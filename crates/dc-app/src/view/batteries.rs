//! The Batteries page and the tray's "Other devices" (design/mock/batteries.js, gap G151; approved
//! by the owner 2026-12-22): every wireless device and its charge, the app's own and the others.
//!
//! A charge is a percentage, or the word the device gives, or a reason: a word never becomes a
//! percentage, and an unknown level is a dash, never 0% (rule A1). A value of a device that is not
//! there, or that nobody can read now, says from when it is and is never drawn as low.

use dc_api::DeviceSnapshot;
use dc_api::input_devices::{NO_ACCESS_SHORT, says_no_access};
use dc_api::peripherals::{
    Charge, Kind, Level as Word, Peripheral, PeripheralBattery, Source, SystemStatus,
};
use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, Part, ReadError, Reading, Timestamp};

use super::device::{
    BatteryView, Level, LinkView, Scope, batteries, display_name, drawn_since, link_view_for,
};
use super::home::{Standing, device_standing, recognised};
use super::input::{self, Shown};
use super::time::{Now, ago, day_time};
use crate::paint::svg::Icon;

/// How a charge is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// As it is.
    Plain,
    /// 30% or less, and not charging: an orange bar.
    Mid,
    /// 15% or less, or the words Low and Critical, and not charging: red.
    Low,
    /// Not current: grey.
    Old,
    /// Not known: a grey dash.
    Unknown,
}

/// One battery at the right of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeView {
    /// "Left", "Right" or "Case", when the device has several batteries.
    pub part: Option<&'static str>,
    /// "62%", "Low" or "—".
    pub text: String,
    /// The bar's fill. `None` draws no bar: a word has none.
    pub percent: Option<u8>,
    /// The device says it is charging now.
    pub charging: bool,
    /// Its colour.
    pub tone: Tone,
    /// From when the value is, "14:05", when it is not current.
    pub since: Option<String>,
    /// Why it is not known, in the middle of a line: "not reported".
    pub why: Option<&'static str>,
    /// The tooltip and accessible name: "Battery low; the device gives no percentage".
    pub name: String,
}

/// Where a device stands: the group it is listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// Connected.
    Up,
    /// Whoever listed it stopped answering: nobody knows whether it is still there.
    LastKnown,
    /// Not connected.
    Gone,
}

/// One device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryRow {
    /// Its entry in the list it is from.
    pub(super) id: DeviceId,
    /// The device's page, which the row opens: the app's own devices, a headset with a USB dongle, a mouse or keyboard on USB.
    pub page: Option<DeviceId>,
    /// Its name, or its kind when it gives none.
    pub name: String,
    /// The drawing of its kind.
    pub icon: Icon,
    /// "Mouse · read 1 min ago · charging".
    pub sub: String,
    /// Its batteries.
    pub charges: Vec<ChargeView>,
    /// Its base does not say whether it is on.
    pub(super) may_be_off: bool,
    /// "Mouse".
    pub(super) kind: &'static str,
    pub(super) place: Place,
}

impl BatteryRow {
    /// Whether the device is connected; its row is dimmed when not.
    pub fn is_up(&self) -> bool {
        self.place == Place::Up
    }

    /// Whether one of its batteries is low now.
    pub fn is_low(&self) -> bool {
        self.charges.iter().any(|c| c.tone == Tone::Low)
    }
}

/// A titled group of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryGroup {
    /// Its title.
    pub title: &'static str,
    /// Its devices.
    pub rows: Vec<BatteryRow>,
    /// The first read of the other devices is under way: a "Looking for other devices…" row.
    pub looking: bool,
}

/// What the page says about the system's list, over the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceNote {
    /// Something is wrong (a warning), or only a fact to know.
    pub warn: bool,
    /// The bold sentence.
    pub bold: &'static str,
    /// The rest.
    pub rest: &'static str,
}

/// The page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteriesPage {
    /// "6 connected · 2 low · 1 not connected"; empty when there is nothing to count.
    pub head: String,
    /// What the system's list lacks, if anything.
    pub note: Option<ServiceNote>,
    /// The groups that have something in them.
    pub groups: Vec<BatteryGroup>,
    /// How many devices have a low battery now: the badge in the sidebar.
    pub low: usize,
    /// The line under "No wireless devices", when there is none and every list was read.
    pub empty: Option<&'static str>,
}

/// The line under the title of the row that waits for the system's first answer.
pub const LOOKING: &str = "Looking for other devices…";
/// The title of the empty page.
pub const NO_DEVICES: &str = "No wireless devices";
/// The button of the empty page.
pub const ADD: &str = "Add headphones or earbuds";

const OTHERS: &str = "Other devices";
pub(super) const UNKNOWN: &str = "—";

/// The page for the app's own `devices` and the `others`. `listed` is false while the app's own
/// devices are not known yet, or never will be (the device manager starts, or failed).
pub fn batteries_page(
    devices: &[DeviceSnapshot],
    others: &[Peripheral],
    status: SystemStatus,
    listed: bool,
    now: &Now,
) -> BatteriesPage {
    let own: Vec<BatteryRow> = recognised(devices)
        .into_iter()
        .map(|(_, d)| own_row(d, now))
        .collect();
    let usb = others.iter().any(|p| p.source == Source::InputDevice);
    let others: Vec<BatteryRow> = others.iter().map(|p| other_row(p, now)).collect();
    let all = || own.iter().chain(&others);
    let looking = status == SystemStatus::NotReadYet;
    let note = service_note(status, usb);

    let of = |rows: Vec<&BatteryRow>, place: Place| -> Vec<BatteryRow> {
        let placed = rows.into_iter().filter(|r| r.place == place);
        placed.cloned().collect()
    };
    let group = |title, rows, looking| BatteryGroup {
        title,
        rows,
        looking,
    };
    let groups = [
        group(
            "Headphones and earbuds",
            of(own.iter().collect(), Place::Up),
            false,
        ),
        group(OTHERS, of(others.iter().collect(), Place::Up), looking),
        group("Last known", of(all().collect(), Place::LastKnown), false),
        group("Not connected", of(all().collect(), Place::Gone), false),
    ];

    let count = |place| all().filter(|r| r.place == place).count();
    let low = all().filter(|r| r.is_low()).count();
    let counts = [
        (count(Place::Up), "connected"),
        (low, "low"),
        (count(Place::Gone), "not connected"),
    ];
    let head: Vec<String> = counts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect();
    let nothing = own.is_empty() && others.is_empty() && listed && !looking;
    BatteriesPage {
        head: head.join(" · "),
        note,
        groups: groups
            .into_iter()
            .filter(|g| g.looking || !g.rows.is_empty())
            .collect(),
        low,
        empty: nothing.then_some(if note.is_some() {
            "Headphones and earbuds appear here once they are paired."
        } else {
            "Headphones, mice, keyboards and game controllers appear here when they are connected."
        }),
    }
}

impl BatteriesPage {
    /// The same page with what the app knows of the mice and keyboards: the page each row opens (`page_of`), and
    /// why one on its cable has no level (design/mock/inputs.js `battery`).
    #[must_use]
    pub fn with_inputs(
        mut self,
        inputs: &[Shown],
        page_of: impl Fn(DeviceId) -> Option<DeviceId>,
    ) -> Self {
        for row in self.groups.iter_mut().flat_map(|g| &mut g.rows) {
            row.page = row.page.or_else(|| page_of(row.id));
            let shown = inputs.iter().find(|s| s.peripheral.id == row.id);
            if row.is_up()
                && let Some(s) = shown
                && s.by_cable
                && matches!(input::battery(s), input::Battery::Line(_))
            {
                let kind = input::kind_word(s);
                row.sub = format!("{kind} \u{b7} USB \u{b7} battery can't be read by cable");
            }
        }
        self
    }
}

/// design/mock/batteries.js `SERVICE`.
/// `usb`: whether mice or keyboards on USB are listed, which this app reads itself.
fn service_note(status: SystemStatus, usb: bool) -> Option<ServiceNote> {
    let (warn, bold, rest) = match status {
        SystemStatus::NotReadYet | SystemStatus::Listed => return None,
        SystemStatus::WithoutService => (
            false,
            "Some Bluetooth devices may be missing here.",
            "The system's battery service (UPower) is not running.",
        ),
        SystemStatus::ServiceMissing => (
            true,
            "The batteries of other wireless devices cannot be read.",
            "The system's battery service (UPower) is not installed or not running.",
        ),
        SystemStatus::NotAnswering => (
            true,
            "The batteries of other wireless devices are not current.",
            "The system's battery service (UPower) did not answer.",
        ),
        SystemStatus::NotOnThisSystem if cfg!(windows) => (
            false,
            "Not every wireless device is listed.",
            "The system's own list of batteries is not read on this system yet, only on Linux. Game \
             controllers and some mice, keyboards and gaming headsets on USB are read directly.",
        ),
        SystemStatus::NotOnThisSystem => (
            false,
            if usb {
                "Only headphones, earbuds, game controllers and some mice and keyboards on USB are listed."
            } else {
                "Only headphones, earbuds and game controllers are listed."
            },
            "The batteries of other wireless devices are not available on this system yet, only on \
             Linux.",
        ),
    };
    Some(ServiceNote { warn, bold, rest })
}

// ---- The app's own devices ----

pub(super) fn own_row(device: &DeviceSnapshot, now: &Now) -> BatteryRow {
    let parts = batteries(device);
    let several = parts.len() > 1;
    let since = drawn_since(device, Scope::Summary).map(|at| day_time(at, now));
    let link = link_view_for(device, Scope::Summary);
    let charges: Vec<ChargeView> = device
        .parts
        .iter()
        .zip(&parts)
        .map(|(part, view)| {
            let read = device.battery.iter().find(|r| r.part == *part);
            let why = read.map_or(Some(NOT_READ_YET), |r| reason(&r.reading));
            // Its own time: another battery may have been read later.
            let own = read.and_then(|r| match freshness(&r.reading)? {
                Freshness::Stale { since } => Some(day_time(since, now)),
                Freshness::Live { .. } | Freshness::Snapshot { .. } => None,
            });
            own_charge(
                *part,
                view,
                why,
                several,
                own.as_deref().or(since.as_deref()),
            )
        })
        .collect();
    let (kind, icon) = class_of(device.class);
    let mut bits = vec![kind.to_owned()];
    bits.extend(own_standing(&link, &charges, now));
    if link_is_current(&link) {
        bits.extend(facts(&charges));
        bits.extend(missing(&charges));
    }
    BatteryRow {
        may_be_off: false,
        id: device.id,
        page: Some(device.id),
        name: display_name(device),
        icon,
        sub: bits.join(" · "),
        charges,
        kind,
        place: match device_standing(device) {
            Standing::Up | Standing::NotResponding => Place::Up,
            Standing::Lost
            | Standing::Reconnecting
            | Standing::Connecting
            | Standing::NotConnected => Place::Gone,
        },
    }
}

/// Whether the row's values are the ones on the link now.
fn link_is_current(link: &LinkView) -> bool {
    match link {
        LinkView::Live { .. } | LinkView::Snapshot { .. } => true,
        LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Busy
        | LinkView::Connecting { .. }
        | LinkView::Lost { .. }
        | LinkView::Reconnecting { .. }
        | LinkView::NotResponding { .. }
        | LinkView::NotConnected { .. } => false,
    }
}

/// How the device and its values stand, in the words of its own page's line.
fn own_standing(link: &LinkView, charges: &[ChargeView], now: &Now) -> Vec<String> {
    let known = charges.iter().any(|c| c.why.is_none());
    let from = |state: &str, at: Timestamp| {
        let mut bits = vec![state.to_owned()];
        if known {
            bits.push(format!("values from {}", day_time(at, now)));
        }
        bits
    };
    match *link {
        // One battery the device says nothing of: only that (design/mock/batteries.js `sub`).
        LinkView::Live { .. } | LinkView::Snapshot { .. } if !known && charges.len() < 2 => {
            Vec::new()
        }
        LinkView::Live { .. } => vec!["live".to_owned()],
        LinkView::Snapshot { at } => vec![format!("read {}", ago(at, now))],
        LinkView::Earlier { at } => vec![format!("values from {}", day_time(at, now))],
        LinkView::NoValues | LinkView::Busy => missing(charges),
        LinkView::NotResponding { values_from } => from("not responding", values_from),
        LinkView::Reconnecting { values_from } => from("reconnecting…", values_from),
        LinkView::Connecting { earlier: Some(at) } => from("reconnecting…", at),
        LinkView::Connecting { earlier: None } => vec!["connecting…".to_owned()],
        LinkView::Lost { at } => gone(known, Some(at), now),
        LinkView::NotConnected { last_seen } => gone(known, last_seen, now),
    }
}

/// "not connected", and the time its values are from, or it was last seen.
fn gone(known: bool, at: Option<Timestamp>, now: &Now) -> Vec<String> {
    let mut bits = vec!["not connected".to_owned()];
    if let Some(at) = at {
        let what = if known { "values from" } else { "last seen" };
        bits.push(format!("{what} {}", day_time(at, now)));
    }
    bits
}

/// Why each battery without a value has none: "case not reported", or "battery level not reported"
/// for the only one.
fn missing(charges: &[ChargeView]) -> Vec<String> {
    let line = |c: &ChargeView| {
        let why = c.why?;
        Some(c.part.map_or_else(
            || format!("battery level {why}"),
            |part| format!("{} {why}", part.to_lowercase()),
        ))
    };
    charges.iter().filter_map(line).collect()
}

fn own_charge(
    part: Part,
    view: &BatteryView,
    why: Option<&'static str>,
    several: bool,
    since: Option<&str>,
) -> ChargeView {
    let part = part_name(part).filter(|_| several);
    let Some(percent) = view.percent else {
        return unknown_charge(part, why.unwrap_or(NOT_REPORTED));
    };
    let old = view.level == Level::Old;
    let from = if old { since } else { None };
    known_charge(part, Value::Percent(percent), view.charging, old, from)
}

/// The class's word and drawing. Only the kinds of the mock have a drawing of their own.
fn class_of(class: Option<DeviceClass>) -> (&'static str, Icon) {
    match class {
        Some(DeviceClass::Headphones) => ("Headphones", Icon::Headset),
        Some(DeviceClass::Earbuds) => ("Earbuds", Icon::Earbuds),
        Some(DeviceClass::Watch) => ("Watch", Icon::Battery),
        Some(DeviceClass::Band) => ("Band", Icon::Battery),
        Some(DeviceClass::Ring) => ("Ring", Icon::Battery),
        Some(DeviceClass::Mic) => ("Microphone", Icon::Microphone),
        Some(DeviceClass::Other) | None => ("Device", Icon::Battery),
    }
}

// ---- The others ----

/// The device's name, or its kind when it gives none.
pub(crate) fn other_name(p: &Peripheral) -> String {
    p.name
        .clone()
        .unwrap_or_else(|| kind_of(p.kind).0.to_owned())
}

pub(super) fn other_row(p: &Peripheral, now: &Now) -> BatteryRow {
    let several = p.batteries.len() > 1;
    let charges: Vec<ChargeView> = p
        .batteries
        .iter()
        .map(|b| match &b.reading {
            Reading::Unsupported { reason } if says_no_access(reason) => {
                said_in_tooltip(b.part, several, NO_ACCESS_SHORT, reason)
            }
            Reading::Unsupported { reason } if p.source == Source::GameController => {
                said_in_tooltip(b.part, several, NOT_REPORTED, reason)
            }
            reading @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
                other_charge(b.part, reading, several, now)
            }
        })
        .collect();
    let mut charges = charges;
    if p.source == Source::HeadsetDongle {
        // The level of the case is from when an earbud was last put in: it warns of nothing.
        for (charge, battery) in charges.iter_mut().zip(&p.batteries) {
            if battery.part == Part::Case && matches!(charge.tone, Tone::Low | Tone::Mid) {
                charge.tone = Tone::Plain;
            }
        }
    }
    let (kind, icon) = if several && p.source == Source::HeadsetDongle {
        ("Earbuds", Icon::Earbuds)
    } else {
        kind_of(p.kind)
    };
    let mut bits = vec![kind.to_owned()];
    match p.source {
        Source::System | Source::GameController => {}
        Source::HeadsetDongle => bits.push("USB dongle".to_owned()),
        Source::InputDevice => bits.push("USB".to_owned()),
    }
    let (state, place) = other_standing(p, &charges, now);
    bits.extend(state);
    let may_be_off = p.may_be_off() && charges.iter().any(|c| c.since.is_none() && c.why.is_none());
    if may_be_off {
        bits.push(MAY_BE_OFF.to_owned());
    }

    BatteryRow {
        may_be_off,
        id: p.id,
        page: match p.source {
            Source::HeadsetDongle => Some(p.id),
            // `BatteriesPage::with_inputs` knows which of them have one.
            Source::System | Source::InputDevice | Source::GameController => None,
        },
        name: other_name(p),
        icon,
        sub: bits.join(" · "),
        charges,
        kind,
        place,
    }
}

/// Of a headset whose base does not say whether it is on.
pub(crate) const MAY_BE_OFF: &str = "may be off";

fn other_standing(p: &Peripheral, charges: &[ChargeView], now: &Now) -> (Vec<String>, Place) {
    let dates = || p.batteries.iter().filter_map(|b| freshness(&b.reading));
    let known = dates().next().is_some();
    let stale = dates()
        .filter_map(|f| match f {
            Freshness::Stale { since } => Some(since),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => None,
        })
        .max();
    match p.link {
        LinkState::Connected { .. } => {
            // The newest reading that is current; without one, from when the values are.
            let current = dates()
                .filter_map(|f| match f {
                    Freshness::Live { received_at } => Some((received_at, true)),
                    Freshness::Snapshot { read_at } => Some((read_at, false)),
                    Freshness::Stale { .. } => None,
                })
                .max_by_key(|(at, _)| *at);
            let mut bits = match (current, stale) {
                (Some((_, true)), _) => vec!["live".to_owned()],
                (Some((at, false)), _) => vec![format!("read {}", ago(at, now))],
                (None, Some(at)) => vec![format!("values from {}", day_time(at, now))],
                (None, None) => Vec::new(),
            };
            bits.extend(facts(charges));
            bits.extend(missing(charges));
            (bits, Place::Up)
        }
        LinkState::Connecting => (vec!["connecting…".to_owned()], Place::Gone),
        LinkState::Reconnecting { lost_at } => (gone(known, Some(lost_at), now), Place::Gone),
        LinkState::Lost { at } => {
            let at = day_time(stale.unwrap_or(at), now);
            (vec![format!("values from {at}")], Place::LastKnown)
        }
        LinkState::NotConnected { last_seen } => {
            (gone(known, stale.or(last_seen), now), Place::Gone)
        }
    }
}

/// "charging", when a battery says so now.
fn facts(charges: &[ChargeView]) -> Option<String> {
    let charging = charges.iter().any(|c| c.charging);
    charging.then(|| "charging".to_owned())
}

fn other_charge(
    part: Part,
    reading: &Reading<PeripheralBattery>,
    several: bool,
    now: &Now,
) -> ChargeView {
    let part = part_name(part).filter(|_| several);
    let Reading::Value { value, freshness } = reading else {
        return unknown_charge(part, reason(reading).unwrap_or(NOT_REPORTED));
    };
    let since = match freshness {
        Freshness::Stale { since } => Some(day_time(*since, now)),
        Freshness::Live { .. } | Freshness::Snapshot { .. } => None,
    };
    let old = since.is_some();
    let charging = value.charging == Some(true) && !old;
    let charge = match value.charge {
        Charge::Percent(p) => Value::Percent(p.get()),
        Charge::Level(word) => Value::Word(word),
    };
    known_charge(part, charge, charging, old, since.as_deref())
}

/// The system does not let this user open a mouse or keyboard, or it is left alone, or a game controller does not tell its
/// level: the line is `short`, and the tooltip says `why`.
fn said_in_tooltip(part: Part, several: bool, short: &'static str, why: &str) -> ChargeView {
    let mut charge = unknown_charge(part_name(part).filter(|_| several), short);
    charge.name = format!("{}: {why}", battery_of(charge.part));
    charge
}

fn freshness<T>(reading: &Reading<T>) -> Option<Freshness> {
    match reading {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

const NOT_REPORTED: &str = "not reported";
const NOT_READ_YET: &str = "not read yet";

/// Why a reading has no value, in the middle of a line. The device's own page has the whole
/// sentence.
fn reason<T>(reading: &Reading<T>) -> Option<&'static str> {
    let error = match reading {
        Reading::Value { .. } => return None,
        Reading::Unsupported { .. } => return Some(NOT_REPORTED),
        Reading::Error(error) => error,
    };
    Some(match error {
        ReadError::NotReported => NOT_REPORTED,
        ReadError::NotReadYet => NOT_READ_YET,
        ReadError::NotConnected | ReadError::LinkDropped => "not connected",
        ReadError::ModelNotRecognised
        | ReadError::FeatureNotOnModel
        | ReadError::NoReply
        | ReadError::ControlChannelBusy
        | ReadError::HeldBySystem
        | ReadError::ConnectionRefused
        | ReadError::InvalidValue { .. } => "could not be read",
    })
}

fn kind_of(kind: Kind) -> (&'static str, Icon) {
    match kind {
        Kind::Mouse => ("Mouse", Icon::Mouse),
        Kind::Keyboard => ("Keyboard", Icon::Keyboard),
        Kind::Headset => ("Headset", Icon::Headset),
        Kind::GameController => ("Game controller", Icon::Controller),
        Kind::Stylus => ("Stylus", Icon::Stylus),
        // The mock draws none of these; the system does report them.
        Kind::Tablet => ("Tablet", Icon::Battery),
        Kind::Speaker => ("Speaker", Icon::Speaker),
        Kind::Phone => ("Phone", Icon::Battery),
        Kind::Other => ("Device", Icon::Battery),
    }
}

// ---- One charge ----

/// What a battery says of itself.
#[derive(Clone, Copy)]
enum Value {
    Percent(u8),
    Word(Word),
}

fn known_charge(
    part: Option<&'static str>,
    value: Value,
    charging: bool,
    old: bool,
    since: Option<&str>,
) -> ChargeView {
    let (text, said, percent, low, mid) = match value {
        Value::Percent(p) => {
            let text = format!("{p}%");
            (text.clone(), text, Some(p), p <= 15, p <= 30)
        }
        Value::Word(word) => {
            let text = word_text(word);
            let said = format!("{}; the device gives no percentage", text.to_lowercase());
            (text.to_owned(), said, None, word.is_low(), false)
        }
    };
    let tone = if old {
        Tone::Old
    } else if charging {
        Tone::Plain
    } else if low {
        Tone::Low
    } else if mid {
        Tone::Mid
    } else {
        Tone::Plain
    };
    let mut name = format!("{} {said}", battery_of(part));
    if charging {
        name.push_str(", charging");
    }
    if let Some(since) = since {
        name.push_str(", from ");
        name.push_str(since);
    }
    ChargeView {
        part,
        text,
        percent,
        charging,
        tone,
        since: since.map(str::to_owned),
        why: None,
        name,
    }
}

fn unknown_charge(part: Option<&'static str>, why: &'static str) -> ChargeView {
    ChargeView {
        part,
        text: UNKNOWN.to_owned(),
        percent: None,
        charging: false,
        tone: Tone::Unknown,
        since: None,
        why: Some(why),
        name: format!("{} {why}", battery_of(part)),
    }
}

/// "Left battery", or "Battery" for the only one.
fn battery_of(part: Option<&'static str>) -> String {
    part.map_or_else(|| "Battery".to_owned(), |p| format!("{p} battery"))
}

fn part_name(part: Part) -> Option<&'static str> {
    match part {
        Part::Left => Some("Left"),
        Part::Right => Some("Right"),
        Part::Case => Some("Case"),
        Part::FirstEarbud => Some("Earbud 1"),
        Part::SecondEarbud => Some("Earbud 2"),
        Part::Single => None,
    }
}

fn word_text(word: Word) -> &'static str {
    match word {
        Word::Critical => "Critical",
        Word::Low => "Low",
        Word::Normal => "Normal",
        Word::High => "High",
        Word::Full => "Full",
    }
}

// ---- The tray ----

/// The most devices the tray lists; the rest are counted.
const TRAY_MOST: usize = 5;

/// "Other devices" in the tray, under the app's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayOthers {
    /// Connected devices, the low ones first, five at most.
    pub rows: Vec<BatteryRow>,
    /// How many more are connected.
    pub more: usize,
    /// One line about the list itself, and whether it is a warning.
    pub note: Option<(&'static str, bool)>,
}

/// The tray's section, or `None` when it has nothing to say: no other device is connected and the
/// list is complete, or this system has no list.
pub fn tray_others(others: &[Peripheral], status: SystemStatus, now: &Now) -> Option<TrayOthers> {
    let mut rows: Vec<BatteryRow> = others
        .iter()
        .map(|p| other_row(p, now))
        .filter(BatteryRow::is_up)
        .collect();
    rows.sort_by_key(|r| !r.is_low());
    let note = match status {
        SystemStatus::NotReadYet => Some((LOOKING, false)),
        SystemStatus::ServiceMissing => Some(("Other batteries cannot be read", true)),
        SystemStatus::NotAnswering => Some(("Other batteries are not current", true)),
        SystemStatus::Listed | SystemStatus::WithoutService | SystemStatus::NotOnThisSystem => None,
    };
    let more = rows.len().saturating_sub(TRAY_MOST);
    rows.truncate(TRAY_MOST);
    (note.is_some() || !rows.is_empty()).then_some(TrayOthers { rows, more, note })
}
