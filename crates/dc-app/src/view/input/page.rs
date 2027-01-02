//! The settings part of the page of a mouse or keyboard, as plain data.

use dc_api::input_devices::{
    Colour, Dpi, InputField, InputSetting, InputSettings, InputSnapshot, InputState, KeyLight,
    KeySystems, KeyWrite, LampShows, LiftOff, Light, LightEffect, LightZone, Limits, LitWhile,
    LockKey, More, MoreForm, Offer, SensitivityCurve, SensorMode, WheelMode, rotations,
};
use dc_api::peripherals::Kind;
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Freshness, ReadError, Reading, WriteState};

use super::keys::{self, DEPTH_TITLE, JOBS_ROW, keys_title};
use super::rows::{
    self, ColourRow, DpiRow, InputRow, Resolutions, StageColoursRow, StagesRow, Swatch, WHITE,
    ZoneLights,
};
use super::{Ask, ReadEnd, name, settings_read, word};
use crate::route::InputSub;
use crate::view::galaxy::WriteLine;
use crate::view::headset::Banner;
use crate::view::kit::{
    Choice, Opt, Range, Row, SETTINGS_GROUP, Slider, Switch, Value, on_off, read_error_words,
    sentence,
};
use crate::view::time::{Now, day_time};

/// The most places a slider has here; the widget counts them in an `i8`.
const PLACES: u16 = 100;

/// The settings part of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputPage {
    /// One banner in place of the settings: it cannot be controlled, or its settings were not read.
    Notice(Banner),
    /// They are being read. Which there are, or what they are, is not known yet, so none is named.
    Loading {
        /// The title over the empty rows.
        title: String,
        /// The line under them.
        note: String,
    },
    /// It uses a profile whose settings were not read yet: nothing of the profile before is shown.
    Profile {
        /// The profiles.
        group: InputGroup,
        /// What stands in place of the settings: [`Self::Loading`], [`Self::Notice`] or [`Self::Nothing`].
        rest: Box<InputPage>,
    },
    /// Nothing: the banner of the page says why.
    Nothing,
    /// The groups.
    Groups {
        /// In the page's order; none is empty.
        groups: Vec<InputGroup>,
        /// The footnote under the last group.
        footnote: String,
    },
}

impl InputPage {
    /// The footnote under the last group.
    #[must_use]
    pub fn footnote(&self) -> Option<&str> {
        match self {
            Self::Groups { footnote, .. } => Some(footnote),
            Self::Profile { rest, .. } => rest.footnote(),
            Self::Notice(_) | Self::Loading { .. } | Self::Nothing => None,
        }
    }
}

/// How the reading of what the keys do stands.
#[derive(Debug, Clone, Copy)]
pub enum KeysRead<'a> {
    /// The first one is on its way.
    Reading,
    /// How the last one ended, once one did.
    Ended(ReadEnd<'a>),
}

/// One titled card of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputGroup {
    /// The title over the card.
    pub title: &'static str,
    /// The rows.
    pub rows: Vec<InputRow>,
    /// The footnote under this card, if it has its own.
    pub note: Option<&'static str>,
}

/// The settings part of the page of `s`. `read` and `keys_read` are how the last readings of its settings and of its
/// keys ended.
#[must_use]
pub fn page(
    s: &InputSnapshot,
    (read, keys_read): (ReadEnd<'_>, KeysRead<'_>),
    ask: Ask<'_>,
    now: &Now,
) -> InputPage {
    let it = word(s);
    if s.state == InputState::NoAccess && s.settings.as_ref().is_none_or(|s| s.offers.is_empty()) {
        return super::access::instead(s).unwrap_or(InputPage::Nothing);
    }
    if super::no_settings(s, read) {
        return only_keys(s, keys_read, now);
    }
    let Some(settings) = &s.settings else {
        return without_settings(s, read);
    };
    let on = s.state == InputState::On;
    let old = !on || settings.values.values().any(is_old);
    let pending = |r: &Reading<WriteState<InputSetting>>| {
        matches!(r.value(), Some(WriteState::Pending { .. }))
    };
    let key_waits = s.keys.as_ref().and_then(|k| k.change.as_ref());
    let waits = matches!(ask, Ask::Waiting(_) | Ask::Busy)
        || matches!(key_waits, Some(KeyWrite::Pending { .. }))
        || settings.values.values().any(pending);
    let rows = Rows {
        settings,
        open: open_rows(s, keys_read),
        follow_row: follow_row(s),
        ask,
        name: name(s),
        word: it,
        by_cable_only: by_cable_only(s),
        on,
        enabled: !old && !waits,
    };
    if let Some(number) = unread_profile(settings) {
        let mut rest = without_settings(s, read);
        if let InputPage::Loading { title, note } = &mut rest {
            *title = format!("Settings of profile {number}");
            "Reading\u{2026}".clone_into(note);
        }
        return InputPage::Profile {
            group: rows.profiles(),
            rest: Box::new(rest),
        };
    }
    let note = off_note(s);
    InputPage::Groups {
        groups: rows.groups(),
        footnote: match settings_read(s) {
            Some(at) if old => format!("Values from {}. {note}", day_time(at, now)),
            Some(_) | None if old => note,
            Some(_) | None => {
                let all = format!("Every setting shows what the {it} last confirmed.");
                let all = with(all, s.settings_not_tried());
                let all = with(all, settings.left_out.map(str::to_owned));
                with(all, s.through_helper().map(str::to_owned))
            }
        },
    }
}

/// When a device that does not store a change forgets it. One without a battery is on as long as it is plugged in.
pub(super) fn loses_power(s: &InputSnapshot) -> &'static str {
    if by_cable_only(s) {
        "is unplugged"
    } else {
        "is switched off"
    }
}

fn by_cable_only(s: &InputSnapshot) -> bool {
    s.by_cable && s.peripheral.batteries.is_empty()
}

/// A footnote, and after it that nobody has tried something.
pub(super) fn with(footnote: String, not_tried: Option<String>) -> String {
    match not_tried {
        Some(more) => format!("{footnote} {more}"),
        None => footnote,
    }
}

/// The profile in use, counted from 1, when it is all that is known: the others are to be read.
pub(super) fn unread_profile(settings: &InputSettings) -> Option<u16> {
    let all = &settings.values;
    let mut others = all.iter().filter(|(f, _)| **f != InputField::Profile);
    let unread = |(_, r): (_, &Reading<_>)| matches!(r, Reading::Error(ReadError::NotReadYet));
    if all.len() < 2 || !others.all(unread) {
        return None;
    }
    profile_in_use(settings)
}

/// Whether nothing but the profile is known of its settings, since that was chosen.
#[must_use]
pub fn profile_is_unread(s: &InputSnapshot) -> bool {
    s.settings
        .as_ref()
        .is_some_and(|s| unread_profile(s).is_some())
}

/// The profile in use, counted from 1.
fn profile_in_use(settings: &InputSettings) -> Option<u16> {
    let used = settings.values.get(&InputField::Profile)?.value()?.shown();
    let InputSetting::Profile(number) = used else {
        return None;
    };
    Some(u16::from(*number).saturating_add(1))
}

/// Whether the buttons of `s` can be given to actions while the app runs: a Logitech mouse that is on.
#[must_use]
pub fn has_app_buttons(s: &InputSnapshot) -> bool {
    is_app_mouse(s) && s.state == InputState::On
}

/// Whether `s` is a Logitech mouse, which has a page of its buttons also while it is away.
#[must_use]
pub fn is_app_mouse(s: &InputSnapshot) -> bool {
    s.ids.0 == 0x046D && s.peripheral.kind == Kind::Mouse
}

/// The row to the page of the lights that follow, in the Lighting group of a device that can.
fn follow_row(s: &InputSnapshot) -> Vec<InputRow> {
    let can = dc_api::live_lights::can_follow(s);
    can.then(|| InputRow::Open {
        title: crate::screens::live_lights::HEAD.to_owned(),
        sub: crate::screens::live_lights::ROW_SUB.to_owned(),
        page: InputSub::FollowLights,
    })
    .into_iter()
    .collect()
}

/// The rows that lead to the pages about keys.
fn open_rows(s: &InputSnapshot, read: KeysRead<'_>) -> Vec<InputRow> {
    let row = |title: &str, sub, page| InputRow::Open {
        title: title.to_owned(),
        sub,
        page,
    };
    let sub = match read {
        KeysRead::Reading => s.keys.is_none().then(|| "Reading\u{2026}".to_owned()),
        KeysRead::Ended(_) => None,
    };
    let end = match read {
        KeysRead::Reading => None,
        KeysRead::Ended(end) => end,
    };
    let sub = sub.or_else(|| keys::keys_sub(s, end));
    let keys = sub.map(|sub| row(keys_title(s), sub, InputSub::Keys));
    let depths = keys::depths_sub(s).map(|sub| row(DEPTH_TITLE, sub, InputSub::Depth));
    let jobs = keys::jobs_sub(s).map(|sub| row(JOBS_ROW, sub, InputSub::Jobs));
    let macros = super::macros::row_sub(s).filter(|_| keys.is_some());
    let macros = macros.map(|sub| row(super::macros::HEAD, sub, InputSub::Macros));
    let buttons = has_app_buttons(s).then(|| {
        let sub = "What a button does while Device Center runs".to_owned();
        // A mouse with stored buttons has a row "Buttons" already.
        let title = if keys.is_some() {
            crate::screens::mouse_buttons::HEAD
        } else {
            "Buttons"
        };
        row(title, sub, InputSub::AppButtons)
    });
    keys.into_iter()
        .chain(buttons)
        .chain(macros)
        .chain(depths)
        .chain(jobs)
        .collect()
}

/// The page of one without known settings: what its keys do, when that is known.
fn only_keys(s: &InputSnapshot, read: KeysRead<'_>, now: &Now) -> InputPage {
    let it = word(s);
    match (&s.keys, read) {
        (Some(keys), _) => InputPage::Groups {
            groups: vec![InputGroup {
                title: "Keys",
                rows: open_rows(s, read),
                note: None,
            }],
            footnote: if s.state != InputState::On {
                format!("{}{}", keys::from_words(&keys.map, now), off_note(s))
            } else if dc_api::input_devices::has_screen(s) {
                String::new()
            } else {
                format!("Device Center knows no other settings of this {it} yet.")
            },
        },
        // It is asked right now, and it takes a moment.
        (None, KeysRead::Reading) if it == "keyboard" => InputPage::Loading {
            title: "Keys".to_owned(),
            note: format!("Waiting for the {it} to say what its keys do."),
        },
        (None, KeysRead::Ended(_))
            if s.state == InputState::On && dc_api::input_devices::has_screen(s) =>
        {
            InputPage::Nothing
        }
        (None, KeysRead::Reading | KeysRead::Ended(_)) => not_yet(s),
    }
}

/// Device Center knows no settings of this model.
fn not_yet(s: &InputSnapshot) -> InputPage {
    let it = word(s);
    let why = if super::battery_view(s).is_some_and(|b| b.percent.is_some() || b.word.is_some()) {
        "Device Center reads its battery. It"
    } else {
        "Device Center"
    };
    InputPage::Notice(Banner {
        warn: false,
        title: format!("This {it} can't be controlled yet."),
        text: format!(
            "{why} does not know a safe way to change its settings, so none are shown. The {it} \
                 works as usual."
        ),
    })
}

/// The page of one whose settings are not known: they are being read, could not be, or it is away.
fn without_settings(s: &InputSnapshot, read: ReadEnd<'_>) -> InputPage {
    let it = word(s);
    match (&s.state, read) {
        (InputState::On, Some(Err(error))) => InputPage::Notice(Banner {
            warn: true,
            title: format!("Device Center could not read the settings of this {it}."),
            text: format!(
                "{} It is tried again every minute.",
                sentence(&error.to_string())
            ),
        }),
        (InputState::On | InputState::NotReadYet, _) => InputPage::Loading {
            title: SETTINGS_GROUP.to_owned(),
            note: format!("Waiting for the {it} to say which settings it has."),
        },
        (
            InputState::Off
            | InputState::NoAnswer
            | InputState::NoAccess
            | InputState::Unplugged
            | InputState::Failed(_),
            _,
        ) => InputPage::Nothing,
    }
}

fn is_old(r: &Reading<WriteState<InputSetting>>) -> bool {
    match r {
        Reading::Value { freshness, .. } => match freshness {
            Freshness::Stale { .. } => true,
            Freshness::Live { .. } | Freshness::Snapshot { .. } => false,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => false,
    }
}

/// Why nothing can be changed while its values are old.
pub(super) fn off_note(s: &InputSnapshot) -> String {
    let it = word(s);
    match &s.state {
        InputState::Unplugged if s.by_bluetooth => {
            format!("Changes are off until the {it} is connected.")
        }
        InputState::Unplugged if !s.by_cable => {
            "Changes are off until the receiver is plugged in.".to_owned()
        }
        InputState::Unplugged => format!("Changes are off until the {it} is plugged in."),
        InputState::NoAccess => {
            format!("Changes are off until Device Center can open the {it}.")
        }
        InputState::NotReadYet
        | InputState::On
        | InputState::Off
        | InputState::NoAnswer
        | InputState::Failed(_) => format!("Changes are off until the {it} answers."),
    }
}

/// How a setting stands: the value shown, the one that waits, and the line under it.
struct Stand {
    shown: Option<InputSetting>,
    waits: Option<InputSetting>,
    line: WriteLine,
    retry: Option<InputSetting>,
}

/// What the line under a control names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    /// Neither what waits nor what failed: the control marks it.
    Nothing,
    /// What waits, which a slider does not mark.
    Waiting,
    /// Both.
    All,
}

/// What a row needs to know of the whole page.
struct Rows<'a> {
    settings: &'a InputSettings,
    /// What leads to the pages about keys.
    open: Vec<InputRow>,
    /// The row to the lights that follow, for a device whose light can.
    follow_row: Vec<InputRow>,
    ask: Ask<'a>,
    name: String,
    word: &'static str,
    /// It has no battery.
    by_cable_only: bool,
    on: bool,
    /// It is on, its values are current and nothing waits.
    enabled: bool,
}

/// Under the switches of the sensor.
const STRAIGHT_LINES: &str =
    "Makes an almost straight movement straight. Good for drawing lines, less so for aiming.";
const MOTION_SYNC: &str =
    "Reads the sensor in step with the reports to the computer, so the pointer moves more evenly.";
/// The rows of the keys or buttons. Not their layout options: those are bits whose meaning differs from model to model.
const KEYS: [InputField; 16] = [
    InputField::Debounce,
    InputField::FnKeysFirst,
    InputField::KeySystem,
    InputField::ArrowSwap,
    InputField::RapidAllTheWay,
    InputField::Haptics,
    InputField::CrownSmooth,
    InputField::ScreenBrightness,
    InputField::More(More::Dial),
    InputField::More(More::TunedPresses),
    InputField::KeyOff(LockKey::CapsLock),
    InputField::KeyOff(LockKey::NumLock),
    InputField::KeyOff(LockKey::ScrollLock),
    InputField::KeyOff(LockKey::Insert),
    InputField::KeyOff(LockKey::Windows),
    InputField::Layers,
];
const DEBOUNCE_MOUSE: &str = "How long a button must be quiet before it counts again. Too short, and one press \
                 can click twice.";
const DEBOUNCE_KEYS: &str = "How long a key must be quiet before it counts again. Too short, and one press can \
                 type twice.";
const ROTATION_UNSURE: &str = "Turns the way the pointer goes, for a hand that holds the mouse at an angle. No source says to which side + turns, so try a small angle first.";
const SENSOR_MODE: &str =
    "How hard the sensor works. The names are the maker's. A faster one can use more battery.";
const PERFORMANCE: &str = "Reacts as fast as it can and uses more battery. Off saves the battery.";
const WHEEL_STAGE: &str = "How the wheel feels when it turns. Which feel a number has, and how many there are, is set in the maker's app: a higher number may do nothing.";
const SCROLL_REVERSED: &str =
    "A page moves the other way when the wheel turns. Your system can have a setting for it, too.";
const KEY_LIGHT: &str = "Automatic follows the light around the keyboard. A level stays until you choose something else.";
const POINTER_SPEED: &str =
    "How far the pointer goes when your hand moves. 100% is the usual speed.";
const FN_KEYS: &str = "Off: these keys do what is printed beside F1 to F12, and Fn makes them F1 to F12. On: the other \
                 way round.";
const ALL_THE_WAY: &str = "A key with rapid trigger goes on with it until you let it go all the way. Off: only below its depth.";
/// The second of two colours, before one is chosen.
const SECOND: Colour = Colour {
    r: 0x2F,
    g: 0x6B,
    b: 0xFF,
};
const ROTATION: &str =
    "Turns the way the pointer goes, for a hand that holds the mouse at an angle";
const DYNAMIC: &str = "The pointer goes further when you move the mouse faster";
const LAMPS: &str = "What the small light on the receiver tells you";
const RIPPLE_CONTROL: &str =
    "Smooths small trembling of the pointer at a high DPI. The pointer can follow a little later.";
/// Under "Shift DPI".
const DPI_SHIFT: &str = "The DPI while a button with \u{201c}Shift DPI while held\u{201d} is held";
/// The rows about the resolution, in their order.
const RESOLUTION: [InputField; 7] = [
    InputField::Dpi,
    InputField::DpiStages,
    InputField::DpiActive,
    InputField::StageColours,
    InputField::DpiShift,
    InputField::DpiStart,
    InputField::LiftOff,
];
/// The rows of a mouse whose sensor can be turned, in their order.
const TURNED: [InputField; 3] = [
    InputField::Rotation,
    InputField::DynamicSensitivity,
    InputField::SensitivityCurve,
];
/// The rows about the wheel, in their order.
const WHEEL: [InputField; 8] = [
    InputField::Wheel,
    InputField::WheelStage,
    InputField::WheelRelease,
    InputField::WheelForce,
    InputField::SmartReel,
    InputField::WheelAcceleration,
    InputField::ScrollReversed,
    InputField::ThumbWheelReversed,
];

/// The rows about the connection and the battery, in their order.
const CONNECTION: [InputField; 7] = [
    InputField::PollingRate,
    InputField::More(More::LongRange),
    InputField::PerformanceMode,
    InputField::SleepAfter,
    InputField::More(More::DimOnBattery),
    InputField::ReceiverLamp,
    InputField::ReceiverLamps,
];

fn is_dpi(field: InputField) -> bool {
    matches!(
        field,
        InputField::Dpi
            | InputField::DpiStages
            | InputField::StageColours
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::DpiActive
            | InputField::LiftOff
    )
}

fn is_light(field: InputField) -> bool {
    matches!(
        field,
        InputField::Light(_)
            | InputField::Brightness(_)
            | InputField::KeyLight
            | InputField::KeysLit
            | InputField::LitFor(_)
    )
}

/// One option or place of a control: its value and its label.
type Option_ = (InputSetting, String);

impl Rows<'_> {
    fn offer(&self, field: InputField) -> Option<&Offer> {
        self.settings.offers.iter().find(|o| o.field == field)
    }

    fn has(&self, field: InputField) -> bool {
        self.offer(field).is_some()
    }

    /// Whether the device can forget a change of one of these settings.
    fn forgets(&self, of: fn(InputField) -> bool) -> bool {
        let mut offers = self.settings.offers.iter();
        offers.any(|o| of(o.field) && o.read_only.is_none() && !o.kept)
    }

    /// A mouse with more settings about how it moves has them together; elsewhere the height is among the DPI rows.
    fn resolution_and_movement(&self) -> (Vec<InputRow>, Vec<InputRow>) {
        let all = |fields: &[InputField]| -> Vec<InputRow> {
            fields.iter().flat_map(|f| self.rows(*f)).collect()
        };
        if !self.has(InputField::StraightLines) {
            return (all(&RESOLUTION), all(&TURNED));
        }
        let height = InputField::LiftOff;
        let dpi: Vec<InputField> = RESOLUTION.into_iter().filter(|f| *f != height).collect();
        let movement = [
            height,
            InputField::StraightLines,
            InputField::MotionSync,
            InputField::RippleControl,
        ];
        let last = all(&[InputField::SensorMode]);
        (all(&dpi), [all(&movement), all(&TURNED), last].concat())
    }

    fn groups(&self) -> Vec<InputGroup> {
        let keyboard = self.word == "keyboard";
        let all = |fields: &[InputField]| -> Vec<InputRow> {
            fields.iter().flat_map(|f| self.rows(*f)).collect()
        };
        let sleep: Vec<InputField> = self
            .settings
            .offers
            .iter()
            .map(|o| o.field)
            .filter(|f| matches!(f, InputField::Sleep(_)))
            .collect();
        let connection = match (
            self.has(InputField::PollingRate),
            self.has(InputField::SleepAfter) || self.has(InputField::PerformanceMode),
        ) {
            (true, true) => "Connection and power",
            (true, false) => "Connection",
            (false, _) => "Power",
        };
        let keys = if keyboard { "Keys" } else { "Buttons" };
        let lost = |of: fn(InputField) -> bool| {
            // Of a mouse it was seen; of a keyboard nobody showed that it stays.
            self.forgets(of)
                .then_some(if self.by_cable_only && keyboard {
                    "A change here can be lost when it is unplugged."
                } else if self.by_cable_only {
                    "A change here is lost when it is unplugged."
                } else {
                    "A change here can be lost when it is switched off."
                })
        };
        let (resolution, movement) = self.resolution_and_movement();
        let groups = [
            ("Pointer", all(&[InputField::PointerSpeed]), None),
            (
                "DPI",
                resolution,
                self.forgets(is_dpi).then_some(if self.by_cable_only {
                    "A change of the DPI is lost when this mouse is unplugged."
                } else {
                    "A change of the DPI can be lost when this mouse is switched off."
                }),
            ),
            (
                keys,
                [self.open.clone(), all(&KEYS)].concat(),
                lost(|f| {
                    matches!(
                        f,
                        InputField::Debounce
                            | InputField::KeyOff(_)
                            | InputField::RapidAllTheWay
                            | InputField::ScreenBrightness
                            | InputField::More(_)
                    )
                }),
            ),
            ("Movement", movement, None),
            (
                "Wheel",
                all(&WHEEL),
                lost(|f| f == InputField::ScrollReversed),
            ),
            ("Lighting", self.lighting(), lost(is_light)),
            ("Sleep", all(&sleep), Some("In minutes without use.")),
            (
                connection,
                all(&CONNECTION),
                lost(|f| matches!(f, InputField::PollingRate | InputField::SleepAfter)),
            ),
        ];
        let group = |(title, rows, note): (&'static str, Vec<InputRow>, _)| {
            (!rows.is_empty()).then_some(InputGroup { title, rows, note })
        };
        let profiles = self.profiles();
        let profiles = (!profiles.rows.is_empty()).then_some(profiles);
        let others = groups.into_iter().filter_map(group);
        profiles.into_iter().chain(others).collect()
    }

    // ---- The profile

    /// The group of the profile; without a row when the device does not offer it.
    fn profiles(&self) -> InputGroup {
        let mut rows = self.rows(InputField::Profile);
        let can = matches!(rows.first(), Some(InputRow::Profiles(..)));
        rows.extend(self.rows(InputField::OnboardProfiles));
        // Where a Logitech mouse has that button, and whether it has one, differs by model.
        let note = if self.name.starts_with("Logitech ") {
            "A button of the mouse can change it too."
        } else {
            "The button under the mouse changes it too."
        };
        InputGroup {
            title: "Profile",
            rows,
            note: can.then_some(note),
        }
    }

    /// The profile `number` of a mouse, counted from 1, with its light.
    fn profile_label(&self, number: u16) -> (String, Option<Colour>) {
        // Counted from 0 there.
        let index = u8::try_from(number.saturating_sub(1)).ok();
        let light = index.and_then(|n| self.settings.profile_lights.get(&n).copied());
        (
            rows::profile_label(number, light),
            light.and_then(rows::named),
        )
    }

    /// The profiles of a mouse. A keyboard has only their numbers.
    fn mouse_profiles(&self, limits: &Limits, title: String) -> Option<InputRow> {
        let Limits::Choices(all) = limits else {
            return None;
        };
        let of = |value: &u16| {
            let setting = of_number(InputField::Profile, *value)?;
            let (label, colour) = self.profile_label(value.saturating_add(1));
            Some(((setting, label), colour))
        };
        let (options, colours) = all.iter().filter_map(of).unzip();
        let choice = self.choices(InputField::Profile, title, options);
        Some(InputRow::Profiles(choice, colours))
    }

    fn lift_off_sub(&self) -> &'static str {
        if self.has(InputField::StraightLines) {
            "How high the mouse can be lifted before the pointer stops. Low suits a hard mat."
        } else {
            "How far above the pad the mouse still follows, for all its DPI stages"
        }
    }

    /// The line under the title: what a setting is for.
    fn sub(&self, field: InputField) -> Option<String> {
        let text = match field {
            InputField::PollingRate => {
                return Some(format!(
                    "How often the {} reports to the computer, in times a second",
                    self.word
                ));
            }
            InputField::SleepAfter if self.word == "mouse" => {
                "Saves the battery. A touch wakes it."
            }
            InputField::SleepAfter => "Saves the battery. A key wakes it.",
            InputField::Debounce if self.word == "mouse" => DEBOUNCE_MOUSE,
            InputField::Debounce => DEBOUNCE_KEYS,
            InputField::DpiShift => DPI_SHIFT,
            InputField::DpiStart => "The stage the mouse begins with when it is switched on",
            InputField::DpiActive => "Choose which DPI stage hardware profile 1 uses",
            InputField::LiftOff => self.lift_off_sub(),
            InputField::SmartReel => "A fast turn frees the wheel until it stops",
            InputField::WheelAcceleration => "A fast turn scrolls further",
            InputField::StraightLines => STRAIGHT_LINES,
            InputField::MotionSync => MOTION_SYNC,
            InputField::RippleControl => RIPPLE_CONTROL,
            InputField::SensorMode => SENSOR_MODE,
            InputField::WheelRelease => {
                "How fast it must be. The wheel then turns freely until it stops."
            }
            InputField::WheelForce => "How strongly the wheel holds between its steps",
            InputField::KeysLit => {
                "Off: the keys stay dark, and the light keys of the keyboard do nothing."
            }
            InputField::PerformanceMode => PERFORMANCE,
            InputField::WheelStage => WHEEL_STAGE,
            InputField::ScrollReversed => SCROLL_REVERSED,
            InputField::KeyLight => KEY_LIGHT,
            InputField::ThumbWheelReversed => "The same for the wheel at the thumb",
            InputField::PointerSpeed => POINTER_SPEED,
            InputField::FnKeysFirst => FN_KEYS,
            InputField::KeyOff(_) => "On: the key does nothing.",
            InputField::KeySystem => {
                "Some keys do something else on each system. Choose the one of this computer."
            }
            InputField::LitFor(LitWhile::HandsAway | LitWhile::HandsNear) => {
                "Counts from the last key you press"
            }
            InputField::LitFor(LitWhile::Charging) => "Counts from the last key, while it charges",
            InputField::Haptics => "How strongly the mouse shakes when it tells you something.",
            InputField::RapidAllTheWay => ALL_THE_WAY,
            InputField::Rotation if self.is_unsure_of_the_side() => ROTATION_UNSURE,
            InputField::Rotation => ROTATION,
            InputField::DynamicSensitivity => DYNAMIC,
            InputField::SensitivityCurve => "Counts only while dynamic sensitivity is on",
            InputField::ReceiverLamp | InputField::ReceiverLamps => LAMPS,
            InputField::ScreenBrightness => "The small screen of the keyboard. At 0% it is dark.",
            InputField::More(more) => more.about(),
            InputField::CrownSmooth => "Off: it turns in steps",
            InputField::ArrowSwap => "Each does what the other did",
            InputField::Profile if self.word == "mouse" => {
                "Each profile has its own settings, such as DPI and lights. This page shows the \
                 one in use."
            }
            InputField::Profile => {
                return Some(format!(
                    "The {} keeps its settings per profile. This page shows the one in use.",
                    self.word
                ));
            }
            InputField::OnboardProfiles => {
                return Some(self.onboard_sub());
            }
            InputField::Layers => "How many sets of keys it can switch between",
            InputField::LayoutOptions
            | InputField::Dpi
            | InputField::DpiStages
            | InputField::StageColours
            | InputField::Sleep(_)
            | InputField::Wheel
            | InputField::Light(_)
            | InputField::Brightness(_) => return None,
        };
        Some(text.to_owned())
    }

    fn onboard_sub(&self) -> String {
        match self.shown(InputField::OnboardProfiles) {
            Some(InputSetting::OnboardProfiles(false)) => format!(
                "Off: what is chosen here counts, until the {0} is switched off. The buttons of the {0} that \
                         change its DPI or profile do nothing meanwhile. Switch this on to go back.",
                self.word
            ),
            _ => format!(
                "The {0} uses the profile of its factory. Switch this off to change the DPI and the polling \
                         rate here. Until the {0} is switched off, its buttons for DPI and profile then do nothing.",
                self.word
            ),
        }
    }

    /// A choice of those in `all` that the device takes.
    fn one_of(&self, offer: &Offer, title: String, all: &[InputSetting]) -> InputRow {
        let all = all.iter().filter(|s| offer.takes(s));
        let all = all.map(|s| (s.clone(), rows::words(s)));
        self.choice(offer.field, title, all.collect())
    }

    /// The rows of a setting the device offers; none of one it does not.
    fn rows(&self, field: InputField) -> Vec<InputRow> {
        let Some(offer) = self.offer(field) else {
            return Vec::new();
        };
        let title = rows::title(field);
        if let Some(row) = self.only_shown(offer, &title) {
            return vec![row];
        }
        vec![match field {
            InputField::Dpi => self.dpi(offer),
            InputField::DpiStages => self.stages(offer),
            InputField::StageColours => self.stage_colours(),
            InputField::DpiShift => self.step(offer, title, InputSetting::DpiShift),
            InputField::DpiStart => self.step(offer, title, InputSetting::DpiStart),
            InputField::DpiActive => self.step(offer, title, InputSetting::DpiActive),
            InputField::LiftOff if offer.limits == Limits::Fixed => {
                let all = [LiftOff::Low, LiftOff::Medium, LiftOff::High];
                self.one_of(offer, title, &all.map(InputSetting::LiftOff))
            }
            InputField::Wheel => self.wheel(offer, title),
            InputField::Rotation => self.rotation(offer, title),
            InputField::DynamicSensitivity => {
                self.switch(field, title, InputSetting::DynamicSensitivity)
            }
            InputField::SensitivityCurve => {
                let all = SensitivityCurve::ALL.map(InputSetting::SensitivityCurve);
                self.one_of(offer, title, &all)
            }
            InputField::ReceiverLamps => return self.lamps(offer),
            InputField::More(more) if more.form() == MoreForm::Switch => {
                self.switch(field, title, |on| InputSetting::More(more, u16::from(on)))
            }
            InputField::CrownSmooth => self.switch(field, title, InputSetting::CrownSmooth),
            InputField::SmartReel => self.switch(field, title, InputSetting::SmartReel),
            InputField::WheelAcceleration => {
                self.switch(field, title, InputSetting::WheelAcceleration)
            }
            InputField::StraightLines => self.switch(field, title, InputSetting::StraightLines),
            InputField::MotionSync => self.switch(field, title, InputSetting::MotionSync),
            InputField::RippleControl => self.switch(field, title, InputSetting::RippleControl),
            InputField::ArrowSwap => self.switch(field, title, InputSetting::ArrowSwap),
            InputField::WheelRelease => self.release(offer, title),
            InputField::KeysLit => self.switch(field, title, InputSetting::KeysLit),
            InputField::PerformanceMode => self.switch(field, title, InputSetting::PerformanceMode),
            InputField::ScrollReversed => self.switch(field, title, InputSetting::ScrollReversed),
            InputField::ThumbWheelReversed => {
                self.switch(field, title, InputSetting::ThumbWheelReversed)
            }
            InputField::FnKeysFirst => self.switch(field, title, InputSetting::FnKeysFirst),
            InputField::KeyOff(key) => {
                let on = |on| InputSetting::KeyOff(key, on);
                self.switch(field, title, on)
            }
            InputField::RapidAllTheWay => self.switch(field, title, InputSetting::RapidAllTheWay),
            InputField::OnboardProfiles => self.switch(field, title, InputSetting::OnboardProfiles),
            InputField::Profile if self.word == "mouse" => self
                .mouse_profiles(&offer.limits, title.clone())
                .unwrap_or_else(|| self.number(offer, title)),
            InputField::PollingRate
            | InputField::LitFor(_)
            | InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::Debounce
            | InputField::LiftOff
            | InputField::Profile
            | InputField::Light(_)
            | InputField::Layers
            | InputField::KeySystem
            | InputField::LayoutOptions
            | InputField::PointerSpeed
            | InputField::WheelStage
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::KeyLight
            | InputField::SensorMode
            | InputField::ReceiverLamp
            | InputField::More(_)
            | InputField::ScreenBrightness
            | InputField::Brightness(_) => self.number(offer, title),
        }]
    }

    fn reading(&self, field: InputField) -> Option<&Reading<WriteState<InputSetting>>> {
        self.settings.values.get(&field)
    }

    fn shown(&self, field: InputField) -> Option<&InputSetting> {
        Some(self.reading(field)?.value()?.shown())
    }

    /// The device sent a value nobody here can name, or one that is no option: one can still be chosen.
    fn unnamed(&self, field: InputField) -> bool {
        matches!(
            self.reading(field),
            Some(Reading::Error(ReadError::InvalidValue { .. }))
        )
    }

    /// The row of a setting that has no control: one that is only read, or has no value.
    fn only_shown(&self, offer: &Offer, title: &str) -> Option<InputRow> {
        let field = offer.field;
        let value = match profile_in_use(self.settings) {
            Some(number) if field == InputField::Profile && self.word == "mouse" => {
                Some(self.profile_label(number).0)
            }
            Some(_) | None => self.shown(field).map(rows::words),
        };
        let choosable = match field {
            InputField::Wheel
            | InputField::WheelStage
            | InputField::KeyLight
            | InputField::PollingRate
            | InputField::LitFor(_)
            | InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::Debounce
            | InputField::Profile
            | InputField::Light(_) => {
                self.unnamed(field) && !matches!(offer.limits, Limits::Range { .. })
            }
            InputField::Dpi
            | InputField::DpiStages
            | InputField::StageColours
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::DpiActive
            | InputField::LiftOff
            | InputField::SmartReel
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst
            | InputField::WheelAcceleration
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorMode
            | InputField::ArrowSwap
            | InputField::OnboardProfiles
            | InputField::Layers
            | InputField::KeySystem
            | InputField::LayoutOptions
            | InputField::Brightness(_) => false,
        };
        let sub = match (&offer.read_only, &value) {
            (_, None) if offer.read_only.is_some() || !choosable => self.why(field),
            (Some(why), _) => sentence(why),
            (None, _) => return None,
        };
        Some(InputRow::Kit(Row::Value(Value {
            title: title.to_owned(),
            sub: Some(sub),
            value,
        })))
    }

    /// Why a setting has no value.
    fn why(&self, field: InputField) -> String {
        match self.reading(field) {
            Some(Reading::Error(error)) if self.on => read_error_words(&self.name, error),
            Some(Reading::Unsupported { reason }) => sentence(reason),
            Some(Reading::Error(_) | Reading::Value { .. }) => "Not read".to_owned(),
            None => read_error_words(&self.name, &ReadError::NotReported),
        }
    }

    /// How a setting stands. What was asked for here fills in what the reading cannot say yet.
    fn stand(&self, field: InputField, names: Names) -> Stand {
        let name = &self.name;
        let state = self.reading(field).and_then(Reading::value);
        let shown = state.map(|v| v.shown().clone());
        let say = |one: &InputSetting| match &shown {
            Some(now) => rows::difference(one, now),
            None => rows::words(one),
        };
        let waits = match (state, self.ask) {
            (Some(WriteState::Pending { requested, .. }), _) => Some(requested.clone()),
            (_, Ask::Waiting(asked)) if asked.field() == field => Some(asked.clone()),
            (_, Ask::Nothing | Ask::Busy | Ask::Waiting(_) | Ask::Ended(..)) => None,
        };
        let stand = |line, retry: Option<InputSetting>| Stand {
            shown: shown.clone(),
            waits: waits.clone(),
            line,
            retry: retry.filter(|_| self.enabled),
        };
        if let Some(value) = &waits {
            let what = if names == Names::Nothing {
                String::new()
            } else {
                format!(" {}", say(value))
            };
            let text = format!("Waiting for {name} to confirm{what}\u{2026}");
            return stand(WriteLine::Waiting(text), None);
        }
        let ended = match self.ask {
            Ask::Ended(asked, answer) if asked.field() == field => Some((asked, answer)),
            Ask::Nothing | Ask::Busy | Ask::Waiting(_) | Ask::Ended(..) => None,
        };
        if let Some((_, Err(error))) = ended {
            return stand(WriteLine::Refused(refusal(error)), None);
        }
        let failed = match (state, ended) {
            (Some(WriteState::NotConfirmed { requested, .. }), _) => Some(requested),
            (None, Some((asked, Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed)))) => {
                Some(asked)
            }
            (Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None, _) => None,
        };
        let Some(requested) = failed else {
            return stand(WriteLine::None, None);
        };
        let what = if names == Names::All {
            say(requested)
        } else {
            "the change".to_owned()
        };
        let still = shown.as_ref().map_or_else(String::new, |now| {
            format!(" Still {}.", rows::difference(now, requested))
        });
        let text = format!("{name} did not confirm {what}.{still}");
        stand(WriteLine::NotConfirmed { text }, Some(requested.clone()))
    }

    /// A setting that is a number: its choices as chips, or its range as a slider.
    fn number(&self, offer: &Offer, title: String) -> InputRow {
        let field = offer.field;
        match &offer.limits {
            Limits::Choices(all) => {
                let options = all
                    .iter()
                    .filter_map(|v| of_number(field, *v))
                    .map(|s| {
                        let label = label(&s);
                        (s, label)
                    })
                    .collect();
                self.choice(field, title, options)
            }
            Limits::Range { min, max, step } => {
                let step = stride(field, (*min, *max, *step));
                let places = places((*min, *max), step);
                let range = Range::new(i32::from(*min), i32::from(*max)).step(i32::from(step));
                let targets: Vec<_> = places.filter_map(|v| of_number(field, v)).collect();
                self.slider(field, title, range, targets)
            }
            Limits::Fixed | Limits::Dpi { .. } | Limits::Light { .. } => {
                InputRow::Kit(Row::Value(Value {
                    title,
                    sub: self.sub(field),
                    value: self.shown(field).map(rows::words),
                }))
            }
        }
    }

    /// One of the DPI stages, each by its DPI.
    fn step(&self, offer: &Offer, title: String, to: fn(u8) -> InputSetting) -> InputRow {
        let stages = match self.shown(InputField::DpiStages) {
            Some(InputSetting::DpiStages(now)) => now.stages.as_slice(),
            _ => &[],
        };
        let Limits::Choices(all) = &offer.limits else {
            return self.number(offer, title);
        };
        let option = |stage: &u16| {
            let setting = to(u8::try_from(*stage).ok()?);
            let dpi = stages.get(usize::from(*stage)).map(|d| rows::dpi_words(*d));
            let label = dpi.unwrap_or_else(|| rows::words(&setting));
            Some((setting, label))
        };
        self.choice(offer.field, title, all.iter().filter_map(option).collect())
    }

    fn choice(&self, field: InputField, title: String, options: Vec<Option_>) -> InputRow {
        InputRow::Kit(Row::Choice(self.choices(field, title, options)))
    }

    fn choices(
        &self,
        field: InputField,
        title: String,
        options: Vec<Option_>,
    ) -> Choice<InputSetting> {
        let stand = self.stand(field, Names::Nothing);
        let known = options
            .iter()
            .any(|(value, _)| Some(value) == stand.shown.as_ref());
        let now = match &stand.shown {
            Some(value) => rows::words(value),
            None => format!(
                "a value Device Center could not read, sent by the {}",
                self.word
            ),
        };
        let notes = if known {
            Vec::new()
        } else {
            vec![format!("{title}: {now}. No option is selected.")]
        };
        Choice {
            title,
            sub: self.sub(field),
            options: options
                .into_iter()
                .map(|(target, label)| {
                    let on = stand.shown.as_ref() == Some(&target);
                    Opt {
                        label,
                        on,
                        pending: !on && stand.waits.as_ref() == Some(&target),
                        target,
                    }
                })
                .collect(),
            enabled: self.enabled,
            notes,
            line: stand.line,
            retry: stand.retry,
        }
    }

    fn slider(
        &self,
        field: InputField,
        title: String,
        range: Range,
        targets: Vec<InputSetting>,
    ) -> InputRow {
        let stand = self.stand(field, Names::Waiting);
        let value = stand.shown.as_ref().and_then(number_of).unwrap_or(0);
        InputRow::Kit(Row::Slider(Slider {
            title,
            sub: self.sub(field),
            value: i32::from(value),
            words: stand.shown.as_ref().map_or_else(String::new, rows::words),
            range,
            enabled: self.enabled,
            notes: Vec::new(),
            targets,
            line: stand.line,
            retry: stand.retry,
        }))
    }

    /// Of a mouse that takes less than the others no source says to which side it turns.
    fn is_unsure_of_the_side(&self) -> bool {
        let offer = self.offer(InputField::Rotation);
        offer.is_some_and(|o| o.limits != Limits::Fixed)
    }

    fn wheel(&self, offer: &Offer, title: String) -> InputRow {
        self.one_of(offer, title, &WheelMode::ALL.map(InputSetting::Wheel))
    }

    /// How far the sensor is turned, either way.
    fn rotation(&self, offer: &Offer, title: String) -> InputRow {
        let all = rotations(&offer.limits);
        let range = Range::new(i32::from(*all.start()), i32::from(*all.end()));
        let stand = self.stand(InputField::Rotation, Names::Waiting);
        let value = match stand.shown {
            Some(InputSetting::Rotation(degrees)) => i32::from(degrees),
            _ => 0,
        };
        let mut row = self.slider(
            InputField::Rotation,
            title,
            range,
            all.map(InputSetting::Rotation).collect(),
        );
        if let InputRow::Kit(Row::Slider(slider)) = &mut row {
            slider.value = value;
        }
        row
    }

    /// One row for each of the three lamps of a receiver.
    fn lamps(&self, offer: &Offer) -> Vec<InputRow> {
        let field = offer.field;
        let Some(InputSetting::ReceiverLamps(now)) = self.shown(field).cloned() else {
            return Vec::new();
        };
        let Limits::Choices(all) = &offer.limits else {
            return Vec::new();
        };
        let row = |place: usize| {
            let choices = LampShows::ALL.iter().filter(|l| all.contains(&l.number()));
            let options = choices.map(|shows| {
                let mut lamps = now;
                if let Some(lamp) = lamps.get_mut(place) {
                    *lamp = *shows;
                }
                let label = rows::lamp_name(*shows).to_owned();
                (InputSetting::ReceiverLamps(lamps), label)
            });
            let title = ["Left lamp", "Middle lamp", "Right lamp"];
            let title = title.get(place).copied().unwrap_or_default();
            let mut row =
                self.choices(field, format!("{title} of the receiver"), options.collect());
            if place != 0 {
                // What is said of a change is of all three, and is said once.
                (row.sub, row.line, row.retry) = (None, WriteLine::None, None);
            }
            InputRow::Kit(Row::Choice(row))
        };
        (0..now.len()).map(row).collect()
    }

    /// The turn that frees the wheel: one place of the slider for each speed, and "never" at its end.
    fn release(&self, offer: &Offer, title: String) -> InputRow {
        let field = offer.field;
        let Limits::Choices(all) = &offer.limits else {
            return self.number(offer, title);
        };
        let targets: Vec<_> = all.iter().filter_map(|v| of_number(field, *v)).collect();
        let stand = self.stand(field, Names::Waiting);
        // The place of the highest speed that is not above the one now, which can lie between two places.
        let speed = stand.shown.as_ref().and_then(number_of).unwrap_or(0);
        let place = all.iter().filter(|v| **v <= speed).count();
        let of = |n: usize| i32::try_from(n.saturating_sub(1)).unwrap_or(0);
        InputRow::Kit(Row::Slider(Slider {
            title,
            sub: self.sub(field),
            value: of(place),
            words: stand.shown.as_ref().map_or_else(String::new, rows::words),
            range: Range::new(0, of(targets.len())),
            enabled: self.enabled,
            notes: Vec::new(),
            targets,
            line: stand.line,
            retry: stand.retry,
        }))
    }

    fn switch(
        &self,
        field: InputField,
        title: String,
        to: impl Fn(bool) -> InputSetting,
    ) -> InputRow {
        let stand = self.stand(field, Names::Nothing);
        let on = stand.shown == Some(to(true));
        InputRow::Kit(Row::Switch(Switch {
            title,
            sub: self.sub(field),
            on,
            pending: stand.waits.is_some(),
            enabled: self.enabled,
            notes: Vec::new(),
            target: to(!on),
            line: stand.line,
            retry: stand.retry,
        }))
    }

    fn dpi(&self, offer: &Offer) -> InputRow {
        let stand = self.stand(InputField::Dpi, Names::All);
        let (takes, _, _) = resolutions(&offer.limits);
        let now = match stand.shown {
            Some(InputSetting::Dpi(now)) => now,
            // `only_shown` has drawn one without a value.
            _ => Dpi { x: 0, y: 0 },
        };
        InputRow::Dpi(DpiRow {
            now,
            takes,
            enabled: self.enabled,
            line: stand.line,
            retry: stand.retry,
        })
    }

    fn stages(&self, offer: &Offer) -> InputRow {
        let stand = self.stand(InputField::DpiStages, Names::All);
        let (takes, most, fewest) = resolutions(&offer.limits);
        let Some(InputSetting::DpiStages(now)) = stand.shown else {
            return InputRow::Line {
                line: stand.line,
                retry: stand.retry,
            };
        };
        let waits = match &stand.waits {
            Some(InputSetting::DpiStages(to)) if to.stages == now.stages => Some(to.active),
            _ => None,
        };
        InputRow::Stages(StagesRow {
            now,
            unmarked: self.settings.stage_unknown,
            waits,
            takes,
            most,
            // docs/input-id-audit.md: only profile 1 of these mice can have fewer. Only they offer a profile.
            always: profile_in_use(self.settings).filter(|n| {
                *n > 1 && most == 5 && self.word == "mouse" && self.has(InputField::Profile)
            }),
            fixed: fewest == most,
            enabled: self.enabled,
            line: stand.line,
            retry: stand.retry,
        })
    }

    fn stage_colours(&self) -> InputRow {
        let stand = self.stand(InputField::StageColours, Names::All);
        let Some(InputSetting::StageColours(now)) = stand.shown else {
            return InputRow::Line {
                line: stand.line,
                retry: stand.retry,
            };
        };
        let active = match self.shown(InputField::DpiStages) {
            Some(InputSetting::DpiStages(stages)) => usize::from(stages.active),
            _ => 0,
        };
        InputRow::StageColours(StageColoursRow {
            active: active.min(now.len().saturating_sub(1)),
            now,
            waits: match stand.waits {
                Some(InputSetting::StageColours(to)) => Some(to),
                _ => None,
            },
            enabled: self.enabled,
            line: stand.line,
            retry: stand.retry,
        })
    }

    // ---- The lights

    /// The lights, and the way to the page of those that follow.
    fn lighting(&self) -> Vec<InputRow> {
        [self.lights(), self.follow_row.clone()].concat()
    }

    fn lights(&self) -> Vec<InputRow> {
        let mut zones: Vec<LightZone> = Vec::new();
        for offer in &self.settings.offers {
            if let InputField::Light(zone) | InputField::Brightness(zone) = offer.field
                && !zones.contains(&zone)
            {
                zones.push(zone);
            }
        }
        // The order of the parts, whatever the order of the offers.
        zones.sort_unstable();
        let mut rows = self.rows(InputField::KeyLight);
        rows.extend(self.rows(InputField::KeysLit));
        for state in LitWhile::ALL {
            rows.extend(self.rows(InputField::LitFor(state)));
        }
        if !zones.is_empty() {
            let zones = zones.into_iter().map(|zone| self.zone(zone));
            rows.push(InputRow::Lights(zones.collect()));
        }
        rows
    }

    fn zone(&self, zone: LightZone) -> ZoneLights {
        let light = match self.shown(InputField::Light(zone)) {
            Some(InputSetting::Light(_, light)) => Some(*light),
            _ => None,
        };
        let brightness = self.shown(InputField::Brightness(zone)).map(rows::words);
        let mut rows = self.light(zone, light);
        rows.extend(self.offer(InputField::Brightness(zone)).map(|offer| {
            self.only_shown(offer, "Brightness")
                .unwrap_or_else(|| self.number(offer, "Brightness".to_owned()))
        }));
        ZoneLights {
            zone,
            name: rows::zone_name(zone),
            effect: light
                .map(|l| rows::effect_name(l.effect).to_owned())
                .or(brightness)
                .unwrap_or_else(|| "Not known".to_owned()),
            swatch: match light {
                None => Swatch::Empty,
                Some(l) => match (l.effect, l.colour) {
                    (LightEffect::Off | LightEffect::Other | LightEffect::Unknown(_), _) => {
                        Swatch::Empty
                    }
                    (_, Some(colour)) => Swatch::Colour(colour),
                    (
                        LightEffect::Spectrum
                        | LightEffect::Wave
                        | LightEffect::WaveBack
                        | LightEffect::BreathingRandom
                        | LightEffect::Starlight,
                        None,
                    ) => Swatch::All,
                    (
                        LightEffect::Static
                        | LightEffect::Breathing
                        | LightEffect::BreathingTwo
                        | LightEffect::Ripple
                        | LightEffect::Reactive,
                        None,
                    ) => Swatch::Empty,
                },
            },
            rows,
        }
    }

    /// The effect, colour and speed of a light.
    fn light(&self, zone: LightZone, now: Option<Light>) -> Vec<InputRow> {
        let field = InputField::Light(zone);
        let Some(offer) = self.offer(field) else {
            return Vec::new();
        };
        if let Some(row) = self.only_shown(offer, "Effect") {
            let colour = now.and_then(|l| l.colour).map(|c| {
                InputRow::Kit(Row::Value(Value {
                    title: "Colour".to_owned(),
                    sub: None,
                    value: Some(rows::colour_name(c)),
                }))
            });
            return std::iter::once(row).chain(colour).collect();
        }
        let Limits::Light {
            effects,
            speeds,
            timed,
            colours,
        } = &offer.limits
        else {
            return Vec::new();
        };
        let stand = self.stand(field, Names::All);
        let asked = match &stand.waits {
            Some(InputSetting::Light(_, light)) => Some(*light),
            _ => None,
        };
        let mut rows = vec![self.effects(zone, now, (effects, (*speeds, timed), *colours), asked)];
        if let Some(light) = now {
            let shows_colour = (uses_colour(light.effect) || light.colour.is_some())
                && effects.contains(&light.effect);
            if shows_colour && !colours {
                rows.push(InputRow::Kit(Row::Value(Value {
                    title: "Colour".to_owned(),
                    sub: Some(format!("It cannot be chosen on this {} yet.", self.word)),
                    value: light.colour.map(rows::colour_name),
                })));
            } else if shows_colour {
                let unsaid = format!(
                    "The {} has not said which colour is on, so none is marked.",
                    self.word
                );
                rows.push(InputRow::Colour(ColourRow {
                    light,
                    zone,
                    waits: asked
                        .and_then(|a| a.colour)
                        .filter(|c| Some(*c) != light.colour),
                    sub: light.colour.is_none().then_some(unsaid),
                    second: false,
                    enabled: self.enabled,
                }));
                if light.effect == LightEffect::BreathingTwo {
                    rows.push(InputRow::Colour(ColourRow {
                        light,
                        zone,
                        waits: asked
                            .and_then(|a| a.second)
                            .filter(|c| Some(*c) != light.second),
                        sub: None,
                        second: true,
                        enabled: self.enabled,
                    }));
                }
            }
            let has_speed = has_speed(light.effect, (*speeds, timed));
            if has_speed && effects.contains(&light.effect) {
                rows.push(self.speed(zone, light, *speeds));
            }
        }
        if stand.line != WriteLine::None {
            rows.push(InputRow::Line {
                line: stand.line,
                retry: stand.retry,
            });
        }
        rows
    }

    /// The effects a light can have. `asked` is the light a change that waits sets.
    fn effects(
        &self,
        zone: LightZone,
        now: Option<Light>,
        (effects, speeds, colours): (&[LightEffect], (u8, &[LightEffect]), bool),
        asked: Option<Light>,
    ) -> InputRow {
        let effect = now.map(|l| l.effect);
        let options = effects.iter().map(|e| Opt {
            label: rows::effect_name(*e).to_owned(),
            on: effect == Some(*e),
            pending: effect != Some(*e) && asked.is_some_and(|a| a.effect == *e),
            target: InputSetting::Light(zone, with_effect(now, *e, speeds, colours)),
        });
        let notes = match effect {
            Some(e) if effects.contains(&e) => Vec::new(),
            Some(LightEffect::Other | LightEffect::Unknown(_)) => {
                vec!["Effect: another effect. No option is selected.".to_owned()]
            }
            Some(e) => vec![format!(
                "Effect: {}. No option is selected.",
                rows::effect_name(e)
            )],
            None => vec![format!(
                "The {} has an effect Device Center does not know. No option is selected.",
                self.word
            )],
        };
        InputRow::Kit(Row::Choice(Choice {
            title: "Effect".to_owned(),
            sub: None,
            options: options.collect(),
            enabled: self.enabled,
            notes,
            line: WriteLine::None,
            retry: None,
        }))
    }

    fn speed(&self, zone: LightZone, light: Light, speeds: u8) -> InputRow {
        let title = "Speed".to_owned();
        let Some(speed) = light.speed else {
            return InputRow::Kit(Row::Value(Value {
                title,
                sub: Some(read_error_words(&self.name, &ReadError::NotReported)),
                value: None,
            }));
        };
        let at = |speed| {
            let light = Light {
                speed: Some(speed),
                ..light
            };
            InputSetting::Light(zone, light)
        };
        InputRow::Kit(Row::Slider(Slider {
            title,
            sub: None,
            value: i32::from(speed),
            words: format!("{speed} of {speeds}"),
            range: Range::new(0, i32::from(speeds)),
            enabled: self.enabled,
            notes: Vec::new(),
            targets: (0..=speeds).map(at).collect(),
            line: WriteLine::None,
            retry: None,
        }))
    }
}

/// Why a change was refused, as a sentence.
pub(super) fn refusal(error: &ApiError) -> String {
    sentence(&error.to_string())
}

fn uses_colour(effect: LightEffect) -> bool {
    match effect {
        LightEffect::Static
        | LightEffect::Breathing
        | LightEffect::BreathingTwo
        | LightEffect::Ripple
        | LightEffect::Reactive => true,
        LightEffect::Off
        | LightEffect::Spectrum
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Wave
        | LightEffect::Other
        | LightEffect::Unknown(_) => false,
    }
}

fn uses_speed(effect: LightEffect) -> bool {
    match effect {
        LightEffect::Breathing
        | LightEffect::Spectrum
        | LightEffect::Wave
        | LightEffect::BreathingTwo
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Ripple
        | LightEffect::Reactive => true,
        LightEffect::Off | LightEffect::Static | LightEffect::Other | LightEffect::Unknown(_) => {
            false
        }
    }
}

/// Whether the speed of `effect` can be chosen on a light with this highest one, and with these effects that have one.
fn has_speed(effect: LightEffect, (speeds, timed): (u8, &[LightEffect])) -> bool {
    speeds > 0 && uses_speed(effect) && (timed.is_empty() || timed.contains(&effect))
}

/// `now` with another effect: its colour and speed stay where the new effect uses them. No colour is asked for where
/// none can be chosen: the device would get nothing at all.
fn with_effect(
    now: Option<Light>,
    effect: LightEffect,
    speeds: (u8, &[LightEffect]),
    colours: bool,
) -> Light {
    let timed = has_speed(effect, speeds);
    let (speeds, _) = speeds;
    let second = now.and_then(|l| l.second).unwrap_or(SECOND);
    let speed = now.and_then(|l| l.speed).unwrap_or(speeds.div_ceil(2));
    let colour = now.and_then(|l| l.colour).unwrap_or(WHITE);
    Light {
        effect,
        colour: (colours && uses_colour(effect)).then_some(colour),
        second: (effect == LightEffect::BreathingTwo).then_some(second),
        speed: timed.then_some(speed.min(speeds)),
    }
}

/// The values a resolution takes, and the most stages.
/// The resolutions, the most of them and the fewest.
fn resolutions(limits: &Limits) -> (Resolutions, u8, u8) {
    match limits {
        Limits::Dpi {
            min,
            max,
            step,
            stages,
            fewest,
        } => (
            Resolutions {
                min: *min,
                max: *max,
                step: *step,
            },
            *stages,
            *fewest,
        ),
        Limits::Fixed | Limits::Choices(_) | Limits::Range { .. } | Limits::Light { .. } => (
            Resolutions {
                min: 0,
                max: 0,
                step: 1,
            },
            0,
            1,
        ),
    }
}

/// The setting `field` with this number; `None` for one that is no number, or out of its type's range.
fn of_number(field: InputField, value: u16) -> Option<InputSetting> {
    let small = || u8::try_from(value).ok();
    match field {
        InputField::PollingRate => Some(InputSetting::PollingRate(value)),
        InputField::SleepAfter => Some(InputSetting::SleepAfter(value)),
        InputField::Sleep(timer) => Some(InputSetting::Sleep(timer, value)),
        InputField::PointerSpeed => Some(InputSetting::PointerSpeed(value)),
        InputField::LitFor(state) => Some(InputSetting::LitFor(state, value)),
        InputField::KeySystem => Some(InputSetting::KeySystem(KeySystems(value))),
        InputField::More(more) => Some(InputSetting::More(more, value)),
        InputField::Haptics => small().map(InputSetting::Haptics),
        InputField::Debounce => small().map(InputSetting::Debounce),
        InputField::LiftOff => LiftOff::of_number(value).map(InputSetting::LiftOff),
        InputField::SensorMode => SensorMode::of_number(value).map(InputSetting::SensorMode),
        InputField::WheelRelease => small().map(InputSetting::WheelRelease),
        InputField::WheelForce => small().map(InputSetting::WheelForce),
        InputField::ScreenBrightness => small().map(InputSetting::ScreenBrightness),
        InputField::ReceiverLamp => {
            let lamp = LampShows::ALL.into_iter().find(|l| l.number() == value);
            lamp.map(InputSetting::ReceiverLamp)
        }
        InputField::WheelStage => small().map(InputSetting::WheelStage),
        InputField::KeyLight => KeyLight::of_number(value).map(InputSetting::KeyLight),
        InputField::Profile => small().map(InputSetting::Profile),
        InputField::Brightness(zone) => small().map(|v| InputSetting::Brightness(zone, v)),
        InputField::Dpi
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamps
        | InputField::CrownSmooth
        | InputField::SmartReel
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::LayoutOptions
        | InputField::Light(_) => None,
    }
}

fn number_of(setting: &InputSetting) -> Option<u16> {
    match setting {
        InputSetting::LiftOff(height) => Some(height.number()),
        InputSetting::SensorMode(mode) => Some(mode.number()),
        InputSetting::KeyLight(light) => light.number(),
        InputSetting::KeySystem(systems) => Some(systems.0),
        InputSetting::ReceiverLamp(shows) => Some(shows.number()),
        InputSetting::PollingRate(v)
        | InputSetting::PointerSpeed(v)
        | InputSetting::LitFor(_, v)
        | InputSetting::More(_, v)
        | InputSetting::SleepAfter(v)
        | InputSetting::Sleep(_, v) => Some(*v),
        InputSetting::Debounce(v)
        | InputSetting::Haptics(v)
        | InputSetting::ScreenBrightness(v)
        | InputSetting::WheelForce(v)
        | InputSetting::WheelRelease(v)
        | InputSetting::WheelStage(v)
        | InputSetting::Profile(v)
        | InputSetting::Brightness(_, v) => Some(u16::from(*v)),
        InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::StageColours(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::Rotation(_)
        | InputSetting::DynamicSensitivity(_)
        | InputSetting::SensitivityCurve(_)
        | InputSetting::ReceiverLamps(_)
        | InputSetting::CrownSmooth(_)
        | InputSetting::SmartReel(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::KeysLit(_)
        | InputSetting::KeyOff(..)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::RapidAllTheWay(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::Layers(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Light(..) => None,
    }
}

/// The label of an option whose row says the unit.
fn label(setting: &InputSetting) -> String {
    match setting {
        InputSetting::PollingRate(rate) => rate.to_string(),
        InputSetting::WheelStage(stage) => stage.to_string(),
        // The names of the maker's app.
        InputSetting::Haptics(0) => "Off".to_owned(),
        InputSetting::Haptics(25) => "Subtle".to_owned(),
        InputSetting::Haptics(45) => "Low".to_owned(),
        InputSetting::Haptics(60) => "Medium".to_owned(),
        InputSetting::Haptics(100) => "High".to_owned(),
        InputSetting::KeyLight(light) => match light {
            KeyLight::Automatic => "Automatic".to_owned(),
            KeyLight::Level(0) => "Off".to_owned(),
            KeyLight::Level(level) => level.to_string(),
            KeyLight::ByHand(_) | KeyLight::SwitchedOff => rows::words(setting),
        },
        InputSetting::Profile(p) => u16::from(*p).saturating_add(1).to_string(),
        InputSetting::SleepAfter(s) | InputSetting::LitFor(_, s) => rows::time_words(*s),
        InputSetting::Sleep(_, s) => rows::time_label(*s),
        InputSetting::WheelAcceleration(on)
        | InputSetting::SmartReel(on)
        | InputSetting::StraightLines(on)
        | InputSetting::MotionSync(on)
        | InputSetting::RippleControl(on)
        | InputSetting::ScrollReversed(on)
        | InputSetting::KeysLit(on)
        | InputSetting::KeyOff(_, on)
        | InputSetting::PerformanceMode(on)
        | InputSetting::ThumbWheelReversed(on)
        | InputSetting::RapidAllTheWay(on)
        | InputSetting::FnKeysFirst(on)
        | InputSetting::ArrowSwap(on)
        | InputSetting::OnboardProfiles(on) => on_off(*on),
        InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::StageColours(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::LiftOff(_)
        | InputSetting::SensorMode(_)
        | InputSetting::Debounce(_)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::Rotation(_)
        | InputSetting::DynamicSensitivity(_)
        | InputSetting::SensitivityCurve(_)
        | InputSetting::ReceiverLamp(_)
        | InputSetting::ReceiverLamps(_)
        | InputSetting::ScreenBrightness(_)
        | InputSetting::More(..)
        | InputSetting::CrownSmooth(_)
        | InputSetting::PointerSpeed(_)
        | InputSetting::Wheel(_)
        | InputSetting::Light(..)
        | InputSetting::Layers(_)
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Brightness(..) => rows::words(setting),
    }
}

/// The distance between two places of a slider: a multiple of the device's own step, at most [`PLACES`]
/// places, and whole minutes for a time that is many of them.
fn stride(field: InputField, (min, max, step): (u16, u16, u16)) -> u16 {
    let step = step.max(1);
    let span = max.saturating_sub(min);
    let minutes = matches!(field, InputField::SleepAfter | InputField::Sleep(_)) && span >= 600;
    let least = if minutes { 60 } else { step }.max(span.div_ceil(PLACES));
    step.saturating_mul(least.div_ceil(step))
}

fn places((min, max): (u16, u16), step: u16) -> impl Iterator<Item = u16> {
    (min..=max).step_by(usize::from(step.max(1)))
}
