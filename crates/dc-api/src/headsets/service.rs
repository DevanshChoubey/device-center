//! The background thread that finds, reads and changes the headsets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId, Timestamp, WriteState};
use dc_protocol::headsets::guard::virtuoso::visit;
use dc_protocol::headsets::models::Family;
use dc_transport::hid::{Dongle, HidBus, HidLink, system_hid};

use super::game_buds::{Access, Shown};
use super::session::{Features, NOT_THERE, Session};
use super::trials::{Desk, HeadsetTrialView, HeadsetTry};
use super::unread::{self, HeadsetSent, HeadsetUnread};
use super::virtuoso::{Recovery, VirtuosoSetting, VirtuosoState, Xt};
use super::{
    Extra, HeadsetSetting, HeadsetSnapshot, HeadsetState, battery_reading, system_entry_ids,
};
use crate::corsair_wake::WakeGuard;
use crate::peripherals::{Peripheral, Source, peripheral_id};
use crate::session::reading::update;
use crate::ticket::Completer;
use crate::{ApiError, Repaint, Ticket, WriteOutcome};

/// How often the list of dongles is read. That asks no device anything (rule D9).
const RESCAN: Duration = Duration::from_secs(5);
/// How often a headset that is on is asked.
const POLL: Duration = Duration::from_secs(60);
/// How often the dongle of a headset that is off is asked whether it is back.
const POLL_OFF: Duration = Duration::from_secs(15);
/// How often a headset is asked whose receiver has to be put in another mode for it.
const POLL_REMOTE: Duration = Duration::from_secs(300);
/// How long after the last change of an equalizer the headset is told to keep it: once for all that was moved.
const KEEP_AFTER: Duration = Duration::from_secs(10);
/// Requests that may wait.
const REQUESTS: usize = 16;

#[derive(Clone, Copy)]
enum Mode<'a> {
    Controls(Option<&'a Path>),
    Monitor(Option<&'a Path>),
    #[cfg(any(test, feature = "testing"))]
    Replay,
}

enum Order {
    /// Everything ordered before this is done.
    Listed(Completer<()>),
    Refresh,
    /// The page of this headset was opened.
    Look(DeviceId),
    /// Whether dongles may be opened.
    Open(bool),
    Set {
        id: DeviceId,
        setting: HeadsetSetting,
        buttons: Option<Shown>,
        done: Completer<WriteOutcome>,
    },
    /// To a headset that cannot confirm it.
    Send {
        id: DeviceId,
        what: HeadsetUnread,
        done: Completer<HeadsetSent>,
    },
    /// Trials are kept in this folder.
    Trials(PathBuf),
    Try(HeadsetTry, Completer<()>),
    VirtuosoDirectory(PathBuf),
    VirtuosoSet(DeviceId, VirtuosoSetting, u8, Completer<WriteOutcome>),
    VirtuosoRestore(DeviceId, Completer<()>),
}

/// The headsets with a USB dongle on this computer. Dropping it stops the thread and closes every
/// dongle.
pub struct Headsets {
    shared: Arc<Shared>,
    orders: Option<SyncSender<Order>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Headsets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Headsets").finish_non_exhaustive()
    }
}

pub(super) struct Shared {
    snapshots: Mutex<BTreeMap<DeviceId, HeadsetSnapshot>>,
    virtuoso: Mutex<BTreeMap<DeviceId, VirtuosoState>>,
    /// The trial that runs, how the last one ended, or one that was cut off.
    pub(super) trial: Mutex<Option<HeadsetTrialView>>,
    /// How long the person has to answer a trial, where a test gives less than usual.
    pub(super) limit: Mutex<Option<Duration>>,
    pub(super) stop: AtomicBool,
    pub(super) repaint: Repaint,
}

impl Shared {
    /// Publishes what is known about a headset, and wakes the front end if that is news.
    pub(super) fn publish(&self, snapshot: &HeadsetSnapshot) {
        let mut all = self
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let old = all.insert(snapshot.peripheral.id, snapshot.clone());
        drop(all);
        if old.as_ref() != Some(snapshot) {
            (self.repaint)();
        }
    }
}

impl Headsets {
    /// Starts reading the headsets of this computer. `key` is the one of
    /// [`crate::load_or_create_id_key`]; `repaint` is called on every change.
    ///
    /// # Errors
    /// [`ApiError::NotSupported`] on macOS, [`ApiError::Startup`] when the thread cannot
    /// start.
    pub fn start(key: [u8; 32], clock: Clock, repaint: Repaint) -> Result<Self, ApiError> {
        Self::start_with_virtuoso(key, clock, repaint, None)
    }

    /// Starts the headset service with a shared recovery folder before its first device read.
    ///
    /// # Errors
    /// As for [`Self::start`].
    pub fn start_with_virtuoso(
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        dir: Option<&Path>,
    ) -> Result<Self, ApiError> {
        let bus = system_hid().map_err(|_| ApiError::NotSupported {
            reason: "headsets with a USB dongle are only supported on Linux and Windows for now",
        })?;
        Self::launch(bus, key, clock, repaint, true, Mode::Controls(dir))
    }

    /// As [`Self::start`], on a recording of `dc_transport::hid::RecordedHid` (tests and
    /// `dcx headset --replay`).
    ///
    /// # Errors
    /// [`ApiError::InvalidValue`] when it is not a recording, and as [`Self::start`].
    #[cfg(any(test, feature = "testing"))]
    pub fn replay(
        recording: &str,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let bus = dc_transport::hid::RecordedHid::parse(recording).map_err(|e| {
            tracing::warn!(error = %e, "not a headset recording");
            ApiError::InvalidValue {
                what: "headset recording",
            }
        })?;
        Self::launch(Box::new(bus), key, clock, repaint, true, Mode::Replay)
    }

    /// As [`Self::start`], but no dongle is opened until [`Self::open_dongles`] allows it: each headset
    /// then has only the level the system itself reports, or [`crate::json::APP_NOT_RUNNING`]. For a
    /// program beside the app (`dcx batteries --passive`).
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_passive(key: [u8; 32], clock: Clock, repaint: Repaint) -> Result<Self, ApiError> {
        Self::start_monitor(key, None, clock, repaint, true)
    }

    /// For `dcx batteries`. Coordinate status reads with the app's `GameBuds` changes,
    /// without enabling Virtuoso hardware-mode recovery. Passive mode starts with dongles closed.
    ///
    /// # Errors
    /// As for [`Self::start`].
    pub fn start_monitor(
        key: [u8; 32],
        dir: Option<&Path>,
        clock: Clock,
        repaint: Repaint,
        passive: bool,
    ) -> Result<Self, ApiError> {
        let bus = system_hid().map_err(|_| ApiError::NotSupported {
            reason: "headsets with a USB dongle are only supported on Linux and Windows for now",
        })?;
        Self::launch(bus, key, clock, repaint, !passive, Mode::Monitor(dir))
    }

    /// Allows opening dongles, or takes it back; every headset is then looked at again. Values read
    /// while it was allowed are not kept.
    pub fn open_dongles(&self, allowed: bool) {
        self.order(Order::Open(allowed));
    }

    #[cfg(test)]
    pub(super) fn on(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        Self::with(bus, key, clock, repaint, true)
    }

    #[cfg(test)]
    pub(super) fn with(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
    ) -> Result<Self, ApiError> {
        Self::launch(bus, key, clock, repaint, open, Mode::Replay)
    }

    fn launch(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
        mode: Mode<'_>,
    ) -> Result<Self, ApiError> {
        let (wake, buttons, virtuoso_dir) = match mode {
            Mode::Controls(dir) => (
                WakeGuard::system(),
                Access::new(dir),
                dir.map(|p| p.join("virtuoso-hardware-mode")),
            ),
            Mode::Monitor(dir) => (WakeGuard::system(), Access::new(dir), None),
            #[cfg(any(test, feature = "testing"))]
            Mode::Replay => (WakeGuard::replay(), Access::Recorded, None),
        };
        let shared = Arc::new(Shared {
            snapshots: Mutex::default(),
            virtuoso: Mutex::default(),
            trial: Mutex::default(),
            limit: Mutex::default(),
            stop: AtomicBool::new(false),
            repaint,
        });
        let (orders, inbox) = sync_channel(REQUESTS);
        let worker = Worker {
            bus,
            key,
            clock,
            shared: Arc::clone(&shared),
            known: BTreeMap::new(),
            open,
            trials: Desk::default(),
            virtuoso_dir,
            buttons,
            wake,
        };
        let thread = std::thread::Builder::new()
            .name("headsets".to_owned())
            .spawn(move || worker.run(&inbox))
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        Ok(Self {
            shared,
            orders: Some(orders),
            thread: Some(thread),
        })
    }

    /// What is known about every headset, in a stable order. Never waits for a device.
    #[must_use]
    pub fn snapshots(&self) -> Vec<HeadsetSnapshot> {
        let all = self
            .shared
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut list: Vec<HeadsetSnapshot> = all.values().cloned().collect();
        drop(all);
        list.sort_by(|a, b| {
            (&a.peripheral.name, a.peripheral.id).cmp(&(&b.peripheral.name, b.peripheral.id))
        });
        list
    }

    /// The headsets as entries of the list of all batteries.
    #[must_use]
    pub fn peripherals(&self) -> Vec<Peripheral> {
        self.snapshots().into_iter().map(|s| s.peripheral).collect()
    }

    /// Answered once every dongle that was plugged in at the start has been read.
    #[must_use]
    pub fn listed(&self) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Listed(done));
        ticket
    }

    /// Reads every headset again now.
    pub fn refresh(&self) {
        self.order(Order::Refresh);
    }

    /// Reopening the page asks for locked `GameBuds` buttons again. A headset that is asked
    /// seldom ([`super::Asked::EveryFiveMinutes`]) is asked again after at least a minute.
    pub fn look(&self, id: &DeviceId) {
        self.order(Order::Look(*id));
    }

    /// Changes a setting. The ticket is answered once the headset has confirmed it or has not.
    #[must_use]
    pub fn set(&self, id: &DeviceId, setting: HeadsetSetting) -> Ticket<WriteOutcome> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Set {
            id: *id,
            setting,
            buttons: None,
            done,
        });
        ticket
    }

    /// Changes one `GameBuds` button from the exact snapshot the user saw. Requires both
    /// earbuds and the shared folder supplied to [`Self::start_with_virtuoso`] on hardware.
    /// A previous assignment can be restored with another single change after confirmation.
    #[must_use]
    pub fn set_button(
        &self,
        shown: &HeadsetSnapshot,
        what: Extra,
        value: u8,
    ) -> Ticket<WriteOutcome> {
        let buttons = match shown.shown_buttons(what) {
            Ok(buttons) => Arc::clone(buttons),
            Err(reason) => return Ticket::refused(ApiError::Refused { reason }),
        };
        if !shown.button_takes(what, value) {
            return Ticket::refused(ApiError::InvalidValue { what: what.title() });
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Set {
            id: shown.peripheral.id,
            setting: HeadsetSetting::Extra(what, value),
            buttons: Some(buttons),
            done,
        });
        ticket
    }

    /// Sends something to a headset that never says what it is set to ([`HeadsetSnapshot::sends`]), once. The ticket is answered once it went
    /// out while the dongle said that the headset is on. Nobody can say whether the headset took it.
    #[must_use]
    pub fn send_unread(&self, id: &DeviceId, what: HeadsetUnread) -> Ticket<HeadsetSent> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Send {
            id: *id,
            what,
            done,
        });
        ticket
    }

    /// Keep crash recovery notes in the same data folder for the app and CLI.
    pub fn keep_virtuoso_in(&self, dir: &Path) {
        self.order(Order::VirtuosoDirectory(dir.join("virtuoso-hardware-mode")));
    }

    /// What a headset that can make a visit has reported, or an empty reading if its settings cannot be read.
    #[must_use]
    pub fn virtuoso(&self, id: &DeviceId) -> Option<VirtuosoState> {
        self.shared
            .virtuoso
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .copied()
    }

    /// Change a setting of such a headset and verify its value after restoring hardware mode.
    #[must_use]
    pub fn set_virtuoso(
        &self,
        id: &DeviceId,
        setting: VirtuosoSetting,
        value: u8,
    ) -> Ticket<WriteOutcome> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::VirtuosoSet(*id, setting, value, done));
        ticket
    }

    /// Retry restoring hardware mode after a failed or interrupted transaction.
    #[must_use]
    pub fn restore_virtuoso(&self, id: &DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::VirtuosoRestore(*id, done));
        ticket
    }

    /// Keeps trials in this folder, reads what an earlier run left, and opens on every headset what a person opened there. Without it
    /// nothing can be tried.
    pub fn keep_trials_in(&self, dir: &Path) {
        self.order(Order::Trials(dir.to_owned()));
    }

    /// The trial that runs, how the last one ended, or one that was cut off.
    #[must_use]
    pub fn trial(&self) -> Option<HeadsetTrialView> {
        let trial = self.shared.trial.lock();
        trial.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Does a step of a trial.
    #[must_use]
    pub fn try_it(&self, step: HeadsetTry) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Try(step, done));
        ticket
    }

    /// Gives a person this long for the answer (tests).
    #[cfg(any(test, feature = "testing"))]
    pub fn limit_trials(&self, limit: Duration) {
        let mut now = self.shared.limit.lock();
        *now.as_deref_mut().unwrap_or(&mut None) = Some(limit);
    }

    /// Queues an order. One that does not fit any more is answered at once.
    fn order(&self, order: Order) {
        let Some(orders) = &self.orders else { return };
        match orders.try_send(order) {
            Err(TrySendError::Full(
                Order::Set { done, .. } | Order::VirtuosoSet(_, _, _, done),
            )) => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Err(TrySendError::Full(Order::Send { done, .. })) => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Err(TrySendError::Full(Order::Try(_, done) | Order::VirtuosoRestore(_, done))) => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Ok(()) | Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
        }
    }
}

impl Drop for Headsets {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            // A tenth of a second at most, the longest single wait of a session; while a trial runs, as long as its old value takes.
            let _ = thread.join();
        }
    }
}

/// A dongle and what the worker keeps about it.
pub(super) struct Known {
    pub(super) dongle: Dongle,
    pub(super) snapshot: HeadsetSnapshot,
    pub(super) features: Features,
    /// The open dongle of a headset that is listened to.
    held: Option<Box<dyn HidLink>>,
    /// When it was last asked for its battery or its link, of a headset that is listened to. It outlasts a dongle that is
    /// closed and opened again, but not one that is unplugged.
    asked: Option<Timestamp>,
    pub(super) plugged: bool,
    pub(super) next: Option<Instant>,
    /// When it is told to keep a changed equalizer.
    keep: Option<Instant>,
}

pub(super) struct Worker {
    pub(super) bus: Box<dyn HidBus>,
    key: [u8; 32],
    pub(super) clock: Clock,
    pub(super) shared: Arc<Shared>,
    pub(super) known: BTreeMap<DeviceId, Known>,
    /// Whether dongles may be opened.
    pub(super) open: bool,
    pub(super) trials: Desk,
    virtuoso_dir: Option<PathBuf>,
    buttons: Access,
    wake: WakeGuard,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Order>) {
        loop {
            self.wake.observe();
            self.rescan();
            self.virtuoso_due(false);
            self.keep_due(false);
            self.read_due(false);
            // A program that runs all day beside the app sleeps longer (rule D9).
            let rest = if self.open { RESCAN } else { POLL };
            let until = Instant::now().checked_add(rest);
            loop {
                if self.shared.stop.load(Ordering::Relaxed) {
                    self.end();
                    return;
                }
                self.trial_due(false);
                let until = self.trials.until().into_iter().chain(until).min();
                let left = until.map_or(rest, |u| u.saturating_duration_since(Instant::now()));
                match inbox.recv_timeout(left) {
                    Ok(Order::Listed(done)) => done.complete(Ok(())),
                    Ok(Order::Refresh) => {
                        self.rescan();
                        self.virtuoso_due(true);
                        self.read_due(true);
                    }
                    Ok(Order::Look(id)) => {
                        self.look(id);
                        self.read_due(false);
                    }
                    Ok(Order::Open(open)) => {
                        if self.open != open {
                            self.open = open;
                            self.rescan();
                            self.virtuoso_due(true);
                            self.read_due(true);
                        }
                        // Out to the outer loop: the time to rest is another one now.
                        break;
                    }
                    Ok(Order::Set {
                        id,
                        setting,
                        buttons,
                        done,
                    }) => {
                        done.complete(self.set(id, setting, buttons.as_ref()));
                    }
                    Ok(Order::Send { id, what, done }) => {
                        done.complete(self.send(id, what));
                    }
                    Ok(Order::Trials(dir)) => {
                        self.keep_trials_in(&dir);
                        self.read_due(false);
                    }
                    Ok(Order::Try(step, done)) => {
                        self.try_it(step, done);
                        self.read_due(false);
                    }
                    Ok(Order::VirtuosoDirectory(dir)) => {
                        self.virtuoso_dir = Some(dir);
                        self.virtuoso_due(true);
                    }
                    Ok(Order::VirtuosoSet(id, setting, value, done)) => {
                        done.complete(self.virtuoso_set(id, setting, value));
                    }
                    Ok(Order::VirtuosoRestore(id, done)) => {
                        done.complete(self.virtuoso_restore(id, true));
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        self.end();
                        return;
                    }
                }
            }
        }
    }

    fn virtuoso_due(&mut self, refresh: bool) {
        let devices: Vec<_> = self
            .known
            .iter()
            .filter(|(_, known)| visit(known.dongle.product).is_some())
            .filter(|(id, known)| {
                refresh
                    || known.next.is_none_or(|next| next <= Instant::now())
                    || self.virtuoso_state(**id).recovery_pending
            })
            .map(|(id, _)| *id)
            .collect();
        if self.virtuoso_dir.is_some() {
            for id in devices {
                let _ = self.virtuoso_restore(id, false);
            }
        }
    }

    fn virtuoso_state(&self, id: DeviceId) -> VirtuosoState {
        self.shared
            .virtuoso
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .copied()
            .unwrap_or_default()
    }

    fn publish_virtuoso(&self, id: DeviceId, state: VirtuosoState) {
        let old = self
            .shared
            .virtuoso
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, state);
        if old != Some(state) {
            (self.shared.repaint)();
        }
    }

    fn virtuoso_exchange<'a>(
        &'a mut self,
        id: DeviceId,
        recovery: &'a Recovery,
    ) -> Result<Xt<'a>, ApiError> {
        let known = self.known.get(&id).ok_or(ApiError::DeviceUnknown)?;
        let visit = visit(known.dongle.product).ok_or(ApiError::FeatureNotOnModel {
            feature: "settings of a visit in software mode",
            model: known.dongle.model.name,
        })?;
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        Ok(Xt {
            visit,
            model: known.dongle.model.name,
            bus: &*self.bus,
            dongle: &known.dongle,
            stop: &self.shared.stop,
            recovery,
            wake: &mut self.wake,
        })
    }

    fn virtuoso_lock(&self, id: DeviceId) -> Result<Recovery, ApiError> {
        Recovery::lock(
            self.virtuoso_dir.as_deref().ok_or(ApiError::Refused {
                reason: "the headset's recovery folder is unavailable",
            })?,
            id,
        )
    }

    fn virtuoso_set(
        &mut self,
        id: DeviceId,
        setting: VirtuosoSetting,
        value: u8,
    ) -> Result<WriteOutcome, ApiError> {
        let recovery = self.virtuoso_lock(id)?;
        let result = self.virtuoso_exchange(id, &recovery)?.set(setting, value);
        self.virtuoso_update(id, &recovery);
        result
    }

    fn virtuoso_restore(&mut self, id: DeviceId, explicit: bool) -> Result<(), ApiError> {
        let recovery = self.virtuoso_lock(id)?;
        let result = self
            .virtuoso_exchange(id, &recovery)
            .and_then(|mut link| link.restore(explicit));
        self.virtuoso_update(id, &recovery);
        result
    }

    /// Which headset it is, with no value read.
    fn virtuoso_blank(&self, id: DeviceId) -> VirtuosoState {
        let old = self.virtuoso_state(id);
        VirtuosoState {
            product: old.product,
            model: old.model,
            ..VirtuosoState::default()
        }
    }

    fn virtuoso_update(&mut self, id: DeviceId, recovery: &Recovery) {
        let pending = recovery.pending().unwrap_or(true);
        let at = self.clock.now();
        let blank = self.virtuoso_blank(id);
        let state = if pending {
            VirtuosoState {
                recovery_pending: true,
                ..blank
            }
        } else {
            self.virtuoso_exchange(id, recovery)
                .and_then(|link| link.read(at))
                .unwrap_or(blank)
        };
        self.publish_virtuoso(id, state);
    }

    /// Device Center ends: nobody says yes to a trial any more, and a changed equalizer is kept now.
    fn end(&mut self) {
        self.trial_due(true);
        self.keep_due(true);
    }

    /// Reads which dongles are plugged in.
    fn rescan(&mut self) {
        let dongles = match self.bus.dongles() {
            Ok(dongles) => dongles,
            Err(error) => {
                tracing::warn!(%error, "the dongles could not be listed");
                return;
            }
        };
        let now = self.clock.now();
        let mut here = Vec::new();
        for dongle in dongles {
            let id = peripheral_id(&self.key, Source::HeadsetDongle, &dongle.identity);
            if visit(dongle.product).is_some()
                && !self
                    .shared
                    .virtuoso
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .contains_key(&id)
            {
                self.publish_virtuoso(
                    id,
                    VirtuosoState {
                        product: dongle.product,
                        model: dongle.model.name,
                        ..VirtuosoState::default()
                    },
                );
            }
            here.push(id);
            let known = self.known.entry(id).or_insert_with(|| Known {
                snapshot: HeadsetSnapshot::new(id, dongle.model, dongle.product),
                dongle: dongle.clone(),
                features: Features::default(),
                held: None,
                asked: None,
                plugged: false,
                next: None,
                keep: None,
            });
            // Kept when an entry goes: the system's list still has it, as not connected.
            for entry in self.bus.system_entries(&dongle) {
                let ids = system_entry_ids(&self.key, &entry);
                if !known.snapshot.system_entries.contains(&ids) {
                    known.snapshot.system_entries.push(ids);
                }
            }
            if !known.plugged || known.dongle != dongle {
                known.dongle = dongle;
                known.features = Features::default();
                known.held = None;
                known.asked = None;
                known.plugged = true;
                known.next = None;
            }
        }
        let mut disconnected_xt = Vec::new();
        for (id, known) in &mut self.known {
            if known.plugged && !here.contains(id) {
                known.plugged = false;
                if visit(known.dongle.product).is_some() {
                    disconnected_xt.push(*id);
                }
                known.held = None;
                known.snapshot.forget_sent();
                known.snapshot.is_gone(HeadsetState::Unplugged, now);
                self.trials.note(known);
                self.shared.publish(&known.snapshot);
            }
        }
        for id in disconnected_xt {
            self.clear_virtuoso_values(id);
        }
    }

    /// Only ask the selected headset. All reads and changes run in order on this worker.
    fn look(&mut self, id: DeviceId) {
        let Some(known) = self.known.get_mut(&id) else {
            return;
        };
        let seldom = POLL_REMOTE.saturating_sub(POLL);
        let remote = known.dongle.model.family == Family::RazerRemote
            && known
                .next
                .is_some_and(|next| next.saturating_duration_since(Instant::now()) <= seldom);
        let buttons = known.dongle.model.family == Family::GameBuds
            && !known.snapshot.waits()
            && known
                .snapshot
                .extras
                .iter()
                .any(|row| row.offer.what.game_buds_button() && row.only_shown.is_some());
        if remote || buttons {
            known.next = None;
        }
    }

    /// Has the headsets keep a changed equalizer whose time has come, or all of them.
    fn keep_due(&mut self, all: bool) {
        let now = Instant::now();
        for known in self.known.values_mut() {
            let due = known.keep.is_some_and(|at| all || at <= now);
            if !due {
                continue;
            }
            known.keep = None;
            // Switched off meanwhile, it cannot hear it.
            if known.plugged && self.open && known.features.unsaved {
                Session {
                    bus: &*self.bus,
                    dongle: &known.dongle,
                    clock: &self.clock,
                    stop: &self.shared.stop,
                }
                .keep(&mut known.snapshot, &mut known.features);
                self.shared.publish(&known.snapshot);
            }
        }
    }

    /// Reads the headsets whose time has come, or every one.
    fn read_due(&mut self, all: bool) {
        let mut unread_xt = Vec::new();
        for (id, known) in self.known.iter_mut().filter(|(_, k)| k.plugged) {
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            let now = Instant::now();
            let session = Session {
                bus: &*self.bus,
                dongle: &known.dongle,
                clock: &self.clock,
                stop: &self.shared.stop,
            };
            if !self.open {
                let level = self.bus.system_battery(&known.dongle);
                known.snapshot.not_opened(level, self.clock.now());
                known.next = None;
                known.held = None;
            } else if known.dongle.model.family == Family::RazerListening {
                // Each look only listens, but for the first, so it costs the headset nothing.
                session.listen(&mut known.snapshot, &mut known.held, &mut known.asked);
            } else if known.dongle.model.family == Family::RazerTells {
                session.overhear(&mut known.snapshot, &mut known.held, &mut known.asked);
            } else if all || known.next.is_none_or(|next| next <= now) {
                // Keep anonymous battery replies out of a concurrent app or CLI setting transaction.
                let _button_lock = match self.buttons.lock(&known.dongle, *id, false) {
                    Ok(lock) => lock,
                    Err(error) => {
                        known
                            .snapshot
                            .is_gone(HeadsetState::Failed(error.to_string()), self.clock.now());
                        self.shared.publish(&known.snapshot);
                        continue;
                    }
                };
                let Ok(_xt_lock) =
                    Self::virtuoso_battery_lock(self.virtuoso_dir.as_deref(), *id, known)
                else {
                    self.shared.publish(&known.snapshot);
                    continue;
                };
                session.read(&mut known.snapshot, &mut known.features);
                if matches!(self.buttons, Access::ReadOnly) {
                    known.snapshot.lock_buttons(super::game_buds::NO_LOCK);
                }
                self.trials
                    .look(&self.shared, &*self.bus, &self.clock, known);
                let remote = known.dongle.model.family == Family::RazerRemote;
                known.next = now.checked_add(match known.snapshot.state {
                    // Whether it is back is asked without that mode, where it can be.
                    HeadsetState::Off if remote => POLL,
                    HeadsetState::NotReadYet
                    | HeadsetState::On
                    | HeadsetState::NoAnswer
                    | HeadsetState::Failed(_)
                        if remote =>
                    {
                        POLL_REMOTE
                    }
                    HeadsetState::Off | HeadsetState::Unplugged => POLL_OFF,
                    // Opening it again asks no device anything.
                    HeadsetState::NoAccess | HeadsetState::SeemsOff => RESCAN,
                    HeadsetState::NotReadYet
                    | HeadsetState::On
                    | HeadsetState::NoAnswer
                    | HeadsetState::Failed(_) => POLL,
                });
            } else if known.snapshot.state == HeadsetState::On
                && let Some(battery) = self.bus.system_battery(&known.dongle)
            {
                // Between two questions the system's own level costs nothing.
                known
                    .snapshot
                    .set_battery(battery_reading(Ok(battery), self.clock.now()));
            }
            if visit(known.dongle.product).is_some() && known.snapshot.state != HeadsetState::On {
                unread_xt.push(*id);
            }
            self.shared.publish(&known.snapshot);
        }
        for id in unread_xt {
            self.clear_virtuoso_values(id);
        }
    }

    fn virtuoso_battery_lock(
        dir: Option<&Path>,
        id: DeviceId,
        known: &Known,
    ) -> Result<Option<Recovery>, ApiError> {
        dir.filter(|_| visit(known.dongle.product).is_some())
            .map(|dir| Recovery::lock(dir, id))
            .transpose()
    }

    fn clear_virtuoso_values(&self, id: DeviceId) {
        self.publish_virtuoso(
            id,
            VirtuosoState {
                recovery_pending: self.virtuoso_state(id).recovery_pending,
                ..self.virtuoso_blank(id)
            },
        );
    }

    fn send(&mut self, id: DeviceId, what: HeadsetUnread) -> Result<HeadsetSent, ApiError> {
        let known = self.known.get_mut(&id).ok_or(ApiError::DeviceUnknown)?;
        if self.trials.holds(id) {
            return Err(ApiError::WritePending);
        }
        let (model, product) = (known.dongle.model, known.dongle.product);
        let frame = unread::frame(model, product, what, known.snapshot.can_keep)?;
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        let session = Session {
            bus: &*self.bus,
            dongle: &known.dongle,
            clock: &self.clock,
            stop: &self.shared.stop,
        };
        let _button_lock = self.buttons.lock(&known.dongle, id, false)?;
        let result = session.send(&mut known.snapshot, &mut known.features, &frame);
        let at = self.clock.now();
        if result.is_ok() {
            known.snapshot.was_sent(what, at);
        }
        self.shared.publish(&known.snapshot);
        result.map(|()| HeadsetSent { what, at })
    }

    fn set(
        &mut self,
        id: DeviceId,
        setting: HeadsetSetting,
        buttons: Option<&Shown>,
    ) -> Result<WriteOutcome, ApiError> {
        let known = self.known.get_mut(&id).ok_or(ApiError::DeviceUnknown)?;
        if self.trials.holds(id) {
            return Err(ApiError::WritePending);
        }
        Session::allowed(known.dongle.model, setting, known.features.five.opened)?;
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        known.snapshot.check_buttons(setting, buttons)?;
        let _button_lock = self.buttons.lock(&known.dongle, id, buttons.is_some())?;
        let value = setting.value();
        let reading = setting
            .reading_of(&mut known.snapshot)
            .ok_or(ApiError::Refused { reason: NOT_THERE })?;
        let since = self.clock.now();
        // One change at a time reaches here, so a pending one cannot be waiting.
        update(reading, |old| match old {
            dc_core::Reading::Value {
                value: state,
                freshness,
            } => dc_core::Reading::Value {
                value: WriteState::Pending {
                    last_confirmed: *state.shown(),
                    requested: value,
                    since,
                },
                freshness,
            },
            dc_core::Reading::Unsupported { .. } | dc_core::Reading::Error(_) => old,
        });
        self.shared.publish(&known.snapshot);
        let session = Session {
            bus: &*self.bus,
            dongle: &known.dongle,
            clock: &self.clock,
            stop: &self.shared.stop,
        };
        let outcome = if let (Some(shown), HeadsetSetting::Extra(what, value)) = (buttons, setting)
        {
            session.change_button(&mut known.snapshot, shown, what, value)
        } else {
            session.change(&mut known.snapshot, &mut known.features, setting)
        };
        if known.features.unsaved {
            known.keep = Instant::now().checked_add(KEEP_AFTER);
        }
        self.shared.publish(&known.snapshot);
        outcome
    }
}
