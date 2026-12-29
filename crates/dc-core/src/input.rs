//! The settings of a mouse or keyboard, as every layer names them.
//!
//! A device says which settings it has with one [`Offer`] each. A setting without an offer is not shown. One that
//! can be read and not changed says why.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::more::More;

/// A resolution in dots per inch, for each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dpi {
    /// Left and right.
    pub x: u16,
    /// Forward and back.
    pub y: u16,
}

/// The resolutions the DPI button goes through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStages {
    /// The stages, in order.
    pub stages: Vec<Dpi>,
    /// Which one is used now: an index into `stages`.
    pub active: u8,
}

/// How the wheel turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WheelMode {
    /// In steps.
    Steps,
    /// Freely.
    Free,
    /// In fine steps. Only some wheels have them.
    FineSteps,
}

impl WheelMode {
    /// Every one of them; its place here is its number in [`Limits::Choices`].
    pub const ALL: [Self; 3] = [Self::Steps, Self::Free, Self::FineSteps];

    /// Its number in [`Limits::Choices`].
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Steps => 0,
            Self::Free => 1,
            Self::FineSteps => 2,
        }
    }
}

/// How the pointer goes further when the mouse is moved faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SensitivityCurve {
    /// Evenly.
    Classic,
    /// More at first, and less later.
    Natural,
    /// From one speed on, at once.
    Jump,
}

impl SensitivityCurve {
    /// Every one of them, in the order the mice count them.
    pub const ALL: [Self; 3] = [Self::Classic, Self::Natural, Self::Jump];
}

/// What a lamp of a receiver shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LampShows {
    /// Nothing: it is off.
    Nothing,
    /// The battery of the mouse.
    Battery,
    /// Only that the battery is low.
    LowBattery,
    /// How good the connection is.
    Connection,
    /// How often the mouse reports.
    PollingRate,
    /// The DPI stage.
    DpiStage,
}

impl LampShows {
    /// Every one of them; its place here is its number in [`Limits::Choices`].
    pub const ALL: [Self; 6] = [
        Self::Nothing,
        Self::Battery,
        Self::LowBattery,
        Self::Connection,
        Self::PollingRate,
        Self::DpiStage,
    ];

    /// Its number in [`Limits::Choices`].
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Nothing => 0,
            Self::Battery => 1,
            Self::LowBattery => 2,
            Self::Connection => 3,
            Self::PollingRate => 4,
            Self::DpiStage => 5,
        }
    }
}

/// From which height a mouse no longer follows the table when it is lifted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LiftOff {
    /// The lowest its sensor has.
    Low,
    /// Between the two, on a sensor with three.
    Medium,
    /// The highest.
    High,
    /// On a sensor with a scale, in tenths of a millimetre.
    Height(u8),
}

impl LiftOff {
    /// The lowest number that is a height in tenths of a millimetre.
    const LOWEST: u8 = 5;

    /// The heights without a scale, from the lowest.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// Its number in [`Limits::Choices`].
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Low => 0,
            Self::Medium => 1,
            Self::High => 2,
            Self::Height(tenths) => tenths as u16,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn of_number(number: u16) -> Option<Self> {
        let tenths = || u8::try_from(number).ok().filter(|t| *t >= Self::LOWEST);
        let named = Self::ALL.into_iter().find(|h| h.number() == number);
        named.or_else(|| tenths().map(Self::Height))
    }
}

/// How hard the sensor of a mouse works, by the names that its maker gives to three choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SensorMode {
    /// "Performance".
    Performance,
    /// "eSports".
    Esports,
    /// "Ultra".
    Ultra,
    /// "Basic Mode", of another maker.
    Basic,
    /// "Competitive", of the same.
    Competitive,
    /// "Competitive Max", of the same.
    CompetitiveMax,
}

impl SensorMode {
    /// The three of MCHOSE, in its order.
    pub const OF_MCHOSE: [Self; 3] = [Self::Performance, Self::Esports, Self::Ultra];
    /// The three of ATK, in its order.
    pub const OF_ATK: [Self; 3] = [Self::Basic, Self::Competitive, Self::CompetitiveMax];

    /// Its number in [`Limits::Choices`].
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Performance => 0,
            Self::Esports => 1,
            Self::Ultra => 2,
            Self::Basic => 3,
            Self::Competitive => 4,
            Self::CompetitiveMax => 5,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn of_number(number: u16) -> Option<Self> {
        let mut all = Self::OF_MCHOSE.into_iter().chain(Self::OF_ATK);
        all.find(|m| m.number() == number)
    }
}

/// How bright the light of an office keyboard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KeyLight {
    /// The keyboard follows the light around it.
    Automatic,
    /// This level, until another is chosen; 0 is dark.
    Level(u8),
    /// This level, set with the keyboard's own keys. It ends by itself, so it cannot be chosen here.
    ByHand(u8),
    /// A program switched the whole light off, with its keys. It cannot be chosen here.
    SwitchedOff,
}

impl KeyLight {
    /// The number of [`Self::Automatic`] in [`Limits::Choices`]: apart from every level.
    const AUTOMATIC: u16 = 0x100;

    /// Its number in [`Limits::Choices`]; `None` for one that cannot be chosen.
    #[must_use]
    pub fn number(self) -> Option<u16> {
        match self {
            Self::Automatic => Some(Self::AUTOMATIC),
            Self::Level(level) => Some(u16::from(level)),
            Self::ByHand(_) | Self::SwitchedOff => None,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn of_number(number: u16) -> Option<Self> {
        if number == Self::AUTOMATIC {
            return Some(Self::Automatic);
        }
        u8::try_from(number).ok().map(Self::Level)
    }
}

/// A part of the device with its own light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LightZone {
    /// All of it.
    Whole,
    /// The logo.
    Logo,
    /// The scroll wheel.
    Wheel,
    /// The strip below or around it.
    Strip,
    /// The keys.
    Keys,
    /// The sides of a keyboard.
    Sides,
    /// Below the keys of a keyboard: it lights the table or the case.
    Below,
    /// The lights that show the DPI stage.
    Stages,
}

/// A colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colour {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

/// What a light does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LightEffect {
    /// It is off.
    Off,
    /// One colour.
    Static,
    /// One colour, brighter and darker.
    Breathing,
    /// Through all colours.
    Spectrum,
    /// Colours that move over it.
    Wave,
    /// A key or button lights up when pressed.
    Reactive,
    /// Two colours in turn, each brighter and darker.
    BreathingTwo,
    /// The same with colours that the device chooses.
    BreathingRandom,
    /// Colours that move over it the other way.
    WaveBack,
    /// Single keys light up here and there, in colours that the device chooses.
    Starlight,
    /// A ring of light around a key that is pressed.
    Ripple,
    /// One of the device's own that has no name here. It can be read, never set.
    Other,
    /// One the firmware gives only a number for. Whether it uses the colour and the speed is not known.
    Unknown(u8),
}

/// One of the timers of a keyboard that sleeps in steps, for each way it is connected without a cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SleepTimer {
    /// Its lights go off, by its receiver.
    LightsReceiver,
    /// Its lights go off, by Bluetooth.
    LightsBluetooth,
    /// It sleeps, by its receiver.
    DeepReceiver,
    /// It sleeps, by Bluetooth.
    DeepBluetooth,
}

/// A key that a program can switch off in an office keyboard: it then does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LockKey {
    /// Caps Lock.
    CapsLock,
    /// Num Lock.
    NumLock,
    /// Scroll Lock.
    ScrollLock,
    /// Insert.
    Insert,
    /// The Windows key.
    Windows,
}

impl LockKey {
    /// Every one of them, in the order the keyboards count them.
    pub const ALL: [Self; 5] = [
        Self::CapsLock,
        Self::NumLock,
        Self::ScrollLock,
        Self::Insert,
        Self::Windows,
    ];
}

/// When the light of an office keyboard goes off by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LitWhile {
    /// The hands are away from it.
    HandsAway,
    /// The hands are near it, and type nothing.
    HandsNear,
    /// It is on its cable.
    Charging,
}

impl LitWhile {
    /// Every one of them, in the order the keyboards count them.
    pub const ALL: [Self; 3] = [Self::HandsAway, Self::HandsNear, Self::Charging];
}

/// The systems that one way of the keys of a keyboard is for, one bit each. A keyboard can have the same for several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeySystems(pub u16);

impl KeySystems {
    /// Each system with its bit and its name.
    pub const NAMES: [(u16, &str); 9] = [
        (0x0100, "Windows"),
        (0x2000, "macOS"),
        (0x0400, "Linux"),
        (0x4000, "iOS"),
        (0x1000, "Android"),
        (0x0800, "ChromeOS"),
        (0x8000, "webOS"),
        (0x0001, "Tizen"),
        (0x0200, "Windows Embedded"),
    ];

    /// The names of all of them. A bit without a name is left out.
    pub fn names(self) -> impl Iterator<Item = &'static str> {
        let has = move |(bit, _): &(u16, &str)| self.0 & bit != 0;
        Self::NAMES.into_iter().filter(has).map(|(_, name)| name)
    }

    /// Whether each of its bits has a name, and there is one.
    #[must_use]
    pub fn is_known(self) -> bool {
        let all = Self::NAMES.iter().fold(0, |all, (bit, _)| all | bit);
        self.0 != 0 && self.0 & !all == 0
    }
}

/// The light of one zone. A part its effect does not use, or the device does not report, is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    /// What it does.
    pub effect: LightEffect,
    /// The colour.
    pub colour: Option<Colour>,
    /// The second one of [`LightEffect::BreathingTwo`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<Colour>,
    /// From 0 to [`Limits::Light::speeds`].
    pub speed: Option<u8>,
}

/// What is particular about the lights of a device, beside what its offers say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LightTraits {
    /// It keeps the hue and the saturation of a colour, and not how dark it is: that is its brightness.
    pub hue_only: bool,
    /// Effects with a speed or a direction that is not read: when such a one is set again, it can have the usual one.
    pub partly_read: Vec<LightEffect>,
    /// The most changes in a day, when each change of a light is stored in the device and counted.
    pub most_a_day: Option<u8>,
}

/// A setting, without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum InputField {
    /// The resolution now.
    Dpi,
    /// The resolutions of the DPI button.
    DpiStages,
    /// The colour of each stage, which the light of the mouse shows while that stage is used.
    StageColours,
    /// Which of the stages is used while a button with
    /// [`MouseFunction::DpiShift`](crate::input_keys::MouseFunction::DpiShift) is held, from 0.
    DpiShift,
    /// Which of the stages it begins with, from 0.
    DpiStart,
    /// Which DPI stage hardware profile 1 uses, from 0.
    DpiActive,
    /// How far above the pad it still follows, in every stage.
    LiftOff,
    /// How often it reports, in Hz.
    PollingRate,
    /// Seconds without use until it sleeps; 0 is never.
    SleepAfter,
    /// The same, for a keyboard with a timer for each step and connection.
    Sleep(SleepTimer),
    /// Milliseconds a key must be quiet.
    Debounce,
    /// How the wheel turns.
    Wheel,
    /// Whether a fast turn of the wheel scrolls further.
    WheelAcceleration,
    /// Whether a fast turn of the wheel frees it.
    SmartReel,
    /// Whether it makes an almost straight movement straight.
    StraightLines,
    /// Whether the sensor reads in step with the reports to the computer.
    MotionSync,
    /// Whether it smooths the small trembling of the pointer at a high resolution.
    RippleControl,
    /// How hard its sensor works, where the maker has names for it. [`Self::PerformanceMode`] is on or off.
    SensorMode,
    /// How far the sensor is turned in the mouse, in degrees.
    Rotation,
    /// Whether the pointer goes further when the mouse is moved faster.
    DynamicSensitivity,
    /// How it does that.
    SensitivityCurve,
    /// What the lamp of its receiver shows.
    ReceiverLamp,
    /// The same of a receiver with three lamps, from left to right.
    ReceiverLamps,
    /// How bright the small screen of a keyboard is, in percent.
    ScreenBrightness,
    /// Whether the crown of a keyboard turns smoothly, or in steps.
    CrownSmooth,
    /// One that only a few models have.
    More(More),
    /// How fast a turn must be to free the wheel, in quarter turns a second; [`NEVER_FREED`] is never.
    WheelRelease,
    /// How strongly the wheel holds between its steps, in percent of the most it can.
    WheelForce,
    /// Which of its numbered stages the wheel is at: how it feels when it turns.
    WheelStage,
    /// How bright the light of an office keyboard is, and who decides.
    KeyLight,
    /// Whether the light of an office keyboard is on at all. For one whose level cannot be chosen.
    KeysLit,
    /// Whether it reacts as fast as it can, which uses more battery, or saves the battery.
    PerformanceMode,
    /// Whether the wheel scrolls the other way round.
    ScrollReversed,
    /// The same of the wheel for the thumb.
    ThumbWheelReversed,
    /// How far the pointer goes for one distance of the hand, in percent of the usual. For a device whose resolution
    /// cannot be chosen.
    PointerSpeed,
    /// Whether F1 to F12 are those keys, or what is printed beside it on them. The other one needs Fn.
    FnKeysFirst,
    /// Whether this key does nothing.
    KeyOff(LockKey),
    /// Which computer system the keys are for: what some of them type depends on it.
    KeySystem,
    /// How many seconds the light of an office keyboard stays on.
    LitFor(LitWhile),
    /// How strongly the mouse shakes, in percent of the most it can; 0 is not at all.
    Haptics,
    /// Whether a key with rapid trigger goes on with it until it is let go all the way.
    RapidAllTheWay,
    /// The profile stored on the device that is used, from 0.
    Profile,
    /// Whether the profiles stored on the device decide, or the computer.
    OnboardProfiles,
    /// Whether W, A, S, D and the arrow keys have changed places.
    ArrowSwap,
    /// What a light does.
    Light(LightZone),
    /// How bright a light is, in percent.
    Brightness(LightZone),
    /// How many layers its keys have. A property: it is never changed.
    Layers,
    /// Which variant of its layout a keyboard is set to.
    LayoutOptions,
}

/// A setting with its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputSetting {
    /// [`InputField::Dpi`].
    Dpi(Dpi),
    /// [`InputField::DpiStages`].
    DpiStages(DpiStages),
    /// [`InputField::StageColours`], one for each stage.
    StageColours(Vec<Colour>),
    /// [`InputField::DpiShift`].
    DpiShift(u8),
    /// [`InputField::DpiStart`].
    DpiStart(u8),
    /// [`InputField::DpiActive`].
    DpiActive(u8),
    /// [`InputField::LiftOff`].
    LiftOff(LiftOff),
    /// [`InputField::PollingRate`].
    PollingRate(u16),
    /// [`InputField::SleepAfter`].
    SleepAfter(u16),
    /// [`InputField::Sleep`].
    Sleep(SleepTimer, u16),
    /// [`InputField::Debounce`].
    Debounce(u8),
    /// [`InputField::Wheel`].
    Wheel(WheelMode),
    /// [`InputField::WheelAcceleration`].
    WheelAcceleration(bool),
    /// [`InputField::SmartReel`].
    SmartReel(bool),
    /// [`InputField::StraightLines`].
    StraightLines(bool),
    /// [`InputField::MotionSync`].
    MotionSync(bool),
    /// [`InputField::RippleControl`].
    RippleControl(bool),
    /// [`InputField::SensorMode`].
    SensorMode(SensorMode),
    /// [`InputField::Rotation`]; 0 is not turned.
    Rotation(i8),
    /// [`InputField::DynamicSensitivity`].
    DynamicSensitivity(bool),
    /// [`InputField::SensitivityCurve`].
    SensitivityCurve(SensitivityCurve),
    /// [`InputField::ReceiverLamp`].
    ReceiverLamp(LampShows),
    /// [`InputField::ReceiverLamps`].
    ReceiverLamps([LampShows; 3]),
    /// [`InputField::ScreenBrightness`].
    ScreenBrightness(u8),
    /// [`InputField::CrownSmooth`].
    CrownSmooth(bool),
    /// [`InputField::More`], as [`More::form`] says.
    More(More, u16),
    /// [`InputField::WheelRelease`].
    WheelRelease(u8),
    /// [`InputField::WheelForce`].
    WheelForce(u8),
    /// [`InputField::WheelStage`], from 1.
    WheelStage(u8),
    /// [`InputField::KeyLight`].
    KeyLight(KeyLight),
    /// [`InputField::KeysLit`].
    KeysLit(bool),
    /// [`InputField::PerformanceMode`].
    PerformanceMode(bool),
    /// [`InputField::ScrollReversed`].
    ScrollReversed(bool),
    /// [`InputField::ThumbWheelReversed`].
    ThumbWheelReversed(bool),
    /// [`InputField::PointerSpeed`].
    PointerSpeed(u16),
    /// [`InputField::FnKeysFirst`].
    FnKeysFirst(bool),
    /// [`InputField::KeyOff`].
    KeyOff(LockKey, bool),
    /// [`InputField::KeySystem`].
    KeySystem(KeySystems),
    /// [`InputField::LitFor`].
    LitFor(LitWhile, u16),
    /// [`InputField::Haptics`].
    Haptics(u8),
    /// [`InputField::RapidAllTheWay`].
    RapidAllTheWay(bool),
    /// [`InputField::Profile`].
    Profile(u8),
    /// [`InputField::OnboardProfiles`].
    OnboardProfiles(bool),
    /// [`InputField::ArrowSwap`].
    ArrowSwap(bool),
    /// [`InputField::Light`].
    Light(LightZone, Light),
    /// [`InputField::Brightness`].
    Brightness(LightZone, u8),
    /// [`InputField::Layers`].
    Layers(u8),
    /// [`InputField::LayoutOptions`], as the firmware keeps them. What a bit means differs per model.
    LayoutOptions(u32),
}

/// The most degrees of [`InputSetting::Rotation`], either way.
pub const MOST_ROTATION: i8 = 44;

/// What is added to the degrees of a rotation for a number that is never below 0, as [`Limits::Range`] has them.
const STRAIGHT: i16 = 128;

/// The number of a rotation in [`Limits::Range`].
#[must_use]
pub fn rotation_number(degrees: i8) -> u16 {
    let number = i16::from(degrees).saturating_add(STRAIGHT);
    u16::try_from(number).unwrap_or(0)
}

/// The degrees with this number.
#[must_use]
pub fn rotation_of(number: u16) -> Option<i8> {
    let degrees = i16::try_from(number).ok()?.checked_sub(STRAIGHT)?;
    i8::try_from(degrees).ok()
}

/// How far a sensor with these limits can be turned, to the one side and to the other: by [`MOST_ROTATION`], or less.
#[must_use]
pub fn rotations(limits: &Limits) -> RangeInclusive<i8> {
    let own = match limits {
        Limits::Range { min, max, .. } => rotation_of(*min).zip(rotation_of(*max)),
        Limits::Fixed | Limits::Choices(_) | Limits::Dpi { .. } | Limits::Light { .. } => None,
    };
    let (min, max) = own.unwrap_or((-MOST_ROTATION, MOST_ROTATION));
    min..=max
}

/// The value of [`InputSetting::WheelRelease`] with which no turn frees the wheel.
pub const NEVER_FREED: u8 = 255;

/// What values a setting takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limits {
    /// On or off, or one of the few values its type has.
    Fixed,
    /// One of these, in order.
    Choices(Vec<u16>),
    /// From `min` to `max` in steps of `step`, which is not 0.
    Range {
        /// The lowest.
        min: u16,
        /// The highest.
        max: u16,
        /// The distance between two.
        step: u16,
    },
    /// Resolutions, from `min` to `max` in steps of `step`, and how many of them (1 for [`InputField::Dpi`]).
    Dpi {
        /// The lowest.
        min: u16,
        /// The highest.
        max: u16,
        /// The distance between two, which is not 0.
        step: u16,
        /// The most stages.
        stages: u8,
        /// The fewest. As many as the most where none can be added or removed.
        #[serde(default = "one")]
        fewest: u8,
    },
    /// What a light can do.
    Light {
        /// The effects, in order.
        effects: Vec<LightEffect>,
        /// The highest speed; 0 when the speed cannot be chosen.
        speeds: u8,
        /// The effects whose speed can be chosen; empty for every one that has a speed.
        #[serde(default)]
        timed: Vec<LightEffect>,
        /// Whether a colour can be chosen. If not, a light is set without one, and the device keeps the one it has.
        colours: bool,
    },
}

/// A setting a device has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// Which one.
    pub field: InputField,
    /// The values it takes.
    pub limits: Limits,
    /// Why it cannot be changed here; `None` when it can.
    pub read_only: Option<String>,
    /// `false` when a changed value is known to be lost once the device is unplugged or switched off. `true` says
    /// only that nobody reports that.
    #[serde(default = "kept")]
    pub kept: bool,
}

/// How a setting can be made to last until the device loses power, without being stored in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unstored {
    /// With every value that its offer takes.
    Any,
    /// Only by choosing one of the DPI steps that the device has stored already.
    Steps,
}

/// For [`Limits::Dpi`] of an older version, which did not say.
fn one() -> u8 {
    1
}

/// For an [`Offer`] of an older version, which did not say.
fn kept() -> bool {
    true
}

fn on_step(value: u16, min: u16, max: u16, step: u16) -> bool {
    let steps = value.checked_sub(min).and_then(|v| v.checked_rem(step));
    value <= max && steps == Some(0)
}

impl InputSetting {
    /// Which setting it is.
    #[must_use]
    pub fn field(&self) -> InputField {
        match self {
            Self::Dpi(_) => InputField::Dpi,
            Self::DpiStages(_) => InputField::DpiStages,
            Self::StageColours(_) => InputField::StageColours,
            Self::DpiShift(_) => InputField::DpiShift,
            Self::DpiStart(_) => InputField::DpiStart,
            Self::DpiActive(_) => InputField::DpiActive,
            Self::LiftOff(_) => InputField::LiftOff,
            Self::PollingRate(_) => InputField::PollingRate,
            Self::SleepAfter(_) => InputField::SleepAfter,
            Self::Sleep(timer, _) => InputField::Sleep(*timer),
            Self::Debounce(_) => InputField::Debounce,
            Self::Wheel(_) => InputField::Wheel,
            Self::WheelAcceleration(_) => InputField::WheelAcceleration,
            Self::SmartReel(_) => InputField::SmartReel,
            Self::StraightLines(_) => InputField::StraightLines,
            Self::MotionSync(_) => InputField::MotionSync,
            Self::RippleControl(_) => InputField::RippleControl,
            Self::SensorMode(_) => InputField::SensorMode,
            Self::WheelRelease(_) => InputField::WheelRelease,
            Self::WheelStage(_) => InputField::WheelStage,
            Self::KeyLight(_) => InputField::KeyLight,
            Self::WheelForce(_) => InputField::WheelForce,
            Self::Rotation(_) => InputField::Rotation,
            Self::DynamicSensitivity(_) => InputField::DynamicSensitivity,
            Self::SensitivityCurve(_) => InputField::SensitivityCurve,
            Self::ReceiverLamp(_) => InputField::ReceiverLamp,
            Self::ReceiverLamps(_) => InputField::ReceiverLamps,
            Self::ScreenBrightness(_) => InputField::ScreenBrightness,
            Self::CrownSmooth(_) => InputField::CrownSmooth,
            Self::More(more, _) => InputField::More(*more),
            Self::KeysLit(_) => InputField::KeysLit,
            Self::PerformanceMode(_) => InputField::PerformanceMode,
            Self::ScrollReversed(_) => InputField::ScrollReversed,
            Self::ThumbWheelReversed(_) => InputField::ThumbWheelReversed,
            Self::PointerSpeed(_) => InputField::PointerSpeed,
            Self::FnKeysFirst(_) => InputField::FnKeysFirst,
            Self::KeyOff(key, _) => InputField::KeyOff(*key),
            Self::KeySystem(_) => InputField::KeySystem,
            Self::LitFor(state, _) => InputField::LitFor(*state),
            Self::Haptics(_) => InputField::Haptics,
            Self::RapidAllTheWay(_) => InputField::RapidAllTheWay,
            Self::Profile(_) => InputField::Profile,
            Self::OnboardProfiles(_) => InputField::OnboardProfiles,
            Self::ArrowSwap(_) => InputField::ArrowSwap,
            Self::Light(zone, _) => InputField::Light(*zone),
            Self::Brightness(zone, _) => InputField::Brightness(*zone),
            Self::Layers(_) => InputField::Layers,
            Self::LayoutOptions(_) => InputField::LayoutOptions,
        }
    }
}

impl Offer {
    /// Whether `setting` is one this offer allows to be set.
    #[must_use]
    pub fn takes(&self, setting: &InputSetting) -> bool {
        self.read_only.is_none() && setting.field() == self.field && self.within(setting)
    }

    fn number(&self, value: u16) -> bool {
        match &self.limits {
            Limits::Choices(choices) => choices.contains(&value),
            Limits::Range { min, max, step } => on_step(value, *min, *max, *step),
            Limits::Fixed | Limits::Dpi { .. } | Limits::Light { .. } => false,
        }
    }

    fn resolutions(&self, all: &[Dpi], active: u8) -> bool {
        let Limits::Dpi {
            min,
            max,
            step,
            stages,
            fewest,
        } = &self.limits
        else {
            return false;
        };
        let fits = |v: u16| on_step(v, *min, *max, *step);
        usize::from(active) < all.len()
            && (usize::from(*fewest)..=usize::from(*stages)).contains(&all.len())
            && all.iter().all(|d| fits(d.x) && fits(d.y))
    }

    fn within(&self, setting: &InputSetting) -> bool {
        match setting {
            InputSetting::Dpi(dpi) => self.resolutions(&[*dpi], 0),
            InputSetting::Rotation(degrees) => rotations(&self.limits).contains(degrees),
            InputSetting::ReceiverLamp(shows) => self.number(shows.number()),
            InputSetting::ReceiverLamps(all) => all.iter().all(|l| self.number(l.number())),
            InputSetting::ScreenBrightness(percent) => self.number((*percent).into()),
            InputSetting::More(_, value) => match self.limits {
                Limits::Fixed => *value <= 1,
                Limits::Choices(_)
                | Limits::Range { .. }
                | Limits::Dpi { .. }
                | Limits::Light { .. } => self.number(*value),
            },
            // A wheel with two modes has no numbers.
            InputSetting::Wheel(mode) => match self.limits {
                Limits::Choices(_) => self.number(mode.number()),
                Limits::Fixed
                | Limits::Range { .. }
                | Limits::Dpi { .. }
                | Limits::Light { .. } => *mode != WheelMode::FineSteps,
            },
            InputSetting::DpiStages(s) => self.resolutions(&s.stages, s.active),
            InputSetting::PollingRate(v)
            | InputSetting::PointerSpeed(v)
            | InputSetting::LitFor(_, v)
            | InputSetting::SleepAfter(v)
            | InputSetting::Sleep(_, v)
            | InputSetting::KeySystem(KeySystems(v)) => self.number(*v),
            InputSetting::Debounce(v)
            | InputSetting::DpiShift(v)
            | InputSetting::DpiStart(v)
            | InputSetting::DpiActive(v)
            | InputSetting::WheelRelease(v)
            | InputSetting::WheelForce(v)
            | InputSetting::WheelStage(v)
            | InputSetting::Haptics(v)
            | InputSetting::Profile(v)
            | InputSetting::Brightness(_, v) => self.number(u16::from(*v)),
            InputSetting::DynamicSensitivity(_)
            | InputSetting::SensitivityCurve(_)
            | InputSetting::CrownSmooth(_)
            | InputSetting::WheelAcceleration(_)
            | InputSetting::SmartReel(_)
            | InputSetting::StraightLines(_)
            | InputSetting::MotionSync(_)
            | InputSetting::RippleControl(_)
            | InputSetting::ScrollReversed(_)
            | InputSetting::ThumbWheelReversed(_)
            | InputSetting::KeysLit(_)
            | InputSetting::KeyOff(..)
            | InputSetting::PerformanceMode(_)
            | InputSetting::RapidAllTheWay(_)
            | InputSetting::FnKeysFirst(_)
            | InputSetting::OnboardProfiles(_)
            | InputSetting::ArrowSwap(_) => self.limits == Limits::Fixed,
            InputSetting::SensorMode(mode) => self.number(mode.number()),
            // `Fixed`: every height without a scale.
            InputSetting::LiftOff(height) => {
                (self.limits == Limits::Fixed && LiftOff::ALL.contains(height))
                    || self.number(height.number())
            }
            // As many as there are stages, which only the device knows.
            InputSetting::StageColours(all) => self.limits == Limits::Fixed && !all.is_empty(),
            InputSetting::KeyLight(light) => light.number().is_some_and(|n| self.number(n)),
            InputSetting::Layers(_) | InputSetting::LayoutOptions(_) => false,
            InputSetting::Light(_, light) => match &self.limits {
                Limits::Light {
                    effects,
                    speeds,
                    timed,
                    colours,
                } => {
                    let has_speed = timed.is_empty() || timed.contains(&light.effect);
                    effects.contains(&light.effect)
                        && light.speed.is_none_or(|s| s <= *speeds && has_speed)
                        && (light.second.is_some() == (light.effect == LightEffect::BreathingTwo))
                        && (*colours || light.colour.is_none())
                }
                Limits::Fixed | Limits::Choices(_) | Limits::Range { .. } | Limits::Dpi { .. } => {
                    false
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(field: InputField, limits: Limits) -> Offer {
        Offer {
            field,
            limits,
            read_only: None,
            kept: true,
        }
    }

    #[test]
    fn an_angle_and_a_mode_have_numbers() {
        for degrees in i8::MIN..=i8::MAX {
            assert_eq!(rotation_of(rotation_number(degrees)), Some(degrees));
        }
        assert_eq!(rotation_of(256), None);
        let (min, max) = (rotation_number(-30), rotation_number(30));
        let turned = offer(InputField::Rotation, Limits::Range { min, max, step: 1 });
        let takes = |d| turned.takes(&InputSetting::Rotation(d));
        assert!(takes(-30) && takes(0) && takes(30) && !takes(-31) && !takes(31));
        let turned = offer(InputField::Rotation, Limits::Fixed);
        let takes = |d| turned.takes(&InputSetting::Rotation(d));
        assert!(takes(-44) && takes(44) && !takes(-45) && !takes(45));
        for mode in [SensorMode::OF_MCHOSE, SensorMode::OF_ATK].concat() {
            assert_eq!(SensorMode::of_number(mode.number()), Some(mode));
        }
        assert_eq!(SensorMode::of_number(6), None);
    }

    #[test]
    fn an_offer_takes_only_its_own_setting_within_its_limits() {
        let sleep = offer(
            InputField::SleepAfter,
            Limits::Range {
                min: 60,
                max: 900,
                step: 60,
            },
        );
        assert!(sleep.takes(&InputSetting::SleepAfter(300)));
        for wrong in [0, 59, 61, 901, 960] {
            assert!(!sleep.takes(&InputSetting::SleepAfter(wrong)), "{wrong}");
        }
        assert!(!sleep.takes(&InputSetting::PollingRate(300)));
        let mut told = sleep;
        told.read_only = Some("why".to_owned());
        assert!(!told.takes(&InputSetting::SleepAfter(300)));
    }

    #[test]
    fn stages_must_exist_and_fit() {
        let limits = Limits::Dpi {
            min: 100,
            max: 30_000,
            step: 50,
            stages: 5,
            fewest: 1,
        };
        let stages = offer(InputField::DpiStages, limits);
        let of = |n: usize, x: u16, active: u8| {
            InputSetting::DpiStages(DpiStages {
                stages: vec![Dpi { x, y: 800 }; n],
                active,
            })
        };
        assert!(stages.takes(&of(5, 1600, 4)));
        assert!(!stages.takes(&of(5, 1600, 5)));
        assert!(!stages.takes(&of(6, 1600, 0)));
        assert!(!stages.takes(&of(0, 1600, 0)));
        assert!(!stages.takes(&of(1, 1601, 0)));
    }

    #[test]
    fn a_list_of_stages_whose_number_stays_takes_no_other_number() {
        let limits = Limits::Dpi {
            min: 100,
            max: 30_000,
            step: 50,
            stages: 4,
            fewest: 4,
        };
        let stages = offer(InputField::DpiStages, limits);
        let takes = |n: usize| {
            stages.takes(&InputSetting::DpiStages(DpiStages {
                stages: vec![Dpi { x: 800, y: 800 }; n],
                active: 0,
            }))
        };
        assert!(takes(4) && !takes(3) && !takes(5));
    }

    #[test]
    fn a_height_is_a_word_or_a_number_and_an_offer_takes_only_its_own() {
        for height in [
            LiftOff::Low,
            LiftOff::High,
            LiftOff::Height(7),
            LiftOff::Height(17),
        ] {
            assert_eq!(LiftOff::of_number(height.number()), Some(height));
        }
        assert_eq!(LiftOff::of_number(3), None);
        let words = offer(InputField::LiftOff, Limits::Fixed);
        let scale = offer(
            InputField::LiftOff,
            Limits::Range {
                min: 7,
                max: 17,
                step: 1,
            },
        );
        let (low, twelve) = (LiftOff::Low, LiftOff::Height(12));
        assert!(
            words.takes(&InputSetting::LiftOff(low))
                && !words.takes(&InputSetting::LiftOff(twelve))
        );
        assert!(
            scale.takes(&InputSetting::LiftOff(twelve))
                && !scale.takes(&InputSetting::LiftOff(low))
        );
        assert!(!scale.takes(&InputSetting::LiftOff(LiftOff::Height(18))));
    }

    #[test]
    fn a_light_takes_the_listed_effects() {
        let zone = LightZone::Logo;
        let limits = Limits::Light {
            effects: vec![LightEffect::Off, LightEffect::Static],
            speeds: 0,
            timed: Vec::new(),
            colours: false,
        };
        let light = offer(InputField::Light(zone), limits);
        let of = |effect, speed| {
            InputSetting::Light(
                zone,
                Light {
                    effect,
                    colour: None,
                    second: None,
                    speed,
                },
            )
        };
        assert!(light.takes(&of(LightEffect::Static, None)));
        assert!(!light.takes(&of(LightEffect::Wave, None)));
        assert!(!light.takes(&of(LightEffect::Static, Some(1))));
    }

    #[test]
    fn a_set_of_systems_has_names_or_is_not_known() {
        let mixed = KeySystems(0x0500);
        assert_eq!(mixed.names().collect::<Vec<_>>(), ["Windows", "Linux"]);
        assert!(mixed.is_known() && KeySystems(0xFF01).is_known());
        for unknown in [0, 0x0002, 0x0102] {
            assert!(!KeySystems(unknown).is_known(), "{unknown:#x}");
        }
        let one = offer(InputField::KeySystem, Limits::Choices(vec![0x0500, 0x2000]));
        assert!(one.takes(&InputSetting::KeySystem(mixed)));
        assert!(!one.takes(&InputSetting::KeySystem(KeySystems(0x0100))));
    }
}
