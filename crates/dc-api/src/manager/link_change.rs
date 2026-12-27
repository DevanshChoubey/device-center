//! Connecting and disconnecting a paired device on request.
//!
//! A change counts only when the OS reports it: its connection event for the device, and a
//! listing after that event that agrees (rule A5). Events can be lost, and a listing is a report
//! from the OS too: when the call succeeded and no event has come [`EVENT_WAIT`] later, one listing
//! started then may confirm alone. The answer to the call itself confirms nothing, and nothing is
//! retried.
//!
//! Opening a control channel can bring a device back (BlueZ `ConnectProfile`), so while a
//! disconnect waits for its answer no supervisor opens one: an open in flight is dropped first,
//! and a dropped session waits. A running session is left alone; it ends when the OS drops its
//! link. If it makes the earbuds ring (find my earbuds), they are told to stop first, see `sound`.
//! Once disconnected, nothing here opens the device until the OS lists it connected again.

use std::sync::Arc;
use std::time::Duration;

use dc_core::DeviceId;
use dc_transport::{BtAddr, TransportError, TransportEvent};
use tokio::sync::{OwnedMutexGuard, oneshot, watch};
use tracing::debug;

use super::{DeviceManager, Entry, Shared, error_kind, or_cancelled};
use crate::ticket::Ticket;
use crate::{ApiError, DeviceSnapshot};

/// How long one request may take, from the call to the OS reporting the change. Our choice: longer
/// than BlueZ needs to give up on a device that is switched off.
const CHANGE_LIMIT: Duration = Duration::from_secs(30);

/// How long after a successful call the event may take before a new listing is read for it.
const EVENT_WAIT: Duration = Duration::from_secs(5);

const NOT_HERE: &str = "connecting and disconnecting devices is not available on this system";

/// How a connect or disconnect request ended well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LinkChange {
    /// The OS reported the change.
    Changed,
    /// The device was already connected (or disconnected), so the OS was not asked.
    Already,
}

/// Whether control channels may be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Yes.
    Open,
    /// No: a disconnect is waiting for its answer.
    Disconnecting,
    /// No: disconnected on request, and the OS has not listed it connected since.
    Disconnected,
}

/// What lets the next listing confirm a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Evidence {
    /// Nothing does.
    None,
    /// A listing that starts from now on, once.
    NextListing,
    /// That listing has started.
    ThisListing,
    /// The OS sent the matching event since the request.
    Event,
}

/// The request a device is waiting on.
struct Pending {
    connect: bool,
    evidence: Evidence,
    done: oneshot::Sender<()>,
}

/// The connect and disconnect state of one listed device.
pub(super) struct LinkRequests {
    phase: watch::Sender<Phase>,
    /// Held while a control channel is being opened.
    opening: Arc<tokio::sync::Mutex<()>>,
    pending: Option<Pending>,
}

impl LinkRequests {
    pub(super) fn new() -> Self {
        Self {
            phase: watch::Sender::new(Phase::Open),
            opening: Arc::default(),
            pending: None,
        }
    }

    /// A listing is about to be read.
    pub(super) fn listing_starts(&mut self) {
        if let Some(p) = &mut self.pending
            && p.evidence == Evidence::NextListing
        {
            p.evidence = Evidence::ThisListing;
        }
    }

    /// Takes in what a listing says, which may answer a pending request; a device disconnected on request may be opened again once it is listed connected.
    pub(super) fn listed(&mut self, connected: bool) {
        if connected && *self.phase.borrow() == Phase::Disconnected {
            self.phase.send_replace(Phase::Open);
        }
        let confirmed = self.pending.take_if(|p| {
            let counts = match p.evidence {
                Evidence::Event => true,
                Evidence::ThisListing => {
                    p.evidence = Evidence::None;
                    true
                }
                Evidence::None | Evidence::NextListing => false,
            };
            counts && p.connect == connected
        });
        if let Some(pending) = confirmed {
            if !connected {
                self.phase.send_replace(Phase::Disconnected);
            }
            let _ = pending.done.send(());
        }
    }

    /// Whether a supervisor may start.
    pub(super) fn may_open(&self) -> bool {
        *self.phase.borrow() == Phase::Open
    }

    pub(super) fn gate(&self) -> Gate {
        Gate {
            phase: self.phase.subscribe(),
            opening: Arc::clone(&self.opening),
        }
    }
}

/// A supervisor's view of its device's [`LinkRequests`].
pub(super) struct Gate {
    phase: watch::Receiver<Phase>,
    opening: Arc<tokio::sync::Mutex<()>>,
}

impl Gate {
    /// Waits while a disconnect is being answered. Returns whether a control channel may be
    /// opened after it.
    pub(super) async fn may_open(&mut self) -> bool {
        self.phase
            .wait_for(|p| *p != Phase::Disconnecting)
            .await
            .is_ok_and(|p| *p == Phase::Open)
    }

    /// Resolves once a control channel may no longer be opened because of a disconnect. A device
    /// that left the listing is not one: its supervisor sees that itself.
    pub(super) async fn closed(&mut self) {
        if self.phase.wait_for(|p| *p != Phase::Open).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    /// Held while opening; a disconnect waits for it before it asks the OS.
    pub(super) async fn opening(&self) -> OwnedMutexGuard<()> {
        Arc::clone(&self.opening).lock_owned().await
    }

    /// Whether the device went away because it was asked to.
    pub(super) fn disconnect_asked(&self) -> bool {
        *self.phase.borrow() != Phase::Open
    }
}

/// Notes an OS connection event for the request that waits for it. The listing that follows
/// decides.
pub(super) fn note_event(shared: &Shared, event: TransportEvent) {
    let (addr, connected) = match event {
        TransportEvent::Connected(addr) => (addr, true),
        TransportEvent::Disconnected(addr) => (addr, false),
        TransportEvent::Changed(_) | TransportEvent::Adapter => return,
    };
    for entry in shared.devices().values_mut().filter(|e| e.addr == addr) {
        if let Some(pending) = &mut entry.link.pending
            && pending.connect == connected
        {
            pending.evidence = Evidence::Event;
        }
    }
}

impl DeviceManager {
    /// Connects a paired device. The ticket answers once the OS reports it connected; the device's
    /// snapshot follows the OS meanwhile.
    ///
    /// Refusals: [`ApiError::DeviceUnknown`], [`ApiError::WritePending`] (an earlier connect or
    /// disconnect of this device is not answered yet), [`ApiError::NotSupported`] (not on this
    /// system), [`ApiError::BluetoothOff`], [`ApiError::NoBluetoothAdapter`], [`ApiError::BluetoothServiceGone`],
    /// [`ApiError::PermissionDenied`], [`ApiError::ConnectFailed`], [`ApiError::LinkNotConfirmed`]
    /// and [`ApiError::Transport`].
    /// Nothing is retried.
    pub fn connect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        self.change_link(id, true)
    }

    /// Disconnects a device, which stays paired. The ticket answers once the OS reports it
    /// disconnected. device-center does not open the device again until it is connected again.
    ///
    /// Refusals as for [`DeviceManager::connect`], without [`ApiError::ConnectFailed`]. After one
    /// the device's session goes on if the OS still lists it connected.
    pub fn disconnect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        self.change_link(id, false)
    }

    /// The device of the last connect asked for through this manager (by the app, a shortcut
    /// or `dcx` through the app) that the OS confirmed; `None` before one. Kept for this run only;
    /// the app stores it.
    pub fn last_connected(&self) -> Option<DeviceId> {
        *self
            .shared
            .last_connected
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn change_link(&self, id: &DeviceId, connect: bool) -> Ticket<LinkChange> {
        let (done, reported) = oneshot::channel();
        let request = {
            let mut devices = self.shared.devices();
            let Some(entry) = devices.get_mut(id) else {
                return Ticket::ready(Err(ApiError::DeviceUnknown));
            };
            if entry.link.pending.is_some() {
                return Ticket::ready(Err(ApiError::WritePending));
            }
            entry.link.pending = Some(Pending {
                connect,
                evidence: Evidence::None,
                done,
            });
            Request {
                shared: Arc::clone(&self.shared),
                id: *id,
                addr: entry.addr,
                state: entry.state.clone(),
                connect,
            }
        };
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let shared = Arc::clone(&self.shared);
        let id = *id;
        self.shared.runtime.spawn(async move {
            let mut cancel = request.shared.cancel.subscribe();
            let work = tokio::time::timeout(CHANGE_LIMIT, request.run(reported));
            let result = match or_cancelled(&mut cancel, work).await {
                Some(Ok(result)) => result,
                Some(Err(_)) => Err(ApiError::LinkNotConfirmed { connected: connect }),
                None => Err(ApiError::Shutdown),
            };
            // Before the answer, so the caller can ask again at once.
            drop(request);
            if connect && result == Ok(LinkChange::Changed) {
                *shared
                    .last_connected
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(id);
            }
            completer.complete(result);
        });
        ticket
    }
}

/// One connect or disconnect. Dropping it ends the request: the next one may be made, and a
/// device that did not disconnect may be opened again.
struct Request {
    shared: Arc<Shared>,
    id: DeviceId,
    addr: BtAddr,
    /// Tells the entry from a later one of the same device.
    state: watch::Sender<DeviceSnapshot>,
    connect: bool,
}

impl Request {
    /// Runs `f` on the device's entry, if it is still listed.
    fn with_entry<T>(&self, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        self.shared
            .devices()
            .get_mut(&self.id)
            .filter(|e| e.state.same_channel(&self.state))
            .map(f)
    }

    /// Whether the OS lists the device connected now.
    async fn listed(&self) -> Result<bool, ApiError> {
        match self.shared.transport.list().await {
            Ok(list) => {
                if let Some(device) = list.devices.iter().find(|d| d.addr == self.addr) {
                    return Ok(device.connected);
                }
                match list.unread.into_iter().find(|d| d.addr == self.addr) {
                    Some(device) => Err(ApiError::Transport(device.error.to_string())),
                    None => Err(ApiError::DeviceUnknown),
                }
            }
            Err(error) => Err(super::table::said(&error)),
        }
    }

    async fn run(&self, mut reported: oneshot::Receiver<()>) -> Result<LinkChange, ApiError> {
        if self.listed().await? == self.connect {
            return Ok(LinkChange::Already);
        }
        let transport = &self.shared.transport;
        let call = if self.connect {
            transport.connect(self.addr)
        } else {
            self.stop_opening().await;
            // The OS drops the session's link, which then cannot stop earbuds that ring.
            super::sound::stop(&self.shared, &self.id).await;
            transport.disconnect(self.addr)
        };
        tokio::pin!(call);
        let mut answered = false;
        let event_wait = tokio::time::sleep(EVENT_WAIT);
        tokio::pin!(event_wait);
        let mut waiting_for_event = false;
        loop {
            tokio::select! {
                biased;
                // The entry, and the sender in it, go when the device leaves the listing.
                done = &mut reported => {
                    return done.map(|()| LinkChange::Changed).map_err(|_| ApiError::DeviceUnknown);
                }
                result = &mut call, if !answered => {
                    answered = true;
                    waiting_for_event = result.is_ok();
                    let now = tokio::time::Instant::now();
                    event_wait.as_mut().reset(now.checked_add(EVENT_WAIT).unwrap_or(now));
                    if let Err(error) = result {
                        debug!(
                            device = %self.id.short(),
                            connect = self.connect,
                            error = error_kind(&error),
                            "link change failed"
                        );
                        // The OS can refuse and still have made the change (one profile of
                        // several failed); then its event is on the way.
                        if self.listed().await != Ok(self.connect) {
                            return Err(self.refusal(&error));
                        }
                    }
                    self.shared.relist.notify_one();
                }
                () = &mut event_wait, if waiting_for_event => {
                    waiting_for_event = false;
                    self.with_entry(|e| {
                        if let Some(p) = &mut e.link.pending
                            && p.evidence == Evidence::None
                        {
                            p.evidence = Evidence::NextListing;
                        }
                    });
                    self.shared.relist.notify_one();
                }
            }
        }
    }

    /// Ends an open in flight and keeps supervisors from opening until this request ends.
    async fn stop_opening(&self) {
        let opening = self.with_entry(|e| {
            e.link.phase.send_replace(Phase::Disconnecting);
            Arc::clone(&e.link.opening)
        });
        if let Some(opening) = opening {
            drop(opening.lock().await);
        }
    }

    fn refusal(&self, error: &TransportError) -> ApiError {
        match error {
            TransportError::NotOnThisPlatform => ApiError::NotSupported { reason: NOT_HERE },
            TransportError::Unsupported { reason } => ApiError::NotSupported { reason },
            TransportError::PermissionDenied => ApiError::PermissionDenied,
            TransportError::NotPaired => ApiError::DeviceUnknown,
            TransportError::AdapterOff => ApiError::BluetoothOff,
            TransportError::AdapterMissing => ApiError::NoBluetoothAdapter,
            TransportError::ServiceGone => ApiError::BluetoothServiceGone,
            TransportError::NotConnected
            | TransportError::ProfileBusy
            | TransportError::HeldBySystem
            | TransportError::ConnectionRefused
            | TransportError::Timeout
            | TransportError::ServiceNotFound
            | TransportError::Os(_) => {
                if self.connect {
                    ApiError::ConnectFailed
                } else {
                    ApiError::Transport(error.to_string())
                }
            }
        }
    }
}

impl Drop for Request {
    fn drop(&mut self) {
        self.with_entry(|e| {
            e.link.pending = None;
            let connected = *e.os_connected.borrow();
            e.link.phase.send_if_modified(|p| {
                let unanswered = *p == Phase::Disconnecting;
                if unanswered {
                    *p = if connected {
                        Phase::Open
                    } else {
                        Phase::Disconnected
                    };
                }
                unanswered
            });
        });
        // Nothing was opened meanwhile, and an `Already` can mean the list is out of date.
        self.shared.relist.notify_one();
    }
}
