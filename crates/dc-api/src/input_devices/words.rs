//! The words for settings, the same in `dcx` and in its JSON.

use super::{
    Colour, InputField, KeyLight, KeySystems, LampShows, LiftOff, LightEffect, LightZone, LitWhile,
    LockKey, RapidMove, RapidMoves, SensitivityCurve, SensorMode, SleepTimer, WheelMode,
};

/// The word for a setting. The zone of a light, which sleep timer, which key or which time is not in it.
#[must_use]
pub const fn field_word(field: InputField) -> &'static str {
    match field {
        InputField::Dpi => "dpi",
        InputField::DpiStages => "dpi-stages",
        InputField::StageColours => "stage-colours",
        InputField::DpiShift => "dpi-shift",
        InputField::DpiStart => "dpi-start",
        InputField::DpiActive => "dpi-active",
        InputField::LiftOff => "lift-off",
        InputField::SensorMode => "sensor-mode",
        InputField::PollingRate => "polling-rate",
        InputField::SleepAfter => "sleep-after",
        InputField::Sleep(_) => "sleep",
        InputField::OnboardProfiles => "onboard-profiles",
        InputField::ArrowSwap => "arrow-swap",
        InputField::Layers => "layers",
        InputField::LayoutOptions => "layout-options",
        InputField::Debounce => "debounce",
        InputField::Wheel => "wheel",
        InputField::WheelAcceleration => "wheel-acceleration",
        InputField::SmartReel => "smart-reel",
        InputField::StraightLines => "straight-lines",
        InputField::MotionSync => "motion-sync",
        InputField::RippleControl => "ripple-control",
        InputField::WheelRelease => "wheel-release",
        InputField::WheelForce => "wheel-force",
        InputField::KeysLit => "keys-lit",
        InputField::PerformanceMode => "performance-mode",
        InputField::WheelStage => "wheel-stage",
        InputField::KeyLight => "key-light",
        InputField::ScrollReversed => "scroll-reversed",
        InputField::ThumbWheelReversed => "thumb-wheel-reversed",
        InputField::PointerSpeed => "pointer-speed",
        InputField::FnKeysFirst => "fn-keys-first",
        InputField::KeyOff(_) => "key-off",
        InputField::KeySystem => "key-system",
        InputField::LitFor(_) => "lit-for",
        InputField::Haptics => "haptics",
        InputField::RapidAllTheWay => "rapid-all-the-way",
        InputField::Rotation => "rotation",
        InputField::DynamicSensitivity => "dynamic-sensitivity",
        InputField::SensitivityCurve => "sensitivity-curve",
        InputField::ReceiverLamp => "receiver-lamp",
        InputField::ReceiverLamps => "receiver-lamps",
        InputField::ScreenBrightness => "screen-brightness",
        InputField::More(more) => more.word(),
        InputField::CrownSmooth => "crown-smooth",
        InputField::Profile => "profile",
        InputField::Light(_) => "light",
        InputField::Brightness(_) => "brightness",
    }
}

/// The word for a part of the device with its own light.
#[must_use]
pub const fn zone_word(zone: LightZone) -> &'static str {
    match zone {
        LightZone::Whole => "whole",
        LightZone::Logo => "logo",
        LightZone::Wheel => "wheel",
        LightZone::Strip => "strip",
        LightZone::Keys => "keys",
        LightZone::Sides => "sides",
        LightZone::Below => "below",
        LightZone::Stages => "dpi-lights",
    }
}

/// The word for what a light does. The number of an unknown effect is not in it.
#[must_use]
pub const fn effect_word(effect: LightEffect) -> &'static str {
    match effect {
        LightEffect::Off => "off",
        LightEffect::Static => "static",
        LightEffect::Breathing => "breathing",
        LightEffect::Spectrum => "spectrum",
        LightEffect::Wave => "wave",
        LightEffect::Reactive => "reactive",
        LightEffect::BreathingTwo => "breathing-two",
        LightEffect::BreathingRandom => "breathing-random",
        LightEffect::WaveBack => "wave-back",
        LightEffect::Starlight => "starlight",
        LightEffect::Ripple => "ripple",
        LightEffect::Other => "other",
        LightEffect::Unknown(_) => "unknown",
    }
}

/// The word for one of the sleep timers of a keyboard.
#[must_use]
pub const fn timer_word(timer: SleepTimer) -> &'static str {
    match timer {
        SleepTimer::LightsReceiver => "lights-receiver",
        SleepTimer::LightsBluetooth => "lights-bluetooth",
        SleepTimer::DeepReceiver => "deep-receiver",
        SleepTimer::DeepBluetooth => "deep-bluetooth",
    }
}

/// The word for a key that can be switched off.
#[must_use]
pub const fn lock_word(key: LockKey) -> &'static str {
    match key {
        LockKey::CapsLock => "caps-lock",
        LockKey::NumLock => "num-lock",
        LockKey::ScrollLock => "scroll-lock",
        LockKey::Insert => "insert",
        LockKey::Windows => "windows",
    }
}

/// What a key that can be switched off is called.
#[must_use]
pub const fn lock_name(key: LockKey) -> &'static str {
    match key {
        LockKey::CapsLock => "Caps Lock",
        LockKey::NumLock => "Num Lock",
        LockKey::ScrollLock => "Scroll Lock",
        LockKey::Insert => "Insert",
        LockKey::Windows => "the Windows key",
    }
}

/// The word for when the light of a keyboard goes off by itself.
#[must_use]
pub const fn lit_word(state: LitWhile) -> &'static str {
    match state {
        LitWhile::HandsAway => "hands-away",
        LitWhile::HandsNear => "hands-near",
        LitWhile::Charging => "charging",
    }
}

/// The systems that the keys are for: "Windows, Linux".
#[must_use]
pub fn systems_words(systems: KeySystems) -> String {
    systems.names().collect::<Vec<_>>().join(", ")
}

/// How far above the pad a mouse still follows: a word, or a distance such as "1.2 mm".
#[must_use]
pub fn lift_word(height: LiftOff) -> String {
    match height {
        LiftOff::Low => "low".to_owned(),
        LiftOff::Medium => "medium".to_owned(),
        LiftOff::High => "high".to_owned(),
        LiftOff::Height(tenths) => {
            let whole = tenths.checked_div(10).unwrap_or(0);
            format!("{whole}.{} mm", tenths.checked_rem(10).unwrap_or(0))
        }
    }
}

/// The word for how hard a sensor works.
#[must_use]
pub const fn sensor_word(mode: SensorMode) -> &'static str {
    match mode {
        SensorMode::Performance => "performance",
        SensorMode::Esports => "esports",
        SensorMode::Ultra => "ultra",
        SensorMode::Basic => "basic",
        SensorMode::Competitive => "competitive",
        SensorMode::CompetitiveMax => "competitive-max",
    }
}

/// The maker's name of it.
#[must_use]
pub const fn sensor_name(mode: SensorMode) -> &'static str {
    match mode {
        SensorMode::Performance => "Performance",
        SensorMode::Esports => "eSports",
        SensorMode::Ultra => "Ultra",
        SensorMode::Basic => "Basic",
        SensorMode::Competitive => "Competitive",
        SensorMode::CompetitiveMax => "Competitive Max",
    }
}

/// A colour as `dcx` takes it: "ff8000".
#[must_use]
pub fn colour_word(c: Colour) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The word for how the wheel turns.
#[must_use]
pub const fn wheel_word(mode: WheelMode) -> &'static str {
    match mode {
        WheelMode::Steps => "steps",
        WheelMode::Free => "free",
        WheelMode::FineSteps => "fine-steps",
    }
}

/// The word for how the pointer goes further with a faster hand.
#[must_use]
pub const fn curve_word(curve: SensitivityCurve) -> &'static str {
    match curve {
        SensitivityCurve::Classic => "classic",
        SensitivityCurve::Natural => "natural",
        SensitivityCurve::Jump => "jump",
    }
}

/// The word for what a lamp of a receiver shows.
#[must_use]
pub const fn lamp_word(shows: LampShows) -> &'static str {
    match shows {
        LampShows::Nothing => "nothing",
        LampShows::Battery => "battery",
        LampShows::LowBattery => "low-battery",
        LampShows::Connection => "connection",
        LampShows::PollingRate => "polling-rate",
        LampShows::DpiStage => "dpi-stage",
    }
}

/// How far the sensor is turned: "-10 degrees".
#[must_use]
pub fn rotation_words(degrees: i8) -> String {
    let unit = if degrees.unsigned_abs() == 1 {
        "degree"
    } else {
        "degrees"
    };
    format!("{degrees} {unit}")
}

/// How bright the light of a keyboard is, in words that a sentence can end with.
#[must_use]
pub fn key_light_words(light: KeyLight) -> String {
    match light {
        KeyLight::Automatic => "automatic".to_owned(),
        KeyLight::Level(0) => "off".to_owned(),
        KeyLight::Level(level) => format!("level {level}"),
        KeyLight::ByHand(level) => format!("level {level}, set with the keyboard's own keys"),
        KeyLight::SwitchedOff => "switched off by another program".to_owned(),
    }
}

/// A distance as the device has it, to the last count: "0.25 mm".
#[must_use]
pub fn distance_words(distance: RapidMove) -> String {
    let all = distance.thousandths();
    let whole = all.checked_div(1000).unwrap_or(0);
    let part = format!("{:03}", all.checked_rem(1000).unwrap_or(0));
    match part.trim_end_matches('0') {
        "" => format!("{whole} mm"),
        part => format!("{whole}.{part} mm"),
    }
}

/// Why rapid trigger is not turned on with these distances, naming both as they were read.
#[must_use]
pub fn unknown_distances(moves: RapidMoves) -> String {
    let (press, release) = (distance_words(moves.press), distance_words(moves.release));
    let then = if moves.can_change() {
        "Set both distances first"
    } else {
        "The report of \"Check my device\" has what the keyboard says of every key"
    };
    format!(
        "for rapid trigger the keyboard says {press} down and {release} up, and Device Center does not know such distances, so it \
         is not turned on. {then}"
    )
}
