//! Gaming headsets with a USB dongle: battery, hearing your own voice (sidetone), the power-off timer
//! and the game and chat balance.
//!
//! [`Headsets`] runs one background thread that finds the dongles, reads each headset from time to
//! time and makes the changes asked for. A dongle is open only while it is being read or changed. A
//! change counts only when the headset's own answer says so (rule A5). On Linux and Windows for now:
//! elsewhere [`Headsets::start`] says that it is not supported.
//!
//! Which models, and what each can do: `docs/headset-id-audit.md`.

use dc_core::{LinkState, Part, PartReading, Percent, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::headsets::guard::maxwell::PRESETS;
use dc_protocol::headsets::guard::nova::{is_five, no_way_back};
use dc_protocol::headsets::guard::only_shown;
#[cfg(not(windows))]
use dc_protocol::headsets::models::LinuxRule;
pub use dc_protocol::headsets::models::{Extra, ExtraOffer, Tap, Tried, Values};
use dc_protocol::headsets::models::{Family, Model, Offer};
pub use dc_protocol::headsets::told::Told;
use dc_protocol::headsets::told::told;
use dc_protocol::headsets::{BatteryReport, Charge as Reported, ChargeWord, Invalid};

use dc_transport::hid::SystemEntry;

pub use dc_protocol::headsets::Balance;

use crate::input_devices::NOT_TRIED_START;
#[cfg(feature = "desktop")]
use crate::peripherals::peripheral_id;
use crate::peripherals::{Charge, Kind, Level, Peripheral, PeripheralBattery, Presence, Source};
use crate::session::reading::update;

mod service;
mod session;
pub(crate) mod special;
mod trials;
mod unread;

pub use service::Headsets;
pub use special::{JUST_WOKE, SpecialMode};
pub use trials::{
    HEADSET_TRIAL, HEADSET_TRIAL_CHANGE, HEADSET_TRIAL_QUESTION, HEADSET_TRIAL_THEN,
    HEADSET_TRIAL_UNSURE, HeadsetOpened, HeadsetTrial, HeadsetTrialView, HeadsetTry,
};
pub use unread::{
    HEADSET_BAND_LIMIT, HeadsetOffers, HeadsetSent, HeadsetUnread, headset_gain, headset_levels,
    headset_unread_line,
};

/// What to do when the system does not let this user open a dongle.
#[cfg(windows)]
pub const NO_ACCESS: &str = "Windows does not let Device Center open this headset's dongle. Unplug \
                             the dongle and plug it in again. If that does not help, close the \
                             maker's own program: it may keep the dongle for itself";
/// What to do when the system does not let this user open a dongle.
#[cfg(not(windows))]
pub const NO_ACCESS: &str = "Linux does not let Device Center open this headset's dongle. Unplug \
                             the dongle and plug it in again. If that does not help, install the \
                             rule file that comes with Device Center, \
                             60-device-center-headsets.rules";
/// The same for a dongle that the rule file leaves out.
#[cfg(not(windows))]
pub const NO_ACCESS_NO_RULE: &str = "Linux does not let Device Center open this headset's dongle. \
                                     Device Center has no rule file for it yet, because it is not \
                                     known whether anything typed passes the same interface";
/// Why there is no level while some headsets charge.
pub const LEVEL_WHILE_CHARGING: &str = "it is charging, and this headset does not say how full it \
                                        is while it charges";
/// Why a headset has no power-off timer although its model does.
const NO_TIMER: &str = "this headset's firmware has no power-off timer";
/// Why the balance is missing on a model that does not report it.
const NO_BALANCE: &str = "this headset does not report a game and chat balance";

/// Where a headset stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadsetState {
    /// It has not been read yet.
    NotReadYet,
    /// The headset is on and connected to its dongle.
    On,
    /// The dongle is plugged in and says that the headset is off or out of reach.
    Off,
    /// The dongle is plugged in and nothing answered. Some headsets that are off do just that.
    NoAnswer,
    /// The dongle has only the interface it has while the headset is off, and Linux does not let us open that one. On
    /// purpose: nobody knows what else passes it.
    SeemsOff,
    /// The system does not let this user open the dongle ([`HeadsetSnapshot::no_access`]).
    NoAccess,
    /// The dongle was unplugged.
    Unplugged,
    /// The system reported an error.
    Failed(String),
}

/// The ids the system's list may have for one battery of the kernel's, the most exact first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemEntryIds(pub(crate) Vec<dc_core::DeviceId>);

/// The headsets and the other devices the system lists (`system`), each device once: the system's own
/// entry for a dongle that is read here is left out, whatever the headset says now.
#[must_use]
pub fn beside(headsets: &[HeadsetSnapshot], mut system: Vec<Peripheral>) -> Vec<Peripheral> {
    for entry in headsets.iter().flat_map(|h| &h.system_entries) {
        let found = entry
            .0
            .iter()
            .find_map(|id| system.iter().position(|p| p.id == *id));
        if let Some(at) = found {
            system.remove(at);
        }
    }
    system.extend(headsets.iter().map(|h| h.peripheral.clone()));
    system.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
    system
}

/// Whether the batteries of two lists show the same, but for when a value that did not change was read.
#[must_use]
pub fn shows_the_same(a: &[HeadsetSnapshot], b: &[HeadsetSnapshot]) -> bool {
    let undated = |list: &[HeadsetSnapshot]| -> Vec<Peripheral> {
        list.iter()
            .map(|h| h.peripheral.clone().undated())
            .collect()
    };
    undated(a) == undated(b)
}

/// The ids of a kernel entry, as `peripherals::system` makes them of the system's list. Two devices with one
/// serial number are told apart there by the entry's name, so that form comes first.
#[cfg(feature = "desktop")]
pub(crate) fn system_entry_ids(key: &[u8; 32], entry: &SystemEntry) -> SystemEntryIds {
    let id = |bytes: &[u8]| peripheral_id(key, Source::System, bytes);
    let keys = |serial: &String| {
        dc_desktop::power::Identity::new(serial, &entry.name)
            .key()
            .to_vec()
    };
    let told_apart = |mut key: Vec<u8>| {
        key.extend_from_slice(b" entry ");
        key.extend_from_slice(entry.name.as_bytes());
        key
    };
    let plain: Vec<Vec<u8>> = entry.serials.iter().map(keys).collect();
    let exact = plain.iter().cloned().map(told_apart);
    SystemEntryIds(exact.chain(plain.iter().cloned()).map(|k| id(&k)).collect())
}

/// Without the feature `desktop` there is no list of the system's to leave anything out of.
#[cfg(not(feature = "desktop"))]
pub(crate) fn system_entry_ids(_key: &[u8; 32], _entry: &SystemEntry) -> SystemEntryIds {
    SystemEntryIds(Vec::new())
}

/// What is known about one headset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadsetSnapshot {
    /// Its id, name, link and battery, as every wireless device outside Bluetooth has them.
    pub peripheral: Peripheral,
    /// The entries the system's own list may have for this headset ([`beside`]).
    pub system_entries: Vec<SystemEntryIds>,
    /// Where it stands.
    pub state: HeadsetState,
    /// How loud you hear your own voice: 0 is off, [`Self::sidetone_max`] the loudest. `Unsupported`
    /// with the reason when it cannot be changed here.
    pub sidetone: Reading<WriteState<u8>>,
    /// The loudest sidetone level; 1 when it is only on or off.
    pub sidetone_max: u8,
    /// The headset cannot be asked for its sidetone: it says it only when it changes, so until then
    /// the reading is [`ReadError::NotReported`] and a change can still be asked for.
    pub sidetone_said_on_change: bool,
    /// Minutes until the headset switches itself off; 0 is never. `Unsupported` with the reason when
    /// it cannot be changed here.
    pub power_off: Reading<WriteState<u8>>,
    /// The timers that can be set, in minutes, in order.
    pub power_off_choices: Vec<u8>,
    /// The equalizer preset, numbered from 1. `Unsupported` with the reason on a headset without.
    pub equalizer: Reading<WriteState<u8>>,
    /// The names of the presets, the first with number 1.
    pub equalizer_presets: &'static [&'static str],
    /// Its further settings, in the order of the page.
    pub extras: Vec<ExtraReading>,
    /// What it only tells.
    pub told: Vec<ToldReading>,
    /// Whether the headset's volume limiter is on. It is only read.
    pub volume_limiter: Reading<bool>,
    /// The position of the headset's own game and chat dial. It is only read.
    pub balance: Reading<Balance>,
    /// Who changed its settings on a real one.
    pub tried: Tried,
    /// The further settings that nobody is known to have changed on this model, although others of it were.
    pub not_tried: Option<&'static str>,
    /// How often it is asked.
    pub asked: Asked,
    /// What its base cannot do.
    pub base: Base,
    /// What to do when the system does not let this user open its dongle.
    pub no_access: &'static str,
    /// What can be sent to a headset that never says what it is set to; `None` for every other one.
    pub sends: Option<&'static HeadsetOffers>,
    /// What was sent last while its dongle is plugged in. It is not what the headset has.
    pub last_sent: Option<HeadsetSent>,
    /// Whether it can be told to keep what it has now: only after something was sent.
    pub can_keep: bool,
    /// A confirmed change waited to be stored in the headset, and then another change failed: the headset is not told to store it, so it
    /// may be gone when the headset is switched off.
    pub may_lose: bool,
    /// Corsair's special mode, of the one headset that takes a change only there.
    pub special: SpecialMode,
    /// Whether its equalizer for Bluetooth can be tried, or was opened by a person.
    pub trial: HeadsetTrial,
}

/// What must be said of the base of a headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// Nothing: it tells when its headset is off, and changes are kept.
    Plain,
    /// It loses a change when it loses power.
    Forgets,
    /// It answers the same while its headset is off.
    CannotTell,
    /// Both.
    ForgetsAndCannotTell,
}

/// How often a headset is asked for what it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Its battery once a minute, its settings when it is switched on and after a change: asking often can make it crackle.
    SettingsOnce,
    /// Once a minute while it is on.
    EveryMinute,
    /// Every five minutes, and when its page is opened: the receiver has to be put in another mode for it.
    EveryFiveMinutes,
    /// Once when it is switched on. Then it tells its battery by itself: asking often breaks its radio link.
    Once,
    /// Never: it tells its battery when it is switched on and when the level changes.
    Never,
}

/// A further setting of a headset, and what it is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraReading {
    /// Which one, and the values it takes.
    pub offer: ExtraOffer,
    /// What the headset says.
    pub reading: Reading<WriteState<u8>>,
    /// The frequency of a band of an equalizer, in hertz, once it is known.
    pub hertz: Option<u16>,
    /// It is read when the headset is switched on and after a change, not every minute.
    pub once: bool,
    /// Why it is only shown, where it cannot be changed here.
    pub only_shown: Option<&'static str>,
    /// A person opened it with a trial, on this model with this firmware. No scene has it.
    pub opened: bool,
}

impl ExtraReading {
    /// Why it cannot be changed here: always, or because what it is set to now could not be put back.
    #[must_use]
    pub fn why_only_shown(&self) -> Option<&'static str> {
        let locked = || no_way_back(&self.offer, *self.reading.value()?.shown());
        self.only_shown.or_else(locked)
    }
}

/// Something a headset only tells ([`Told::words`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToldReading {
    /// What it is.
    pub what: Told,
    /// What the headset says.
    pub reading: Reading<u8>,
}

/// A setting of a headset that can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HeadsetSetting {
    /// How loud you hear your own voice; 0 is off.
    Sidetone(u8),
    /// Minutes until the headset switches itself off; 0 is never.
    PowerOff(u8),
    /// The equalizer preset, numbered from 1.
    Equalizer(u8),
    /// A further setting, to a value of its [`ExtraOffer`].
    Extra(Extra, u8),
}

impl HeadsetSetting {
    /// What it asks for.
    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Sidetone(v) | Self::PowerOff(v) | Self::Equalizer(v) | Self::Extra(_, v) => v,
        }
    }

    /// The reading of `s` that it changes; `None` for one the headset does not have.
    fn reading_of(self, s: &mut HeadsetSnapshot) -> Option<&mut Reading<WriteState<u8>>> {
        match self {
            Self::Sidetone(_) => Some(&mut s.sidetone),
            Self::PowerOff(_) => Some(&mut s.power_off),
            Self::Equalizer(_) => Some(&mut s.equalizer),
            Self::Extra(what, _) => s
                .extras
                .iter_mut()
                .find(|e| e.offer.what == what)
                .map(|e| &mut e.reading),
        }
    }
}

/// Why a further setting is not there.
const NO_EXTRA: &str = "Device Center does not have this setting on this headset";
/// Of a headset whose settings others changed.
const TRIED_BY_OTHERS: &str = "Others have changed these settings on this model, but nobody has yet with Device \
                               Center. A change counts only when the headset confirms it.";
/// Why a headset has no equalizer preset here.
pub const NO_EQUALIZER: &str =
    "this headset has no equalizer presets that Device Center can select";
/// Why a headset has no volume limiter reading here.
const NO_LIMITER: &str = "Device Center does not read a volume limiter on this headset";

/// The names of the equalizer presets of `model`, the first with number 1; none where there is no preset.
#[must_use]
pub fn equalizer_presets(model: &Model) -> &'static [&'static str] {
    if model.family == Family::AudezeMaxwell {
        &PRESETS
    } else {
        &[]
    }
}

/// What to do when the dongle of `model` cannot be opened.
#[cfg(not(windows))]
const fn no_access(model: &Model) -> &'static str {
    match model.linux_rule {
        LinuxRule::Whole | LinuxRule::Interface(_) => NO_ACCESS,
        LinuxRule::Without => NO_ACCESS_NO_RULE,
    }
}

/// What to do when a dongle cannot be opened: Windows has no rules.
#[cfg(windows)]
const fn no_access(_model: &Model) -> &'static str {
    NO_ACCESS
}

/// The batteries of `model`.
const fn parts_of(model: &Model) -> &'static [Part] {
    if matches!(model.family, Family::InzoneBuds) {
        &[Part::Left, Part::Right, Part::Case]
    } else if matches!(model.family, Family::GameBuds) {
        &[Part::Left, Part::Right]
    } else {
        &[Part::Single]
    }
}

/// The name a headset is listed under.
fn name_of(model: &Model) -> String {
    format!("{} {}", model.maker, model.name)
}

/// The first reading of a setting.
fn unread<T>(offer: Offer) -> Reading<T> {
    match offer {
        Offer::Change => Reading::Error(ReadError::NotReadYet),
        Offer::No(reason) => unsupported(reason),
    }
}

fn unsupported<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// Its further settings, before they are read.
fn extras_of(model: &Model) -> Vec<ExtraReading> {
    let one = |offer: &ExtraOffer| ExtraReading {
        offer: *offer,
        reading: Reading::Error(ReadError::NotReadYet),
        hertz: None,
        once: session::asked_once(model, offer.what),
        only_shown: only_shown(model, offer.what),
        opened: false,
    };
    model.extras.iter().map(one).collect()
}

impl ToldReading {
    const fn new(what: Told) -> Self {
        Self {
            what,
            reading: Reading::Error(ReadError::NotReadYet),
        }
    }
}

impl HeadsetSnapshot {
    fn new(id: dc_core::DeviceId, model: &Model, product: u16) -> Self {
        Self {
            peripheral: Peripheral {
                presence: if model.tells_when_off() {
                    Presence::Told
                } else {
                    Presence::MayBeOff
                },
                id,
                name: Some(name_of(model)),
                kind: Kind::Headset,
                source: Source::HeadsetDongle,
                link: LinkState::NotConnected { last_seen: None },
                batteries: parts_of(model)
                    .iter()
                    .map(|part| PartReading {
                        part: *part,
                        reading: Reading::Error(ReadError::NotReadYet),
                    })
                    .collect(),
            },
            system_entries: Vec::new(),
            state: HeadsetState::NotReadYet,
            sidetone: unread(model.sidetone),
            sidetone_max: model.sidetone_max,
            sidetone_said_on_change: false,
            power_off: unread(model.power_off),
            power_off_choices: model.power_off_choices.to_vec(),
            equalizer: if equalizer_presets(model).is_empty() {
                unsupported(NO_EQUALIZER)
            } else {
                Reading::Error(ReadError::NotReadYet)
            },
            equalizer_presets: equalizer_presets(model),
            extras: extras_of(model),
            told: told(model).iter().copied().map(ToldReading::new).collect(),
            volume_limiter: if model.limiter {
                Reading::Error(ReadError::NotReadYet)
            } else {
                unsupported(NO_LIMITER)
            },
            balance: if model.balance {
                Reading::Error(ReadError::NotReadYet)
            } else {
                unsupported(NO_BALANCE)
            },
            tried: model.tried,
            not_tried: model.not_tried(),
            asked: if model.family == Family::RazerListening {
                Asked::Once
            } else if model.family == Family::RazerRemote {
                Asked::EveryFiveMinutes
            } else if model.family == Family::RazerTells {
                Asked::Never
            } else if is_five(model) || session::visited(model).is_some() {
                Asked::SettingsOnce
            } else {
                Asked::EveryMinute
            },
            base: match (model.forgets(), model.tells_when_off()) {
                (false, true) => Base::Plain,
                (true, true) => Base::Forgets,
                (false, false) => Base::CannotTell,
                (true, false) => Base::ForgetsAndCannotTell,
            },
            no_access: no_access(model),
            sends: unread::offers(product),
            last_sent: None,
            can_keep: false,
            may_lose: false,
            special: if session::visited(model).is_some() {
                SpecialMode::NoNote
            } else {
                SpecialMode::Never
            },
            trial: HeadsetTrial::No,
        }
    }

    /// Its bands for Bluetooth are open, or only shown.
    fn is_opened(&mut self, model: &Model, opened: bool) {
        for extra in &mut self.extras {
            if trials::is_tried(extra.offer.what) {
                extra.opened = opened;
                extra.only_shown = only_shown(model, extra.offer.what).filter(|_| !opened);
            }
        }
    }

    /// Its settings that can be changed, whatever is known of each.
    pub fn settings(&self) -> impl Iterator<Item = &Reading<WriteState<u8>>> {
        [&self.sidetone, &self.power_off, &self.equalizer]
            .into_iter()
            .chain(self.extras.iter().map(|e| &e.reading))
    }

    /// Whether a change waits for the headset.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.settings()
            .any(|r| matches!(r.value(), Some(WriteState::Pending { .. })))
    }

    /// Whether "on" is only that its base answers: the headset itself may be off.
    #[must_use]
    pub const fn may_be_off(&self) -> bool {
        matches!(self.base, Base::CannotTell | Base::ForgetsAndCannotTell)
    }

    /// Why its battery may be missing for a while, if that is so.
    #[must_use]
    pub const fn about_its_battery(&self) -> Option<&'static str> {
        match self.asked {
            Asked::Never => Some(
                "It tells its battery by itself, when it is switched on and when the level changes. Until then it is not known.",
            ),
            Asked::EveryMinute | Asked::SettingsOnce | Asked::EveryFiveMinutes | Asked::Once => {
                None
            }
        }
    }

    /// What must be said of its base, if anything.
    #[must_use]
    pub const fn about_its_base(&self) -> Option<&'static str> {
        match self.base {
            Base::Plain => None,
            Base::Forgets => Some(
                "A change lasts until the base loses power. To keep it, save it in the maker's app.",
            ),
            Base::CannotTell => Some(
                "The base does not say whether the headset is on: while it is off, these are its last values.",
            ),
            Base::ForgetsAndCannotTell => Some(
                "The base does not say whether the headset is on: while it is off, its battery is the last one it \
                 had. A change lasts until the base loses power. To keep it, save it in the maker's app.",
            ),
        }
    }

    /// What is to be said of Corsair's special mode, in the one headset that takes a change only there.
    #[must_use]
    pub const fn about_its_special_mode(&self) -> Option<&'static str> {
        match self.special {
            SpecialMode::Never => None,
            SpecialMode::Before | SpecialMode::NoNote => Some(
                "This headset takes a change only in a special mode of Corsair's, for a moment. You hear a short pop, and its lights and \
                 buttons may pause. Others have changed these settings on this model, but nobody has yet with Device Center.",
            ),
            SpecialMode::Owed | SpecialMode::StillOwed => Some(
                "It may still be in Corsair's special mode. Turn it off and on again if its buttons or lights behave oddly.",
            ),
            SpecialMode::Back => {
                Some("It was left in Corsair's special mode, and is back in its own mode.")
            }
            SpecialMode::AnotherProgram => Some(
                "Another program has it in Corsair's special mode. Close iCUE, OpenLinkHub or ckb-next to change it here.",
            ),
            SpecialMode::JustWoke => {
                Some("This computer may have just woken up. Changes are on again in half a minute.")
            }
        }
    }

    /// That nobody has tried its changes, or nobody with this app, where that is so.
    #[must_use]
    pub fn settings_not_tried(&self) -> Option<String> {
        if self.tried == Tried::ByOthers {
            return Some(TRIED_BY_OTHERS.to_owned());
        }
        (self.tried == Tried::ByNobody).then(|| {
            format!(
                "{NOT_TRIED_START} these changes on this model yet. A change counts only when the headset \
                 confirms it."
            )
        })
    }

    /// That an earlier change may not last, where that is so. It is said where a change failed.
    #[must_use]
    pub fn about_an_earlier_change(&self) -> Option<&'static str> {
        self.may_lose
            .then_some("An earlier change may be lost when the headset is switched off.")
    }

    /// That nobody has tried some of its settings, where that is so.
    #[must_use]
    pub fn some_not_tried(&self) -> Option<String> {
        let which = self.not_tried?;
        Some(format!("{NOT_TRIED_START} {which} on this model yet."))
    }

    /// Its battery. Of earbuds the lower one that is known: never the case, whose level is from when an earbud was last
    /// put in.
    #[must_use]
    pub fn battery(&self) -> Option<&Reading<PeripheralBattery>> {
        let level = |reading: &Reading<PeripheralBattery>| match reading.value().map(|b| b.charge) {
            Some(Charge::Percent(p)) => p.get(),
            Some(Charge::Level(_)) | None => u8::MAX,
        };
        self.peripheral
            .batteries
            .iter()
            .filter(|b| b.part != Part::Case)
            .map(|b| &b.reading)
            .min_by_key(|reading| level(reading))
    }

    /// Whether it is a pair of earbuds with a battery each.
    #[must_use]
    pub fn is_earbuds(&self) -> bool {
        self.peripheral.batteries.len() > 1
    }

    fn set_batteries(&mut self, readings: impl Iterator<Item = Reading<PeripheralBattery>>) {
        for (battery, reading) in self.peripheral.batteries.iter_mut().zip(readings) {
            battery.reading = reading;
        }
    }

    fn set_battery(&mut self, reading: Reading<PeripheralBattery>) {
        if let Some(battery) = self.peripheral.batteries.first_mut() {
            if let (Presence::MayBeOff, Some(Charge::Percent(was)), Some(Charge::Percent(now))) = (
                self.peripheral.presence,
                battery.reading.value().map(|b| b.charge),
                reading.value().map(|b| b.charge),
            ) && now < was
            {
                self.peripheral.presence = Presence::MayBeOffButUsed;
            }
            battery.reading = reading;
        }
    }

    /// The headset answered at `now`.
    fn is_on(&mut self, now: Timestamp) {
        if matches!(self.state, HeadsetState::Off | HeadsetState::SeemsOff) {
            // It was switched off, so what it has now is what it kept.
            self.may_lose = false;
        }
        self.state = HeadsetState::On;
        if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral.link = LinkState::Connected { since: now };
        }
    }

    /// Its dongle is plugged in and must not be opened: only `level`, what the system reports, is known.
    /// Whether the headset is on is not, so the link is the dongle's, as in the system's own list.
    fn not_opened(&mut self, level: Option<BatteryReport>, now: Timestamp) {
        self.state = HeadsetState::NotReadYet;
        if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral.link = LinkState::Connected { since: now };
        }
        self.set_battery(level.map_or_else(
            || unsupported(crate::json::APP_NOT_RUNNING),
            |level| battery_reading(Ok(level), now),
        ));
        for setting in [&mut self.sidetone, &mut self.power_off, &mut self.equalizer] {
            unknown(setting);
        }
        for extra in &mut self.extras {
            unknown(&mut extra.reading);
        }
        for told in &mut self.told {
            unknown(&mut told.reading);
        }
        unknown(&mut self.volume_limiter);
        unknown(&mut self.balance);
    }

    /// The headset cannot be read as of `now`: nothing it said before is current any more (rule A2).
    fn is_gone(&mut self, state: HeadsetState, now: Timestamp) {
        self.state = state;
        if matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral = self.peripheral.clone().gone(now);
        }
        for battery in &mut self.peripheral.batteries {
            // "Charging" was only true while it was there.
            if let Reading::Unsupported { .. } = battery.reading {
                battery.reading = Reading::Error(ReadError::NotConnected);
            }
            gone(&mut battery.reading, now);
        }
        gone(&mut self.sidetone, now);
        gone(&mut self.power_off, now);
        gone(&mut self.equalizer, now);
        for extra in &mut self.extras {
            gone(&mut extra.reading, now);
        }
        for told in &mut self.told {
            gone(&mut told.reading, now);
        }
        gone(&mut self.volume_limiter, now);
        gone(&mut self.balance, now);
    }
}

fn unknown<T>(reading: &mut Reading<T>) {
    update(reading, |old| match old {
        Reading::Error(_) | Reading::Value { .. } => Reading::Error(ReadError::NotReadYet),
        Reading::Unsupported { .. } => old,
    });
}

fn gone<T>(reading: &mut Reading<T>, now: Timestamp) {
    update(reading, |old| match old {
        Reading::Error(_) => Reading::Error(ReadError::NotConnected),
        Reading::Value { .. } | Reading::Unsupported { .. } => old.make_stale(now),
    });
}

/// A battery report as a reading. [`BatteryReport::HeadsetOff`] is dealt with before.
fn battery_reading(
    report: Result<BatteryReport, Invalid>,
    now: Timestamp,
) -> Reading<PeripheralBattery> {
    let (charge, charging) = match report {
        Ok(BatteryReport::Level { charge, charging }) => (charge, charging),
        Ok(BatteryReport::NotReported | BatteryReport::HeadsetOff) => {
            return Reading::Error(ReadError::NotReported);
        }
        Err(Invalid { what, raw }) => return invalid(what, raw),
    };
    let charge = match charge {
        Reported::Percent(raw) => match Percent::new(raw) {
            Some(percent) => Charge::Percent(percent),
            None => return invalid("battery level", u16::from(raw)),
        },
        Reported::Word(word) => Charge::Level(match word {
            ChargeWord::Critical => Level::Critical,
            ChargeWord::Low => Level::Low,
            ChargeWord::Medium => Level::Normal,
            ChargeWord::High => Level::High,
            ChargeWord::Full => Level::Full,
        }),
        Reported::NotKnownWhileCharging => return unsupported(LEVEL_WHILE_CHARGING),
    };
    Reading::Value {
        value: PeripheralBattery { charge, charging },
        freshness: dc_core::Freshness::Snapshot { read_at: now },
    }
}

fn invalid<T>(what: &'static str, raw: u16) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    })
}

#[cfg(test)]
mod tests;
