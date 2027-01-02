//! What `dcx input set` takes. Which values a device takes is known only once it was asked, so a wrong one is
//! answered with the right ones (`input.rs`).

use clap::{Subcommand, ValueEnum};
use dc_api::input_devices::{
    Colour, Dpi, DpiStages, InputField, InputSetting, InputSettings, KeyLight, KeySystems,
    LampShows, LiftOff, Light, LightEffect, LightZone, Limits, LitWhile, LockKey, More,
    NEVER_FREED, SensitivityCurve, SensorMode, SleepTimer, WheelMode, field_word, zone_word,
};

use crate::input::{current, light_of};

/// A setting of a mouse or keyboard to change. `dcx input status <device>` shows which ones the device has and
/// the values each takes.
#[derive(Debug, Subcommand)]
pub(crate) enum InputChange {
    /// The resolution now.
    Dpi {
        /// One number for both axes, or `<x>x<y>`: 1600 or 1600x800.
        #[arg(value_parser = dpi)]
        dpi: Dpi,
    },
    /// The resolutions the DPI button goes through.
    DpiStages {
        /// Every stage in order, with commas: 800,1600,3200. Each as for `dpi`.
        #[arg(required = true, value_delimiter = ',', value_parser = dpi)]
        stages: Vec<Dpi>,
        /// The stage to use now, from 1. Without it, the one with the same number as now.
        #[arg(long, value_name = "N")]
        active: Option<u8>,
    },
    /// The colour of each DPI stage, which the light of the mouse shows.
    StageColours {
        /// One for each stage, such as `ff0000 00ff00`.
        #[arg(required = true, value_delimiter = ',', value_parser = colour)]
        colours: Vec<Colour>,
    },
    /// The stage that is used while a button that does `dpi-shift` is held.
    DpiShift {
        /// Its number, from 1.
        stage: u8,
    },
    /// The stage the mouse begins with when it is switched on.
    DpiStart {
        /// Its number, from 1.
        stage: u8,
    },
    /// Choose which DPI stage hardware profile 1 uses.
    DpiActive {
        /// Its number, from 1.
        stage: u8,
    },
    /// How far above the pad the mouse still follows, in every stage.
    LiftOff {
        /// `low`, `medium` or `high`; on a mouse with a scale, millimetres such as `1.2`.
        #[arg(value_parser = lift_off)]
        height: LiftOff,
    },
    /// How often it reports to the computer, in Hz.
    PollingRate {
        /// Hz, as `status` lists them.
        hertz: u16,
    },
    /// How long without use until it sleeps.
    SleepAfter {
        /// `never`, seconds, or minutes with an m: 300 or 5m.
        #[arg(value_parser = seconds)]
        time: u16,
    },
    /// One of the sleep timers of a keyboard that sleeps in steps.
    Sleep {
        /// Which one: when its lights go off or when it sleeps, by its receiver or by Bluetooth.
        timer: TimerArg,
        /// As for `sleep-after`.
        #[arg(value_parser = seconds)]
        time: u16,
    },
    /// Whether W, A, S, D and the arrow keys have changed places.
    ArrowSwap {
        /// On or off.
        state: Switch,
    },
    /// Whether the profiles stored on the mouse decide on DPI and polling rate, or the computer.
    OnboardProfiles {
        /// On or off.
        state: Switch,
    },
    /// How long a key must be quiet before it counts again, in milliseconds.
    Debounce {
        /// Milliseconds.
        ms: u8,
    },
    /// Whether the mouse makes an almost straight movement straight.
    StraightLines {
        /// On or off.
        state: Switch,
    },
    /// Whether the sensor reads in step with the reports to the computer.
    MotionSync {
        /// On or off.
        state: Switch,
    },
    /// Whether the mouse smooths the small trembling of the pointer at a high DPI.
    RippleControl {
        /// On or off.
        state: Switch,
    },
    /// How hard the sensor of the mouse works, by the maker's names. A faster one can use more battery.
    SensorMode {
        /// One of the maker's names.
        mode: SensorArg,
    },
    /// How the wheel turns.
    Wheel {
        /// In steps or freely; some wheels also have fine steps.
        mode: WheelArg,
    },
    /// Whether a fast turn of the wheel scrolls further.
    WheelAcceleration {
        /// On or off.
        state: Switch,
    },
    /// Whether a fast turn of the wheel frees it.
    SmartReel {
        /// On or off.
        state: Switch,
    },
    /// How far the sensor is turned in the mouse, for a hand that holds it at an angle.
    Rotation {
        /// Degrees, from -44 to 44, on MCHOSE mice from -30 to 30; 0 is not turned. To which side a number above 0 turns no source says of those: try a small one first.
        #[arg(allow_negative_numbers = true)]
        degrees: i8,
    },
    /// Whether the pointer goes further when the mouse is moved faster.
    DynamicSensitivity {
        /// On or off.
        state: Switch,
    },
    /// How it does that, while `dynamic-sensitivity` is on.
    SensitivityCurve {
        /// Which way.
        curve: CurveArg,
    },
    /// What the lamp of the receiver shows.
    ReceiverLamp {
        /// What.
        shows: LampArg,
    },
    /// What the three lamps of the receiver show.
    ReceiverLamps {
        /// From left to right, with commas: battery,connection,nothing.
        #[arg(required = true, value_delimiter = ',')]
        shows: Vec<LampArg>,
    },
    /// How bright the small screen of the keyboard is.
    ScreenBrightness {
        /// Percent.
        percent: u8,
    },
    /// Whether the crown of the keyboard turns smoothly. If not, it turns in steps.
    CrownSmooth {
        /// On or off.
        state: Switch,
    },
    /// A setting that only a few models have, by the words that `dcx input show` has for it.
    More {
        /// Which one, such as `dial`.
        #[arg(value_parser = more)]
        name: More,
        /// A number, `on`, `off`, `never`, or a word that `dcx input show` names.
        value: String,
    },
    /// How fast a turn must be to free the wheel. It then turns freely until it stops.
    WheelRelease {
        /// Quarter turns a second, from 2 to 49, or `never`.
        #[arg(value_parser = release)]
        speed: u8,
    },
    /// How strongly the wheel holds between its steps.
    WheelForce {
        /// Percent of the most it can, from 1 to 100.
        percent: u8,
    },
    /// The stage of a wheel that has numbered ones: how it feels when it turns. How many there are is set in the maker's
    /// app: a higher number may do nothing.
    WheelStage {
        /// The number of the stage, from 1.
        stage: u8,
    },
    /// How bright the light of an office keyboard is.
    KeyLight {
        /// `automatic`, or a level: 0 is dark.
        #[arg(value_parser = key_light)]
        light: KeyLight,
    },
    /// Whether the light of an office keyboard is on at all, on one whose level cannot be chosen.
    KeysLit {
        /// On or off.
        state: Switch,
    },
    /// Whether the mouse reacts as fast as it can. That uses more battery; off saves the battery.
    PerformanceMode {
        /// On or off.
        state: Switch,
    },
    /// Whether the wheel scrolls the other way round.
    ScrollReversed {
        /// On or off.
        state: Switch,
    },
    /// Whether the wheel for the thumb scrolls the other way round.
    ThumbWheelReversed {
        /// On or off.
        state: Switch,
    },
    /// How far the pointer goes, on a device whose DPI cannot be chosen.
    PointerSpeed {
        /// Percent of the usual speed.
        percent: u16,
    },
    /// Whether F1 to F12 are those keys. If not, they do what is printed beside it, and need Fn to be F1 to F12.
    FnKeysFirst {
        /// On or off.
        state: Switch,
    },
    /// Whether a key of an office keyboard does nothing.
    KeyOff {
        /// Which one.
        key: LockArg,
        /// `on`: it does nothing.
        state: Switch,
    },
    /// Which computer system the keys of an office keyboard are for. What some of them type depends on it.
    KeySystem {
        /// Its name: windows, macos, linux, ios, android, chromeos.
        system: String,
    },
    /// How long the light of an office keyboard stays on.
    LitFor {
        /// While what.
        #[arg(id = "while", value_name = "WHILE")]
        state: LitArg,
        /// Seconds, or minutes with an m: 30 or 5m.
        #[arg(value_parser = seconds)]
        time: u16,
    },
    /// How strongly the mouse shakes.
    Haptics {
        /// Percent of the most it can; 0 is not at all.
        percent: u8,
    },
    /// Whether a key with rapid trigger goes on with it until it is let go all the way.
    RapidAllTheWay {
        /// On or off.
        state: Switch,
    },
    /// The profile on the device that is used.
    Profile {
        /// Its number, from 1.
        number: u8,
    },
    /// What a light does.
    Light {
        /// The effect.
        effect: EffectArg,
        /// The colour, second: None, as rrggbb: ff8000. Without it, the one the light has now.
        #[arg(long, visible_alias = "color", value_parser = colour)]
        colour: Option<Colour>,
        /// The second colour of `breathing-two`.
        #[arg(long, value_name = "COLOUR", value_parser = colour)]
        second: Option<Colour>,
        /// How fast, from 0 to the highest `status` shows.
        #[arg(long)]
        speed: Option<u8>,
        /// Which light; needed when the device has more than one.
        #[arg(long)]
        zone: Option<ZoneArg>,
    },
    /// How bright a light is.
    Brightness {
        /// Percent.
        percent: u8,
        /// Which light; needed when the device has more than one.
        #[arg(long)]
        zone: Option<ZoneArg>,
    },
}

/// On or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Switch {
    /// On.
    On,
    /// Off.
    Off,
}

/// A key that can be switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum LockArg {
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

impl LockArg {
    const fn key(self) -> LockKey {
        match self {
            Self::CapsLock => LockKey::CapsLock,
            Self::NumLock => LockKey::NumLock,
            Self::ScrollLock => LockKey::ScrollLock,
            Self::Insert => LockKey::Insert,
            Self::Windows => LockKey::Windows,
        }
    }
}

/// When the light of a keyboard goes off by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum LitArg {
    /// The hands are away from it.
    HandsAway,
    /// The hands are near it and type nothing.
    HandsNear,
    /// It is on its cable.
    Charging,
}

impl LitArg {
    const fn state(self) -> LitWhile {
        match self {
            Self::HandsAway => LitWhile::HandsAway,
            Self::HandsNear => LitWhile::HandsNear,
            Self::Charging => LitWhile::Charging,
        }
    }
}

/// A sleep timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TimerArg {
    /// The lights go off, by its receiver.
    LightsReceiver,
    /// The lights go off, by Bluetooth.
    LightsBluetooth,
    /// It sleeps, by its receiver.
    DeepReceiver,
    /// It sleeps, by Bluetooth.
    DeepBluetooth,
}

impl TimerArg {
    const fn timer(self) -> SleepTimer {
        match self {
            Self::LightsReceiver => SleepTimer::LightsReceiver,
            Self::LightsBluetooth => SleepTimer::LightsBluetooth,
            Self::DeepReceiver => SleepTimer::DeepReceiver,
            Self::DeepBluetooth => SleepTimer::DeepBluetooth,
        }
    }
}

/// How hard a sensor works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SensorArg {
    /// "Performance".
    Performance,
    /// "eSports".
    Esports,
    /// "Ultra".
    Ultra,
    /// "Basic Mode" of ATK.
    Basic,
    /// "Competitive" of ATK.
    Competitive,
    /// "Competitive Max" of ATK.
    CompetitiveMax,
}

/// How the wheel turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum WheelArg {
    /// In steps.
    Steps,
    /// Freely.
    Free,
    /// In fine steps.
    FineSteps,
}

/// How the pointer goes further with a faster hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CurveArg {
    /// Evenly.
    Classic,
    /// More at first, and less later.
    Natural,
    /// From one speed on, at once.
    Jump,
}

impl CurveArg {
    const fn curve(self) -> SensitivityCurve {
        match self {
            Self::Classic => SensitivityCurve::Classic,
            Self::Natural => SensitivityCurve::Natural,
            Self::Jump => SensitivityCurve::Jump,
        }
    }
}

/// What a lamp of a receiver shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum LampArg {
    /// It is off.
    Nothing,
    /// The battery.
    Battery,
    /// Only a low battery.
    LowBattery,
    /// How good the connection is.
    Connection,
    /// How often the mouse reports.
    PollingRate,
    /// The DPI stage.
    DpiStage,
}

impl LampArg {
    const fn shows(self) -> LampShows {
        match self {
            Self::Nothing => LampShows::Nothing,
            Self::Battery => LampShows::Battery,
            Self::LowBattery => LampShows::LowBattery,
            Self::Connection => LampShows::Connection,
            Self::PollingRate => LampShows::PollingRate,
            Self::DpiStage => LampShows::DpiStage,
        }
    }
}

/// What a light does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum EffectArg {
    /// The light is off.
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
    /// The same in colours that the device chooses.
    BreathingRandom,
    /// A wave the other way.
    WaveBack,
    /// Single keys light up here and there.
    Starlight,
    /// A ring of light around a key that is pressed.
    Ripple,
}

impl EffectArg {
    const fn effect(self) -> LightEffect {
        match self {
            Self::Off => LightEffect::Off,
            Self::Static => LightEffect::Static,
            Self::Breathing => LightEffect::Breathing,
            Self::Spectrum => LightEffect::Spectrum,
            Self::Wave => LightEffect::Wave,
            Self::Reactive => LightEffect::Reactive,
            Self::BreathingTwo => LightEffect::BreathingTwo,
            Self::BreathingRandom => LightEffect::BreathingRandom,
            Self::WaveBack => LightEffect::WaveBack,
            Self::Starlight => LightEffect::Starlight,
            Self::Ripple => LightEffect::Ripple,
        }
    }
}

/// A part of the device with its own light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ZoneArg {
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
    /// Below the keys of a keyboard.
    Below,
}

impl ZoneArg {
    const fn zone(self) -> LightZone {
        match self {
            Self::Whole => LightZone::Whole,
            Self::Logo => LightZone::Logo,
            Self::Wheel => LightZone::Wheel,
            Self::Strip => LightZone::Strip,
            Self::Keys => LightZone::Keys,
            Self::Sides => LightZone::Sides,
            Self::Below => LightZone::Below,
        }
    }
}

fn dpi(text: &str) -> Result<Dpi, String> {
    let (x, y) = text.split_once('x').unwrap_or((text, text));
    match (x.trim().parse(), y.trim().parse()) {
        (Ok(x), Ok(y)) => Ok(Dpi { x, y }),
        (Ok(_) | Err(_), _) => Err("give a number such as 1600, or 1600x800".to_owned()),
    }
}

fn seconds(text: &str) -> Result<u16, String> {
    let time = match text.strip_suffix('m') {
        _ if text == "never" => Some(0),
        // 0 is never, which has its own word.
        Some(minutes) => minutes.parse().ok().and_then(|m: u16| m.checked_mul(60)),
        None => text.parse().ok(),
    };
    time.filter(|t| *t != 0 || text == "never")
        .ok_or_else(|| "give \"never\", seconds, or minutes such as 5m".to_owned())
}

fn lift_off(text: &str) -> Result<LiftOff, String> {
    let wrong = || "give low, medium or high, or millimetres such as 1.2".to_owned();
    match text {
        "low" => return Ok(LiftOff::Low),
        "medium" => return Ok(LiftOff::Medium),
        "high" => return Ok(LiftOff::High),
        _ => {}
    }
    let (whole, tenth) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if tenth.len() != 1 || !digits(whole) || !digits(tenth) {
        return Err(wrong());
    }
    let tenths = format!("{whole}{tenth}").parse().ok();
    match tenths.and_then(LiftOff::of_number) {
        Some(height @ LiftOff::Height(_)) => Ok(height),
        _ => Err(wrong()),
    }
}

fn more(text: &str) -> Result<More, String> {
    let words = || More::ALL.map(More::word).join(", ");
    More::of_word(text).ok_or_else(|| format!("give one of: {}", words()))
}

fn release(text: &str) -> Result<u8, String> {
    if text == "never" {
        return Ok(NEVER_FREED);
    }
    let speed = text.parse().ok().filter(|v| *v != NEVER_FREED);
    speed.ok_or_else(|| "give a number, such as 10, or never".to_owned())
}

fn key_light(text: &str) -> Result<KeyLight, String> {
    if text == "automatic" {
        return Ok(KeyLight::Automatic);
    }
    let level = text.parse().map(KeyLight::Level);
    level.map_err(|_| "give a level, such as 3, or automatic".to_owned())
}

pub(crate) fn colour(text: &str) -> Result<Colour, String> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    let digits = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    let number = u32::from_str_radix(hex, 16).ok().filter(|_| digits);
    let [_, r, g, b] = number
        .ok_or_else(|| "give six hex digits, such as ff8000".to_owned())?
        .to_be_bytes();
    Ok(Colour { r, g, b })
}

/// The way of the keys for the system with this name, of those that the device has. Without any, its own answer says that.
fn key_system(name: &str, has: &InputSettings) -> Result<KeySystems, String> {
    let offer = has.offers.iter().find(|o| o.field == InputField::KeySystem);
    let Some(Limits::Choices(all)) = offer.map(|o| &o.limits) else {
        return Ok(KeySystems(0));
    };
    let mut ways = all.iter().map(|v| KeySystems(*v));
    let is = |system: &str| system.eq_ignore_ascii_case(name);
    ways.find(|w| w.names().any(is))
        .ok_or_else(|| "give the name of a system that it has, such as windows".to_owned())
}

/// What people count from 1, as the device counts it.
fn index(number: u8, what: &str) -> Result<u8, String> {
    number
        .checked_sub(1)
        .ok_or_else(|| format!("The first {what} is 1."))
}

/// The light to change: the one named, or the only one the device has.
fn zone(
    asked: Option<ZoneArg>,
    has: &InputSettings,
    field: fn(LightZone) -> InputField,
) -> Result<LightZone, String> {
    if let Some(zone) = asked {
        return Ok(zone.zone());
    }
    let mut zones = has.offers.iter().filter_map(|o| match o.field {
        InputField::Light(zone) | InputField::Brightness(zone) if o.field == field(zone) => {
            Some(zone)
        }
        InputField::Light(_)
        | InputField::Brightness(_)
        | InputField::Dpi
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::PollingRate
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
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
        | InputField::Profile => None,
    });
    let first = zones.next();
    let others: Vec<&str> = zones.map(zone_word).collect();
    match first {
        Some(first) if !others.is_empty() => Err(format!(
            "This device has more than one light. Give --zone {}, {}.",
            zone_word(first),
            others.join(", ")
        )),
        // Without any, the device's own answer says that it has none.
        first => Ok(first.unwrap_or(LightZone::Whole)),
    }
}

impl InputChange {
    /// The setting to ask for, on a device that `has` these.
    pub(crate) fn setting(&self, has: &InputSettings) -> Result<InputSetting, String> {
        Ok(match self {
            Self::Dpi { dpi } => InputSetting::Dpi(*dpi),
            Self::DpiStages { stages, active } => InputSetting::DpiStages(DpiStages {
                stages: stages.clone(),
                active: active_stage(*active, stages.len(), has)?,
            }),
            Self::StageColours { colours } => InputSetting::StageColours(colours.clone()),
            Self::DpiShift { stage } => InputSetting::DpiShift(index(*stage, "stage")?),
            Self::DpiStart { stage } => InputSetting::DpiStart(index(*stage, "stage")?),
            Self::DpiActive { stage } => InputSetting::DpiActive(index(*stage, "stage")?),
            Self::LiftOff { height } => InputSetting::LiftOff(*height),
            Self::PollingRate { hertz } => InputSetting::PollingRate(*hertz),
            Self::SleepAfter { time } => InputSetting::SleepAfter(*time),
            Self::Sleep { timer, time } => InputSetting::Sleep(timer.timer(), *time),
            Self::OnboardProfiles { state } => InputSetting::OnboardProfiles(*state == Switch::On),
            Self::ArrowSwap { state } => InputSetting::ArrowSwap(*state == Switch::On),
            Self::StraightLines { state } => InputSetting::StraightLines(*state == Switch::On),
            Self::MotionSync { state } => InputSetting::MotionSync(*state == Switch::On),
            Self::RippleControl { state } => InputSetting::RippleControl(*state == Switch::On),
            Self::SensorMode { mode } => InputSetting::SensorMode(mode.mode()),
            Self::Debounce { ms } => InputSetting::Debounce(*ms),
            Self::Wheel { mode } => InputSetting::Wheel(match mode {
                WheelArg::Steps => WheelMode::Steps,
                WheelArg::Free => WheelMode::Free,
                WheelArg::FineSteps => WheelMode::FineSteps,
            }),
            Self::Rotation { degrees } => InputSetting::Rotation(*degrees),
            Self::DynamicSensitivity { state } => {
                InputSetting::DynamicSensitivity(*state == Switch::On)
            }
            Self::SensitivityCurve { curve } => InputSetting::SensitivityCurve(curve.curve()),
            Self::ReceiverLamp { shows } => InputSetting::ReceiverLamp(shows.shows()),
            Self::ReceiverLamps { shows } => InputSetting::ReceiverLamps(three_lamps(shows)?),
            Self::ScreenBrightness { percent } => InputSetting::ScreenBrightness(*percent),
            Self::More { name, value } => InputSetting::More(*name, more_value(*name, value)?),
            Self::CrownSmooth { state } => InputSetting::CrownSmooth(*state == Switch::On),
            Self::WheelAcceleration { state } => {
                InputSetting::WheelAcceleration(*state == Switch::On)
            }
            Self::SmartReel { state } => InputSetting::SmartReel(*state == Switch::On),
            Self::WheelRelease { speed } => InputSetting::WheelRelease(*speed),
            Self::WheelForce { percent } => InputSetting::WheelForce(*percent),
            Self::KeysLit { state } => InputSetting::KeysLit(*state == Switch::On),
            Self::PerformanceMode { state } => InputSetting::PerformanceMode(*state == Switch::On),
            Self::WheelStage { stage } => InputSetting::WheelStage(*stage),
            Self::KeyLight { light } => InputSetting::KeyLight(*light),
            Self::ScrollReversed { state } => InputSetting::ScrollReversed(*state == Switch::On),
            Self::ThumbWheelReversed { state } => {
                InputSetting::ThumbWheelReversed(*state == Switch::On)
            }
            Self::PointerSpeed { percent } => InputSetting::PointerSpeed(*percent),
            Self::FnKeysFirst { state } => InputSetting::FnKeysFirst(*state == Switch::On),
            Self::KeyOff { key, state } => InputSetting::KeyOff(key.key(), *state == Switch::On),
            Self::KeySystem { system } => InputSetting::KeySystem(key_system(system, has)?),
            Self::LitFor { state, time } => InputSetting::LitFor(state.state(), *time),
            Self::Haptics { percent } => InputSetting::Haptics(*percent),
            Self::RapidAllTheWay { state } => InputSetting::RapidAllTheWay(*state == Switch::On),
            Self::Profile { number } => InputSetting::Profile(index(*number, "profile")?),
            Self::Light {
                effect,
                colour,
                second,
                speed,
                zone: asked,
            } => {
                let zone = zone(*asked, has, InputField::Light)?;
                let given = Light {
                    effect: effect.effect(),
                    colour: *colour,
                    second: *second,
                    speed: *speed,
                };
                InputSetting::Light(zone, complete(given, zone, has)?)
            }
            Self::Brightness {
                percent,
                zone: asked,
            } => InputSetting::Brightness(zone(*asked, has, InputField::Brightness)?, *percent),
        })
    }
}

impl SensorArg {
    fn mode(self) -> SensorMode {
        match self {
            Self::Performance => SensorMode::Performance,
            Self::Esports => SensorMode::Esports,
            Self::Ultra => SensorMode::Ultra,
            Self::Basic => SensorMode::Basic,
            Self::Competitive => SensorMode::Competitive,
            Self::CompetitiveMax => SensorMode::CompetitiveMax,
        }
    }
}

fn three_lamps(shows: &[LampArg]) -> Result<[LampShows; 3], String> {
    let all: Vec<LampShows> = shows.iter().map(|l| l.shows()).collect();
    let three = all.try_into();
    three.map_err(|_| "Give three, one for each lamp.".to_owned())
}

fn more_value(name: More, value: &str) -> Result<u16, String> {
    let known = name.value_of(value);
    known.ok_or_else(|| format!("{} has no value {value}.", name.word()))
}

fn active_stage(asked: Option<u8>, stages: usize, has: &InputSettings) -> Result<u8, String> {
    let active = match (asked, current(has, InputField::DpiStages)) {
        (Some(number), _) => Some(index(number, "stage")?),
        (None, Some(InputSetting::DpiStages(now))) => Some(now.active),
        (None, _) => None,
    };
    active
        .filter(|a| usize::from(*a) < stages)
        .ok_or_else(|| format!("Say which stage to use now: --active 1 to {stages}."))
}

/// `given` with what was left out taken from the light as it is now, where that still means the same.
fn complete(given: Light, zone: LightZone, has: &InputSettings) -> Result<Light, String> {
    let field = InputField::Light(zone);
    let now = current(has, field).and_then(light_of);
    let same = now.filter(|n| n.effect == given.effect);
    let one_colour = given.effect == LightEffect::Static;
    // Both are one colour, so it stays when only the effect changes.
    let keeps = one_colour || given.effect == LightEffect::Breathing;
    let from = if keeps { now } else { same };
    let light = Light {
        effect: given.effect,
        colour: given.colour.or(from.and_then(|n| n.colour)),
        second: given.second.or(same.and_then(|n| n.second)),
        speed: given.speed.or(same.and_then(|n| n.speed)),
    };
    let offered = has.offers.iter().any(|o| o.field == field);
    let two = given.effect == LightEffect::BreathingTwo;
    if two && offered && (light.colour.is_none() || light.second.is_none()) {
        return Err("Give both colours: --colour ff8000 --second 0040ff.".to_owned());
    }
    if one_colour && offered && light.colour.is_none() {
        return Err(format!(
            "Give the colour of the {}: --colour ff8000.",
            field_word(field)
        ));
    }
    Ok(light)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use dc_api::input_devices::{LightTraits, Offer, effect_word, timer_word, wheel_word};
    use dc_core::{Freshness, Reading, Timestamp, WriteState};

    use super::*;

    #[test]
    fn values_are_read_as_written() {
        assert_eq!(dpi("1600"), Ok(Dpi { x: 1600, y: 1600 }));
        assert_eq!(dpi("1600x800"), Ok(Dpi { x: 1600, y: 800 }));
        assert_eq!(seconds("never"), Ok(0));
        assert_eq!(seconds("5m"), Ok(300));
        assert_eq!(seconds("90"), Ok(90));
        let (r, g, b) = (0xFF, 0x80, 0);
        assert_eq!(colour("#ff8000"), Ok(Colour { r, g, b }));
        for wrong in ["", "x", "1600x", "-1", "70000", "1x2x3"] {
            assert!(dpi(wrong).is_err(), "{wrong}");
        }
        assert_eq!(release("never"), Ok(255));
        assert_eq!(release("10"), Ok(10));
        for wrong in ["", "255", "256", "-1", "x"] {
            assert!(release(wrong).is_err(), "{wrong}");
        }
        assert_eq!(lift_off("medium"), Ok(LiftOff::Medium));
        assert_eq!(lift_off("1.2"), Ok(LiftOff::Height(12)));
        assert_eq!(lift_off("1"), Ok(LiftOff::Height(10)));
        for wrong in ["", ".", "1.25", "-1", "0.1", "30", "x", "+1.2", "1.x"] {
            assert!(lift_off(wrong).is_err(), "{wrong}");
        }
        for wrong in ["", "0", "0m", "m", "2000m", "-5"] {
            assert!(seconds(wrong).is_err(), "{wrong}");
        }
        for wrong in ["", "ff80", "+f8000", "ff80000", "gggggg"] {
            assert!(colour(wrong).is_err(), "{wrong}");
        }
    }

    // The CLI counts the active stage from 1, as it does for all DPI stages.
    #[test]
    fn the_active_stage_can_be_changed_on_its_own() {
        let has = lights(&[]);
        assert_eq!(
            InputChange::DpiActive { stage: 3 }.setting(&has),
            Ok(InputSetting::DpiActive(2))
        );
        assert!(InputChange::DpiActive { stage: 0 }.setting(&has).is_err());
    }

    // What `status` and the JSON say can be given back.
    #[test]
    fn the_words_are_the_ones_that_are_shown() {
        let word = |v: Option<clap::builder::PossibleValue>| v.unwrap().get_name().to_owned();
        for e in EffectArg::value_variants() {
            assert_eq!(word(e.to_possible_value()), effect_word(e.effect()));
        }
        for t in TimerArg::value_variants() {
            assert_eq!(word(t.to_possible_value()), timer_word(t.timer()));
        }
        for z in ZoneArg::value_variants() {
            assert_eq!(word(z.to_possible_value()), zone_word(z.zone()));
        }
        assert_eq!(
            word(WheelArg::Free.to_possible_value()),
            wheel_word(WheelMode::Free)
        );
    }

    fn lights(zones: &[(LightZone, Light)]) -> InputSettings {
        let offer = |zone| Offer {
            field: InputField::Light(zone),
            limits: Limits::Fixed,
            read_only: None,
            kept: true,
        };
        let value = |(zone, light): &(LightZone, Light)| {
            let reading = Reading::Value {
                value: WriteState::Confirmed(InputSetting::Light(*zone, *light)),
                freshness: Freshness::Snapshot {
                    read_at: Timestamp::from_millis(0),
                },
            };
            (InputField::Light(*zone), reading)
        };
        InputSettings {
            offers: zones.iter().map(|z| offer(z.0)).collect(),
            values: zones.iter().map(value).collect::<BTreeMap<_, _>>(),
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
        }
    }

    #[test]
    fn what_a_light_was_not_told_comes_from_the_light_or_is_asked_for() {
        let red = Some(Colour { r: 255, g: 0, b: 0 });
        let light = |effect, colour, speed| Light {
            effect,
            colour,
            second: None,
            speed,
        };
        let change = |effect, speed, zone| InputChange::Light {
            effect,
            colour: None,
            second: None,
            speed,
            zone,
        };
        let breathing = light(LightEffect::Breathing, red, Some(1));
        let logo = lights(&[(LightZone::Logo, breathing)]);
        assert_eq!(
            change(EffectArg::Static, None, None).setting(&logo),
            Ok(InputSetting::Light(
                LightZone::Logo,
                light(LightEffect::Static, red, None)
            ))
        );
        assert_eq!(
            change(EffectArg::Breathing, Some(2), None).setting(&logo),
            Ok(InputSetting::Light(
                LightZone::Logo,
                light(LightEffect::Breathing, red, Some(2))
            ))
        );
        let off = light(LightEffect::Off, None, None);
        let two = lights(&[(LightZone::Logo, off), (LightZone::Wheel, off)]);
        let error = change(EffectArg::Off, None, None).setting(&two);
        assert!(error.unwrap_err().contains("--zone logo, wheel"));
        let error = change(EffectArg::Static, None, Some(ZoneArg::Wheel)).setting(&two);
        assert!(error.unwrap_err().contains("--colour"));
    }

    fn having(offers: Vec<Offer>) -> InputSettings {
        InputSettings {
            offers,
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
        }
    }

    #[test]
    fn a_setting_of_few_models_is_given_by_its_words() {
        let none = having(Vec::new());
        let ask = |name: &str, value: &str| {
            let name = more(name)?;
            let value = value.to_owned();
            InputChange::More { name, value }.setting(&none)
        };
        let dial = InputSetting::More(More::Dial, 1);
        assert_eq!(ask("dial", "tracks"), Ok(dial));
        let never = InputSetting::More(More::DimOnBattery, 0);
        assert_eq!(ask("dim-on-battery", "never"), Ok(never));
        let error = ask("dial", "coffee").unwrap_err();
        assert_eq!(error, "dial has no value coffee.");
        assert!(ask("lamp", "on").unwrap_err().contains("typing-presses"));
    }

    #[test]
    fn three_lamps_are_given_and_a_mouse_is_turned_either_way() {
        let none = having(Vec::new());
        let lamps = |shows: &[LampArg]| {
            let shows = shows.to_vec();
            InputChange::ReceiverLamps { shows }.setting(&none)
        };
        let all = [LampShows::Battery, LampShows::Nothing, LampShows::DpiStage];
        assert_eq!(
            lamps(&[LampArg::Battery, LampArg::Nothing, LampArg::DpiStage]),
            Ok(InputSetting::ReceiverLamps(all))
        );
        assert!(lamps(&[LampArg::Battery]).is_err());
        let parse = |args: &[&str]| {
            use clap::Parser;
            #[derive(Debug, Parser)]
            struct Line {
                #[command(subcommand)]
                change: InputChange,
            }
            let all = ["dcx"].iter().chain(args);
            let line = Line::try_parse_from(all).map_err(|e| e.to_string())?;
            line.change.setting(&none)
        };
        let left = parse(&["rotation", "-10"]);
        assert_eq!(left, Ok(InputSetting::Rotation(-10)));
        let given = parse(&["receiver-lamps", "battery,nothing,dpi-stage"]);
        assert_eq!(given, Ok(InputSetting::ReceiverLamps(all)));
        let two = parse(&[
            "light",
            "breathing-two",
            "--colour",
            "ff0000",
            "--second",
            "0000ff",
        ]);
        let light = Light {
            effect: LightEffect::BreathingTwo,
            colour: Some(Colour { r: 255, g: 0, b: 0 }),
            second: Some(Colour { r: 0, g: 0, b: 255 }),
            speed: None,
        };
        assert_eq!(two, Ok(InputSetting::Light(LightZone::Whole, light)));
        let fine = parse(&["wheel", "fine-steps"]);
        assert_eq!(fine, Ok(InputSetting::Wheel(WheelMode::FineSteps)));
    }

    #[test]
    fn a_system_is_named_and_the_keyboard_says_what_goes_with_it() {
        let offer = Offer {
            field: InputField::KeySystem,
            limits: Limits::Choices(vec![0x0500, 0x6000]),
            read_only: None,
            kept: true,
        };
        let has = having(vec![offer]);
        let asked = |name: &str| {
            let system = name.to_owned();
            InputChange::KeySystem { system }.setting(&has)
        };
        let both = InputSetting::KeySystem(KeySystems(0x0500));
        assert_eq!(asked("linux"), Ok(both.clone()));
        assert_eq!(asked("Windows"), Ok(both));
        assert!(asked("android").is_err() && asked("").is_err());
    }

    #[test]
    fn the_stage_in_use_must_be_one_of_them() {
        let none = having(Vec::new());
        assert_eq!(active_stage(Some(2), 2, &none), Ok(1));
        for asked in [None, Some(0), Some(3)] {
            assert!(active_stage(asked, 2, &none).is_err());
        }
    }
}
