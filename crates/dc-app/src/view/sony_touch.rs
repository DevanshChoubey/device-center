//! A Sony protocol v2 device's Touch Controls page and its More row (feature 7, gap G124): the
//! function of each earbud's touch sensor and the modes the noise control steps through, as pure
//! functions of a [`DeviceSnapshot`], the app's [`Writes`] and the clock. No egui.
//!
//! Every text is the approved mock's (`design/mock/index.html` `pageSonyTouch`, `stSub`, `ST_FN`,
//! `ST_CYCLE`, `ST_LINE`, `ST_LIMITED` and `pageWalk`, approved 2026-12-06 as drawn in 4376cc1,
//! with the `stouch-limited` scene added by ruling the same day). The groups and chips a model
//! has come from the device's own list, or from the model table until it has given one ([`dc_api::touch_controls_of`]); a reason text is never read, only
//! asked about through [`dc_api::not_reported_by_device`].
//!
//! The two settings are separate readings, so each group is built from its own (the mock has one
//! state for both). A chip is on only when the device confirmed that value, and a write is
//! applied only when the device confirms it (rule A5): one message sets both earbuds, so a write
//! carries the other earbud's confirmed function, and neither earbud can change while the other
//! has a function this app does not know.

use dc_api::{
    ApiError, DeviceSnapshot, DeviceTouchControls, NcCycle, Setting, SettingsSupport,
    TouchFunction, TouchFunctions, not_reported_by_device, touch_controls_of,
};
use dc_core::{DeviceClass, ReadError, Reading, WriteState};

use super::device::{can_write, display_name, link_is_connected};
use super::galaxy::{Side, WriteLine};
use super::skeleton::reading_in_flight;
use super::time::Now;
use crate::writes::Writes;

/// The page's title and the More row's (mock `SUB_TITLE["s-touch"]`, `pageWalk`).
pub const TITLE: &str = "Touch Controls";
/// The first group's title.
pub const TOUCH_GROUP: &str = "Touch sensor";
/// The second group's title.
pub const CYCLE_GROUP: &str = "Noise control cycle";
/// The second group's one row.
pub const CYCLE_ROW: &str = "Modes in the cycle";
/// The first group's footnote under chips.
pub const TOUCH_NOTE: &str = "What each earbud's taps and touch and hold do. Sony decides the gestures within each function.";
/// The second group's footnote under chips, on earbuds.
pub const CYCLE_NOTE_EARBUDS: &str = "What a touch sensor set to Noise control steps through.";
/// The second group's footnote under chips, on headphones (NOTES.md, G124).
pub const CYCLE_NOTE_HEADPHONES: &str = "What the noise control button steps through.";
/// The second group's footnote while not connected (`stouch-nc`).
pub const OFF_NOTE: &str = "Changes are off while not connected.";
/// A row's line while not connected (`stouch-nc`), and the More row's.
pub const NOT_CONNECTED: &str = "Not connected";
/// `stouch-busy`.
pub const BUSY: &str = "Another app is using the device's control channel.";
/// The computer's own Bluetooth service holds the channel (`ReadError::HeldBySystem`).
pub const HELD: &str =
    "The computer's own Bluetooth service is using the device's control channel.";
/// `stouch-limited` (`ST_LIMITED`), and any other reason this app does not read the setting on
/// this model or link.
pub const NOT_ON_MODEL: &str = "Device Center does not read touch controls on this model.";
/// The More row's line while a read is in flight (`stSub`).
pub const READING: &str = "Reading\u{2026}";
/// The width of each row's value skeleton (`skValueRow`): left, right and the cycle.
pub const READING_WIDTHS: (f32, f32, f32) = (110.0, 90.0, 200.0);

/// The touch controls of a device whose page has the Touch Controls row: a Sony protocol v2
/// device (its other settings are on the device page, `view::brands::sonyv2`) with functions to choose from
/// per earbud or a noise control cycle. `None` for every other device.
pub fn controls_of(s: &DeviceSnapshot) -> Option<DeviceTouchControls> {
    match s.settings {
        SettingsSupport::CliOnly => {}
        SettingsSupport::Full | SettingsSupport::ReadingsOnly | SettingsSupport::NotSupported => {
            return None;
        }
    }
    touch_controls_of(s).filter(|c| c.left.len() > 1 || c.right.len() > 1 || c.cycle)
}

fn has_touch(c: &DeviceTouchControls) -> bool {
    !c.left.is_empty() || !c.right.is_empty()
}

/// Whether the device's page has the Touch Controls row and page.
pub fn has_page(s: &DeviceSnapshot) -> bool {
    controls_of(s).is_some()
}

/// A function's chip label (`ST_FN`; NOTES.md for the WF-1000XM5's). `None` for a byte the table
/// does not name.
pub fn function_label(f: TouchFunction) -> Option<&'static str> {
    match f {
        TouchFunction::NoiseControl => Some("Noise control"),
        TouchFunction::NoiseControlQuickAccess => Some("Noise control and Quick Access"),
        TouchFunction::Volume => Some("Volume"),
        TouchFunction::Playback => Some("Playback"),
        TouchFunction::Tracks => Some("Next and previous track"),
        TouchFunction::QuickAccess => Some("Quick Access"),
        TouchFunction::ListeningModeQuickAccess => Some("Listening mode and Quick Access"),
        TouchFunction::NoiseControlListeningMode => Some("Noise control and listening mode"),
        TouchFunction::Nothing => Some("Nothing"),
        TouchFunction::Unknown(_) => None,
    }
}

/// A cycle's chip label (`ST_CYCLE`). `None` for a byte the table does not name.
pub fn cycle_label(c: NcCycle) -> Option<&'static str> {
    match c {
        NcCycle::NcAmbientOff => Some("Noise cancelling, Ambient sound, Off"),
        NcCycle::NcAmbient => Some("Noise cancelling, Ambient sound"),
        NcCycle::NcOff => Some("Noise cancelling, Off"),
        NcCycle::AmbientOff => Some("Ambient sound, Off"),
        NcCycle::Unknown(_) => None,
    }
}

/// The cycles, in the mock's order.
const CYCLES: [NcCycle; 4] = [
    NcCycle::NcAmbientOff,
    NcCycle::NcAmbient,
    NcCycle::NcOff,
    NcCycle::AmbientOff,
];

/// The row title of an earbud.
pub fn side_title(side: Side) -> &'static str {
    match side {
        Side::Left => "Left earbud",
        Side::Right => "Right earbud",
    }
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

fn of_side(f: TouchFunctions, side: Side) -> TouchFunction {
    match side {
        Side::Left => f.left,
        Side::Right => f.right,
    }
}

/// "unrecognised value (0x45)" (mock `stouch-unrec`).
fn unrecognised_value(n: u8) -> String {
    format!("unrecognised value (0x{n:02X})")
}

/// What a group draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body<C> {
    /// A read in flight: each row's value is a skeleton (`stouch-reading`).
    Reading,
    /// Each row has this line and a dash, and no chip.
    Dash(String),
    /// The chips.
    Chips(C),
}

/// One chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chip<V> {
    /// What a click sets.
    pub value: V,
    /// Its text.
    pub label: &'static str,
    /// The device confirmed this value (`aria-pressed`).
    pub on: bool,
    /// A write of this value waits for the device (`.chip.pending`).
    pub pending: bool,
}

/// One earbud's row of the Touch sensor group, and the lines under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideRow {
    /// Which earbud.
    pub side: Side,
    /// "Left earbud" or "Right earbud".
    pub title: &'static str,
    /// The functions this side can have, in the order of the device or of the model.
    pub chips: Vec<Chip<TouchFunction>>,
    /// The chips' accessible names, which tell the earbuds apart: "Left earbud: Volume".
    pub names: Vec<String>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The other earbud has a function this app does not know, so this one cannot change.
    pub lock: Option<String>,
    /// This earbud has a function this app does not know.
    pub unrecognised: Option<String>,
    /// The line about a write that changed this earbud.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

/// The Touch sensor group's chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchChips {
    /// Left, then right.
    pub sides: [SideRow; 2],
    /// The manager's refusal of the last touch write, under the group.
    pub refused: WriteLine,
    /// What the device confirmed.
    shown: TouchFunctions,
}

impl TouchChips {
    /// The write a click on chip `index` of `side` makes: that earbud's new function with the
    /// other earbud's confirmed one. `None` for a chip that cannot be used or is already on.
    pub fn write(&self, side: Side, index: usize) -> Option<Setting> {
        let row = self.sides.iter().find(|r| r.side == side)?;
        if !row.enabled {
            return None;
        }
        let value = row.chips.get(index).filter(|c| !c.on)?.value;
        let mut next = self.shown;
        match side {
            Side::Left => next.left = value,
            Side::Right => next.right = value,
        }
        Some(Setting::TouchFunctions(next))
    }
}

/// The Noise control cycle group's chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleChips {
    /// The four cycles, in the mock's order.
    pub chips: Vec<Chip<NcCycle>>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The device reported a cycle this app does not know.
    pub unrecognised: Option<String>,
    /// The line about a write, or the manager's refusal of one.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl CycleChips {
    /// The write a click on chip `index` makes. `None` for a chip that cannot be used or is
    /// already on.
    pub fn write(&self, index: usize) -> Option<Setting> {
        if !self.enabled {
            return None;
        }
        let value = self.chips.get(index).filter(|c| !c.on)?.value;
        Some(Setting::NcCycle(value))
    }
}

/// The Touch Controls page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchPage {
    /// The Touch sensor group, when the model has it.
    pub touch: Option<Body<TouchChips>>,
    /// Its footnote.
    pub touch_note: Option<&'static str>,
    /// The Noise control cycle group, when the model has it.
    pub cycle: Option<Body<CycleChips>>,
    /// Its footnote.
    pub cycle_note: Option<&'static str>,
}

/// Whether the reading's write waits for the device.
fn waits<T>(r: &Reading<WriteState<T>>) -> bool {
    matches!(
        r,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

/// Why a group has no chips.
enum NoValue {
    /// A read in flight.
    Reading,
    /// This line, with a dash.
    Dash(String),
}

impl<C> From<NoValue> for Body<C> {
    fn from(n: NoValue) -> Self {
        match n {
            NoValue::Reading => Self::Reading,
            NoValue::Dash(line) => Self::Dash(line),
        }
    }
}

/// Why a group cannot draw its chips, or `None` for a value. The mock's `ST_LINE`, `ST_LIMITED`,
/// `stouch-reading` and `stouch-nc`.
fn no_value<T>(s: &DeviceSnapshot, r: &Reading<T>, now: &Now) -> Option<NoValue> {
    if let Reading::Error(ReadError::NotReadYet) = r
        && reading_in_flight(s, r, now)
    {
        return Some(NoValue::Reading);
    }
    if !link_is_connected(s) {
        return Some(NoValue::Dash(NOT_CONNECTED.to_owned()));
    }
    let name = display_name(s);
    let line = match r {
        Reading::Value { .. } => return None,
        // The model table and `not_reported_by_device` decide; the reason is never shown.
        Reading::Unsupported { reason } if not_reported_by_device(reason) => {
            format!("{name} did not report this setting.")
        }
        Reading::Unsupported { .. } => NOT_ON_MODEL.to_owned(),
        Reading::Error(error) => match error {
            // Past the session's reply wait the device has not answered (`view::skeleton`).
            ReadError::NotReadYet | ReadError::NoReply | ReadError::LinkDropped => {
                format!("{name} did not answer.")
            }
            ReadError::ControlChannelBusy => BUSY.to_owned(),
            ReadError::HeldBySystem => HELD.to_owned(),
            ReadError::ConnectionRefused => format!("{name} refused the connection."),
            ReadError::InvalidValue { .. } | ReadError::NotReported => {
                format!("{name} sent a value Device Center could not read.")
            }
            ReadError::FeatureNotOnModel | ReadError::ModelNotRecognised => NOT_ON_MODEL.to_owned(),
            ReadError::NotConnected => NOT_CONNECTED.to_owned(),
        },
    };
    Some(NoValue::Dash(line))
}

/// The manager's refusal of the last write, if it was one `is_this` names.
fn refusal<'a>(
    s: &DeviceSnapshot,
    writes: &'a Writes,
    is_this: fn(&Setting) -> bool,
) -> Option<&'a ApiError> {
    writes
        .refusal_of(s.id)
        .and_then(|(setting, error)| is_this(setting).then_some(error))
}

fn refused_line(error: Option<&ApiError>) -> WriteLine {
    error.map_or(WriteLine::None, |e| {
        WriteLine::Refused(crate::view::kit::sentence(&e.to_string()))
    })
}

/// Whether any control of the page can be clicked: the link is connected, the value is current,
/// and no write of the device waits (mock: "the other chips are off while it waits").
fn page_enabled<T>(s: &DeviceSnapshot, r: &Reading<T>, writes: &Writes) -> bool {
    can_write(s, r) && !writes.pending(s.id) && !waits(&s.touch_functions) && !waits(&s.nc_cycle)
}

/// "The left earbud is still on Noise control" (`stouch-failed`).
fn still_on(side: Side, f: TouchFunction) -> String {
    let what = match (function_label(f), f) {
        (Some(label), _) => label.to_owned(),
        (None, TouchFunction::Unknown(n)) => format!("an {}", unrecognised_value(n)),
        (
            None,
            TouchFunction::NoiseControl
            | TouchFunction::NoiseControlQuickAccess
            | TouchFunction::Volume
            | TouchFunction::Playback
            | TouchFunction::Tracks
            | TouchFunction::QuickAccess
            | TouchFunction::ListeningModeQuickAccess
            | TouchFunction::NoiseControlListeningMode
            | TouchFunction::Nothing,
        ) => String::new(),
    };
    format!("The {} earbud is still on {what}", side_word(side))
}

/// The line under one earbud's row about a write, and what its "Try again" sends. The line goes
/// under the earbud the write changes; a write that changes neither (a retry of the same value)
/// under the left one.
fn side_line(
    s: &DeviceSnapshot,
    side: Side,
    value: &WriteState<TouchFunctions>,
    enabled: bool,
) -> (WriteLine, Option<Setting>) {
    let name = display_name(s);
    let own = of_side(*value.shown(), side);
    let changes = |requested: &TouchFunctions, confirmed: &TouchFunctions| {
        of_side(*requested, side) != of_side(*confirmed, side)
            || (side == Side::Left && requested == confirmed)
    };
    match value {
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } if changes(requested, last_confirmed) => (
            WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
            None,
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } if changes(requested, last_confirmed) => (
            WriteLine::NotConfirmed {
                text: format!(
                    "{name} did not confirm the change. {}.",
                    still_on(side, own)
                ),
            },
            enabled.then_some(Setting::TouchFunctions(*requested)),
        ),
        WriteState::Pending { .. } | WriteState::NotConfirmed { .. } | WriteState::Confirmed(_) => {
            (WriteLine::None, None)
        }
    }
}

fn side_row(
    s: &DeviceSnapshot,
    functions: &[TouchFunction],
    side: Side,
    value: &WriteState<TouchFunctions>,
    enabled: bool,
) -> SideRow {
    let shown = *value.shown();
    let own = of_side(shown, side);
    let asked = match value {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    };
    let mut list: Vec<TouchFunction> = functions.to_vec();
    // A known function the model's list does not have is still what the earbud reported: its
    // chip is added at the end, so it is shown and not guessed away (G124).
    if function_label(own).is_some() && !list.contains(&own) {
        list.push(own);
    }
    let chips: Vec<Chip<TouchFunction>> = list
        .iter()
        .filter_map(|f| {
            Some(Chip {
                value: *f,
                label: function_label(*f)?,
                on: *f == own,
                pending: asked.is_some_and(|a| of_side(a, side) == *f && *f != own),
            })
        })
        .collect();
    let names = chips
        .iter()
        .map(|c| format!("{}: {}", side_title(side), c.label))
        .collect();
    let other_side = other(side);
    let lock = match of_side(shown, other_side) {
        TouchFunction::Unknown(_) => Some(format!(
            "Device Center sets both earbuds in one change, so the {} earbud cannot change until the {} earbud has a function Device Center knows.",
            side_word(side),
            side_word(other_side)
        )),
        TouchFunction::NoiseControl
        | TouchFunction::NoiseControlQuickAccess
        | TouchFunction::Volume
        | TouchFunction::Playback
        | TouchFunction::Tracks
        | TouchFunction::QuickAccess
        | TouchFunction::ListeningModeQuickAccess
        | TouchFunction::NoiseControlListeningMode
        | TouchFunction::Nothing => None,
    };
    let unrecognised = match own {
        TouchFunction::Unknown(n) => Some(format!(
            "{}: {}. No option is selected.",
            side_title(side),
            unrecognised_value(n)
        )),
        TouchFunction::NoiseControl
        | TouchFunction::NoiseControlQuickAccess
        | TouchFunction::Volume
        | TouchFunction::Playback
        | TouchFunction::Tracks
        | TouchFunction::QuickAccess
        | TouchFunction::ListeningModeQuickAccess
        | TouchFunction::NoiseControlListeningMode
        | TouchFunction::Nothing => None,
    };
    let (line, retry) = side_line(s, side, value, enabled);
    SideRow {
        side,
        title: side_title(side),
        chips,
        names,
        enabled: enabled && lock.is_none(),
        lock,
        unrecognised,
        line,
        retry,
    }
}

fn touch_group(
    s: &DeviceSnapshot,
    controls: &DeviceTouchControls,
    writes: &Writes,
    now: &Now,
) -> Body<TouchChips> {
    let r = &s.touch_functions;
    if let Some(no) = no_value(s, r, now) {
        return no.into();
    }
    let Reading::Value { value, .. } = r else {
        return Body::Dash(NOT_ON_MODEL.to_owned());
    };
    let enabled = page_enabled(s, r, writes);
    let refused = match value {
        WriteState::Confirmed(_) => refused_line(refusal(s, writes, |x| {
            matches!(x, Setting::TouchFunctions(_))
        })),
        WriteState::Pending { .. } | WriteState::NotConfirmed { .. } => WriteLine::None,
    };
    Body::Chips(TouchChips {
        sides: [
            side_row(s, &controls.left, Side::Left, value, enabled),
            side_row(s, &controls.right, Side::Right, value, enabled),
        ],
        refused,
        shown: *value.shown(),
    })
}

fn cycle_group(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Body<CycleChips> {
    let r = &s.nc_cycle;
    if let Some(no) = no_value(s, r, now) {
        return no.into();
    }
    let Reading::Value { value, .. } = r else {
        return Body::Dash(NOT_ON_MODEL.to_owned());
    };
    let enabled = page_enabled(s, r, writes);
    let shown = *value.shown();
    let asked = match value {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    };
    let chips = CYCLES
        .iter()
        .filter_map(|c| {
            Some(Chip {
                value: *c,
                label: cycle_label(*c)?,
                on: *c == shown,
                pending: asked == Some(*c) && *c != shown,
            })
        })
        .collect();
    let unrecognised = match shown {
        NcCycle::Unknown(n) => Some(format!(
            "{CYCLE_ROW}: {}. No option is selected.",
            unrecognised_value(n)
        )),
        NcCycle::NcAmbientOff | NcCycle::NcAmbient | NcCycle::NcOff | NcCycle::AmbientOff => None,
    };
    let name = display_name(s);
    let (line, retry) = match value {
        WriteState::Pending { .. } => (
            WriteLine::Waiting(format!("Waiting for {name} to confirm\u{2026}")),
            None,
        ),
        WriteState::NotConfirmed { requested, .. } => {
            let still = cycle_label(shown).map_or_else(
                || match shown {
                    NcCycle::Unknown(n) => format!("on an {}", unrecognised_value(n)),
                    NcCycle::NcAmbientOff
                    | NcCycle::NcAmbient
                    | NcCycle::NcOff
                    | NcCycle::AmbientOff => String::new(),
                },
                str::to_owned,
            );
            (
                WriteLine::NotConfirmed {
                    text: format!("{name} did not confirm the change. Still {still}."),
                },
                enabled.then_some(Setting::NcCycle(*requested)),
            )
        }
        WriteState::Confirmed(_) => (
            refused_line(refusal(s, writes, |x| matches!(x, Setting::NcCycle(_)))),
            None,
        ),
    };
    Body::Chips(CycleChips {
        chips,
        enabled,
        unrecognised,
        line,
        retry,
    })
}

/// The Touch Controls page of `s`, or `None` for a device without it ([`has_page`]).
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<TouchPage> {
    let controls = controls_of(s)?;
    let touch = has_touch(&controls).then(|| touch_group(s, &controls, writes, now));
    let cycle = controls.cycle.then(|| cycle_group(s, writes, now));
    let touch_note = matches!(touch, Some(Body::Chips(_))).then_some(TOUCH_NOTE);
    let cycle_note = match &cycle {
        Some(Body::Chips(_)) => Some(match s.class {
            Some(DeviceClass::Headphones) => CYCLE_NOTE_HEADPHONES,
            Some(
                DeviceClass::Earbuds
                | DeviceClass::Watch
                | DeviceClass::Band
                | DeviceClass::Ring
                | DeviceClass::Mic
                | DeviceClass::Other,
            )
            | None => CYCLE_NOTE_EARBUDS,
        }),
        Some(Body::Reading | Body::Dash(_)) | None => None,
    };
    // `stouch-nc`: the last group says why nothing can change.
    let (touch_note, cycle_note) = match (link_is_connected(s), cycle.is_some()) {
        (true, _) => (touch_note, cycle_note),
        (false, true) => (None, Some(OFF_NOTE)),
        (false, false) => (Some(OFF_NOTE), None),
    };
    Some(TouchPage {
        touch,
        touch_note,
        cycle,
        cycle_note,
    })
}

/// The More row's line (`stSub`): the earbuds' functions, or for a model without them the cycle,
/// or the line of a group that cannot be drawn. `None` for a device without the page.
pub fn row_sub(s: &DeviceSnapshot, now: &Now) -> Option<String> {
    let controls = controls_of(s)?;
    let lower =
        |f: TouchFunction| function_label(f).map_or("unrecognised".to_owned(), str::to_lowercase);
    let line = if has_touch(&controls) {
        match no_value(s, &s.touch_functions, now) {
            Some(NoValue::Reading) => READING.to_owned(),
            Some(NoValue::Dash(line)) => line,
            None => match &s.touch_functions {
                Reading::Value { value, .. } => {
                    let shown = value.shown();
                    format!(
                        "Left {} \u{b7} right {}",
                        lower(shown.left),
                        lower(shown.right)
                    )
                }
                Reading::Unsupported { .. } | Reading::Error(_) => NOT_ON_MODEL.to_owned(),
            },
        }
    } else {
        match no_value(s, &s.nc_cycle, now) {
            Some(NoValue::Reading) => READING.to_owned(),
            Some(NoValue::Dash(line)) => line,
            None => match &s.nc_cycle {
                Reading::Value { value, .. } => cycle_label(*value.shown())
                    .unwrap_or("Unrecognised")
                    .to_owned(),
                Reading::Unsupported { .. } | Reading::Error(_) => NOT_ON_MODEL.to_owned(),
            },
        }
    };
    Some(line)
}

#[cfg(test)]
mod tests;
