//! A mouse or keyboard on USB: its hero, banner, sidebar row and Home card, and its settings
//! ([`page`]); design/mock/inputs.js, approved by the owner 2026-12-23. No egui.
//!
//! It is no Bluetooth device, so nothing here connects, disconnects or forgets it. A control is there
//! only for what the device offers (`dc_api::input_devices::Offer`).

pub mod access;
pub mod extras;
pub mod key_colours;
mod keys;
pub mod macros;
mod names;
mod page;
mod rows;
#[cfg(test)]
mod tests;
pub mod trial;
pub mod unread;

pub use keys::{
    ActionChip, BOTH, BottomRow, Choice, ChosenDepth, ChosenJob, ChosenKey, Count, DEEP_POINTS,
    DEPTH_TITLE, DOES_TITLE, DeepCell, DeepDraft, DeepPoint, DeepRow, DeepView, DeeperRow,
    DeeperView, DepthCell, DepthSlider, DepthView, Drawing, ForAll, GUARD_TITLE, JOBS_ROW,
    JOBS_TITLE, JobCell, JobClick, JobDraft, JobKind, JobsView, KeepRow, KeyAsk, KeyAsks, KeyCell,
    KeysPage, KeysView, LayerPart, LineAt, MacroChips, OlderCopies, Opened, PRESSES, PUT_BACK,
    PairWay, Picked, Picks, ProfileDepthView, ProfilePick, PutBack, READY, READY_LEAD, RapidWay,
    ReadyChange, ReadyList, ReadyView, SecondKey, Slides, TapTime, Target, Together, TogetherDraft,
    depth_mark, depth_page, has_depths, has_jobs, has_keys, jobs_page, keys_page, keys_title, part,
    put_back, ready_list, ready_name, ready_page, ready_sub,
};
pub use names::{Board, Kind as ActionKind, Placed, stroke_name as stroke_words};
pub use page::{
    InputGroup, InputPage, KeysRead, has_app_buttons, is_app_mouse, page, profile_is_unread,
};
pub use rows::{
    COLOURS, ColourRow, DpiRow, InputRow, Resolutions, StageColoursRow, StagesRow, Swatch,
    ZoneLights, colour_name, dpi_words, hex, stage_words,
};

use std::collections::BTreeMap;

use dc_api::connected_inputs::{ConnectedInput, Control, Way};
use dc_api::input_devices::{
    InputSetting, InputSettings, InputSnapshot, InputState, KEYS_NOT_KNOWN, LightTraits, NO_ACCESS,
    says_no_access,
};
use dc_api::peripherals::{Charge as Level, Kind, Peripheral, PeripheralBattery, Source};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{
    DeviceId, Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp, WriteState,
};
use egui::Color32;

use super::device::{BatteryView, FreshKind, FreshLine, Level as Tone, level, read_error_note};
pub use super::headset::Banner;
use super::home::{Card, Standing, Via, tone};
use super::kit::sentence;
use super::nav::{NavItem, NavSub, ring};
use super::notices::{
    About, Alert, AlertKind, AlertSub, Attention, Event, Key, Notice, Stand, is_well, severity,
    stand,
};
use super::time::{Now, at_phrase, day_time};
use crate::paint::svg::Art;
use crate::route::{InputSub, Route};
use crate::theme::tokens::ToneFamily;

/// What a device that Device Center cannot control says for itself, in the sidebar.
const NOT_YET: &str = "Can't be controlled yet";
const BY_CABLE: &str = "The battery can't be read by cable.";

/// How the last reading of a device's settings ended, once one did.
pub type ReadEnd<'a> = Option<&'a Result<(), ApiError>>;

/// What was last asked of a device here.
#[derive(Debug, PartialEq)]
pub enum Ask<'a, T = InputSetting> {
    /// Nothing, or its end no longer matters.
    Nothing,
    /// This change was asked for and has no answer yet.
    Waiting(&'a T),
    /// This change ended so.
    Ended(&'a T, &'a Result<WriteOutcome, ApiError>),
    /// A change of another kind has no answer yet: of a key while this is about the settings, or the other way
    /// round. A device takes one at a time.
    Busy,
}

// By hand: a derived one would ask it of the change itself.
impl<T> Clone for Ask<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Ask<'_, T> {}

/// What is known of its battery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Battery {
    /// A charge, or a dash and why.
    Shown(BatteryView),
    /// It cannot be read this way: a plain line in place of a number.
    Line(String),
    /// It has none to tell of.
    None,
}

/// A mouse or keyboard as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    snapshot: InputSnapshot,
    /// How one that is only listed is connected; `None` for one that Device Center reads.
    pub way: Option<Way>,
    /// Why one that is only listed may not be opened.
    pub no_access: Option<&'static str>,
    /// Its entries in the system's list of batteries.
    pub stands_for: Vec<DeviceId>,
}

impl std::ops::Deref for Shown {
    type Target = InputSnapshot;

    fn deref(&self) -> &InputSnapshot {
        &self.snapshot
    }
}

impl Shown {
    /// One that Device Center reads.
    #[must_use]
    pub fn read(snapshot: InputSnapshot) -> Self {
        Self {
            snapshot,
            way: None,
            no_access: None,
            stands_for: Vec::new(),
        }
    }

    /// The same with `batteries`, which the system reads.
    #[must_use]
    pub fn with_batteries(mut self, batteries: &[PartReading<PeripheralBattery>]) -> Self {
        self.snapshot.peripheral.batteries = batteries.to_vec();
        self
    }

    /// One that is only listed, with the battery the system (`system`) reads. `None` for one that Device Center
    /// is about to read itself.
    #[must_use]
    pub fn listed(c: ConnectedInput, system: &[Peripheral]) -> Option<Self> {
        let (state, no_access) = match c.control {
            Control::Ours => return None,
            Control::NotYet => (InputState::On, None),
            Control::NoAccess(why) => (InputState::NoAccess, Some(why)),
        };
        let own = system.iter().find(|p| c.shown_as.contains(&p.id));
        let snapshot = InputSnapshot {
            peripheral: Peripheral {
                presence: dc_api::peripherals::Presence::Told,
                id: c.id,
                name: c.name,
                kind: c.kind,
                source: own.map_or(Source::InputDevice, |p| p.source),
                // The list names only what is connected now. Since when is not known, and no page says it.
                link: own.map_or(
                    LinkState::Connected {
                        since: Timestamp::from_millis(0),
                    },
                    |p| p.link,
                ),
                batteries: own.map_or_else(Vec::new, |p| p.batteries.clone()),
            },
            plugged: c.id,
            ids: (0, 0),
            slot: 0,
            system_entries: None,
            state,
            access: None,
            by_cable: false,
            by_bluetooth: c.way == Way::Bluetooth,
            only_ours: false,
            battery_from_system: own.is_some(),
            known_lit: false,
            told_lights: dc_api::input_devices::ToldLights::No,
            keys: None,
            stores_macros: false,
            macros: None,
            macro_stage: None,
            // It offers nothing.
            settings: Some(InputSettings {
                offers: Vec::new(),
                values: BTreeMap::new(),
                profile_lights: BTreeMap::new(),
                not_tried: Vec::new(),
                new_effects: Vec::new(),
                unstored: Vec::new(),
                unstored_tried: Vec::new(),
                light_traits: LightTraits::default(),
                left_out: None,
                stage_unknown: false,
                by_hand_only: false,
                kept_copy: None,
            }),
        };
        Some(Self {
            snapshot,
            way: Some(c.way),
            no_access,
            stands_for: c.shown_as,
        })
    }
}

/// "mouse" or "keyboard", in a sentence.
#[must_use]
pub fn word(s: &InputSnapshot) -> &'static str {
    match s.peripheral.kind {
        Kind::Mouse => "mouse",
        Kind::Keyboard => "keyboard",
        Kind::Headset
        | Kind::GameController
        | Kind::Stylus
        | Kind::Tablet
        | Kind::Speaker
        | Kind::Phone
        | Kind::Other => "device",
    }
}

pub(super) fn kind_word(s: &InputSnapshot) -> &'static str {
    match word(s) {
        "mouse" => "Mouse",
        "keyboard" => "Keyboard",
        _ => "Device",
    }
}

/// Its drawing.
#[must_use]
pub fn art(s: &InputSnapshot) -> Art {
    if s.peripheral.kind == Kind::Keyboard {
        Art::Keyboard
    } else {
        Art::Mouse
    }
}

/// The name it is listed by.
#[must_use]
pub fn name(s: &InputSnapshot) -> String {
    let own = s.peripheral.name.clone();
    own.unwrap_or_else(|| kind_word(s).to_owned())
}

/// The line under the name.
#[must_use]
pub fn model_line(s: &Shown) -> String {
    let by = match s.way {
        // The system does not say whether it is a cable or a receiver.
        Some(Way::Usb) => "USB",
        None if s.by_cable => "USB cable",
        None if s.by_bluetooth => "Bluetooth",
        Some(Way::Receiver) | None => "USB receiver",
        Some(Way::Bluetooth) => "Bluetooth",
    };
    format!("{} \u{b7} {by}", kind_word(s))
}

/// Whether it is drawn as connected: it answered, or the first question is on its way.
#[must_use]
pub fn is_live(s: &InputSnapshot) -> bool {
    match s.state {
        InputState::On | InputState::NotReadYet => true,
        InputState::Off
        | InputState::NoAnswer
        | InputState::NoAccess
        | InputState::Unplugged
        | InputState::Failed(_) => false,
    }
}

/// Whether Device Center knows no settings of it, nor what its keys do.
#[must_use]
pub fn not_controlled(s: &InputSnapshot, read: ReadEnd<'_>) -> bool {
    s.keys.is_none() && no_settings(s, read)
}

/// Whether Device Center knows no settings of it. What its keys do may be known.
fn no_settings(s: &InputSnapshot, read: ReadEnd<'_>) -> bool {
    match &s.settings {
        Some(settings) => settings.offers.is_empty(),
        None => matches!(read, Some(Err(ApiError::NotSupported { .. }))),
    }
}

/// The tone of the device at `position` in the sidebar.
#[must_use]
pub fn tone_at(s: &InputSnapshot, position: usize) -> Color32 {
    tone(ToneFamily::Positional, position, is_live(s))
}

fn time_of<T>(reading: &Reading<T>) -> Option<Timestamp> {
    match reading {
        Reading::Value { freshness, .. } => Some(match *freshness {
            Freshness::Live { received_at } => received_at,
            Freshness::Snapshot { read_at } => read_at,
            Freshness::Stale { since } => since,
        }),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// When its settings were last read.
fn settings_read(s: &InputSnapshot) -> Option<Timestamp> {
    let values = s.settings.iter().flat_map(|s| s.values.values());
    values.filter_map(time_of).max_by_key(|t| t.as_millis())
}

/// When anything of it was last read.
fn last_read(s: &InputSnapshot) -> Option<Timestamp> {
    [s.battery().and_then(time_of), settings_read(s)]
        .into_iter()
        .flatten()
        .max_by_key(|t| t.as_millis())
}

/// The freshness line: `short` in the sidebar and on a card. It never says "live": the device is asked
/// from time to time.
#[must_use]
pub fn fresh(s: &Shown, now: &Now, short: bool) -> FreshLine {
    let word = match &s.state {
        // Whether it is on is not known: a receiver also lists one that is off.
        InputState::On if s.way.is_some() => "Connected",
        InputState::NotReadYet => "Reading\u{2026}",
        InputState::On => "On",
        InputState::Off => "Asleep",
        InputState::NoAnswer => "No answer",
        InputState::NoAccess => "No access",
        InputState::Unplugged if s.by_bluetooth => "Not connected",
        InputState::Unplugged => "Unplugged",
        InputState::Failed(_) => "Not readable",
    };
    let live = is_live(s);
    let text = match last_read(s).filter(|_| !short && s.state != InputState::NotReadYet) {
        Some(at) if live => format!("{word} \u{b7} read {}", day_time(at, now)),
        Some(at) => format!("{word} \u{b7} last read {}", day_time(at, now)),
        None => word.to_owned(),
    };
    let kind = if live {
        FreshKind::Plain
    } else {
        FreshKind::Off
    };
    FreshLine { kind, text }
}

/// Its battery (rule A1: an unknown level is a dash or a line, never 0%).
#[must_use]
pub fn battery(s: &InputSnapshot) -> Battery {
    let live = is_live(s);
    let view = |level: Tone, note: Option<&str>| BatteryView {
        label: "Battery".to_owned(),
        percent: None,
        word: None,
        charging: false,
        level,
        note: note.map(str::to_owned),
    };
    let unknown = |note: &str| {
        let level = if live { Tone::Ok } else { Tone::Old };
        Battery::Shown(view(level, Some(note)))
    };
    match s.battery() {
        None => Battery::None,
        Some(Reading::Value {
            value: PeripheralBattery { charge, charging },
            freshness,
        }) => {
            let old = !live || matches!(freshness, Freshness::Stale { .. });
            // An old value does not claim that it is charging now.
            let charging = *charging == Some(true) && !old;
            let note = charging.then_some("charging");
            let known = match charge {
                Level::Percent(p) => BatteryView {
                    percent: Some(p.get()),
                    ..view(level(p.get(), old), note)
                },
                Level::Level(w) => BatteryView {
                    word: Some(super::headset::word(*w)),
                    ..view(super::headset::word_level(*w, old), note)
                },
            };
            Battery::Shown(BatteryView { charging, ..known })
        }
        Some(Reading::Unsupported { reason }) if says_no_access(reason) => unknown("no access"),
        Some(Reading::Unsupported { .. }) if s.by_cable && !s.battery_from_system => {
            Battery::Line(BY_CABLE.to_owned())
        }
        Some(Reading::Unsupported { reason }) => Battery::Line(sentence(reason)),
        Some(Reading::Error(ReadError::NotReadYet)) => unknown("not read yet"),
        Some(Reading::Error(ReadError::NoReply)) => unknown("no answer"),
        Some(Reading::Error(ReadError::NotConnected)) => unknown("not connected"),
        Some(Reading::Error(error)) => unknown(&read_error_note(error)),
    }
}

/// Its battery, when there is something to draw as one.
#[must_use]
pub fn battery_view(s: &InputSnapshot) -> Option<BatteryView> {
    match battery(s) {
        Battery::Shown(view) => Some(view),
        Battery::Line(_) | Battery::None => None,
    }
}

/// The notice for a device with limited access, pending recovery or a temporary interruption during changes.
#[must_use]
pub fn banner(s: &Shown, now: &Now) -> Option<Banner> {
    if let Some(text) = s.software_mode_recovery_notice() {
        return Some(Banner {
            warn: true,
            title: "Hardware mode could not be confirmed".to_owned(),
            text: text.to_owned(),
        });
    }
    if let Some(text) = s.settings_change_notice() {
        return Some(Banner {
            warn: true,
            title: "Changes use software mode".to_owned(),
            text: text.to_owned(),
        });
    }
    banner_over(s, s.settings.is_some(), last_read(s), now)
}

/// The same on the pages about keys: the values below it are what the keys do.
#[must_use]
pub fn keys_banner(s: &Shown, now: &Now) -> Option<Banner> {
    let read = s.keys.as_ref().and_then(|k| time_of(&k.map));
    banner_over(s, read.is_some(), read.or(last_read(s)), now)
}

fn banner_over(s: &Shown, values: bool, read: Option<Timestamp>, now: &Now) -> Option<Banner> {
    let it = word(s);
    let from = read.map_or_else(String::new, |at| {
        let what = if values {
            "Values below are"
        } else {
            "The battery is"
        };
        format!("{what} from {}. ", day_time(at, now))
    });
    let (warn, title, text) = match &s.state {
        InputState::NotReadYet | InputState::On => return None,
        InputState::Off => {
            let wake = match it {
                "mouse" => "Move it or press one of its buttons",
                "keyboard" => "Press one of its keys",
                _ => "Switch it on",
            };
            (
                false,
                format!("The {it} is asleep, off or out of reach."),
                format!("{from}{wake}; this page fills in when it answers."),
            )
        }
        InputState::Unplugged if s.by_bluetooth => (
            false,
            format!("The {it} is not connected."),
            format!(
                "{from}It is asleep, off, out of reach or with another computer. This page fills in \
                 when it connects."
            ),
        ),
        InputState::Unplugged => {
            let what = if s.by_cable {
                format!("The {it}")
            } else {
                format!("The receiver of the {it}")
            };
            (
                false,
                format!("{what} is unplugged."),
                format!("{from}Plug it in again."),
            )
        }
        InputState::NoAnswer => (
            true,
            format!("The {it} does not answer."),
            format!(
                "{from}It is {}. It is asked again every minute.",
                if s.by_bluetooth {
                    "connected"
                } else {
                    "plugged in"
                }
            ),
        ),
        InputState::NoAccess => no_access(s, &from),
        InputState::Failed(error) => (
            true,
            format!("Device Center could not read this {it}."),
            format!("{from}{} It is tried again every minute.", sentence(error)),
        ),
    };
    Some(Banner { warn, title, text })
}

/// Whether to warn, the title and the text of the banner over a device that is not opened, after `from`.
fn no_access(s: &Shown, from: &str) -> (bool, String, String) {
    if let Some(access) = s.access() {
        let (title, text) = access::banner(access);
        return (true, title, format!("{from}{text}"));
    }
    let left = s.left_alone();
    if s.no_access.is_some() || left.is_some() || cfg!(not(target_os = "linux")) {
        // The service's own words: what to do is not the same everywhere.
        let why = s.no_access.or(left).unwrap_or(NO_ACCESS);
        let (title, todo) = why.split_once(". ").unwrap_or((why, ""));
        // Nothing is wrong with one that is left alone. On Linux it is the helper program that is missing.
        return (
            left.is_none() || (cfg!(target_os = "linux") && left != Some(KEYS_NOT_KNOWN)),
            format!("{title}."),
            format!("{from}{todo}."),
        );
    }
    let (it, what) = (word(s), if s.by_cable { "it" } else { "its receiver" });
    (
        true,
        format!("Linux does not let Device Center open this {it}."),
        format!(
            "{from}Unplug {what} and plug it in again. If that does not help, install the rule \
             file that comes with Device Center, 60-device-center-input.rules. The Flatpak \
             version cannot do this."
        ),
    )
}

// ---- The sidebar and Home

/// Its row in the sidebar: the charge while it is there, else what the freshness line says.
pub(super) fn nav_item(s: &Shown, read: ReadEnd<'_>, position: usize, now: &Now) -> NavItem {
    let (live, battery) = (is_live(s), battery_view(s));
    let sub = match &battery {
        _ if !live || s.state == InputState::NotReadYet => NavSub::Seen(fresh(s, now, true).text),
        Some(BatteryView {
            percent: Some(percent),
            ..
        }) => NavSub::Battery(format!("{percent}%")),
        Some(BatteryView {
            word: Some(word), ..
        }) => NavSub::Battery((*word).to_owned()),
        Some(_) | None if not_controlled(s, read) => NavSub::Seen(NOT_YET.to_owned()),
        Some(_) => NavSub::Battery("\u{2014}".to_owned()),
        None if s.by_cable => NavSub::Seen(format!("{} \u{b7} by cable", kind_word(s))),
        None => NavSub::Seen(kind_word(s).to_owned()),
    };
    NavItem {
        id: s.peripheral.id,
        name: name(s),
        sub,
        art: art(s),
        ring: ring(battery.as_slice(), live),
        charging: battery.is_some_and(|b| b.charging),
        dim: !live,
        tone: tone_at(s, position),
    }
}

/// What needs attention on it: a low battery that is current, and each change it did not confirm while
/// it is on. One that is asleep or unplugged has none.
pub(super) fn attention(s: &InputSnapshot, now: &Now) -> Attention {
    let (name, device) = (name(s), s.peripheral.id);
    let row = |kind, title: String, sub: String, about, event| Alert {
        kind,
        title,
        sub: AlertSub::Text(sub),
        target: Some(Route::Device(device)),
        notice: Notice::new(device, about, event),
    };
    let mut out = Attention::default();
    let about = About::Battery(Part::Single);
    let view = battery_view(s);
    if let Some(view) = view.as_ref().filter(|v| v.level == Tone::Low)
        && let Some(reading @ Reading::Value { value, .. }) = s.battery()
        && let Some(at) = time_of(reading)
    {
        let low = match (view.percent, view.word) {
            (Some(percent), _) => format!("low ({percent}%)"),
            (None, word) => word.unwrap_or("low").to_lowercase(),
        };
        out.alerts.push(row(
            AlertKind::BatteryLow,
            format!("{name} battery is {low}"),
            format!("Read {}", at_phrase(at, now)),
            about,
            Event::Low(severity(value.charge)),
        ));
    } else if view.as_ref().is_some_and(is_well) {
        out.over.push(Key { device, about });
    }
    if s.state != InputState::On {
        return out;
    }
    let not_confirmed = format!("{name} did not confirm a change");
    for (field, reading) in s.settings.iter().flat_map(|s| &s.values) {
        let about = About::Change(format!("{field:?}"));
        match (reading.value(), stand(reading)) {
            (
                Some(WriteState::NotConfirmed {
                    requested,
                    last_confirmed,
                }),
                _,
            ) => {
                out.alerts.push(row(
                    AlertKind::NotConfirmed,
                    not_confirmed.clone(),
                    format!(
                        "{}: still {}",
                        rows::title(last_confirmed.field()),
                        rows::words(last_confirmed)
                    ),
                    about,
                    Event::Asked(format!("{requested:?}")),
                ));
            }
            (_, Stand::Settled) => out.over.push(Key { device, about }),
            (_, Stand::Failed(_) | Stand::Unknown) => {}
        }
    }
    let about = About::Change("Keys".to_owned());
    match (keys::failed(s), keys::asked(s)) {
        (Some(sub), Some(asked)) => out.alerts.push(Alert {
            target: Some(Route::Input(device, InputSub::Keys)),
            ..row(
                AlertKind::NotConfirmed,
                not_confirmed,
                sub,
                about,
                Event::Asked(format!("{asked:?}")),
            )
        }),
        // The keys were read, and no change of them is open, or a new one is on its way.
        _ if s.keys.is_some() => out.over.push(Key { device, about }),
        _ => {}
    }
    out
}

/// Its card on Home. There is nothing to connect, so it has no button.
pub(super) fn card(s: &Shown, read: ReadEnd<'_>, position: usize, now: &Now) -> Card {
    let live = is_live(s);
    let kind = kind_word(s);
    let mode_line = if live && not_controlled(s, read) {
        format!("{kind} \u{b7} can't be controlled yet")
    } else if live && s.by_cable && matches!(battery(s), Battery::Line(_)) {
        format!("{kind} \u{b7} battery can't be read by cable")
    } else {
        kind.to_owned()
    };
    Card {
        id: s.peripheral.id,
        name: name(s),
        mode_line,
        batteries: battery_view(s).filter(|_| live).into_iter().collect(),
        several_parts: false,
        fresh: fresh(s, now, true),
        off: !live,
        tone: tone_at(s, position),
        loading: false,
        standing: if live {
            Standing::Up
        } else {
            Standing::NotConnected
        },
        request: None,
        via: Via::Usb(art(s)),
    }
}
