//! The words for settings, the same in `dcx` and in its JSON.

use super::{InputField, LightEffect, LightZone, WheelMode};

/// The word for a setting. The zone of a light is not in it.
#[must_use]
pub const fn field_word(field: InputField) -> &'static str {
    match field {
        InputField::Dpi => "dpi",
        InputField::DpiStages => "dpi-stages",
        InputField::PollingRate => "polling-rate",
        InputField::SleepAfter => "sleep-after",
        InputField::Debounce => "debounce",
        InputField::Wheel => "wheel",
        InputField::WheelAcceleration => "wheel-acceleration",
        InputField::SmartReel => "smart-reel",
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
    }
}

/// The word for what a light does.
#[must_use]
pub const fn effect_word(effect: LightEffect) -> &'static str {
    match effect {
        LightEffect::Off => "off",
        LightEffect::Static => "static",
        LightEffect::Breathing => "breathing",
        LightEffect::Spectrum => "spectrum",
        LightEffect::Wave => "wave",
        LightEffect::Reactive => "reactive",
    }
}

/// The word for how the wheel turns.
#[must_use]
pub const fn wheel_word(mode: WheelMode) -> &'static str {
    match mode {
        WheelMode::Steps => "steps",
        WheelMode::Free => "free",
    }
}
