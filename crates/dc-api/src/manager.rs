//! The device manager: lists paired devices, matches them to models, runs one session per
//! connected device, reconnects, and answers front ends without ever blocking them (rule D1).
//!
//! Threads and tasks:
//! - [`DeviceManager::start`] builds a multi-thread tokio runtime (2 workers) and a `dc-api`
//!   thread that drives the manager task on it. When the manager task ends (after
//!   [`DeviceManager::shutdown`] or a drop) that thread drops the runtime, outside any async
//!   context.
//! - The manager task lists paired devices at start and again on every [`TransportEvent`]
//!   (events only say "look again"; the listing is the truth). It owns one supervisor task per
//!   connected Sony v1 device.
//! - A supervisor opens the control channel, runs the session, and after a drop or a busy
//!   channel reopens it on the backoff schedule, while the OS still reports the device connected.
//! - Front-end calls only take a short `std` mutex, read `watch` values and `try_send` to a
//!   session; they never wait on the device.
//!
//! Link states a Sony v1 device goes through: `NotConnected` → `Connecting` → `Connected`
//! (session running) → on a drop `Lost { at }` (set by the session), immediately replaced by
//! `Reconnecting { lost_at: at }` if the OS still reports the device connected, or left as
//! `Lost` if not. A busy control channel shows `Connected` (audio is connected) with every
//! reading `Error(ControlChannelBusy)`.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dc_core::{Brand, Clock, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::model::{
    DeviceFacts, Family, MatchResult, ModelEntry, ModelMatch, Uuid128, match_device,
};
use dc_transport::{
    BtAddr, PERMISSION_DENIED, PairedDevice, Transport, TransportError, TransportEvent,
};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use tracing::{debug, info, info_span, warn};

use crate::confirm::{Confirmation, FORGET_EFFECT};
use crate::device_id::device_id;
use crate::events::{DeviceEvent, Hub};
use crate::frames::{FrameSink, Tap};
use crate::session::SessionCommand;
use crate::snapshot::listening_modes_of;
use crate::ticket::{Completer, Repaint, Ticket};
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod start;
mod supervisor;

pub use start::SYSTEM_START_TIMEOUT;

/// The default reconnect backoff, in milliseconds; the last delay repeats.
pub const DEFAULT_BACKOFF_MS: [u64; 5] = [1000, 2000, 5000, 10_000, 30_000];

/// The shortest reconnect delay, in milliseconds: a shorter configured delay is raised to this,
/// so a reopen never runs in a busy loop (rule D9).
const MIN_BACKOFF_MS: u64 = 100;

/// Readings of a Sony device whose protocol v2 is not ported.
pub(crate) const SONY_V2_REASON: &str = "Sony protocol v2 is not ported yet";
/// Appended to a refusal's reason: how to make device-center try again.
pub const REFUSAL_RETRY_HINT: &str =
    "If this stays after you fix it, switch the headphones off and on to try again.";

/// Appended to a refused device's reason once the OS event stream has ended.
pub const EVENTS_CLOSED_HINT: &str = "device-center stopped receiving Bluetooth connection events, so it cannot tell whether this device is connected; restart device-center to check again.";

const NOT_RECOGNISED: &str = "this device's model is not recognised";

/// How the manager runs.
#[derive(Clone, PartialEq, Eq)]
pub struct ManagerConfig {
    /// The key device ids are derived with (see [`load_or_create_id_key`]).
    ///
    /// [`load_or_create_id_key`]: crate::load_or_create_id_key
    pub id_key: [u8; 32],
    /// Delays before each reopen attempt, in milliseconds; the last one repeats, and the
    /// schedule starts over after a successful init. Empty means [`DEFAULT_BACKOFF_MS`]. A delay
    /// below 100 ms is raised to 100 ms, so a reopen never runs in a busy loop.
    pub reconnect_backoff_ms: Vec<u64>,
    /// Where every raw chunk of every control-channel link goes, if anywhere (for
    /// `dc --trace-frames` and `dc record`; see [`frames`](crate::frames)). `None` by default:
    /// raw frames are never logged unless asked for (rule D8).
    pub frames: Option<FrameSink>,
}

impl ManagerConfig {
    /// A configuration with this key and the default backoff.
    pub fn new(id_key: [u8; 32]) -> Self {
        Self {
            id_key,
            reconnect_backoff_ms: DEFAULT_BACKOFF_MS.to_vec(),
            frames: None,
        }
    }

    /// The delay before reopen attempt `attempt` (0-based), at least `MIN_BACKOFF_MS`.
    pub(crate) fn backoff_ms(&self, attempt: usize) -> u64 {
        let schedule = if self.reconnect_backoff_ms.is_empty() {
            &DEFAULT_BACKOFF_MS[..]
        } else {
            &self.reconnect_backoff_ms[..]
        };
        schedule
            .get(attempt)
            .or(schedule.last())
            .copied()
            .unwrap_or(1000)
            .max(MIN_BACKOFF_MS)
    }
}

impl fmt::Debug for ManagerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagerConfig")
            .field("id_key", &"<hidden>")
            .field("reconnect_backoff_ms", &self.reconnect_backoff_ms)
            .field("frames", &self.frames)
            .finish()
    }
}

/// What the model table says about a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// No Sony UUID, or no table entry matches.
    NotRecognised,
    /// A Sony UUID, but the OS has not reported the modalias yet (re-checked on every event).
    NeedsModalias,
    /// A Sony protocol v2 model (not ported).
    SonyV2(&'static ModelEntry),
    /// A Sony protocol v1 model: a session can run.
    SonyV1 {
        model: &'static ModelEntry,
        profile: Uuid128,
    },
}

impl Kind {
    fn of(device: &PairedDevice) -> Self {
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        match match_device(&facts) {
            MatchResult::NotSupported => Self::NotRecognised,
            MatchResult::NeedsModalias => Self::NeedsModalias,
            MatchResult::Matched(ModelMatch {
                model,
                family: Family::SonyV2,
                ..
            }) => Self::SonyV2(model),
            MatchResult::Matched(ModelMatch {
                model,
                family: Family::SonyV1,
                profile_uuid,
            }) => Self::SonyV1 {
                model,
                profile: profile_uuid,
            },
        }
    }

    /// The snapshot of a device of this kind that has no session: model readings, and the link
    /// as the OS reports it (`connected_since` is when it was first seen connected).
    fn snapshot(
        self,
        id: DeviceId,
        name: Option<String>,
        connected_since: Option<Timestamp>,
    ) -> DeviceSnapshot {
        let link = connected_since.map_or(LinkState::NotConnected { last_seen: None }, |since| {
            LinkState::Connected { since }
        });
        match self {
            Self::NotRecognised | Self::NeedsModalias => {
                let mut s = DeviceSnapshot::not_connected(id, name, None, None);
                s.link = link;
                s.listening = Reading::Error(ReadError::ModelNotRecognised);
                s.equalizer = Reading::Error(ReadError::ModelNotRecognised);
                s.firmware = Reading::Error(ReadError::ModelNotRecognised);
                s.speak_to_chat = Reading::Error(ReadError::ModelNotRecognised);
                s.speak_to_chat_config = Reading::Error(ReadError::ModelNotRecognised);
                s.dsee = Reading::Error(ReadError::ModelNotRecognised);
                s.pause_when_taken_off = Reading::Error(ReadError::ModelNotRecognised);
                s.auto_power_off = Reading::Error(ReadError::ModelNotRecognised);
                s.voice_notifications = Reading::Error(ReadError::ModelNotRecognised);
                s.paired_hosts = Reading::Error(ReadError::ModelNotRecognised);
                s
            }
            Self::SonyV2(model) => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.link = link;
                s.brand = Some(Brand::Sony);
                s.parts = model.parts;
                s.battery = model
                    .parts
                    .iter()
                    .map(|part| dc_core::PartReading {
                        part: *part,
                        reading: v2_unsupported(),
                    })
                    .collect();
                s.listening = v2_unsupported();
                s.equalizer = v2_unsupported();
                s.firmware = v2_unsupported();
                s.speak_to_chat = v2_unsupported();
                s.speak_to_chat_config = v2_unsupported();
                s.dsee = v2_unsupported();
                s.pause_when_taken_off = v2_unsupported();
                s.auto_power_off = v2_unsupported();
                s.voice_notifications = v2_unsupported();
                s.paired_hosts = v2_unsupported();
                s
            }
            // The supervisor takes the link from here once the device is connected.
            Self::SonyV1 { model, .. } => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.brand = Some(Brand::Sony);
                s.parts = model.parts;
                s.listening_modes = listening_modes_of(&model.caps);
                s
            }
        }
    }
}

/// A transport error for logs: its kind only. `Os` text can carry OS device paths, which hold
/// the address (rule D7), so it is never logged.
pub(crate) fn error_kind(error: &TransportError) -> &'static str {
    match error {
        TransportError::AdapterMissing => "adapter missing",
        TransportError::AdapterOff => "adapter off",
        TransportError::NotPaired => "not paired",
        TransportError::NotConnected => "not connected",
        TransportError::ProfileBusy => "profile busy",
        TransportError::Timeout => "timeout",
        TransportError::Os(_) => "OS Bluetooth stack error",
        TransportError::Unsupported { .. } => "unsupported",
        TransportError::PermissionDenied => "permission denied",
    }
}

/// Why the OS refuses to open this device at all, if that is what `error` says. Exhaustive: a new
/// transport error must be placed here (rule A3).
pub(crate) fn refusal(error: &TransportError) -> Option<&'static str> {
    match error {
        TransportError::Unsupported { reason } => Some(reason),
        TransportError::PermissionDenied => Some(PERMISSION_DENIED),
        TransportError::AdapterMissing
        | TransportError::AdapterOff
        | TransportError::NotPaired
        | TransportError::NotConnected
        | TransportError::ProfileBusy
        | TransportError::Timeout
        | TransportError::Os(_) => None,
    }
}

fn v2_unsupported<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: SONY_V2_REASON.to_owned(),
    }
}

/// Resolves once the manager is shutting down (or its handle is gone).
pub(crate) async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    let _ = cancel.wait_for(|c| *c).await;
}

/// `work`'s output, or `None` if the manager shuts down first (`work` is then dropped).
pub(crate) async fn or_cancelled<T>(
    cancel: &mut watch::Receiver<bool>,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = cancelled(cancel) => None,
        out = work => Some(out),
    }
}

/// Who holds a Sony v1 device's control channel right now.
#[derive(Debug)]
pub(crate) enum Control {
    /// No session: not connected, connecting, or waiting to reconnect.
    Idle,
    /// Another program holds the channel.
    Busy,
    /// The OS refused the open; requests are answered `NotSupported` with this reason.
    Refused(&'static str),
    /// A session runs; requests go here.
    Session(mpsc::Sender<SessionCommand>),
}

struct Entry {
    addr: BtAddr,
    kind: Kind,
    state: watch::Sender<DeviceSnapshot>,
    control: Control,
    /// Whether the OS reported the device connected at the last listing.
    os_connected: watch::Sender<bool>,
    supervised: bool,
    /// Why the OS refused to open the control channel, while that refusal stands. While it is
    /// `Some`, no supervisor is spawned. It is cleared by a `Connected` event for this device,
    /// by a listing that reports the device disconnected, and by a listing that succeeds after
    /// one that failed. `Changed` does not clear it: the OS sends it for any property update, and
    /// neither does a model-match change. A `Connected` event that arrives after the supervisor
    /// ended but before the manager has stored its refusal is lost; it most likely belongs to the
    /// connection just refused.
    refused: Option<&'static str>,
}

/// State shared by the manager task, the supervisors and the front-end handle.
pub(crate) struct Shared {
    devices: Mutex<BTreeMap<DeviceId, Entry>>,
    hub: Arc<Hub>,
    repaint: Repaint,
    runtime: Handle,
    clock: Clock,
    transport: Arc<dyn Transport>,
    config: ManagerConfig,
    cancel: watch::Sender<bool>,
    listed: watch::Sender<Option<Result<(), ApiError>>>,
    /// Set when something the transport's own events may not report has changed the paired
    /// devices (a forget): the manager task lists them again. A permit is kept, so a request made
    /// before the task waits is not lost.
    relist: tokio::sync::Notify,
}

impl Shared {
    fn devices(&self) -> MutexGuard<'_, BTreeMap<DeviceId, Entry>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the control state of device `id`, if it is still the entry whose snapshot is
    /// `state` (a device removed and listed again is a new entry its old supervisor never
    /// touches).
    pub(crate) fn set_control(
        &self,
        id: DeviceId,
        state: &watch::Sender<DeviceSnapshot>,
        control: Control,
    ) {
        if let Some(entry) = self.devices().get_mut(&id)
            && entry.state.same_channel(state)
        {
            entry.control = control;
        }
    }

    /// Whether the OS reports `addr` connected right now (asked directly; a failed listing
    /// counts as not connected).
    pub(crate) async fn os_connected(&self, addr: BtAddr) -> bool {
        match self.transport.paired_devices().await {
            Ok(list) => list.iter().any(|d| d.addr == addr && d.connected),
            Err(error) => {
                debug!(error = error_kind(&error), "listing paired devices failed");
                false
            }
        }
    }

    pub(crate) fn clock(&self) -> &Clock {
        &self.clock
    }

    pub(crate) fn transport(&self) -> &dyn Transport {
        self.transport.as_ref()
    }

    pub(crate) fn config(&self) -> &ManagerConfig {
        &self.config
    }
}

/// The handle front ends use. All methods return at once; answers come as [`Ticket`]s, changes
/// as [`DeviceEvent`]s and a [`Repaint`] call.
pub struct DeviceManager {
    shared: Arc<Shared>,
    shutdown: Option<oneshot::Sender<Completer<()>>>,
}

impl fmt::Debug for DeviceManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceManager").finish_non_exhaustive()
    }
}

impl DeviceManager {
    /// Starts the manager on a runtime the caller owns (tests drive it on a paused clock).
    #[cfg(feature = "testing")]
    pub(crate) fn start_on(
        runtime: &Handle,
        transport: Arc<dyn Transport>,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Self {
        let (manager, task) = Self::build(runtime.clone(), transport, clock, repaint, config);
        runtime.spawn(task);
        manager
    }

    fn build(
        runtime: Handle,
        transport: Arc<dyn Transport>,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let transport = match &config.frames {
            Some(sink) => Arc::new(Tap::new(transport, sink.clone(), config.id_key)),
            None => transport,
        };
        let shared = Arc::new(Shared {
            devices: Mutex::new(BTreeMap::new()),
            hub: Arc::new(Hub::default()),
            repaint,
            runtime,
            clock,
            transport,
            config,
            cancel: watch::Sender::new(false),
            listed: watch::Sender::new(None),
            relist: tokio::sync::Notify::new(),
        });
        let (shutdown, shutdown_rx) = oneshot::channel();
        let task = run(Arc::clone(&shared), shutdown_rx);
        (
            Self {
                shared,
                shutdown: Some(shutdown),
            },
            task,
        )
    }

    /// Every paired device, sorted by name and then by id (rule A7: devices without a name come
    /// after named ones; names compare by their bytes, not by locale). Never blocks.
    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        let mut list: Vec<DeviceSnapshot> = self
            .shared
            .devices()
            .values()
            .map(|e| e.state.borrow().clone())
            .collect();
        list.sort_by(|a, b| {
            (a.name.is_none(), &a.name, a.id).cmp(&(b.name.is_none(), &b.name, b.id))
        });
        list
    }

    /// Answered `Ok` once the paired devices have been listed for the first time, or with the
    /// error the first listing failed with (the manager keeps running and lists again on the
    /// next OS event). Lets a command-line tool wait before reading [`DeviceManager::devices`].
    pub fn listed(&self) -> Ticket<()> {
        let current = self.shared.listed.borrow().clone();
        if let Some(result) = current {
            return Ticket::ready(result);
        }
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let mut rx = self.shared.listed.subscribe();
        self.shared.runtime.spawn(async move {
            let result = match rx.wait_for(Option::is_some).await {
                Ok(value) => value.clone().unwrap_or(Err(ApiError::Shutdown)),
                Err(_) => Err(ApiError::Shutdown),
            };
            completer.complete(result);
        });
        ticket
    }

    /// A bounded stream (256) of change events. When the reader falls behind, changes of one
    /// device merge into one pending event; no session ever waits for a reader. The stream ends
    /// (`recv` yields `None`) once the manager has shut down or its handle was dropped.
    ///
    /// A stream that ends means every device is now not connected: changes after the close are
    /// not delivered, so a front end must show each device as not connected from then on and
    /// never keep drawing its last values as live.
    pub fn subscribe(&self) -> mpsc::Receiver<DeviceEvent> {
        self.shared.hub.subscribe(&self.shared.runtime)
    }

    /// Asks the device to change a setting. The ticket answers once the device confirmed it or
    /// did not ([`WriteOutcome`]); the snapshot shows the write pending meanwhile (rule A5).
    ///
    /// Refusals: [`ApiError::DeviceUnknown`], [`ApiError::NotSupported`] (model not recognised,
    /// or protocol not ported), [`ApiError::ControlChannelBusy`], [`ApiError::NotConnected`]
    /// (also while connecting or reconnecting), [`ApiError::TooManyRequests`], and the
    /// session's own refusals (for example [`ApiError::FeatureNotOnModel`]).
    pub fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        let devices = self.shared.devices();
        let sender = match session_of(devices.get(id)) {
            Ok(sender) => sender,
            Err(error) => return Ticket::ready(Err(error)),
        };
        let (tx, rx) = oneshot::channel();
        match sender.try_send(SessionCommand::Set(setting, tx)) {
            Ok(()) => {
                Ticket::from_reply(&self.shared.runtime, rx, Arc::clone(&self.shared.repaint))
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                Ticket::ready(Err(ApiError::TooManyRequests))
            }
            Err(mpsc::error::TrySendError::Closed(_)) => Ticket::ready(Err(ApiError::NotConnected)),
        }
    }

    /// Asks the device to report its state again. `Ok` means the session accepted the request;
    /// the new readings (or `NoReply`) then arrive as changes. Refusals as for
    /// [`DeviceManager::set`].
    pub fn refresh(&self, id: &DeviceId) -> Ticket<()> {
        let devices = self.shared.devices();
        let result = session_of(devices.get(id)).and_then(|sender| {
            sender
                .try_send(SessionCommand::Refresh)
                .map_err(|error| match error {
                    mpsc::error::TrySendError::Full(_) => ApiError::TooManyRequests,
                    mpsc::error::TrySendError::Closed(_) => ApiError::NotConnected,
                })
        });
        Ticket::ready(result)
    }

    /// Forgets (unpairs) a device from this computer. A sensitive action (rule A4): it needs a
    /// [`Confirmation`] made by [`Confirmation::shown`] once the user has seen a dialog naming
    /// the device, model and effect. The token is used up by the call.
    ///
    /// The ticket answers `Ok` once the OS has removed the pairing. The manager then lists the
    /// paired devices again (it does not wait for the OS's own change event, which can be lost),
    /// and the device leaves [`DeviceManager::devices`] only when that listing no longer has it;
    /// until then its snapshot is the device's, not a guess. Nothing is
    /// retried: a failure answers with its error and the device stays paired.
    ///
    /// Refusals: [`ApiError::InvalidValue`] (`what: "confirmation"`) if the confirmation names
    /// another device or an effect other than [`FORGET_EFFECT`], [`ApiError::DeviceUnknown`],
    /// [`ApiError::NotSupported`] if this OS cannot unpair a device (the reason says where to do
    /// it), and [`ApiError::Transport`] if the OS refused.
    /// A mismatched confirmation is refused before the transport is touched.
    pub fn forget(&self, id: &DeviceId, confirmation: Confirmation) -> Ticket<()> {
        // The token is for this effect only: a dialog that named another sentence (a ring, a
        // reset) never confirms an unpair.
        let effect_is_forget = confirmation.effect() == FORGET_EFFECT;
        if confirmation.consume() != *id || !effect_is_forget {
            return Ticket::ready(Err(ApiError::InvalidValue {
                what: "confirmation",
            }));
        }
        let Some(addr) = self.shared.devices().get(id).map(|e| e.addr) else {
            return Ticket::ready(Err(ApiError::DeviceUnknown));
        };
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let shared = Arc::clone(&self.shared);
        let device = id.short();
        self.shared.runtime.spawn(async move {
            let mut cancel = shared.cancel.subscribe();
            let result = match or_cancelled(&mut cancel, shared.transport.forget(addr)).await {
                Some(Ok(())) => {
                    // The device leaves the list because the manager lists again and the OS no
                    // longer has it, whether or not the OS's own event arrives.
                    shared.relist.notify_one();
                    Ok(())
                }
                Some(Err(TransportError::NotPaired)) => {
                    // The OS does not have the device: it was dropped and its removal event
                    // was lost, or the list is out of date. List again so it leaves.
                    shared.relist.notify_one();
                    Err(ApiError::DeviceUnknown)
                }
                Some(Err(TransportError::Unsupported { reason })) => {
                    Err(ApiError::NotSupported { reason })
                }
                Some(Err(error)) => {
                    debug!(device = %device, error = error_kind(&error), "forget failed");
                    Err(ApiError::Transport(error.to_string()))
                }
                None => Err(ApiError::Shutdown),
            };
            completer.complete(result);
        });
        ticket
    }

    /// Closes every link and stops the manager, cancelling any listing of paired devices in
    /// flight. The ticket answers once every session has ended (each device then shows
    /// `NotConnected` with its values stale); every event stream then ends.
    pub fn shutdown(mut self) -> Ticket<()> {
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        if let Some(shutdown) = self.shutdown.take() {
            // If the manager task is gone the completer comes back and drops: `Shutdown`.
            let _ = shutdown.send(completer);
        }
        self.shared.cancel.send_replace(true);
        ticket
    }
}

/// Dropping the handle shuts the manager down as [`DeviceManager::shutdown`] does, without a
/// ticket: every link is closed and every event stream ends.
impl Drop for DeviceManager {
    fn drop(&mut self) {
        self.shared.cancel.send_replace(true);
    }
}

/// The session a request for this device goes to, or why there is none.
fn session_of(entry: Option<&Entry>) -> Result<&mpsc::Sender<SessionCommand>, ApiError> {
    let entry = entry.ok_or(ApiError::DeviceUnknown)?;
    match entry.kind {
        Kind::NotRecognised | Kind::NeedsModalias => Err(ApiError::NotSupported {
            reason: NOT_RECOGNISED,
        }),
        Kind::SonyV2(_) => Err(ApiError::NotSupported {
            reason: SONY_V2_REASON,
        }),
        Kind::SonyV1 { .. } => match &entry.control {
            Control::Session(sender) => Ok(sender),
            Control::Busy => Err(ApiError::ControlChannelBusy),
            Control::Refused(reason) => Err(ApiError::NotSupported { reason }),
            Control::Idle => Err(ApiError::NotConnected),
        },
    }
}

/// The supervisor tasks; each ends with its device's id and snapshot channel.
type Supervisors = JoinSet<(
    DeviceId,
    watch::Sender<DeviceSnapshot>,
    Option<&'static str>,
)>;

/// The manager task: list, react to events and supervisor exits, shut down (also when the
/// handle is dropped). Every listing races the shutdown, so a listing that never answers cannot
/// hold it up; once every supervisor has ended, every event stream ends.
async fn run(shared: Arc<Shared>, mut shutdown: oneshot::Receiver<Completer<()>>) {
    let mut cancel = shared.cancel.subscribe();
    let mut events = shared.transport.events();
    let mut events_open = true;
    let mut supervisors = Supervisors::new();
    // Whether the last listing failed: the next one that succeeds retries refused opens.
    let mut listing_failed = false;
    async {
        let first = or_cancelled(
            &mut cancel,
            relist(&shared, &mut supervisors, listing_failed, events_open),
        )
        .await;
        listing_failed = matches!(first, Some(Err(_)));
        shared
            .listed
            .send_replace(Some(first.unwrap_or(Err(ApiError::Shutdown))));
        loop {
            tokio::select! {
                biased;
                () = cancelled(&mut cancel) => return,
                Some(done) = supervisors.join_next(), if !supervisors.is_empty() => {
                    // Only the entry this supervisor served: a device removed and listed again
                    // is a new entry with its own supervisor.
                    if let Ok((id, state, refused)) = done
                        && let Some(entry) = shared.devices().get_mut(&id)
                        && entry.state.same_channel(&state)
                    {
                        entry.supervised = false;
                        entry.refused = refused;
                        entry.control = refused.map_or(Control::Idle, Control::Refused);
                    }
                }
                // The OS unpaired a device on our request: list again without waiting for its
                // own event, which a lost one would never deliver.
                () = shared.relist.notified() => {}
                event = events.recv(), if events_open => match event {
                    // A new connection allows one more open of a refused device.
                    Some(TransportEvent::Connected(addr)) => clear_refusals(&shared, addr),
                    Some(TransportEvent::Disconnected(_) | TransportEvent::Changed(_)) => {}
                    None => {
                        warn!("the Bluetooth event stream ended; devices are listed again only when a supervisor ends");
                        events_open = false;
                        // A refused device has no supervisor, so nothing would list it again.
                        mark_refused_events_closed(&shared);
                        continue;
                    }
                },
            }
            // An event, or a supervisor ended (the device may have come back meanwhile).
            let listed = or_cancelled(
                &mut cancel,
                relist(&shared, &mut supervisors, listing_failed, events_open),
            )
            .await;
            let Some(listed) = listed else {
                return;
            };
            listing_failed = listed.is_err();
        }
    }
    .await;
    info!("shutting down");
    while supervisors.join_next().await.is_some() {}
    for entry in shared.devices().values_mut() {
        entry.control = Control::Idle;
    }
    shared.hub.close();
    if let Ok(completer) = shutdown.try_recv() {
        completer.complete(Ok(()));
    }
}

/// Lists paired devices and brings the device table in line: adds and removes devices, updates
/// names and model matches, and starts a supervisor for every connected Sony v1 device without
/// one.
///
/// `recovering` is set when the previous listing failed: a listing that succeeds now clears every
/// refusal (the user may have allowed Bluetooth meanwhile). `events_open` is whether the OS event
/// stream still delivers.
async fn relist(
    shared: &Arc<Shared>,
    supervisors: &mut Supervisors,
    recovering: bool,
    events_open: bool,
) -> Result<(), ApiError> {
    let list = match shared.transport.paired_devices().await {
        Ok(list) => list,
        Err(error) => {
            debug!(error = error_kind(&error), "listing paired devices failed");
            return Err(ApiError::Transport(error.to_string()));
        }
    };
    let now = shared.clock.now();
    let mut changed = Vec::new();
    let mut start = Vec::new();
    {
        let mut devices = shared.devices();
        let seen: Vec<DeviceId> = list
            .iter()
            .map(|d| device_id(&shared.config.id_key, d.addr))
            .collect();
        devices.retain(|id, entry| {
            let keep = seen.contains(id);
            if !keep {
                entry.os_connected.send_replace(false);
                changed.push(*id);
            }
            keep
        });
        if recovering {
            for entry in devices.values_mut() {
                entry.clear_refusal(now);
            }
        }
        for (device, id) in list.iter().zip(seen) {
            if let Some(ready) = upsert(
                shared,
                &mut devices,
                device,
                id,
                Listing { now, events_open },
                &mut changed,
            ) {
                start.push(ready);
            }
        }
    }
    // Added and removed devices; later snapshot changes come through `forward_changes`.
    if !changed.is_empty() {
        for id in changed {
            shared.hub.changed(id);
        }
        (shared.repaint)();
    }
    for (id, addr, kind, state, os_connected) in start {
        let span = info_span!("device", device = %id.short());
        let last_seen = supervisor::connecting(&state);
        supervisors.spawn(supervisor::run(
            Arc::clone(shared),
            supervisor::Target {
                id,
                addr,
                kind,
                last_seen,
            },
            state,
            os_connected,
            span,
        ));
    }
    Ok(())
}

type Start = (
    DeviceId,
    BtAddr,
    supervisor::SessionKind,
    watch::Sender<DeviceSnapshot>,
    watch::Receiver<bool>,
);

/// What a listing knows beyond the devices in it.
#[derive(Clone, Copy)]
struct Listing {
    /// When it was made.
    now: Timestamp,
    /// Whether the OS event stream still delivers.
    events_open: bool,
}

/// Adds or updates one listed device. Returns what a new supervisor needs, if one should start.
fn upsert(
    shared: &Arc<Shared>,
    devices: &mut BTreeMap<DeviceId, Entry>,
    device: &PairedDevice,
    id: DeviceId,
    listing: Listing,
    changed: &mut Vec<DeviceId>,
) -> Option<Start> {
    let now = listing.now;
    let kind = Kind::of(device);
    let since = device.connected.then_some(now);
    let entry = devices.entry(id).or_insert_with(|| {
        debug!(device = %id.short(), ?kind, "device listed");
        changed.push(id);
        let state = watch::Sender::new(kind.snapshot(id, device.name.clone(), since));
        forward_changes(shared, id, &state);
        Entry {
            addr: device.addr,
            kind,
            state,
            control: Control::Idle,
            os_connected: watch::Sender::new(device.connected),
            supervised: false,
            refused: None,
        }
    });
    entry.os_connected.send_replace(device.connected);
    if entry.kind != kind && !entry.supervised {
        debug!(device = %id.short(), ?kind, "model match changed");
        entry.kind = kind;
        entry
            .state
            .send_replace(kind.snapshot(id, device.name.clone(), since));
        // The refusal describes the OS or adapter, not the model, so it stands; the rebuilt
        // snapshot shows it again.
        if let (Some(reason), Kind::SonyV1 { model, profile }) = (entry.refused, kind) {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            entry.state.send_modify(|s| session.refused(s, reason));
        }
    }
    let name = device.name.clone();
    entry.state.send_if_modified(|s| {
        let renamed = s.name != name;
        if renamed {
            s.name = name;
        }
        renamed
    });
    match entry.kind {
        Kind::NotRecognised | Kind::NeedsModalias | Kind::SonyV2(_) => {
            entry
                .state
                .send_if_modified(|s| os_link(&mut s.link, device.connected, now));
            None
        }
        Kind::SonyV1 { model, profile } => {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            if entry.refused.is_some() {
                follow_refused(entry, session, device.connected, listing);
                None
            } else if device.connected && !entry.supervised {
                entry.supervised = true;
                Some((
                    id,
                    entry.addr,
                    session,
                    entry.state.clone(),
                    entry.os_connected.subscribe(),
                ))
            } else {
                None
            }
        }
    }
}

impl Entry {
    /// Allows the next listing to spawn a supervisor again, and takes the refusal off the
    /// snapshot: the device shows as not connected, every reading `NotConnected`, until the next
    /// listing says otherwise (a supervisor then moves it to `Connecting`). Without a refusal it
    /// changes nothing.
    fn clear_refusal(&mut self, now: Timestamp) {
        if self.refused.take().is_none() {
            return;
        }
        if matches!(self.control, Control::Refused(_)) {
            self.control = Control::Idle;
        }
        if let Kind::SonyV1 { model, profile } = self.kind {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            self.state.send_if_modified(|s| {
                let before = s.clone();
                if !matches!(s.link, LinkState::NotConnected { .. }) {
                    s.link = LinkState::NotConnected {
                        last_seen: Some(now),
                    };
                }
                session.unreadable(s, &ReadError::NotConnected);
                *s != before
            });
        }
    }
}

/// Clears the refusal of the device with this address.
fn clear_refusals(shared: &Shared, addr: BtAddr) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        if entry.addr == addr {
            entry.clear_refusal(now);
        }
    }
}

/// With the event stream closed nothing relists a refused device, so none may show as connected.
fn mark_refused_events_closed(shared: &Shared) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        if let (Some(_), Kind::SonyV1 { model, profile }) = (entry.refused, entry.kind) {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            entry.mark_events_closed(session, now);
        }
    }
}

impl Entry {
    /// A refused device whose connection can no longer be followed: not connected as of `now`,
    /// every reading saying so. `refused` stays set, so no open happens either.
    fn mark_events_closed(&self, session: supervisor::SessionKind, now: Timestamp) {
        let Some(reason) = self.refused else {
            return;
        };
        self.state.send_if_modified(|s| {
            let before = s.clone();
            if !matches!(s.link, LinkState::NotConnected { .. }) {
                s.link = LinkState::NotConnected {
                    last_seen: Some(now),
                };
            }
            session.refused_events_closed(s, reason);
            *s != before
        });
    }
}

/// A listed device whose open the OS refused has no supervisor: keep its link following the OS,
/// end the refusal when the listing says it disconnected, and never show it connected once the
/// event stream is closed.
fn follow_refused(
    entry: &mut Entry,
    session: supervisor::SessionKind,
    connected: bool,
    listing: Listing,
) {
    let now = listing.now;
    if !listing.events_open {
        // Nothing would list this device again, so a `Connected` link would outlive the truth.
        entry.mark_events_closed(session, now);
    } else if !connected {
        // A later `connected: true` is a new connection.
        entry.clear_refusal(now);
    } else {
        entry
            .state
            .send_if_modified(|s| os_link(&mut s.link, true, now));
    }
}

/// The link of a device without a session follows what the OS reports. Returns whether it
/// changed.
fn os_link(link: &mut LinkState, connected: bool, now: Timestamp) -> bool {
    let next = match (*link, connected) {
        (LinkState::Connected { .. }, true) | (LinkState::NotConnected { .. }, false) => {
            return false;
        }
        (
            LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
            true,
        ) => LinkState::Connected { since: now },
        (
            LinkState::Connected { .. }
            | LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. },
            false,
        ) => LinkState::NotConnected {
            last_seen: Some(now),
        },
    };
    *link = next;
    true
}

/// Reports every change of the device's snapshot to subscribers and the front end, until the
/// device is removed.
fn forward_changes(shared: &Arc<Shared>, id: DeviceId, state: &watch::Sender<DeviceSnapshot>) {
    let mut rx = state.subscribe();
    let hub = Arc::clone(&shared.hub);
    let repaint = Arc::clone(&shared.repaint);
    shared.runtime.spawn(async move {
        while rx.changed().await.is_ok() {
            hub.changed(id);
            repaint();
        }
    });
}

#[cfg(test)]
mod tests;
