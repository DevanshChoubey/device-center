//! Mice and keyboards on USB, by their receiver or cable: their batteries.
//!
//! [`InputDevices`] runs one background thread that finds the listed ones and asks each for its battery from
//! time to time. Its settings are read only when somebody asks for them ([`InputDevices::read_settings`]), and
//! changed one at a time ([`InputDevices::set`]). A device is open only while it is asked. What is typed or
//! moved is never read. Linux only for now: elsewhere [`InputDevices::start`] says that it is not supported.
//!
//! Which models: `docs/input-id-audit.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    WriteState,
};
use dc_protocol::input::{self, Found, Model, Plug, Presence};
use dc_transport::input::{HidError, InputBus, Interface, system_input};

use crate::peripherals::{Charge, Kind, Peripheral, PeripheralBattery, Source, peripheral_id};
use crate::ticket::Completer;
use crate::{ApiError, Repaint, Ticket, WriteOutcome};

pub use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer,
    WheelMode,
};
pub use dc_core::input_keys::{
    DepthLimits, KeyAction, KeyBinding, KeyChange, KeyDepth, KeyMap, KeyOffer, KeyPosition,
    KeyStroke, MediaKey, MouseButton, OtherAction, PressDepth,
};
pub use json::{device as json_device, devices as json_devices, outcome as json_outcome};
pub use keys::{InputKeys, KeyRequest, KeyWrite};
pub use list::{beside, for_alerts, shows_the_same};
pub use settings::NO_ACCESS_SETTINGS;
pub use words::{effect_word, field_word, wheel_word, zone_word};

mod backups;
mod json;
mod keys;
mod list;
#[cfg(any(test, feature = "testing"))]
mod made_up;
mod settings;
mod talk;
mod words;

use backups::Backups;
use keys::KeysRead;
use settings::{Dialogs, Read};
use talk::exchange;

/// How often the list of devices is read. That asks no device anything (rule D9).
const RESCAN: Duration = Duration::from_secs(5);
/// How often a device that is on is asked. A battery changes slowly, and each question wakes its radio.
const POLL: Duration = Duration::from_mins(5);
/// How often one that is asleep, or that gave no answer, is asked whether it is back.
const POLL_OFF: Duration = Duration::from_mins(1);
/// The longest wait before looking whether to stop.
const SLICE: Duration = Duration::from_millis(100);
/// Requests that may wait.
const REQUESTS: usize = 16;

/// What to do when the system does not let this user open a device.
pub const NO_ACCESS: &str = "Linux does not let Device Center ask this device for its battery. \
                             Unplug it or its receiver and plug it in again. If that does not \
                             help, install the rule file that comes with Device Center, \
                             60-device-center-input.rules. The Flatpak version cannot do this";

/// Where a device stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputState {
    /// It has not been asked yet.
    NotReadYet,
    /// It answered.
    On,
    /// Its receiver is plugged in and says that it is asleep, off or out of reach.
    Off,
    /// It is plugged in and gave no usable answer.
    NoAnswer,
    /// The system does not let this user open it ([`NO_ACCESS`]).
    NoAccess,
    /// It, or its receiver, was unplugged.
    Unplugged,
    /// The system reported an error.
    Failed(String),
}

/// What is known about one mouse or keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSnapshot {
    /// Its id, name, link and battery, as every wireless device outside Bluetooth has them.
    pub peripheral: Peripheral,
    /// Where it stands.
    pub state: InputState,
    /// Whether this is its cable; its receiver otherwise.
    pub by_cable: bool,
    /// Its settings; `None` until [`InputDevices::read_settings`] was answered, and for a model without any.
    pub settings: Option<InputSettings>,
    /// What its keys and buttons do; `None` until [`InputDevices::read_keys`] was answered, and for a model whose
    /// keys are not known.
    pub keys: Option<InputKeys>,
}

/// The settings of a mouse or keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSettings {
    /// The settings it has, in the order they are shown.
    pub offers: Vec<Offer>,
    /// The value of each offer.
    pub values: BTreeMap<InputField, Reading<WriteState<InputSetting>>>,
}

enum Order {
    Listed(Completer<()>),
    Refresh,
    Open(bool),
    ReadSettings {
        id: DeviceId,
        done: Completer<()>,
    },
    Set {
        id: DeviceId,
        setting: InputSetting,
        done: Completer<WriteOutcome>,
    },
    ReadKeys {
        id: DeviceId,
        done: Completer<()>,
    },
    ChangeKeys {
        id: DeviceId,
        requested: KeyRequest,
        done: Completer<WriteOutcome>,
    },
}

struct Shared {
    snapshots: Mutex<BTreeMap<DeviceId, InputSnapshot>>,
    /// The devices with a change that is not answered yet.
    changing: Mutex<BTreeSet<DeviceId>>,
    /// Where copies of key maps are kept; `None` until somebody says it.
    backups: Mutex<Option<Backups>>,
    stop: AtomicBool,
    repaint: Repaint,
}

/// The mice and keyboards of this computer. Dropping it stops the thread and closes every device.
pub struct InputDevices {
    shared: Arc<Shared>,
    orders: Option<SyncSender<Order>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for InputDevices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputDevices").finish_non_exhaustive()
    }
}

fn system() -> Result<Box<dyn InputBus>, ApiError> {
    system_input().map_err(|_| ApiError::NotSupported {
        reason: "the batteries of mice and keyboards on USB are only read on Linux for now",
    })
}

impl InputDevices {
    /// Starts reading the devices of this computer. `key` is the one of [`crate::load_or_create_id_key`];
    /// `repaint` is called on every change.
    ///
    /// # Errors
    /// [`ApiError::NotSupported`] on Windows and macOS, [`ApiError::Startup`] when the thread cannot start.
    pub fn start(key: [u8; 32], clock: Clock, repaint: Repaint) -> Result<Self, ApiError> {
        Self::on(system()?, key, clock, repaint, true)
    }

    /// As [`Self::start`], but no device is opened until [`Self::open_devices`] allows it. For a program
    /// beside the app (`dcx batteries --passive`).
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_passive(key: [u8; 32], clock: Clock, repaint: Repaint) -> Result<Self, ApiError> {
        Self::on(system()?, key, clock, repaint, false)
    }

    /// As [`Self::start`], on a recording of `dc_transport::input::RecordedInput` (tests and `--replay`).
    /// When its first line is `made-up settings`, the settings are the ones the recording itself describes
    /// (`made_up.rs`), not what a real device was asked.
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
        let (dialogs, recording) = made_up::dialogs_for(recording);
        Self::with(recorded(recording)?, key, clock, repaint, true, dialogs)
    }

    /// As [`Self::start_passive`], on a recording.
    ///
    /// # Errors
    /// As [`Self::replay`].
    #[cfg(any(test, feature = "testing"))]
    pub fn replay_passive(
        recording: &str,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let (dialogs, recording) = made_up::dialogs_for(recording);
        Self::with(recorded(recording)?, key, clock, repaint, false, dialogs)
    }

    fn on(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
    ) -> Result<Self, ApiError> {
        Self::with(bus, key, clock, repaint, open, Dialogs::REAL)
    }

    fn with(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
        dialogs: Dialogs,
    ) -> Result<Self, ApiError> {
        let shared = Arc::new(Shared {
            snapshots: Mutex::default(),
            changing: Mutex::default(),
            backups: Mutex::default(),
            stop: AtomicBool::new(false),
            repaint,
        });
        let (orders, inbox) = sync_channel(REQUESTS);
        let worker = Worker {
            bus,
            key,
            clock,
            shared: Arc::clone(&shared),
            known: Vec::new(),
            open,
            dialogs,
        };
        let thread = std::thread::Builder::new()
            .name("input-devices".to_owned())
            .spawn(move || worker.run(&inbox))
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        Ok(Self {
            shared,
            orders: Some(orders),
            thread: Some(thread),
        })
    }

    /// What is known about every device, in a stable order. Never waits for a device.
    #[must_use]
    pub fn snapshots(&self) -> Vec<InputSnapshot> {
        let mut list: Vec<InputSnapshot> = self
            .shared
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            (&a.peripheral.name, a.peripheral.id).cmp(&(&b.peripheral.name, b.peripheral.id))
        });
        list
    }

    /// The devices as entries of the list of all batteries.
    #[must_use]
    pub fn peripherals(&self) -> Vec<Peripheral> {
        self.snapshots().into_iter().map(|s| s.peripheral).collect()
    }

    /// Answered once every device that was plugged in at the start has been asked.
    #[must_use]
    pub fn listed(&self) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Listed(done));
        ticket
    }

    /// Reads the settings of a device, as when its page is opened. They are then in its snapshot.
    ///
    /// The answer is an error when the device could not be asked; what was read before is then stale.
    /// [`ApiError::NotSupported`]: no settings of this model are known.
    #[must_use]
    pub fn read_settings(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ReadSettings { id, done });
        ticket
    }

    /// Changes a setting. Answered once the device has confirmed it, or has not. Until then its reading is
    /// pending, with the last value the device confirmed. One change at a time: another one for the same device
    /// is answered with [`ApiError::WritePending`], and nothing is sent.
    #[must_use]
    pub fn set(&self, id: DeviceId, setting: InputSetting) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Set { id, setting, done });
        ticket
    }

    /// Asks every device again now.
    pub fn refresh(&self) {
        self.order(Order::Refresh);
    }

    /// Allows opening devices, or takes it back.
    pub fn open_devices(&self, allowed: bool) {
        self.order(Order::Open(allowed));
    }

    fn order(&self, order: Order) {
        let Some(orders) = &self.orders else { return };
        let Err(TrySendError::Full(order)) = orders.try_send(order) else {
            return;
        };
        match order {
            // A full queue has a look at every device in it already.
            Order::Listed(_) | Order::Refresh | Order::Open(_) => {}
            Order::ReadSettings { done, .. } | Order::ReadKeys { done, .. } => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Order::Set { id, done, .. } | Order::ChangeKeys { id, done, .. } => {
                self.shared.changing().remove(&id);
                done.complete(Err(ApiError::TooManyRequests));
            }
        }
    }
}

impl Drop for InputDevices {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            // Not longer than `SLICE` and one report.
            let _ = thread.join();
        }
    }
}

#[cfg(any(test, feature = "testing"))]
fn recorded(recording: &str) -> Result<Box<dyn InputBus>, ApiError> {
    let bus = dc_transport::input::RecordedInput::parse(recording).map_err(|e| {
        tracing::warn!(error = %e, "not a recording of a mouse or keyboard");
        ApiError::InvalidValue {
            what: "mouse or keyboard recording",
        }
    })?;
    Ok(Box::new(bus))
}

/// An interface and what the worker keeps about it.
struct Known {
    interface: Interface,
    plugged: bool,
    next: Option<Instant>,
    snapshots: BTreeMap<u8, InputSnapshot>,
    /// The slot of the entry that stands for an interface that was never heard from.
    stand_in: Option<u8>,
    /// Entries that are not listed any more.
    withdrawn: Vec<DeviceId>,
    /// Its cable or receiver came or went a moment ago, so what it says may change once more.
    settling: bool,
    /// What its devices last said of their settings, by slot.
    read: BTreeMap<u8, Read>,
    /// The same of their keys.
    keys_read: BTreeMap<u8, KeysRead>,
}

struct Worker {
    bus: Box<dyn InputBus>,
    key: [u8; 32],
    clock: Clock,
    shared: Arc<Shared>,
    known: Vec<Known>,
    open: bool,
    dialogs: Dialogs,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Order>) {
        loop {
            self.rescan();
            self.ask_due(false);
            let rest = if self.open { RESCAN } else { POLL_OFF };
            let until = Instant::now().checked_add(rest);
            loop {
                if self.shared.stop.load(Ordering::Relaxed) {
                    return;
                }
                let left = until.map_or(rest, |u| u.saturating_duration_since(Instant::now()));
                match inbox.recv_timeout(left) {
                    Ok(Order::Listed(done)) => done.complete(Ok(())),
                    Ok(Order::Refresh) => {
                        self.rescan();
                        self.ask_due(true);
                    }
                    Ok(Order::Open(open)) => {
                        if self.open != open {
                            self.open = open;
                            self.rescan();
                            self.ask_due(true);
                        }
                        break;
                    }
                    Ok(Order::ReadSettings { id, done }) => done.complete(self.read_settings(id)),
                    Ok(Order::Set { id, setting, done }) => {
                        let outcome = self.set(id, &setting);
                        // Before the answer, which may bring the next change at once.
                        self.shared.changing().remove(&id);
                        done.complete(outcome);
                    }
                    Ok(Order::ReadKeys { id, done }) => done.complete(self.read_keys(id)),
                    Ok(Order::ChangeKeys {
                        id,
                        requested,
                        done,
                    }) => {
                        let outcome = self.change_keys(id, requested);
                        self.shared.changing().remove(&id);
                        done.complete(outcome);
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    /// Reads which devices are plugged in.
    fn rescan(&mut self) {
        let here = match self.bus.interfaces() {
            Ok(here) => here,
            Err(error) => {
                tracing::warn!(%error, "the mice and keyboards could not be listed");
                return;
            }
        };
        let mut changed = Vec::new();
        for known in &mut self.known {
            if known.plugged && !here.iter().any(|i| i.identity == known.interface.identity) {
                known.plugged = false;
                known.leave(&InputState::Unplugged, &self.clock);
                self.shared.publish(known);
                changed.push(known.interface.model);
            }
        }
        for interface in here {
            let same = |k: &&mut Known| k.interface.identity == interface.identity;
            if let Some(known) = self.known.iter_mut().find(same) {
                if !known.plugged || known.interface != interface {
                    changed.push(interface.model);
                    known.settings_are_old(self.clock.now());
                    known.interface = interface;
                    known.plugged = true;
                    known.next = None;
                }
            } else {
                changed.push(interface.model);
                self.forget_moved(interface.model);
                self.known.push(Known {
                    interface,
                    plugged: true,
                    next: None,
                    snapshots: BTreeMap::new(),
                    stand_in: None,
                    withdrawn: Vec::new(),
                    settling: false,
                    read: BTreeMap::new(),
                    keys_read: BTreeMap::new(),
                });
            }
        }
        // A cable that comes or goes changes what the receiver of the same mouse says, and the reverse.
        let other_way = |k: &Known, model: &Model| {
            let ours = k.interface.model;
            (ours.maker, ours.name) == (model.maker, model.name) && ours.plug != model.plug
        };
        for known in &mut self.known {
            if changed.iter().any(|model| other_way(known, model)) {
                known.next = None;
                known.settling = true;
            }
        }
    }

    /// One of `model` is new at a USB port: if another was unplugged before, this is that one, moved.
    fn forget_moved(&mut self, model: &Model) {
        let moved = |k: &Known| {
            let ours = k.interface.model;
            !k.plugged && (ours.vendor, ours.product) == (model.vendor, model.product)
        };
        if let Some(at) = self.known.iter().position(moved) {
            let mut old = self.known.remove(at);
            let entries = std::mem::take(&mut old.snapshots);
            old.withdrawn
                .extend(entries.into_values().map(|s| s.peripheral.id));
            self.shared.publish(&mut old);
        }
    }

    /// Asks the devices whose time has come, or every one.
    fn ask_due(&mut self, all: bool) {
        for known in self.known.iter_mut().filter(|k| k.plugged) {
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            let now = Instant::now();
            if !self.open {
                known.not_opened(&self.key, &self.clock);
                known.next = None;
            } else if all || known.next.is_none_or(|next| next <= now) {
                known.ask_battery(&*self.bus, &self.key, &self.clock, &self.shared.stop);
            }
            self.shared.publish(known);
        }
    }
}

impl Shared {
    fn changing(&self) -> MutexGuard<'_, BTreeSet<DeviceId>> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes what is known about an interface, and wakes the front end if that is news.
    fn publish(&self, known: &mut Known) {
        let mut all = self
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut news = false;
        for id in known.withdrawn.drain(..) {
            news |= all.remove(&id).is_some();
        }
        for snapshot in known.snapshots.values() {
            let old = all.insert(snapshot.peripheral.id, snapshot.clone());
            news |= old.as_ref() != Some(snapshot);
        }
        drop(all);
        if news {
            (self.repaint)();
        }
    }
}

fn kind_of(kind: input::Kind) -> Kind {
    match kind {
        input::Kind::Mouse => Kind::Mouse,
        input::Kind::Keyboard => Kind::Keyboard,
    }
}

impl Known {
    /// The snapshot of `slot`, made on first use.
    fn slot(&mut self, slot: u8, kind: input::Kind, key: &[u8; 32]) -> &mut InputSnapshot {
        let interface = &self.interface;
        self.snapshots.entry(slot).or_insert_with(|| {
            let mut identity = interface.identity.clone();
            identity.extend_from_slice(format!(" slot {slot}").as_bytes());
            InputSnapshot {
                peripheral: Peripheral {
                    id: peripheral_id(key, Source::InputDevice, &identity),
                    name: Some(format!(
                        "{} {}",
                        interface.model.maker, interface.model.name
                    )),
                    kind: kind_of(kind),
                    source: Source::InputDevice,
                    link: LinkState::NotConnected { last_seen: None },
                    batteries: vec![PartReading {
                        part: Part::Single,
                        reading: Reading::Error(ReadError::NotReadYet),
                    }],
                },
                state: InputState::NotReadYet,
                by_cable: interface.model.plug == Plug::Cable,
                settings: None,
                keys: None,
            }
        })
    }

    /// Lists the interface itself while nothing was heard of what it carries.
    fn stand_for(&mut self, kind: input::Kind, key: &[u8; 32]) {
        if self.snapshots.is_empty() {
            self.slot(0, kind, key);
            self.stand_in = Some(0);
        }
    }

    /// What was heard takes the place of the stand-in, which may have another slot.
    fn drop_stand_in(&mut self, found: &[Found]) {
        if found.iter().all(|f| f.presence == Presence::NoAnswer) {
            // Nothing was heard: what it lists now, if it had nothing yet, stands for it too.
            if self.snapshots.is_empty() {
                self.stand_in = found.first().map(|f| f.slot);
            }
            return;
        }
        if let Some(slot) = self.stand_in.take()
            && found.iter().all(|f| f.slot != slot)
        {
            let dropped = self.snapshots.remove(&slot);
            self.withdrawn.extend(dropped.map(|s| s.peripheral.id));
        }
    }

    /// Takes in what was heard, and says when to ask again.
    fn take_in(
        &mut self,
        heard: Result<Vec<Found>, HidError>,
        key: &[u8; 32],
        clock: &Clock,
    ) -> Duration {
        let (kind, now) = (self.interface.model.kind, clock.now());
        let no_battery = input::no_battery(self.interface.model);
        let found = match heard {
            Ok(found) => found,
            Err(error) => {
                let (state, wait) = match error {
                    HidError::PermissionDenied => (InputState::NoAccess, RESCAN),
                    HidError::Unplugged => (InputState::Unplugged, POLL_OFF),
                    HidError::Os(_) => (InputState::Failed(error.to_string()), POLL_OFF),
                    HidError::NotTheListedInterface | HidError::NotOnThisPlatform => {
                        (InputState::Failed(error.to_string()), POLL)
                    }
                };
                self.stand_for(kind, key);
                self.leave(&state, clock);
                return wait;
            }
        };
        self.drop_stand_in(&found);
        // One that a receiver does not name any more is not there; if the receiver gave no usable answer, nothing
        // is known of it. Either way its last level is not current (rule A2).
        let unnamed = if found.iter().any(|f| f.presence == Presence::NoAnswer) {
            InputState::NoAnswer
        } else {
            InputState::Off
        };
        for (slot, snapshot) in &mut self.snapshots {
            if found.iter().all(|f| f.slot != *slot) {
                snapshot.leave(&unnamed, now);
            }
        }
        let mut away = false;
        let mut renamed = Vec::new();
        for device in found {
            let snapshot = self.slot(device.slot, device.kind, key);
            // The stand-in for the receiver may have been of the other kind.
            snapshot.peripheral.kind = kind_of(device.kind);
            if let Some(name) = device.name {
                if snapshot.peripheral.name.as_deref() != Some(name) {
                    // Another model than the one whose settings were read.
                    snapshot.settings = None;
                    snapshot.keys = None;
                    renamed.push(device.slot);
                }
                snapshot.peripheral.name = Some(name.to_owned());
            }
            match device.presence {
                Presence::On => snapshot.is_on(&device, no_battery, now),
                Presence::Off => {
                    away = true;
                    snapshot.leave(&InputState::Off, now);
                }
                Presence::NoAnswer => {
                    away = true;
                    snapshot.leave(&InputState::NoAnswer, now);
                }
            }
        }
        self.read.retain(|slot, _| !renamed.contains(slot));
        self.keys_read.retain(|slot, _| !renamed.contains(slot));
        if away { POLL_OFF } else { POLL }
    }

    fn leave(&mut self, state: &InputState, clock: &Clock) {
        for snapshot in self.snapshots.values_mut() {
            snapshot.leave(state, clock.now());
        }
    }

    /// It is plugged in and must not be opened: nothing is known of its battery.
    fn not_opened(&mut self, key: &[u8; 32], clock: &Clock) {
        let kind = self.interface.model.kind;
        self.stand_for(kind, key);
        self.settings_are_old(clock.now());
        for snapshot in self.snapshots.values_mut() {
            snapshot.state = InputState::NotReadYet;
            if !matches!(snapshot.peripheral.link, LinkState::Connected { .. }) {
                snapshot.peripheral.link = LinkState::Connected { since: clock.now() };
            }
            snapshot.set_battery(Reading::Unsupported {
                reason: crate::json::APP_NOT_RUNNING.to_owned(),
            });
        }
    }
}

impl InputSnapshot {
    /// Its battery.
    #[must_use]
    pub fn battery(&self) -> Option<&Reading<PeripheralBattery>> {
        self.peripheral.batteries.first().map(|b| &b.reading)
    }

    fn set_battery(&mut self, reading: Reading<PeripheralBattery>) {
        if let Some(battery) = self.peripheral.batteries.first_mut() {
            battery.reading = reading;
        }
    }

    fn is_on(&mut self, device: &Found, no_battery: Option<&'static str>, now: dc_core::Timestamp) {
        self.state = InputState::On;
        if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral.link = LinkState::Connected { since: now };
        }
        self.set_battery(match device.percent {
            None => no_battery.map_or(Reading::Error(ReadError::NotReported), |reason| {
                Reading::Unsupported {
                    reason: reason.to_owned(),
                }
            }),
            Some(raw) => Percent::new(raw).map_or(
                Reading::Error(ReadError::InvalidValue {
                    what: "battery level",
                    raw: u32::from(raw),
                }),
                |percent| Reading::Value {
                    value: PeripheralBattery {
                        charge: Charge::Percent(percent),
                        charging: device.charging,
                    },
                    freshness: Freshness::Snapshot { read_at: now },
                },
            ),
        });
    }

    /// It cannot be read as of `now`: what it said before is not current any more (rule A2).
    fn leave(&mut self, state: &InputState, now: dc_core::Timestamp) {
        self.state = state.clone();
        self.said_is_old(now);
        if *state == InputState::NoAccess {
            // It is plugged in, and why it is not read matters more than what it said before.
            if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
                self.peripheral.link = LinkState::Connected { since: now };
            }
            self.set_battery(Reading::Unsupported {
                reason: NO_ACCESS.to_owned(),
            });
            return;
        }
        if matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral = self.peripheral.clone().gone(now);
        }
        let reading = match state {
            InputState::NoAnswer => Reading::Error(ReadError::NoReply),
            InputState::NotReadYet => Reading::Error(ReadError::NotReadYet),
            InputState::On
            | InputState::Off
            | InputState::NoAccess
            | InputState::Unplugged
            | InputState::Failed(_) => Reading::Error(ReadError::NotConnected),
        };
        // A level it said before stays, as an old one.
        if self.battery().is_none_or(|b| b.value().is_none()) {
            self.set_battery(reading);
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_settings;
