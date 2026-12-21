//! What `dcx` prints for the readings of Huawei and Honor earbuds.

use dc_api::huawei::{CancellingLevel, EqPreset, HuaweiReadings, HuaweiSetting, NoiseMode};
use dc_core::{Freshness, Part};

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(h: &HuaweiReadings) -> Vec<(String, String)> {
    let mut lines = vec![
        (
            "Noise control".to_owned(),
            reading(&h.noise_control, |w| {
                write_state(w, |v| mode(*v).to_owned())
            }),
        ),
        (
            "Noise cancelling level".to_owned(),
            reading(&h.cancelling_level, |w| write_state(w, |v| level(*v))),
        ),
    ];
    for ear in &h.in_ear {
        let label = match ear.part {
            Part::Left => "In ear, left",
            Part::Right => "In ear, right",
            Part::Case | Part::Single => "In ear",
        };
        let worn = reading(&ear.reading, |v| if *v { "Yes" } else { "No" }.to_owned());
        lines.push((label.to_owned(), worn));
    }
    lines.extend([
        (
            "Wearing detection".to_owned(),
            reading(&h.wear_detection, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Low latency".to_owned(),
            reading(&h.low_latency, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Equalizer".to_owned(),
            reading(&h.eq_preset, |w| write_state(w, |v| preset(*v))),
        ),
    ]);
    lines
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    h: &HuaweiReadings,
    setting: HuaweiSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        HuaweiSetting::NoiseControl(_) => {
            crate::confirmed(&h.noise_control, |v| mode(*v).to_owned())
        }
        HuaweiSetting::CancellingLevel(_) => crate::confirmed(&h.cancelling_level, |v| level(*v)),
        HuaweiSetting::WearDetection(_) => crate::confirmed(&h.wear_detection, |v| switch(*v)),
        HuaweiSetting::LowLatency(_) => crate::confirmed(&h.low_latency, |v| switch(*v)),
        HuaweiSetting::Equalizer(_) => crate::confirmed(&h.eq_preset, |v| preset(*v)),
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Awareness => "Awareness",
        NoiseMode::Off => "Off",
    }
}

fn level(v: CancellingLevel) -> String {
    match v {
        CancellingLevel::Dynamic => "Dynamic".to_owned(),
        CancellingLevel::Cozy => "Cozy".to_owned(),
        CancellingLevel::General => "General".to_owned(),
        CancellingLevel::Ultra => "Ultra".to_owned(),
        CancellingLevel::Unknown(raw) => unrecognised(raw),
    }
}

fn preset(v: EqPreset) -> String {
    match v {
        EqPreset::Default => "Default".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::Voice => "Voice".to_owned(),
        EqPreset::Sport => "Sport".to_owned(),
        EqPreset::Movie => "Movie".to_owned(),
        EqPreset::Game => "Game".to_owned(),
        EqPreset::Podcast => "Podcast".to_owned(),
        EqPreset::Adaptive => "Adaptive".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(raw),
    }
}
