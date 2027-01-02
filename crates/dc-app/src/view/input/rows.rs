//! The rows the page kit does not have: resolutions, DPI stages and lights; and every setting in words.

use super::trial::TrialRow;
use dc_api::input_devices::{
    Colour, Dpi, DpiStages, InputField, InputSetting, KeyLight, LampShows, LiftOff, Light,
    LightEffect, LightZone, LitWhile, NEVER_FREED, SensitivityCurve, WheelMode, key_light_words,
    lift_word, lock_name, rotation_words, sensor_name, systems_words,
};
use dc_core::input::SleepTimer;

use crate::route::InputSub;
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Row, on_off};

/// One row of the page, or one control with its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputRow {
    /// A row of the page kit.
    Kit(Row<InputSetting>),
    /// The profiles stored in a mouse, and the colour of the light under it for each, where that is known.
    Profiles(Choice<InputSetting>, Vec<Option<Colour>>),
    /// The resolution now.
    Dpi(DpiRow),
    /// The stages of the DPI button.
    Stages(StagesRow),
    /// The colour of each stage.
    StageColours(StageColoursRow),
    /// The lights: the parts that have one, of which one is open.
    Lights(Vec<ZoneLights>),
    /// The colours of a light.
    Colour(ColourRow),
    /// A row that opens a page about its keys.
    Open {
        /// The title.
        title: String,
        /// The line under it.
        sub: String,
        /// The page.
        page: InputSub,
    },
    /// A row that only says something.
    Said {
        /// The title.
        title: &'static str,
        /// The line under it.
        sub: &'static str,
    },
    /// A row with a button: something to try, or what a trial opened.
    Button {
        /// The title.
        title: String,
        /// The line under it.
        sub: String,
        /// The button.
        label: &'static str,
        /// What it does.
        does: TrialRow,
    },
    /// Only the line about a write of the rows above.
    Line {
        /// The line.
        line: WriteLine,
        /// What "Try again" sends, when the line offers it.
        retry: Option<InputSetting>,
    },
}

/// The resolutions a mouse takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolutions {
    /// The lowest.
    pub min: u16,
    /// The highest.
    pub max: u16,
    /// The distance between two.
    pub step: u16,
}

/// How far − and + go, and the slider's grid: whole tens of the mouse's own steps.
const STRIDE: u16 = 50;

impl Resolutions {
    /// The distance of the buttons and the slider: a multiple of the mouse's own step.
    fn stride(self) -> u16 {
        let step = self.step.max(1);
        let steps = STRIDE.div_ceil(step);
        step.saturating_mul(steps)
    }

    /// `value` as one the mouse takes: the nearest on its own grid.
    #[must_use]
    pub fn nearest(self, value: u16) -> u16 {
        self.on(value, self.step.max(1))
    }

    /// `value` on the slider's grid.
    #[must_use]
    pub fn round(self, value: u16) -> u16 {
        self.on(value, self.stride())
    }

    fn on(self, value: u16, step: u16) -> u16 {
        // The grid of the buttons starts at 0 when the mouse's own does, or 100 would go to 150 by way of 149.
        let from = if self.min.checked_rem(step) == Some(0) {
            0
        } else {
            self.min
        };
        let value = value.clamp(self.min, self.max);
        let half = step.checked_div(2).unwrap_or(0);
        let steps = value
            .saturating_sub(from)
            .saturating_add(half)
            .checked_div(step)
            .unwrap_or(0);
        let on_grid = from.saturating_add(steps.saturating_mul(step));
        if on_grid > self.max {
            on_grid.saturating_sub(step)
        } else {
            on_grid
        }
    }

    /// The next value of the "−" button; `None` at the end.
    #[must_use]
    pub fn less(self, value: u16) -> Option<u16> {
        let at = self.round(value);
        let next = if at < value {
            at
        } else {
            self.round(at.checked_sub(self.stride())?)
        };
        (next >= self.min && next < value).then_some(next)
    }

    /// The next value of the "+" button; `None` at the end.
    #[must_use]
    pub fn more(self, value: u16) -> Option<u16> {
        let at = self.round(value);
        let next = if at > value {
            at
        } else {
            self.round(at.saturating_add(self.stride()))
        };
        (next <= self.max && next > value).then_some(next)
    }

    /// A value typed by hand; `None` when it is no number the mouse takes.
    #[must_use]
    pub fn typed(self, text: &str) -> Option<u16> {
        let value: u16 = text.trim().parse().ok()?;
        ((self.min..=self.max).contains(&value) && self.nearest(value) == value).then_some(value)
    }
}

/// The resolution now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiRow {
    /// What the mouse confirmed.
    pub now: Dpi,
    /// The values it takes.
    pub takes: Resolutions,
    /// Whether it can be changed now.
    pub enabled: bool,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<InputSetting>,
}

impl DpiRow {
    /// Whether left-right and forward-back differ: then each has its own control.
    #[must_use]
    pub fn split(&self) -> bool {
        self.now.x != self.now.y
    }

    /// The write that sets one value for both; `None` when nothing would change.
    #[must_use]
    pub fn both(&self, value: u16) -> Option<InputSetting> {
        self.to(Dpi { x: value, y: value })
    }

    /// The write that sets left-right only.
    #[must_use]
    pub fn across(&self, x: u16) -> Option<InputSetting> {
        self.to(Dpi { x, y: self.now.y })
    }

    /// The write that sets forward-back only.
    #[must_use]
    pub fn along(&self, y: u16) -> Option<InputSetting> {
        self.to(Dpi { x: self.now.x, y })
    }

    fn to(&self, dpi: Dpi) -> Option<InputSetting> {
        (self.enabled && dpi != self.now).then_some(InputSetting::Dpi(dpi))
    }
}

/// The stages of the DPI button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagesRow {
    /// What the mouse confirmed.
    pub now: DpiStages,
    /// Which stage is in use is not known: none is marked, and none is chosen.
    pub unmarked: bool,
    /// The stage a write that waits chooses.
    pub waits: Option<u8>,
    /// The values it takes.
    pub takes: Resolutions,
    /// The most stages.
    pub most: u8,
    /// The profile in use, counted from 1, when it always has the most: no stage can be added or removed then.
    pub always: Option<u16>,
    /// No stage can be added or removed on this mouse, so nothing for that is there.
    pub fixed: bool,
    /// Whether it can be changed now.
    pub enabled: bool,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<InputSetting>,
}

impl StagesRow {
    /// The write that uses stage `index` now. `None` for the one in use.
    #[must_use]
    pub fn choose(&self, index: usize) -> Option<InputSetting> {
        let active = u8::try_from(index).ok()?;
        self.now.stages.get(index)?;
        (self.enabled && !self.unmarked && active != self.now.active).then(|| {
            InputSetting::DpiStages(DpiStages {
                stages: self.now.stages.clone(),
                active,
            })
        })
    }

    /// The write of an edited list. `None` when it is what the mouse has.
    #[must_use]
    pub fn save(&self, list: &DpiStages) -> Option<InputSetting> {
        (self.enabled && *list != self.now).then(|| InputSetting::DpiStages(list.clone()))
    }

    /// `list` with one more stage, twice as fast as the last; `None` when the mouse holds no more.
    #[must_use]
    pub fn added(&self, list: &DpiStages) -> Option<DpiStages> {
        let fastest = list.stages.last()?;
        if self.fixed || self.always.is_some() || list.stages.len() >= usize::from(self.most) {
            return None;
        }
        let next = self.takes.round(fastest.x.saturating_mul(2));
        let mut list = list.clone();
        list.stages.push(Dpi { x: next, y: next });
        Some(list)
    }

    /// `list` without stage `index`; `None` for the last one there is.
    #[must_use]
    pub fn removed(&self, list: &DpiStages, index: usize) -> Option<DpiStages> {
        if self.fixed
            || self.always.is_some()
            || list.stages.len() < 2
            || index >= list.stages.len()
        {
            return None;
        }
        let mut list = list.clone();
        list.stages.remove(index);
        let end = u8::try_from(list.stages.len())
            .unwrap_or(u8::MAX)
            .saturating_sub(1);
        if usize::from(list.active) > index {
            list.active = list.active.saturating_sub(1);
        }
        list.active = list.active.min(end);
        Some(list)
    }
}

/// The colours of the stages of the DPI button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageColoursRow {
    /// What the mouse confirmed.
    pub now: Vec<Colour>,
    /// The stage in use, which is open at first.
    pub active: usize,
    /// The colours a write that waits sets.
    pub waits: Option<Vec<Colour>>,
    /// Whether they can be changed now.
    pub enabled: bool,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<InputSetting>,
}

impl StageColoursRow {
    /// The write that gives stage `index` this colour. `None` when it has it.
    #[must_use]
    pub fn write(&self, index: usize, colour: Colour) -> Option<InputSetting> {
        let mut all = self.now.clone();
        let place = all.get_mut(index).filter(|now| **now != colour)?;
        *place = colour;
        self.enabled.then_some(InputSetting::StageColours(all))
    }

    /// The colour that a write that waits gives stage `index`.
    #[must_use]
    pub fn waiting(&self, index: usize) -> Option<Colour> {
        let to = self.waits.as_ref()?.get(index)?;
        (self.now.get(index) != Some(to)).then_some(*to)
    }
}

/// How a light looks, as a dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swatch {
    /// Off, or not known.
    Empty,
    /// One colour.
    Colour(Colour),
    /// All colours.
    All,
}

/// The light of one part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneLights {
    /// Which part.
    pub zone: LightZone,
    /// "Logo".
    pub name: &'static str,
    /// What it does now, in words.
    pub effect: String,
    /// How it looks.
    pub swatch: Swatch,
    /// Its settings.
    pub rows: Vec<InputRow>,
}

/// The colours that are offered by name.
pub const COLOURS: [(Colour, &str); 9] = [
    (rgb(0xFF, 0x3B, 0x30), "Red"),
    (rgb(0xFF, 0x95, 0x00), "Orange"),
    (rgb(0xFF, 0xD6, 0x0A), "Yellow"),
    (rgb(0x34, 0xD0, 0x58), "Green"),
    (rgb(0x32, 0xD5, 0xE6), "Cyan"),
    (rgb(0x2F, 0x6B, 0xFF), "Blue"),
    (rgb(0xA8, 0x55, 0xF7), "Purple"),
    (rgb(0xFF, 0x4F, 0xA3), "Pink"),
    (WHITE, "White"),
];
/// The colour an effect starts with when the light had none.
pub(super) const WHITE: Colour = rgb(0xFF, 0xFF, 0xFF);

const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    Colour { r, g, b }
}

/// The colour of a light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourRow {
    /// The light as the device confirmed it.
    pub light: Light,
    /// Whose light it is.
    pub zone: LightZone,
    /// The colour a write that waits sets.
    pub waits: Option<Colour>,
    /// Why no colour is marked, when the device did not say one.
    pub sub: Option<String>,
    /// It is the second of two colours.
    pub second: bool,
    /// Whether it can be changed now.
    pub enabled: bool,
}

impl ColourRow {
    /// The colour that is on.
    #[must_use]
    pub fn now(&self) -> Option<Colour> {
        if self.second {
            self.light.second
        } else {
            self.light.colour
        }
    }

    /// The write that sets `colour`. `None` when it is the one that is on.
    #[must_use]
    pub fn write(&self, colour: Colour) -> Option<InputSetting> {
        let mut light = self.light;
        if self.second {
            light.second = Some(colour);
        } else {
            light.colour = Some(colour);
        }
        (self.enabled && light != self.light).then_some(InputSetting::Light(self.zone, light))
    }
}

/// "#34d058".
#[must_use]
pub fn hex(c: Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The colour's name, or its code.
#[must_use]
pub fn colour_name(c: Colour) -> String {
    let known = COLOURS.iter().find(|(colour, _)| *colour == c);
    known.map_or_else(|| hex(c), |(_, name)| (*name).to_owned())
}

/// A profile stored in a mouse, `number` counted from 1: "Profile 2 · red light", or only "Profile 2".
pub(super) fn profile_label(number: u16, light: Option<&str>) -> String {
    match light {
        Some(colour) => format!("Profile {number} \u{b7} {colour} light"),
        None => format!("Profile {number}"),
    }
}

/// The colour with this name.
pub(super) fn named(name: &str) -> Option<Colour> {
    let known = COLOURS.iter().find(|(_, n)| n.eq_ignore_ascii_case(name));
    known.map(|(colour, _)| *colour)
}

/// The name of an effect.
pub(super) fn effect_name(effect: LightEffect) -> &'static str {
    match effect {
        LightEffect::Off => "Off",
        LightEffect::Static => "One colour",
        LightEffect::Breathing => "Breathing",
        LightEffect::Spectrum => "All colours",
        LightEffect::Wave => "Wave",
        LightEffect::Reactive => "When pressed",
        LightEffect::BreathingTwo => "Breathing, two colours",
        LightEffect::BreathingRandom => "Breathing, all colours",
        LightEffect::WaveBack => "Wave, other way",
        LightEffect::Starlight => "Stars",
        LightEffect::Ripple => "Ring when pressed",
        LightEffect::Other | LightEffect::Unknown(_) => "Another effect",
    }
}

/// The name of a part with a light.
pub(super) fn zone_name(zone: LightZone) -> &'static str {
    match zone {
        LightZone::Whole => "Whole device",
        LightZone::Logo => "Logo",
        LightZone::Wheel => "Wheel",
        LightZone::Strip => "Strip",
        LightZone::Keys => "Keys",
        LightZone::Sides => "Sides",
        LightZone::Below => "Below the keys",
        LightZone::Stages => "DPI lights",
    }
}

/// The title of a setting's row.
#[must_use]
pub(super) fn title(field: InputField) -> String {
    match field {
        InputField::Dpi => "DPI now",
        InputField::DpiStages => "DPI stages",
        InputField::StageColours => "Colours of the stages",
        InputField::DpiShift => "Shift DPI",
        InputField::DpiStart => "DPI at the start",
        InputField::DpiActive => "Profile 1 DPI stage",
        InputField::LiftOff => "Lift-off distance",
        InputField::PollingRate => "Polling rate",
        InputField::SleepAfter => "Sleep when not used",
        InputField::Sleep(SleepTimer::LightsReceiver) => "Lights go off, with the receiver",
        InputField::Sleep(SleepTimer::LightsBluetooth) => "Lights go off, by Bluetooth",
        InputField::Sleep(SleepTimer::DeepReceiver) => "Sleeps, with the receiver",
        InputField::Sleep(SleepTimer::DeepBluetooth) => "Sleeps, by Bluetooth",
        InputField::Debounce => "Debounce",
        InputField::Wheel => "How the wheel turns",
        InputField::WheelAcceleration => "Acceleration",
        InputField::SmartReel => "Smart reel",
        InputField::StraightLines => "Straight lines",
        InputField::MotionSync => "Motion sync",
        InputField::RippleControl => "Ripple control",
        InputField::WheelRelease => "A fast turn frees the wheel",
        InputField::WheelForce => "Wheel force",
        InputField::PerformanceMode | InputField::SensorMode => "Performance mode",
        InputField::WheelStage => "Wheel stage",
        InputField::KeyLight | InputField::KeysLit => "Light of the keys",
        InputField::ScrollReversed => "Scroll the other way",
        InputField::ThumbWheelReversed => "Thumb wheel the other way",
        InputField::PointerSpeed => "Pointer speed",
        InputField::FnKeysFirst => "F1 to F12 without Fn",
        InputField::KeyOff(key) => return format!("Switch off {}", lock_name(key)),
        InputField::KeySystem => "The keys are for",
        InputField::LitFor(LitWhile::HandsAway) => "Light stays on, hands away",
        InputField::LitFor(LitWhile::HandsNear) => "Light stays on, hands near",
        InputField::LitFor(LitWhile::Charging) => "Light stays on, on the cable",
        InputField::Haptics => "Vibration",
        InputField::RapidAllTheWay => "Rapid trigger all the way",
        InputField::Rotation => "Rotation of the sensor",
        InputField::DynamicSensitivity => "Dynamic sensitivity",
        InputField::SensitivityCurve => "Curve of dynamic sensitivity",
        InputField::ReceiverLamp => "Lamp of the receiver",
        InputField::ReceiverLamps => "Lamps of the receiver",
        InputField::ScreenBrightness => "Brightness of the screen",
        InputField::More(more) => more.title(),
        InputField::CrownSmooth => "Crown turns smoothly",
        InputField::Profile => "Profile in use",
        InputField::OnboardProfiles => "Onboard profiles",
        InputField::ArrowSwap => "Swap W A S D and the arrow keys",
        InputField::Layers => "Layers",
        InputField::LayoutOptions => "Layout",
        InputField::Light(zone) => return format!("{}, effect", zone_name(zone)),
        InputField::Brightness(zone) => return format!("{}, brightness", zone_name(zone)),
    }
    .to_owned()
}

/// What a lamp of a receiver shows.
pub(super) const fn lamp_name(shows: LampShows) -> &'static str {
    match shows {
        LampShows::Nothing => "Off",
        LampShows::Battery => "Battery",
        LampShows::LowBattery => "Only a low battery",
        LampShows::Connection => "Connection",
        LampShows::PollingRate => "Polling rate",
        LampShows::DpiStage => "DPI stage",
    }
}

/// A time in words.
pub(super) fn time_words(seconds: u16) -> String {
    match (seconds.checked_div(60), seconds.checked_rem(60)) {
        _ if seconds == 0 => "Never".to_owned(),
        (Some(1), Some(0)) => "1 minute".to_owned(),
        (Some(minutes), Some(0)) if minutes >= 120 && minutes.is_multiple_of(60) => {
            format!("{} hours", minutes.div_euclid(60))
        }
        (Some(minutes), Some(0)) => format!("{minutes} minutes"),
        (_, _) => format!("{seconds} seconds"),
    }
}

/// A time as an option of a row that counts in minutes.
pub(super) fn time_label(seconds: u16) -> String {
    match (seconds.checked_div(60), seconds.checked_rem(60)) {
        _ if seconds == 0 => "Never".to_owned(),
        (Some(minutes), Some(0)) => minutes.to_string(),
        (_, _) => format!("{seconds} s"),
    }
}

/// A resolution without its unit: "1600", or "1600 × 800".
#[must_use]
pub fn dpi_words(d: Dpi) -> String {
    if d.x == d.y {
        d.x.to_string()
    } else {
        format!("{} \u{d7} {}", d.x, d.y)
    }
}

fn list_words(stages: &[Dpi]) -> String {
    let all: Vec<String> = stages.iter().map(|d| dpi_words(*d)).collect();
    all.join(", ")
}

/// "stage 3 (1600 DPI)".
#[must_use]
pub fn stage_words(s: &DpiStages) -> String {
    let number = u16::from(s.active).saturating_add(1);
    match s.stages.get(usize::from(s.active)) {
        Some(dpi) => format!("stage {number} ({} DPI)", dpi_words(*dpi)),
        None => format!("stage {number}"),
    }
}

/// A value inside a sentence.
#[must_use]
pub(super) fn words(setting: &InputSetting) -> String {
    match setting {
        InputSetting::Dpi(d) => format!("{} DPI", dpi_words(*d)),
        InputSetting::DpiStages(s) => list_words(&s.stages),
        InputSetting::DpiShift(stage)
        | InputSetting::DpiStart(stage)
        | InputSetting::DpiActive(stage) => {
            format!("stage {}", u16::from(*stage).saturating_add(1))
        }
        InputSetting::LiftOff(LiftOff::Low) => "Low".to_owned(),
        InputSetting::LiftOff(LiftOff::Medium) => "Medium".to_owned(),
        InputSetting::LiftOff(LiftOff::High) => "High".to_owned(),
        InputSetting::LiftOff(height @ LiftOff::Height(_)) => lift_word(*height),
        // With a minus of its own, as on the slider.
        InputSetting::SensorMode(mode) => sensor_name(*mode).to_owned(),
        InputSetting::StageColours(all) => {
            let all: Vec<String> = all.iter().map(|c| colour_name(*c)).collect();
            all.join(", ")
        }
        InputSetting::PollingRate(rate) => format!("{rate} a second"),
        InputSetting::SleepAfter(s) | InputSetting::Sleep(_, s) | InputSetting::LitFor(_, s) => {
            time_words(*s)
        }
        InputSetting::KeySystem(systems) => systems_words(*systems),
        InputSetting::Haptics(0) => "Off".to_owned(),
        InputSetting::Debounce(ms) => format!("{ms} ms"),
        InputSetting::WheelRelease(NEVER_FREED) => "Never".to_owned(),
        InputSetting::WheelRelease(speed) => format!("{speed} quarter turns a second"),
        InputSetting::WheelStage(stage) => format!("stage {stage}"),
        // It is only read, so it stands alone as a value.
        InputSetting::KeyLight(KeyLight::SwitchedOff) => "Switched off".to_owned(),
        InputSetting::KeyLight(light) => key_light_words(*light),
        InputSetting::PointerSpeed(percent) => format!("{percent}%"),
        InputSetting::Wheel(WheelMode::Steps) => "In steps".to_owned(),
        InputSetting::Wheel(WheelMode::Free) => "Freely".to_owned(),
        InputSetting::Wheel(WheelMode::FineSteps) => "In fine steps".to_owned(),
        InputSetting::Rotation(0) => "Not turned".to_owned(),
        InputSetting::Rotation(degrees) => rotation_words(*degrees),
        InputSetting::SensitivityCurve(SensitivityCurve::Classic) => "Classic".to_owned(),
        InputSetting::SensitivityCurve(SensitivityCurve::Natural) => "Natural".to_owned(),
        InputSetting::SensitivityCurve(SensitivityCurve::Jump) => "Jump".to_owned(),
        InputSetting::More(more, v) => more.value_name(*v),
        InputSetting::ReceiverLamp(shows) => lamp_name(*shows).to_owned(),
        InputSetting::ReceiverLamps(all) => all.map(lamp_name).join(", "),
        InputSetting::WheelAcceleration(on)
        | InputSetting::SmartReel(on)
        | InputSetting::StraightLines(on)
        | InputSetting::MotionSync(on)
        | InputSetting::RippleControl(on)
        | InputSetting::DynamicSensitivity(on)
        | InputSetting::CrownSmooth(on)
        | InputSetting::ScrollReversed(on)
        | InputSetting::KeysLit(on)
        | InputSetting::KeyOff(_, on)
        | InputSetting::PerformanceMode(on)
        | InputSetting::ThumbWheelReversed(on)
        | InputSetting::RapidAllTheWay(on)
        | InputSetting::FnKeysFirst(on)
        | InputSetting::ArrowSwap(on)
        | InputSetting::OnboardProfiles(on) => on_off(*on),
        InputSetting::Profile(p) => format!("profile {}", u16::from(*p).saturating_add(1)),
        InputSetting::Layers(n) => n.to_string(),
        InputSetting::LayoutOptions(bits) => format!("0x{bits:X}"),
        InputSetting::Light(_, light) => effect_name(light.effect).to_owned(),
        InputSetting::Brightness(_, percent)
        | InputSetting::WheelForce(percent)
        | InputSetting::ScreenBrightness(percent)
        | InputSetting::Haptics(percent) => {
            format!("{percent}%")
        }
    }
}

/// `one` in words, as far as it differs from `other`: the stage or the list, the effect, the colour or the
/// speed.
pub(super) fn difference(one: &InputSetting, other: &InputSetting) -> String {
    match (one, other) {
        (InputSetting::DpiStages(a), InputSetting::DpiStages(b)) if a.stages == b.stages => {
            stage_words(a)
        }
        (InputSetting::DpiStages(a), InputSetting::DpiStages(_)) => {
            format!("the stages {}", list_words(&a.stages))
        }
        (InputSetting::StageColours(a), InputSetting::StageColours(b)) => {
            let other = |(n, c): &(usize, &Colour)| b.get(*n) != Some(*c);
            match a.iter().enumerate().find(other) {
                Some((n, c)) => format!("stage {} {}", n.saturating_add(1), colour_name(*c)),
                None => words(one),
            }
        }
        (InputSetting::Light(_, a), InputSetting::Light(_, b)) if a.effect == b.effect => {
            match (a.colour, a.speed) {
                (Some(colour), _) if a.colour != b.colour => colour_name(colour),
                (_, _) if a.second != b.second && a.second.is_some() => {
                    a.second.map_or_else(String::new, colour_name)
                }
                (_, Some(speed)) if a.speed != b.speed => format!("speed {speed}"),
                (_, _) => effect_name(a.effect).to_owned(),
            }
        }
        _ => words(one),
    }
}
