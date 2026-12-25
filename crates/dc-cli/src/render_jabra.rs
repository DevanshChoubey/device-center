//! What `dcx` prints for the readings of Jabra headphones and earbuds.

use dc_api::jabra::{
    EqPreset, Equalizer, HearThroughLevel, JabraReadings, JabraSetting, NoiseMode,
};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(j: &JabraReadings) -> Vec<(String, String)> {
    vec![
        (
            "Noise control".to_owned(),
            reading(&j.noise_mode, |w| write_state(w, |v| mode(*v).to_owned())),
        ),
        (
            "HearThrough level".to_owned(),
            reading(&j.hear_through_level, |w| write_state(w, |v| level(*v))),
        ),
        (
            "Equalizer".to_owned(),
            reading(&j.equalizer, |w| write_state(w, curve)),
        ),
        (
            "In-ear detection".to_owned(),
            reading(&j.in_ear_detection, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Pause when taken out".to_owned(),
            reading(&j.auto_pause, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Wind noise reduction".to_owned(),
            reading(&j.reduce_wind, |w| write_state(w, |v| switch(*v))),
        ),
    ]
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    j: &JabraReadings,
    setting: JabraSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        JabraSetting::NoiseMode(_) => crate::confirmed(&j.noise_mode, |v| mode(*v).to_owned()),
        JabraSetting::HearThroughLevel(_) => crate::confirmed(&j.hear_through_level, |v| level(*v)),
        JabraSetting::Equalizer(_) => crate::confirmed(&j.equalizer, curve),
        JabraSetting::Switch(which, _) => crate::confirmed(j.switch(which), |v| switch(*v)),
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::Off => "Off",
        NoiseMode::HearThrough => "HearThrough",
        NoiseMode::Anc => "Noise cancelling",
    }
}

fn level(v: HearThroughLevel) -> String {
    format!("{} of 4", v.get())
}

fn curve(v: &Equalizer) -> String {
    let name = match v {
        Equalizer::Preset(EqPreset::Neutral) => "Neutral",
        Equalizer::Preset(EqPreset::BassBoost) => "Bass boost",
        Equalizer::Preset(EqPreset::Smooth) => "Smooth",
        Equalizer::Preset(EqPreset::Speech) => "Speech",
        Equalizer::Preset(EqPreset::TrebleBoost) => "Treble boost",
        Equalizer::Preset(EqPreset::Energize) => "Energize",
        Equalizer::Custom(_) => "Custom",
    };
    name.to_owned()
}
