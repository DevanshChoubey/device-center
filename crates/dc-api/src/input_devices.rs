//! Mice and keyboards on USB, by their receiver or cable: their batteries.
//!
//! [`InputDevices`] runs one background thread that finds the listed ones and asks each for its battery from
//! time to time. A device is open only while it is asked. Nothing is ever changed, and what is typed or moved
//! is never read. On Linux, Windows and macOS: elsewhere [`InputDevices::start`] says that it is not supported.
//!
//! macOS wants the "Input Monitoring" permission before a program may open anything that is also a mouse or a
//! keyboard. Such a device is [`InputState::NoAccess`] until it is there. Only [`ask_for_access`] makes macOS ask.
//!
//! Which models: `docs/input-id-audit.md`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    WriteState,
};
use dc_protocol::input::{self, Conversation, Family, Found, Model, Plug, Presence};
use dc_transport::input::{HidError, InputBus, Interface, system_input};

use crate::peripherals::{Charge, Kind, Peripheral, PeripheralBattery, Source, peripheral_id};
use crate::ticket::Completer;
use crate::{ApiError, Repaint, Ticket, WriteOutcome};

pub use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer,
    WheelMode,
};

/// How often the list of devices is read. That asks no device anything (rule D9).
const RESCAN: Duration = Duration::from_secs(5);
/// How often a device that is on is asked. A battery changes slowly, and each question wakes its radio.
const POLL: Duration = Duration::from_mins(5);
/// How often one that is asleep, or that gave no answer, is asked whether it is back.
const POLL_OFF: Duration = Duration::from_mins(1);
/// When one that does not speak what its descriptor promised is asked again. What it takes our question for is not
/// known, so it is asked once, and again only when it is plugged in again or the user asks for it.
const POLL_NOT_OURS: Duration = Duration::from_hours(24);
/// The longest wait before looking whether to stop.
const SLICE: Duration = Duration::from_millis(100);
/// Requests that may wait.
const REQUESTS: usize = 16;

/// What to do when the system does not let this user open a device.
#[cfg(windows)]
pub const NO_ACCESS: &str = "Windows does not let Device Center ask this device for its battery. \
                             Unplug it or its receiver and plug it in again. If that does not \
                             help, close the maker's own program: it may keep the device for itself";
/// What to do when the system does not let this user open a device.
#[cfg(target_os = "macos")]
pub const NO_ACCESS: &str = "macOS needs the Input Monitoring permission before an app may open this device, even \
                             only to read its battery. The permission would also let an app read what you type. \
                             Device Center never does that, and it does not ask for the permission by itself. \
                             If you want to allow it, open System Settings, Privacy & Security, Input Monitoring, \
                             add Device Center (for dcx: your terminal app), then quit it and open it again";

/// What to do when the system does not let this user open a device.
#[cfg(not(any(windows, target_os = "macos")))]
pub const NO_ACCESS: &str = "Linux does not let Device Center ask this device for its battery. \
                             Unplug it or its receiver and plug it in again. If that does not \
                             help, install the rule file that comes with Device Center, \
                             60-device-center-input.rules. The Flatpak version cannot do this";

/// [`NO_ACCESS`] in a few words, after "battery level".
pub const NO_ACCESS_SHORT: &str = if cfg!(target_os = "macos") {
    "needs permission"
} else {
    "could not be read"
};

/// Makes macOS ask the person for the "Input Monitoring" permission. Answered with whether it is there, once they
/// answered; if they refused it before, macOS asks nothing and the answer is no. macOS may want the program to be
/// opened again before the permission counts.
///
/// Call it only for a click of the person on something that says what the permission allows ([`NO_ACCESS`]). Nothing
/// else in this crate makes macOS ask.
///
/// The answer is [`ApiError::NotSupported`] on every other system.
#[must_use]
pub fn ask_for_access(repaint: Repaint) -> Ticket<bool> {
    let (ticket, done) = Ticket::pending(repaint);
    // Dropping `done` answers too, when the thread cannot start.
    let started = std::thread::Builder::new()
        .name("input-permission".to_owned())
        .spawn(move || {
            done.complete(dc_transport::input::ask_for_access().map_err(|_| {
                ApiError::NotSupported {
                    reason: "only macOS has a permission for mice and keyboards",
                }
            }));
        });
    if let Err(error) = started {
        tracing::warn!(%error, "the permission could not be asked for");
    }
    ticket
}

/// What to say when the system does not let this user open a keyboard that may speak VIA. No rule comes with
/// Device Center for these: "VIA" in `docs/input-id-audit.md`.
pub const VIA_NO_ACCESS: &str = "This keyboard may speak VIA, and Linux does not let Device Center \
                                 ask it. Device Center does not change that by itself: every \
                                 program you run could then change the keys of the keyboard. Its \
                                 documentation says how to allow it";

/// Said of a battery the system reads.
pub const SYSTEM_BATTERY: &str = "the system's own list has this battery";

/// Until the service talks with devices about their settings.
const NO_SETTINGS: ApiError = ApiError::NotSupported {
    reason: "the settings of mice and keyboards are not in this version yet",
};

/// The mice and keyboards and the other devices (`others`), each device once.
///
/// The system's list does not say which USB device an entry is, so an entry is taken for one of ours only
/// by its kind and name, and only when there is exactly one of each. Otherwise both are listed: one device
/// twice is better than another device left out.
///
/// One that is known both by its cable and by its receiver is listed once, by the one that reaches it.
///
/// A Logitech entry whose battery is asked here is never paired: the kernel does not read it, so a system entry of
/// the same name is another device, or another way to it such as Bluetooth. One whose battery the kernel reads is
/// listed once, with the system's battery.
///
/// Of a pair, ours is listed. The system's is listed instead when ours has no current level, the system has
/// one, and ours does not say that the device is off: a level the system kept from before is then not shown.
#[must_use]
pub fn beside(inputs: &[InputSnapshot], mut others: Vec<Peripheral>) -> Vec<Peripheral> {
    // One without a battery has no place in a list of batteries.
    let with_battery = |i: &&InputSnapshot| !i.peripheral.batteries.is_empty();
    let inputs: Vec<InputSnapshot> = inputs.iter().filter(with_battery).cloned().collect();
    let inputs = once_each(&inputs);
    let mut ours = Vec::new();
    for input in &inputs {
        if input.battery_from_system {
            let twin = only_twin(&inputs, input, &others).map(|at| others.remove(at));
            ours.push(with_system_battery(input, twin));
            continue;
        }
        match only_twin(&inputs, input, &others) {
            Some(at) if others.get(at).is_some_and(|o| system_knows_more(input, o)) => continue,
            Some(at) => {
                others.remove(at);
            }
            None => {}
        }
        ours.push(input.peripheral.clone());
    }
    others.extend(ours);
    others.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
    others
}

/// Ours, with what the system says of its battery. One that is off or gone shows none.
fn with_system_battery(input: &InputSnapshot, system: Option<Peripheral>) -> Peripheral {
    let mut shown = input.peripheral.clone();
    let there = match input.state {
        InputState::Off | InputState::Unplugged => false,
        InputState::NotReadYet
        | InputState::On
        | InputState::NoAnswer
        | InputState::NoAccess
        | InputState::Failed(_) => true,
    };
    if let Some(system) = system.filter(|_| there) {
        shown.link = system.link;
        shown.batteries = system.batteries;
    }
    shown
}

/// The list `shown` ([`beside`]) for the low-battery warnings.
#[must_use]
pub fn for_alerts(inputs: &[InputSnapshot], mut shown: Vec<Peripheral>) -> Vec<Peripheral> {
    // One that is not shown while its cable is in must not be a new device, warned about again, when it is back.
    let hidden: Vec<Peripheral> = inputs
        .iter()
        .map(|i| &i.peripheral)
        .filter(|p| {
            !p.batteries.is_empty() && !p.has_current_value() && shown.iter().all(|s| s.id != p.id)
        })
        .cloned()
        .collect();
    shown.extend(hidden);
    // On its cable it most likely charges, even when it cannot say so.
    let silent_cable = |i: &InputSnapshot| {
        i.by_cable
            && i.battery()
                .and_then(Reading::value)
                .is_some_and(|b| b.charging.is_none())
    };
    shown.retain(|p| {
        !inputs
            .iter()
            .any(|i| i.peripheral.id == p.id && silent_cable(i))
    });
    shown
}

/// Without those that another entry says more of ([`other_way`]). An entry stands for one other at most: a
/// second mouse of the same model is not hidden.
fn once_each(inputs: &[InputSnapshot]) -> Vec<InputSnapshot> {
    let mut stands: Vec<DeviceId> = Vec::new();
    let mut shown = Vec::new();
    for input in inputs {
        let other = inputs
            .iter()
            .find(|o| !stands.contains(&o.peripheral.id) && other_way(input, o));
        match other {
            Some(other) => stands.push(other.peripheral.id),
            None => shown.push(input.clone()),
        }
    }
    shown
}

/// Whether `other` is the same model by its other way, cable or receiver, and says more than `input`: a mouse that
/// charges on its cable is away for its receiver, and a cable that was pulled out leaves the receiver.
fn other_way(input: &InputSnapshot, other: &InputSnapshot) -> bool {
    let gone = |i: &InputSnapshot| i.state == InputState::Unplugged;
    input.by_cable != other.by_cable
        && same_device(&input.peripheral, &other.peripheral)
        && ((input.state != InputState::On && other.state == InputState::On)
            || (gone(input) && !gone(other))
            || (gone(input) && gone(other) && input.by_cable))
}

/// Where in `others` the system's entry for `input` is, when that is certain enough ([`beside`]).
fn only_twin(
    inputs: &[InputSnapshot],
    input: &InputSnapshot,
    others: &[Peripheral],
) -> Option<usize> {
    if input.only_ours {
        return None;
    }
    let ours = &input.peripheral;
    let plugged = |i: &InputSnapshot| i.state != InputState::Unplugged;
    // One that was unplugged claims nothing while another of its name is there.
    let rivals = inputs.iter().filter(|i| {
        i.peripheral.id != ours.id
            && same_device(&i.peripheral, ours)
            && (plugged(i) || !plugged(input))
    });
    if rivals.count() > 0 {
        return None;
    }
    let mut twins = others
        .iter()
        .enumerate()
        .filter(|(_, o)| o.source == Source::System && same_device(o, ours));
    match (twins.next(), twins.next()) {
        (Some((at, _)), None) => Some(at),
        (Some(_) | None, _) => None,
    }
}

/// Whether two entries have one name and can be of one kind.
fn same_device(a: &Peripheral, b: &Peripheral) -> bool {
    // The kernel joins the maker and the product of a USB device, which often starts with the maker again.
    let words = |name: &str| {
        let mut words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
        words.dedup();
        words
    };
    let kind = a.kind == b.kind || a.kind == Kind::Other || b.kind == Kind::Other;
    kind && matches!((&a.name, &b.name), (Some(a), Some(b)) if words(a) == words(b))
}

fn system_knows_more(input: &InputSnapshot, system: &Peripheral) -> bool {
    let may_ask = match input.state {
        InputState::Off => false,
        InputState::NotReadYet
        | InputState::On
        | InputState::NoAnswer
        | InputState::NoAccess
        | InputState::Unplugged
        | InputState::Failed(_) => true,
    };
    may_ask && !input.peripheral.has_current_value() && system.has_current_value()
}

/// Whether two lists show the same, but for when a value that did not change was read.
#[must_use]
pub fn shows_the_same(a: &[InputSnapshot], b: &[InputSnapshot]) -> bool {
    let undated = |list: &[InputSnapshot]| -> Vec<(InputState, Peripheral)> {
        list.iter()
            .map(|i| (i.state.clone(), i.peripheral.clone().undated()))
            .collect()
    };
    undated(a) == undated(b)
}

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
    /// Its id, name, link and battery, as every wireless device outside Bluetooth has them. A keyboard that speaks
    /// VIA has no battery to tell of, so its list of batteries is empty.
    pub peripheral: Peripheral,
    /// The id of what is plugged in: the same for all devices of one receiver.
    pub plugged: DeviceId,
    /// Where it stands.
    pub state: InputState,
    /// Whether this is its cable; its receiver otherwise.
    pub by_cable: bool,
    /// Whether no entry of the system's can be this one: it is asked only when the system's own driver does
    /// not see to it ([`beside`]).
    pub only_ours: bool,
    /// Whether the system reads this battery: it is not asked here, and [`beside`] puts the system's in.
    pub battery_from_system: bool,
    /// Its settings; `None` until [`InputDevices::read_settings`] was answered, and for a model without any.
    pub settings: Option<InputSettings>,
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
}

struct Shared {
    snapshots: Mutex<BTreeMap<DeviceId, InputSnapshot>>,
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
        reason: "the batteries of mice and keyboards on USB are not read on this system",
    })
}

impl InputDevices {
    /// Starts reading the devices of this computer. `key` is the one of [`crate::load_or_create_id_key`];
    /// `repaint` is called on every change.
    ///
    /// # Errors
    /// [`ApiError::NotSupported`] on another system, [`ApiError::Startup`] when the thread cannot start.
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
        Self::on(recorded(recording)?, key, clock, repaint, true)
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
        Self::on(recorded(recording)?, key, clock, repaint, false)
    }

    fn on(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
    ) -> Result<Self, ApiError> {
        let shared = Arc::new(Shared {
            snapshots: Mutex::default(),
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
    #[must_use]
    pub fn read_settings(&self, _id: DeviceId) -> Ticket<()> {
        Ticket::ready(Err(NO_SETTINGS))
    }

    /// Changes a setting. Answered once the device has confirmed it, or has not.
    #[must_use]
    pub fn set(&self, _id: DeviceId, _setting: InputSetting) -> Ticket<WriteOutcome> {
        Ticket::ready(Err(NO_SETTINGS))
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
        if let Some(orders) = &self.orders {
            // A full queue has a look at every device in it already.
            let _ = orders.try_send(order);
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
    /// A driver of the system reads the batteries here.
    system_battery: bool,
}

struct Worker {
    bus: Box<dyn InputBus>,
    key: [u8; 32],
    clock: Clock,
    shared: Arc<Shared>,
    known: Vec<Known>,
    open: bool,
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
                    known.interface = interface;
                    known.plugged = true;
                    known.next = None;
                }
            } else {
                changed.push(interface.model);
                self.forget_moved(interface.ids);
                self.known.push(Known {
                    interface,
                    plugged: true,
                    next: None,
                    snapshots: BTreeMap::new(),
                    stand_in: None,
                    withdrawn: Vec::new(),
                    settling: false,
                    system_battery: false,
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

    /// One with these ids is new at a USB port: if another was unplugged before, this is that one, moved.
    fn forget_moved(&mut self, ids: (u16, u16)) {
        let moved = |k: &Known| !k.plugged && k.interface.ids == ids;
        if let Some(at) = self.known.iter().position(moved) {
            let mut old = self.known.remove(at);
            let entries = std::mem::take(&mut old.snapshots);
            old.withdrawn
                .extend(entries.into_values().map(|s| s.peripheral.id));
            self.shared.publish(&old);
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
                known.system_battery = self.bus.system_has_battery(&known.interface);
                let heard = ask(&*self.bus, known, &self.shared.stop);
                let wait = known.take_in(heard, &self.key, &self.clock);
                let settling = std::mem::take(&mut known.settling);
                let wait = if settling { wait.min(RESCAN) } else { wait };
                known.next = Instant::now().checked_add(wait);
            }
            self.shared.publish(known);
            known.withdrawn.clear();
        }
    }
}

impl Shared {
    /// Publishes what is known about an interface, and wakes the front end if that is news.
    fn publish(&self, known: &Known) {
        let mut all = self
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut news = false;
        for id in &known.withdrawn {
            news |= all.remove(id).is_some();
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

/// What one conversation heard.
struct Heard {
    found: Vec<Found>,
    /// The slots nothing is known of ([`Conversation::unheard`]).
    unheard: Vec<u8>,
}

impl Heard {
    fn of(talk: &dyn Conversation) -> Self {
        Self {
            found: talk.found(),
            unheard: talk.unheard(),
        }
    }
}

/// Has the whole conversation with one interface.
fn ask(bus: &dyn InputBus, known: &Known, stop: &AtomicBool) -> Result<Heard, HidError> {
    let mut link = bus.open(&known.interface)?;
    let model = known.interface.model;
    let mut talk = if known.system_battery {
        input::ask_without_battery(model)
    } else {
        input::ask(model)
    };
    let failed = |talk: &dyn Conversation, error: HidError| match error {
        // One transfer failed: what was read before it stands.
        HidError::Os(_) if talk.found().iter().any(|f| f.presence == Presence::On) => {
            Ok(Heard::of(talk))
        }
        HidError::Os(_)
        | HidError::Unplugged
        | HidError::PermissionDenied
        | HidError::NotTheListedInterface
        | HidError::NotOnThisPlatform => Err(error),
    };
    while let Some(next) = talk.next() {
        if let Some(frame) = &next.frame
            && let Err(error) = link.send(frame)
        {
            return failed(&*talk, error);
        }
        let mut left = next.wait;
        while !left.is_zero() && !stop.load(Ordering::Relaxed) {
            let slice = left.min(SLICE);
            std::thread::sleep(slice);
            left = left.saturating_sub(slice);
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if next.read {
            match link.fetch() {
                Ok(report) => talk.answer(&report),
                Err(error) => return failed(&*talk, error),
            }
        }
    }
    Ok(Heard::of(&*talk))
}

/// The id of what is plugged in, by [`Interface::identity`].
pub(crate) fn plugged_id(key: &[u8; 32], identity: &[u8]) -> DeviceId {
    peripheral_id(key, Source::InputDevice, identity)
}

pub(crate) fn kind_of(kind: input::Kind) -> Kind {
    match kind {
        input::Kind::Mouse => Kind::Mouse,
        input::Kind::Keyboard => Kind::Keyboard,
        input::Kind::Other => Kind::Other,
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
                plugged: plugged_id(key, &interface.identity),
                peripheral: Peripheral {
                    id: peripheral_id(key, Source::InputDevice, &identity),
                    name: Some(interface.name.clone().unwrap_or_else(|| {
                        format!("{} {}", interface.model.maker, interface.model.name)
                    })),
                    kind: kind_of(kind),
                    source: Source::InputDevice,
                    link: LinkState::NotConnected { last_seen: None },
                    batteries: if input::has_battery(interface.model) {
                        vec![PartReading {
                            part: Part::Single,
                            reading: Reading::Error(ReadError::NotReadYet),
                        }]
                    } else {
                        Vec::new()
                    },
                },
                state: InputState::NotReadYet,
                by_cable: interface.model.plug == Plug::Cable,
                only_ours: interface.model.family == input::Family::Logitech
                    && !self.system_battery,
                battery_from_system: self.system_battery,
                settings: None,
            }
        })
    }

    /// Whether it was only recognised by its descriptor, and has not shown yet that it is what that promised.
    fn unproven(&self) -> bool {
        let by_descriptor = match self.interface.model.family {
            Family::Razer
            | Family::RongYuan
            | Family::Logitech
            | Family::SteelSeries
            | Family::Corsair
            | Family::CorsairNxp => false,
            Family::Via => true,
        };
        // It may come back with other firmware.
        let mut entries = self.snapshots.values();
        by_descriptor
            && (self.stand_in.is_some() || entries.all(|s| s.state == InputState::Unplugged))
    }

    /// Takes in what was heard from one that is [`Self::unproven`]. `None` when that is to be shown; otherwise it is
    /// a device like any other, which is not listed here, and this says when to ask again.
    fn not_ours(&mut self, heard: &Result<Heard, HidError>) -> Option<Duration> {
        let wait = match heard {
            Ok(heard) if heard.found.iter().any(|f| f.presence == Presence::On) => return None,
            Err(HidError::PermissionDenied) => return None,
            Ok(_) | Err(HidError::NotTheListedInterface | HidError::NotOnThisPlatform) => {
                POLL_NOT_OURS
            }
            Err(HidError::Unplugged | HidError::Os(_)) => POLL_OFF,
        };
        let entries = std::mem::take(&mut self.snapshots);
        self.withdrawn
            .extend(entries.into_values().map(|s| s.peripheral.id));
        self.stand_in = None;
        Some(wait)
    }

    /// Lists the interface itself while nothing was heard of what it carries.
    fn stand_for(&mut self, kind: input::Kind, key: &[u8; 32]) {
        // Where the system reads the batteries, only a device that said its name is listed beside them.
        if self.snapshots.is_empty() && !self.system_battery {
            self.slot(0, kind, key);
            self.stand_in = Some(0);
        }
    }

    /// What was heard takes the place of the stand-in, which may have another slot. A receiver that says
    /// that it carries nothing takes it away.
    fn drop_stand_in(&mut self, heard: &Heard) {
        let Heard { found, unheard } = heard;
        let silent = !found.is_empty() || !unheard.is_empty();
        if silent && found.iter().all(|f| f.presence == Presence::NoAnswer) {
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
        heard: Result<Heard, HidError>,
        key: &[u8; 32],
        clock: &Clock,
    ) -> Duration {
        if self.unproven()
            && let Some(wait) = self.not_ours(&heard)
        {
            return wait;
        }
        let (kind, now) = (self.interface.model.kind, clock.now());
        let no_battery = input::no_battery(self.interface.model);
        let heard = match heard {
            Ok(heard) => heard,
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
        self.drop_stand_in(&heard);
        let Heard { found, unheard } = heard;
        // A receiver that answered nothing at all is still listed, so that its silence can be seen.
        if found.is_empty() && !unheard.is_empty() && self.snapshots.is_empty() {
            self.stand_for(kind, key);
            self.stand_in = Some(0);
        }
        // One that a receiver does not name any more is not there; if the receiver gave no usable answer, nothing
        // is known of it. Either way its last level is not current (rule A2).
        let unnamed = if found.iter().any(|f| f.presence == Presence::NoAnswer) {
            InputState::NoAnswer
        } else {
            InputState::Off
        };
        let mut away = false;
        for (slot, snapshot) in &mut self.snapshots {
            if found.iter().all(|f| f.slot != *slot) {
                // The stand-in is of whichever slot did not answer.
                if unheard.contains(slot) || (self.stand_in == Some(*slot) && !unheard.is_empty()) {
                    away = true;
                    snapshot.leave(&InputState::NoAnswer, now);
                } else {
                    snapshot.leave(&unnamed, now);
                }
            }
        }
        for device in found {
            let unknown = !self.snapshots.contains_key(&device.slot);
            if self.system_battery && unknown && device.name.is_none() {
                continue;
            }
            let snapshot = self.slot(device.slot, device.kind, key);
            // The stand-in for the receiver may have been of the other kind. A device that did not say keeps
            // what it said before.
            if device.kind != input::Kind::Other {
                snapshot.peripheral.kind = kind_of(device.kind);
            }
            if let Some(name) = &device.name {
                snapshot.peripheral.name = Some(name.as_ref().to_owned());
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
        if away { POLL_OFF } else { POLL }
    }

    fn leave(&mut self, state: &InputState, clock: &Clock) {
        for snapshot in self.snapshots.values_mut() {
            snapshot.leave(state, clock.now());
        }
    }

    /// It is plugged in and must not be opened: nothing is known of its battery.
    fn not_opened(&mut self, key: &[u8; 32], clock: &Clock) {
        if self.unproven() {
            return;
        }
        let kind = self.interface.model.kind;
        self.stand_for(kind, key);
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
        if self.battery_from_system {
            self.set_battery(Reading::Unsupported {
                reason: SYSTEM_BATTERY.to_owned(),
            });
            return;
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
