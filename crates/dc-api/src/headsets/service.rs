//! The background thread that finds, reads and changes the headsets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId, Timestamp, WriteState};
use dc_protocol::headsets::models::Family;
use dc_transport::hid::{Dongle, HidBus, HidLink, system_hid};

use super::session::{Features, NOT_THERE, Session};
use super::special::{JUST_WOKE, OWED, SpecialMode, Wakes};
use super::trials::{Desk, HeadsetTrialView, HeadsetTry};
use super::unread::{self, HeadsetSent, HeadsetUnread};
use super::{HeadsetSetting, HeadsetSnapshot, HeadsetState, battery_reading, system_entry_ids};
use crate::corsair_visits::Notes;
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
        let bus = system_hid().map_err(|_| ApiError::NotSupported {
            reason: "headsets with a USB dongle are only supported on Linux and Windows for now",
        })?;
        let wakes = Wakes::told_by(dc_transport::slept_so_far);
        Self::begin(bus, key, clock, repaint, (true, wakes))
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
        Self::on(Box::new(bus), key, clock, repaint)
    }

    /// As [`Self::start`], but no dongle is opened until [`Self::open_dongles`] allows it: each headset
    /// then has only the level the system itself reports, or [`crate::json::APP_NOT_RUNNING`]. For a
    /// program beside the app (`dcx batteries --passive`).
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_passive(key: [u8; 32], clock: Clock, repaint: Repaint) -> Result<Self, ApiError> {
        let bus = system_hid().map_err(|_| ApiError::NotSupported {
            reason: "headsets with a USB dongle are only supported on Linux and Windows for now",
        })?;
        let wakes = Wakes::told_by(dc_transport::slept_so_far);
        Self::begin(bus, key, clock, repaint, (false, wakes))
    }

    /// Allows opening dongles, or takes it back; every headset is then looked at again. Values read
    /// while it was allowed are not kept.
    pub fn open_dongles(&self, allowed: bool) {
        self.order(Order::Open(allowed));
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn on(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        Self::with(bus, key, clock, repaint, true)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn with(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
    ) -> Result<Self, ApiError> {
        Self::begin(bus, key, clock, repaint, (open, Wakes::default()))
    }

    /// Whether dongles may be opened, and what tells that the computer slept.
    fn begin(
        bus: Box<dyn HidBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        (open, wakes): (bool, Wakes),
    ) -> Result<Self, ApiError> {
        let shared = Arc::new(Shared {
            snapshots: Mutex::default(),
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
            visits: Notes::default(),
            wakes,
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

    /// Its page was opened: a headset that is asked seldom ([`super::Asked::EveryFiveMinutes`]) is asked again, unless that was
    /// less than a minute ago. The others are asked every minute anyway, and this does nothing.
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
            Err(TrySendError::Full(Order::Set { done, .. })) => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Err(TrySendError::Full(Order::Send { done, .. })) => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Err(TrySendError::Full(Order::Try(_, done))) => {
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
    /// The notes about the special mode of a Corsair headset.
    visits: Notes,
    wakes: Wakes,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Order>) {
        loop {
            self.look_at_the_clocks();
            self.rescan();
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
                            self.read_due(true);
                        }
                        // Out to the outer loop: the time to rest is another one now.
                        break;
                    }
                    Ok(Order::Set { id, setting, done }) => {
                        done.complete(self.set(id, setting));
                    }
                    Ok(Order::Send { id, what, done }) => {
                        done.complete(self.send(id, what));
                    }
                    Ok(Order::Trials(dir)) => {
                        self.keep_trials_in(&dir);
                        self.keep_visits_in(&dir);
                        self.read_due(false);
                    }
                    Ok(Order::Try(step, done)) => {
                        self.try_it(step, done);
                        self.read_due(false);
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

    /// Device Center ends: nobody says yes to a trial any more, and a changed equalizer is kept now.
    fn end(&mut self) {
        self.trial_due(true);
        self.keep_due(true);
        self.settle_visits();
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
        for (id, known) in &mut self.known {
            if known.plugged && !here.contains(id) {
                known.plugged = false;
                known.held = None;
                known.snapshot.forget_sent();
                known.snapshot.is_gone(HeadsetState::Unplugged, now);
                self.trials.note(known);
                self.shared.publish(&known.snapshot);
            }
        }
    }

    /// Makes a headset due that is asked seldom, when it was asked a minute ago or longer.
    fn look(&mut self, id: DeviceId) {
        let seldom = POLL_REMOTE.saturating_sub(POLL);
        if let Some(known) = self.known.get_mut(&id)
            && known.dongle.model.family == Family::RazerRemote
            && known
                .next
                .is_some_and(|next| next.saturating_duration_since(Instant::now()) <= seldom)
        {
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
        for known in self.known.values_mut().filter(|k| k.plugged) {
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            let now = Instant::now();
            if !self.open {
                let level = self.bus.system_battery(&known.dongle);
                known.snapshot.not_opened(level, self.clock.now());
                known.next = None;
                known.held = None;
            } else if known.dongle.model.family == Family::RazerListening {
                // Each look only listens, but for the first, so it costs the headset nothing.
                Session {
                    bus: &*self.bus,
                    dongle: &known.dongle,
                    clock: &self.clock,
                    stop: &self.shared.stop,
                }
                .listen(&mut known.snapshot, &mut known.held, &mut known.asked);
            } else if known.dongle.model.family == Family::RazerTells {
                Session {
                    bus: &*self.bus,
                    dongle: &known.dongle,
                    clock: &self.clock,
                    stop: &self.shared.stop,
                }
                .overhear(&mut known.snapshot, &mut known.held, &mut known.asked);
            } else if all || known.next.is_none_or(|next| next <= now) {
                // What is owed comes before every question.
                Self::settle(&*self.bus, &self.clock, &self.shared, &self.visits, known);
                Session {
                    bus: &*self.bus,
                    dongle: &known.dongle,
                    clock: &self.clock,
                    stop: &self.shared.stop,
                }
                .read(&mut known.snapshot, &mut known.features);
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
                    _ if known.snapshot.special == SpecialMode::Owed => POLL_OFF,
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
            self.shared.publish(&known.snapshot);
        }
    }

    fn look_at_the_clocks(&mut self) {
        let rest = if self.open { RESCAN } else { POLL };
        let at = Instant::now();
        self.wakes.look(at, self.clock.now(), rest);
        let woke = self.wakes.just_now(at);
        for known in self.known.values_mut() {
            let special = &mut known.snapshot.special;
            *special = special.after_waking(woke);
        }
        let mut all = self.known.values();
        if all.any(|k| k.snapshot.special != SpecialMode::Never) {
            self.wakes.remember(at);
        }
    }

    /// The notes about the special mode are in this folder: what is owed is settled before anything else is asked.
    fn keep_visits_in(&mut self, dir: &Path) {
        self.visits = Notes::within(dir);
        self.wakes.keep_in(dir);
        for known in self.known.values_mut() {
            if known.snapshot.special != SpecialMode::Never {
                known.next = None;
            }
        }
    }

    /// Sends the way back where it is owed.
    fn settle(bus: &dyn HidBus, clock: &Clock, shared: &Shared, visits: &Notes, known: &mut Known) {
        Session {
            bus,
            dongle: &known.dongle,
            clock,
            stop: &shared.stop,
        }
        .settle_visit(&mut known.snapshot, visits);
    }

    /// Once more while Device Center ends.
    fn settle_visits(&mut self) {
        for known in self.known.values_mut() {
            if self.open && known.plugged && known.snapshot.special == SpecialMode::Owed {
                Self::settle(&*self.bus, &self.clock, &self.shared, &self.visits, known);
            }
        }
    }

    /// Whether a visit can be made now.
    fn may_visit(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let woke = self.wakes.just_now(Instant::now());
        let known = self.known.get_mut(&id).ok_or(ApiError::DeviceUnknown)?;
        Self::settle(&*self.bus, &self.clock, &self.shared, &self.visits, known);
        let special = known.snapshot.special;
        self.shared.publish(&known.snapshot);
        let reason = match special {
            _ if woke => JUST_WOKE,
            SpecialMode::Owed | SpecialMode::StillOwed => OWED,
            SpecialMode::NoNote => super::special::NO_NOTE,
            SpecialMode::Never
            | SpecialMode::Before
            | SpecialMode::Back
            | SpecialMode::AnotherProgram
            | SpecialMode::JustWoke => return Ok(()),
        };
        Err(ApiError::Refused { reason })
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
        let result = session.send(&mut known.snapshot, &mut known.features, &frame);
        let at = self.clock.now();
        if result.is_ok() {
            known.snapshot.was_sent(what, at);
        }
        self.shared.publish(&known.snapshot);
        result.map(|()| HeadsetSent { what, at })
    }

    fn set(&mut self, id: DeviceId, setting: HeadsetSetting) -> Result<WriteOutcome, ApiError> {
        let known = self.known.get_mut(&id).ok_or(ApiError::DeviceUnknown)?;
        if self.trials.holds(id) {
            return Err(ApiError::WritePending);
        }
        Session::allowed(known.dongle.model, setting, known.features.five.opened)?;
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        if let HeadsetSetting::Extra(what, _) = setting
            && let Some(e) = known.snapshot.extras.iter().find(|e| e.offer.what == what)
            && e.only_shown.is_none()
            && let Some(reason) = e.why_only_shown()
        {
            return Err(ApiError::Refused { reason });
        }
        let visited = known.snapshot.special != SpecialMode::Never;
        if visited {
            self.look_at_the_clocks();
            self.may_visit(id)?;
        }
        let known = self.known.get_mut(&id).ok_or(ApiError::DeviceUnknown)?;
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
        let outcome = if visited {
            let outcome = session.visit(&mut known.snapshot, setting, &self.visits);
            if known.snapshot.special == SpecialMode::Owed {
                known.next = Instant::now().checked_add(POLL_OFF);
            }
            outcome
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
