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
//!   connected Sony v1, Sony v2 or Galaxy Buds device whose model has a ported session.
//! - A supervisor opens the control channel, runs the session, and after a drop or a busy
//!   channel reopens it on the backoff schedule, while the OS still reports the device connected.
//! - Front-end calls only take a short `std` mutex, read `watch` values and `try_send` to a
//!   session; they never wait on the device.
//!
//! Link states a Sony v1, Sony v2 or Galaxy device goes through: `NotConnected` → `Connecting` →
//! `Connected` (session running) → on a drop `Lost { at }` (set by the session), immediately
//! replaced by `Reconnecting { lost_at: at }` if the OS still reports the device connected, or left as
//! `Lost` if not. A busy control channel shows `Connected` (audio is connected) with every
//! reading `Error(ControlChannelBusy)`.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dc_core::{Clock, DeviceId};
use dc_protocol::bose::guard::nothing_sent as bose_nothing_sent;
use dc_protocol::soundcore::guard::nothing_sent;
use dc_transport::{BtAddr, Transport, TransportError, TransportEvent};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use tracing::{debug, info, warn};

use crate::check::CheckControl;
use crate::check::journal::Journal;
use crate::confirm::{Confirmation, FIND_EFFECT, FORGET_EFFECT, PairConfirmation};
use crate::events::{DeviceEvent, Hub};
use crate::frames::{FrameSink, PROTOCOL_GFPS, PROTOCOL_V2, Tap};
use crate::oppo::{FIND_NEEDS_CONFIRMATION, FindAction, OppoSetting};
use crate::pairing::{self, Pairing};
use crate::scan::Scan;
use crate::session::SessionCommand;
use crate::ticket::{Completer, Repaint, Ticket};
use crate::{ApiError, DeviceSnapshot, GalaxySetting, ListedBy, Setting, WriteOutcome};

mod discovery;
mod kind;
mod link_change;
mod refusal;
mod sound;
mod start;
mod steady;
mod supervisor;
mod table;

pub(crate) use kind::{Kind, row_in_use};
use refusal::{Refusal, clear_refusals, mark_refused_events_closed, refusal};
use table::relist;

pub use link_change::LinkChange;
pub use start::SYSTEM_START_TIMEOUT;

/// The default reconnect backoff, in milliseconds; the last delay repeats.
pub const DEFAULT_BACKOFF_MS: [u64; 5] = [1000, 2000, 5000, 10_000, 30_000];

/// How long until the devices are listed again after one could not be read.
const UNREAD_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

/// The shortest reconnect delay, in milliseconds: a shorter configured delay is raised to this,
/// so a reopen never runs in a busy loop (rule D9).
const MIN_BACKOFF_MS: u64 = 100;

/// Appended to a refusal's reason when a retry can change it (permission, not an unsupported
/// link): how to make device-center try again.
pub const REFUSAL_RETRY_HINT: &str =
    "If this stays after you fix it, switch the headphones off and on to try again.";

/// Appended to a refused device's reason once the OS event stream has ended.
pub const EVENTS_CLOSED_HINT: &str = "device-center stopped receiving Bluetooth connection events, so it cannot tell whether this device is connected; restart device-center to check again.";

const NOT_RECOGNISED: &str = "this device's model is not recognised";
/// Why a request is refused while the OS has not read the device's identity facts.
const NOT_IDENTIFIED: &str = "this device has not been identified yet";

/// How the manager runs.
#[derive(Clone, PartialEq, Eq)]
pub struct ManagerConfig {
    /// The key device ids are derived with (see [`load_or_create_id_key`]).
    ///
    /// [`load_or_create_id_key`]: crate::load_or_create_id_key
    pub id_key: [u8; 32],
    /// Delays before each reopen attempt, in milliseconds; the last one repeats, and the
    /// schedule starts over after a successful init, unless the device's last sessions were all
    /// short (`manager/steady.rs`). Empty means [`DEFAULT_BACKOFF_MS`]. A delay
    /// below 100 ms is raised to 100 ms, so a reopen never runs in a busy loop.
    pub reconnect_backoff_ms: Vec<u64>,
    /// Where every raw chunk of every control-channel link goes, if anywhere (for
    /// `dcx --trace-frames` and `dcx record`; see [`frames`](crate::frames)). `None` by default:
    /// raw frames are never logged unless asked for (rule D8).
    pub frames: Option<FrameSink>,
    /// The challenge a Xiaomi session sends in its handshake. `None` by default: a fresh random
    /// one on every link. Replays fix it, so the recorded answer matches (see
    /// [`testing::replay_challenge`](crate::testing::replay_challenge)).
    pub xiaomi_challenge: Option<[u8; 16]>,
    /// Never opens a device's control channel on its own: every device is only what the system
    /// says of it, paired and connected or not, and nothing is read (see
    /// [`passive`](crate::passive)). `false` by default.
    pub passive: bool,
    /// Whether the link to AirPods is opened only after the person chose that for the device
    /// ([`DeviceManager::set_apple_link`]). [`DeviceManager::start_system`] sets it on macOS,
    /// which talks to them itself. `false` by default.
    pub asks_before_apples_link: bool,
    /// The folder those choices are kept in, so that they last.
    pub apple_link_dir: Option<std::path::PathBuf>,
}

impl ManagerConfig {
    /// A configuration with this key and the default backoff.
    pub fn new(id_key: [u8; 32]) -> Self {
        Self {
            id_key,
            reconnect_backoff_ms: DEFAULT_BACKOFF_MS.to_vec(),
            frames: None,
            xiaomi_challenge: None,
            passive: false,
            asks_before_apples_link: false,
            apple_link_dir: None,
        }
    }

    /// How many attempts make one round: one per delay of the schedule.
    pub(crate) fn round(&self) -> usize {
        match self.reconnect_backoff_ms.len() {
            0 => DEFAULT_BACKOFF_MS.len(),
            delays => delays,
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
            .field(
                "xiaomi_challenge",
                &self.xiaomi_challenge.map(|_| "<fixed>"),
            )
            .field("passive", &self.passive)
            .field("asks_before_apples_link", &self.asks_before_apples_link)
            .finish_non_exhaustive()
    }
}

/// A transport error for logs: its kind only. `Os` text can carry OS device paths, which hold
/// the address (rule D7), so it is never logged.
pub(crate) fn error_kind(error: &TransportError) -> &'static str {
    match error {
        TransportError::AdapterMissing => "adapter missing",
        TransportError::ServiceGone => "Bluetooth service gone",
        TransportError::AdapterOff => "adapter off",
        TransportError::NotPaired => "not paired",
        TransportError::NotConnected => "not connected",
        TransportError::ProfileBusy => "profile busy",
        TransportError::HeldBySystem => "profile held by the system",
        TransportError::ConnectionRefused => "refused by the device",
        TransportError::Timeout => "timeout",
        TransportError::NotOnThisPlatform => "not on this platform",
        TransportError::ServiceNotFound => "no such control channel",
        TransportError::Os(_) => "OS Bluetooth stack error",
        TransportError::Unsupported { .. } => "unsupported",
        TransportError::PermissionDenied => "permission denied",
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

/// Who holds a Sony v1, Sony v2 or Galaxy device's control channel right now.
#[derive(Debug)]
pub(crate) enum Control {
    /// No session: not connected, connecting, or waiting to reconnect.
    Idle,
    /// Another program holds the channel.
    Busy,
    /// The computer's own Bluetooth service holds it.
    HeldBySystem,
    /// The device has not answered an open for a whole round of attempts; more follow.
    NoAnswer,
    /// A whole round of attempts failed, and the device refused the last one; more follow.
    RefusedByDevice,
    /// A whole round of attempts failed, the last one in the system; more follow.
    NotOpened,
    /// The OS refused the open; requests are answered `NotSupported` with its reason.
    Refused(Refusal),
    /// No link is opened until the person asks for it (`apple_link`): why.
    NotChosen,
    /// A session runs; requests go here.
    Session(mpsc::Sender<SessionCommand>),
}

struct Entry {
    addr: BtAddr,
    kind: Kind,
    /// The numbers of its maker and its product, from the modalias.
    ids: Option<(u16, u16)>,
    state: watch::Sender<DeviceSnapshot>,
    control: Control,
    /// Whether the OS reported the device connected at the last listing.
    os_connected: watch::Sender<bool>,
    supervised: bool,
    /// Whether it was listed without its facts, because the OS failed to read them.
    unread: bool,
    /// Why the OS refused to open the control channel, while that refusal stands. While it is
    /// `Some`, no supervisor is spawned. It is cleared by a `Connected` event for this device,
    /// by a listing that reports the device disconnected, and by a listing that succeeds after
    /// one that failed. `Changed` does not clear it: the OS sends it for any property update, and
    /// neither does a model-match change. A `Connected` event that arrives after the supervisor
    /// ended but before the manager has stored its refusal is lost; it most likely belongs to the
    /// connection just refused.
    refused: Option<Refusal>,
    /// Connecting and disconnecting it on request.
    link: link_change::LinkRequests,
}

impl Entry {
    /// What a front end is told of the device: its state, and whether its name alone lists it.
    /// That is a fact about the kind, so no session has to keep it.
    fn snapshot(&self) -> DeviceSnapshot {
        let mut s = self.state.borrow().clone();
        if self.kind.tried_by_name() {
            s.listed_by = ListedBy::Name;
        }
        s
    }
}

/// State shared by the manager task, the supervisors and the front-end handle.
pub(crate) struct Shared {
    devices: Mutex<BTreeMap<DeviceId, Entry>>,
    hub: Arc<Hub>,
    repaint: Repaint,
    runtime: Handle,
    clock: Clock,
    transport: Arc<dyn Transport>,
    /// What happened on every link, for "Check my device".
    pub(crate) journal: Arc<Journal>,
    /// The device a check runs for: if it waits for its next attempt, that is made now.
    pub(crate) check_now: watch::Sender<Option<DeviceId>>,
    config: ManagerConfig,
    cancel: watch::Sender<bool>,
    listed: watch::Sender<Option<Result<(), ApiError>>>,
    /// Set when something the transport's own events may not report has changed the paired
    /// devices (a forget): the manager task lists them again. A permit is kept, so a request made
    /// before the task waits is not lost.
    relist: tokio::sync::Notify,
    /// The live scan and the single pairing slot.
    scans: Mutex<crate::scan::Registry>,
    /// The tasks answering `dcx`, which the manager task waits for before it ends: the runtime
    /// is dropped after it, which would cut a closing server off.
    servers: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    /// The device of the last connect asked for here (the app, a shortcut, `dcx` through the
    /// app) that the OS confirmed.
    last_connected: Mutex<Option<DeviceId>>,
    /// What a person tries on their own earbuds, and what they opened.
    pub(crate) buds: crate::buds_trials::Desk,
    /// The curves kept before they were changed.
    pub(crate) curves: crate::saved_curves::Curves,
    /// Where the person chose a link to AirPods.
    pub(crate) apple_links: crate::apple_link::Desk,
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
        match self.transport.list().await {
            Ok(list) => {
                list.devices.iter().any(|d| d.addr == addr && d.connected)
                    || list.unread.iter().any(|d| d.addr == addr && d.connected)
            }
            Err(error) => {
                debug!(error = error_kind(&error), "listing paired devices failed");
                false
            }
        }
    }

    pub(crate) fn scans(&self) -> MutexGuard<'_, crate::scan::Registry> {
        self.scans.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn runtime(&self) -> &Handle {
        &self.runtime
    }

    pub(crate) fn repaint(&self) -> &Repaint {
        &self.repaint
    }

    /// Ends the manager: at once, or once the old value of a trial that runs is back.
    fn end(self: &Arc<Self>) {
        if !self.buds.say_no() {
            self.cancel.send_replace(true);
            return;
        }
        let shared = Arc::clone(self);
        self.runtime.spawn(async move {
            shared.buds.over().await;
            shared.cancel.send_replace(true);
        });
    }

    /// Becomes `true` once the manager is shutting down.
    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.cancel.subscribe()
    }

    /// A change stream of the device table, for a task that waits for a device to be listed.
    pub(crate) fn subscribe_hub(&self) -> mpsc::Receiver<DeviceEvent> {
        self.hub.subscribe(&self.runtime)
    }

    /// Asks the supervisor to list the OS's devices again (after a change the transport's own
    /// events may not report, such as a forget).
    pub(crate) fn request_relist(&self) {
        self.relist.notify_one();
    }

    /// A copy of the snapshot of device `id`, if the manager lists it.
    pub(crate) fn snapshot_of(&self, id: DeviceId) -> Option<DeviceSnapshot> {
        self.devices().get(&id).map(Entry::snapshot)
    }

    /// Whether the manager lists device `id` now.
    pub(crate) fn is_listed(&self, id: DeviceId) -> bool {
        self.devices().contains_key(&id)
    }

    /// The ids of all listed devices.
    pub(crate) fn listed_ids(&self) -> Vec<DeviceId> {
        self.devices().keys().copied().collect()
    }

    /// Where requests to the session of device `id` go, and what it says; or why there is none.
    pub(crate) fn session_line(
        &self,
        id: DeviceId,
    ) -> Result<
        (
            mpsc::Sender<SessionCommand>,
            watch::Receiver<DeviceSnapshot>,
        ),
        ApiError,
    > {
        let devices = self.devices();
        let entry = devices.get(&id);
        let sender = session_of(entry)?.clone();
        let entry = entry.ok_or(ApiError::DeviceUnknown)?;
        Ok((sender, entry.state.subscribe()))
    }

    /// What `f` makes of device `id`: its snapshot, its kind, and whether the system lists it
    /// connected. `None` when it is not listed.
    pub(crate) fn with_entry<T>(
        &self,
        id: DeviceId,
        f: impl FnOnce(DeviceSnapshot, Kind, bool) -> T,
    ) -> Option<T> {
        let devices = self.devices();
        let entry = devices.get(&id)?;
        let connected = *entry.os_connected.borrow();
        Some(f(entry.snapshot(), entry.kind, connected))
    }

    /// The numbers of the maker and the product of device `id`, if the system has them.
    pub(crate) fn ids_of(&self, id: DeviceId) -> Option<(u16, u16)> {
        self.devices().get(&id)?.ids
    }

    /// How many devices are listed, and how many of them the system reported connected.
    pub(crate) fn count_devices(&self) -> (usize, usize) {
        let devices = self.devices();
        let connected = devices.values().filter(|e| *e.os_connected.borrow());
        (devices.len(), connected.count())
    }

    /// How a check gets device `id` to say something.
    pub(crate) fn control_of(&self, id: DeviceId) -> CheckControl {
        self.devices()
            .get(&id)
            .map_or(CheckControl::Waiting, |e| CheckControl::from(&e.control))
    }

    /// A check asks for one more open of a device the system refused.
    pub(crate) fn allow_again(&self, id: DeviceId) {
        let now = self.clock.now();
        if let Some(entry) = self.devices().get_mut(&id) {
            entry.clear_refusal(now);
        }
        self.request_relist();
    }

    /// Whether the last listing of the paired devices worked; `None` before the first.
    pub(crate) fn listed_now(&self) -> Option<bool> {
        self.listed.borrow().as_ref().map(Result::is_ok)
    }

    /// The names of the listed devices, to keep out of a report.
    pub(crate) fn device_names(&self) -> Vec<String> {
        let devices = self.devices();
        let names = devices
            .values()
            .filter_map(|e| e.state.borrow().name.clone());
        names.collect()
    }

    pub(crate) fn clock(&self) -> &Clock {
        &self.clock
    }

    /// A handle on the transport that outlives a borrow of the manager.
    pub(crate) fn transport_handle(&self) -> Arc<dyn Transport> {
        Arc::clone(&self.transport)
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
        let journal = Arc::<Journal>::default();
        let transport = Arc::new(Tap::with(
            transport,
            config.frames.clone(),
            Arc::clone(&journal),
            config.id_key,
        ));
        let apple_links = crate::apple_link::Desk::new(config.apple_link_dir.clone());
        let shared = Arc::new(Shared {
            devices: Mutex::new(BTreeMap::new()),
            hub: Arc::new(Hub::default()),
            repaint,
            runtime,
            clock,
            transport,
            journal,
            check_now: watch::Sender::new(None),
            config,
            cancel: watch::Sender::new(false),
            listed: watch::Sender::new(None),
            relist: tokio::sync::Notify::new(),
            scans: Mutex::new(crate::scan::Registry::default()),
            servers: Mutex::new(Vec::new()),
            last_connected: Mutex::new(None),
            buds: crate::buds_trials::Desk::default(),
            curves: crate::saved_curves::Curves::default(),
            apple_links,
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

    pub(crate) fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// Every paired device, sorted by name and then by id (rule A7: devices without a name come
    /// after named ones; names compare by their bytes, not by locale). Never blocks.
    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        let mut list: Vec<DeviceSnapshot> = self
            .shared
            .devices()
            .values()
            .map(Entry::snapshot)
            .collect();
        sort(&mut list);
        list
    }

    /// Another handle to the same manager, which does not end it when dropped.
    #[cfg(any(unix, windows))]
    pub(crate) fn handle(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            shutdown: None,
        }
    }

    /// A task answering `dcx`, which the manager waits for when it shuts down.
    #[cfg(any(unix, windows))]
    pub(crate) fn add_server(&self, server: tokio::task::JoinHandle<()>) {
        self.shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(server);
    }

    #[cfg(any(unix, windows))]
    pub(crate) fn runtime(&self) -> &Handle {
        self.shared.runtime()
    }

    #[cfg(any(unix, windows))]
    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.shared.shutdown_signal()
    }

    /// The latest listing's result, followed as it changes; `None` before the first.
    pub(crate) fn listings(&self) -> tokio::sync::watch::Receiver<Option<Result<(), ApiError>>> {
        self.shared.listed.subscribe()
    }

    /// Answered `Ok` once the paired devices have been listed for the first time, or with the
    /// error the first listing failed with (the manager keeps running and lists again on the
    /// next OS event). Lets a command-line tool wait before reading [`DeviceManager::devices`].
    ///
    /// Once answered, a ticket made later reports the latest listing, not the first: an error
    /// such as "Bluetooth is off" clears after the adapter is switched on and a listing succeeds,
    /// and comes back if the next one fails (rule A1). A ticket already answered is unchanged.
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

    /// Whether the latest listing failed because the computer's Bluetooth service does not run.
    #[must_use]
    pub fn service_gone(&self) -> bool {
        *self.shared.listed.borrow() == Some(Err(ApiError::BluetoothServiceGone))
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
    ///
    /// A start of find my earbuds is refused here before anything is sent
    /// ([`crate::oppo::FIND_NEEDS_CONFIRMATION`]): it is a sensitive action, made only by
    /// [`DeviceManager::find_earbuds`]. Stopping it is not refused.
    pub fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        if setting == Setting::Oppo(OppoSetting::Find(FindAction::Start))
            || setting == Setting::Galaxy(GalaxySetting::Find(FindAction::Start))
        {
            return Ticket::ready(Err(ApiError::NotSupported {
                reason: FIND_NEEDS_CONFIRMATION,
            }));
        }
        self.send_setting(id, setting)
    }

    /// Makes both earbuds of an OPPO-family or Galaxy Buds device play a tone (find my earbuds), a
    /// sensitive action
    /// (rule A4): it needs a [`Confirmation`] made by [`Confirmation::shown`] once the user has seen
    /// a dialog naming the device, its model and [`FIND_EFFECT`]. The start is sent once and never
    /// again; the ticket answers [`WriteOutcome::Confirmed`] when the earbuds acknowledge it, an
    /// [`ApiError::Refused`] when they refuse it, and [`WriteOutcome::NotConfirmed`] with no answer.
    /// Stop it with [`DeviceManager::set`] and [`crate::oppo::FindAction::Stop`].
    ///
    /// Galaxy Buds are not known to acknowledge a start, so theirs always answers
    /// [`WriteOutcome::NotConfirmed`]. It is refused while an earbud is worn or it is not known
    /// whether one is, and the session stops the tone when an earbud goes into an ear and when it
    /// closes.
    ///
    /// Refusals: [`ApiError::InvalidValue`] (`what: "confirmation"`) if the confirmation names
    /// another device or an effect other than [`FIND_EFFECT`], before anything else; then those of
    /// [`DeviceManager::set`].
    pub fn find_earbuds(&self, id: &DeviceId, confirmation: Confirmation) -> Ticket<WriteOutcome> {
        let effect_is_find = confirmation.effect() == FIND_EFFECT;
        if confirmation.consume() != *id || !effect_is_find {
            return Ticket::ready(Err(ApiError::InvalidValue {
                what: "confirmation",
            }));
        }
        let galaxy = matches!(
            self.shared.devices().get(id).map(|entry| &entry.kind),
            Some(Kind::Galaxy(..))
        );
        let start = if galaxy {
            Setting::Galaxy(GalaxySetting::Find(FindAction::Start))
        } else {
            Setting::Oppo(OppoSetting::Find(FindAction::Start))
        };
        self.send_setting(id, start)
    }

    /// Hands `setting` to the device's session.
    fn send_setting(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        // A trial on it runs, and the old value is still to go back.
        if self.shared.buds.holds(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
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

    /// The fixture `protocol` header value a recording of this device needs: `Some(PROTOCOL_V2)`
    /// for a Sony device on the v2 profile, `None` for every other device (a Sony v1 device
    /// included, since an absent header means v1) and for an unknown one.
    pub fn protocol_header(&self, id: &DeviceId) -> Option<&'static str> {
        let devices = self.shared.devices();
        let entry = devices.get(id);
        match entry.map(|e| e.kind) {
            // Its frames are Fast Pair frames while its own control link is not used.
            Some(Kind::Jbl { .. }) if entry.is_some_and(|e| e.state.borrow().gfps.is_some()) => {
                Some(PROTOCOL_GFPS)
            }
            Some(Kind::SonyV2 { .. }) => Some(PROTOCOL_V2),
            Some(Kind::Gfps(_)) => Some(PROTOCOL_GFPS),
            Some(
                Kind::SonyV1 { .. }
                | Kind::Galaxy(..)
                | Kind::GalaxyBudsOn
                | Kind::Pixel(_)
                | Kind::Nothing { .. }
                | Kind::Soundcore(..)
                | Kind::MaybeSoundcore(..)
                | Kind::Bose(_)
                | Kind::Oppo { .. }
                | Kind::Cambridge
                | Kind::CambridgeConnect(_)
                | Kind::Xiaomi
                | Kind::Sennheiser
                | Kind::SennheiserOlder(_)
                | Kind::Airpods(_)
                | Kind::Edifier
                | Kind::EdifierModel(_)
                | Kind::CambridgeOther(_)
                | Kind::Vivo(..)
                | Kind::Earbuds(..)
                | Kind::VivoListed(_)
                | Kind::Jbl { .. }
                | Kind::Huawei(_)
                | Kind::Jabra(..)
                | Kind::NotRecognised
                | Kind::NotIdentifiedYet
                | Kind::NeedsModalias,
            )
            | None => None,
        }
    }

    /// Opens Device Center's link to the AirPods `id` (`on`), now and whenever they are
    /// connected, or closes it and opens it no more. Asking again starts over after it was given
    /// up. The choice is kept for the device: the answer comes once it is written.
    ///
    /// The answer is [`ApiError::DeviceUnknown`], [`ApiError::NotSupported`] for a device whose
    /// link is not chosen this way, or [`ApiError::Refused`] when the choice holds but could not
    /// be written.
    pub fn set_apple_link(&self, id: &DeviceId, on: bool) -> Ticket<()> {
        let state = match self.apple_entry(id) {
            Ok(state) => state,
            Err(error) => return Ticket::ready(Err(error)),
        };
        self.shared.apple_links.set(*id, on);
        let link = self.shared.apple_links.shown(*id);
        state.send_if_modified(|s| {
            s.airpods.as_mut().is_some_and(|a| {
                let changed = a.link.as_ref() != Some(&link);
                a.link = Some(link);
                changed
            })
        });
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let shared = Arc::clone(&self.shared);
        self.shared.runtime.spawn_blocking(move || {
            let kept = shared.apple_links.keep().map_err(|error| {
                tracing::warn!(kind = ?error.kind(), "a choice of a link was not written");
                ApiError::Refused {
                    reason: "the choice holds now, but could not be written on this computer",
                }
            });
            completer.complete(kept);
        });
        ticket
    }

    /// The state of `id`, when its link is one that is chosen.
    fn apple_entry(&self, id: &DeviceId) -> Result<watch::Sender<DeviceSnapshot>, ApiError> {
        let devices = self.shared.devices();
        let entry = devices.get(id).ok_or(ApiError::DeviceUnknown)?;
        if !self.shared.config.asks_before_apples_link || !matches!(entry.kind, Kind::Airpods(_)) {
            return Err(ApiError::NotSupported {
                reason: "this device has no link that is chosen here",
            });
        }
        Ok(entry.state.clone())
    }

    /// The address the system lists device `id` under, for a front end that shows it because
    /// the user asked to see it (gap G123 (c)). It is not part of [`DeviceSnapshot`]: the front
    /// end holds it only while it shows it, and must never log it (rule D7). Never blocks, and
    /// works whatever the link.
    ///
    /// # Errors
    /// [`ApiError::DeviceUnknown`] for an id that is not listed.
    pub fn address(&self, id: &DeviceId) -> Result<crate::BluetoothAddress, ApiError> {
        self.shared
            .devices()
            .get(id)
            .map(|e| crate::BluetoothAddress::new(e.addr))
            .ok_or(ApiError::DeviceUnknown)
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
        let id = *id;
        let device = id.short();
        self.shared.runtime.spawn(async move {
            let mut cancel = shared.cancel.subscribe();
            // Unpairing drops the link, after which earbuds that ring cannot be told to stop.
            let work = async {
                sound::stop(&shared, &id).await;
                shared.transport.forget(addr).await
            };
            let result = match or_cancelled(&mut cancel, work).await {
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
                    Err(table::said(&error))
                }
                None => Err(ApiError::Shutdown),
            };
            completer.complete(result);
        });
        ticket
    }

    /// Starts scanning for devices to pair. Rows arrive through the [`Scan`]; dropping it stops
    /// discovery. Only the newest scan can be paired from.
    pub fn scan(&self) -> Scan {
        Scan::start(&self.shared)
    }

    /// Starts pairing the device `confirmation` names, a row of the live scan. A sensitive action
    /// (rule A4): it needs a [`PairConfirmation`] made by [`PairConfirmation::shown`] once the
    /// user has seen a dialog naming the device, its likely model and [`PAIR_EFFECT`](crate::PAIR_EFFECT).
    ///
    /// # Errors
    /// [`ApiError::InvalidValue`] (`what: "confirmation"`) for another effect, or when no scan is
    /// live (the confirmation is for a scan that ended); [`ApiError::DeviceUnknown`] when the row
    /// left the scan. A row already paired, or a second pairing while one runs, is not an error:
    /// the [`Pairing`] ends at once with [`crate::PairFailure::AlreadyPaired`] or [`crate::PairFailure::Busy`]
    /// and the transport is not called.
    pub fn pair(&self, confirmation: PairConfirmation) -> Result<Pairing, ApiError> {
        pairing::start(&self.shared, confirmation)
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
        self.shared.end();
        ticket
    }
}

/// Dropping the handle shuts the manager down as [`DeviceManager::shutdown`] does, without a
/// ticket: every link is closed and every event stream ends.
impl Drop for DeviceManager {
    fn drop(&mut self) {
        // `None`: a second handle, or `shutdown` has cancelled already.
        if self.shutdown.is_some() {
            self.shared.end();
        }
    }
}

/// The order front ends list devices in; see [`DeviceManager::devices`].
pub(crate) fn sort(list: &mut [DeviceSnapshot]) {
    list.sort_by(|a, b| (a.name.is_none(), &a.name, a.id).cmp(&(b.name.is_none(), &b.name, b.id)));
}

/// The session a request for this device goes to, or why there is none.
fn session_of(entry: Option<&Entry>) -> Result<&mpsc::Sender<SessionCommand>, ApiError> {
    let entry = entry.ok_or(ApiError::DeviceUnknown)?;
    match entry.kind {
        Kind::NotRecognised | Kind::NeedsModalias => Err(ApiError::NotSupported {
            reason: NOT_RECOGNISED,
        }),
        Kind::NotIdentifiedYet => Err(ApiError::NotSupported {
            reason: NOT_IDENTIFIED,
        }),
        Kind::GalaxyBudsOn => Err(ApiError::NotSupported {
            reason: kind::BUDS_ON_UNPROVEN,
        }),
        Kind::Soundcore(model, _) if let Some(reason) = nothing_sent(model) => {
            Err(ApiError::NotSupported { reason })
        }
        Kind::CambridgeOther(_) => Err(ApiError::NotSupported {
            reason: crate::cambridge::NOT_SUPPORTED_YET,
        }),
        Kind::Bose(model) if let Some(reason) = bose_nothing_sent(model) => {
            Err(ApiError::NotSupported { reason })
        }
        Kind::MaybeSoundcore(..)
            if entry.state.borrow().soundcore.is_none() && entry.state.borrow().gfps.is_none() =>
        {
            Err(ApiError::NotSupported {
                reason: if entry.state.borrow().identified {
                    NOT_RECOGNISED
                } else {
                    NOT_IDENTIFIED
                },
            })
        }
        Kind::VivoListed(model) => Err(ApiError::NotSupported {
            reason: crate::vivo::nothing_sent(model),
        }),
        Kind::Huawei(model) if let Some(reason) = model.nothing_sent() => {
            Err(ApiError::NotSupported { reason })
        }
        Kind::Jabra(model, _) if let Some(reason) = crate::jabra::nothing_sent(model) => {
            Err(ApiError::NotSupported { reason })
        }
        Kind::SonyV1 { .. }
        | Kind::SonyV2 { .. }
        | Kind::Galaxy(..)
        | Kind::Nothing { .. }
        | Kind::Soundcore(..)
        | Kind::MaybeSoundcore(..)
        | Kind::Bose(_)
        | Kind::Pixel(_)
        | Kind::Oppo { .. }
        | Kind::Cambridge
        | Kind::CambridgeConnect(_)
        | Kind::Xiaomi
        | Kind::Sennheiser
        | Kind::SennheiserOlder(_)
        | Kind::Airpods(_)
        | Kind::Edifier
        | Kind::EdifierModel(_)
        | Kind::Vivo(..)
        | Kind::Earbuds(..)
        | Kind::Jbl { .. }
        | Kind::Huawei(_)
        | Kind::Jabra(..)
        | Kind::Gfps(_) => match &entry.control {
            Control::Session(sender) => Ok(sender),
            Control::Busy => Err(ApiError::ControlChannelBusy),
            Control::HeldBySystem => Err(ApiError::HeldBySystem),
            Control::RefusedByDevice => Err(ApiError::ConnectionRefused),
            Control::NoAnswer => Err(ApiError::Transport(TransportError::Timeout.to_string())),
            Control::NotOpened => Err(ApiError::Transport(
                supervisor::CHANNEL_NOT_OPENED.to_owned(),
            )),
            Control::Refused(refusal) => Err(ApiError::NotSupported {
                reason: refusal.reason(),
            }),
            Control::NotChosen => Err(ApiError::Refused {
                reason: crate::apple_link::NOT_CHOSEN,
            }),
            Control::Idle => Err(ApiError::NotConnected),
        },
    }
}

/// The supervisor tasks; each ends with its device's id and snapshot channel.
type Supervisors = JoinSet<(DeviceId, watch::Sender<DeviceSnapshot>, Option<Refusal>)>;

/// Frees the entry a supervisor served. Only that one: a device removed and listed again is a new
/// entry with its own supervisor.
fn supervisor_ended(
    shared: &Shared,
    id: DeviceId,
    state: &watch::Sender<DeviceSnapshot>,
    refused: Option<Refusal>,
) {
    if let Some(entry) = shared.devices().get_mut(&id)
        && entry.state.same_channel(state)
    {
        entry.supervised = false;
        entry.refused = refused;
        entry.control = refused.map_or(Control::Idle, Control::Refused);
    }
}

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
                    if let Ok((id, state, refused)) = done {
                        supervisor_ended(&shared, id, &state, refused);
                    }
                }
                // The OS unpaired a device on our request: list again without waiting for its
                // own event, which a lost one would never deliver.
                () = shared.relist.notified() => {}
                // A device the OS failed to read may send no event when it can be read again.
                () = tokio::time::sleep(UNREAD_RETRY), if table::any_unread(&shared) => {}
                event = events.recv(), if events_open => {
                    let Some(event) = event else {
                        warn!("the Bluetooth event stream ended; devices are listed again only when a supervisor ends");
                        events_open = false;
                        // A refused device has no supervisor, so nothing would list it again.
                        mark_refused_events_closed(&shared);
                        continue;
                    };
                    match event {
                        // A new connection allows one more open of a refused device.
                        TransportEvent::Connected(addr) => clear_refusals(&shared, addr),
                        // The adapter came, went or switched: the listing below is what clears a
                        // stale `AdapterOff` or `AdapterMissing` (rule A1).
                        TransportEvent::Disconnected(_)
                        | TransportEvent::Changed(_)
                        | TransportEvent::Adapter => {}
                    }
                    link_change::note_event(&shared, event);
                }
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
            // The latest listing, so an error clears when a later one succeeds (rule A1).
            let changed = shared.listed.send_if_modified(|current| {
                let same = current.as_ref() == Some(&listed);
                if !same {
                    *current = Some(listed);
                }
                !same
            });
            if changed {
                // A front end that draws the listing error learns of it; no device event may follow.
                (shared.repaint)();
            }
        }
    }
    .await;
    info!("shutting down");
    while supervisors.join_next().await.is_some() {}
    for entry in shared.devices().values_mut() {
        entry.control = Control::Idle;
    }
    shared.hub.close();
    // After the close, which ends their connections.
    servers_ended(&shared).await;
    if let Ok(completer) = shutdown.try_recv() {
        completer.complete(Ok(()));
    }
}

/// Waits for the tasks answering `dcx`; each is bounded by its own limit.
async fn servers_ended(shared: &Shared) {
    let servers = std::mem::take(
        &mut *shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    );
    for server in servers {
        let _ = server.await;
    }
}

/// What the brand test modules (`*_tests.rs`) take from this module through `use super::*`.
#[cfg(test)]
use {
    crate::snapshot::SettingsSupport,
    dc_core::{Brand, DeviceClass, ReadError, Reading},
    dc_protocol::model::Uuid128,
    dc_protocol::nothing::models::NOTHING_UUID,
    dc_transport::PairedDevice,
};

/// The session a device of this kind runs, as the brand test modules ask for it.
#[cfg(test)]
fn session_kind(kind: Kind) -> Option<supervisor::SessionKind> {
    kind.session()
}

#[cfg(test)]
mod galaxy_tests;
#[cfg(test)]
mod nothing_tests;

#[cfg(test)]
mod gfps_tests;
#[cfg(test)]
mod soundcore_named_tests;

#[cfg(test)]
mod pixel_tests;

#[cfg(test)]
mod airpods_tests;
#[cfg(test)]
mod apple_tests;
#[cfg(test)]
mod cambridge_tests;
#[cfg(test)]
mod earbuds_tests;
#[cfg(test)]
mod edifier_tests;
#[cfg(test)]
mod huawei_tests;
#[cfg(test)]
mod jabra_tests;
#[cfg(test)]
mod jbl_tests;
#[cfg(test)]
mod oppo_tests;
#[cfg(test)]
mod sennheiser_tests;
#[cfg(test)]
mod vivo_tests;
#[cfg(test)]
mod xiaomi_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bose_tests;
