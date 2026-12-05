//! What `dcx` prints for the readings of AirPods and Beats.

use dc_api::airpods::{AirpodsReadings, AirpodsSetting, NoiseMode};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(a: &AirpodsReadings) -> Vec<(String, String)> {
    vec![
        (
            "Noise control".to_owned(),
            reading(&a.noise_control, |w| {
                write_state(w, |v| mode(*v).to_owned())
            }),
        ),
        (
            "Conversational awareness".to_owned(),
            reading(&a.conversational_awareness, |v| switch(*v)),
        ),
    ]
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    a: &AirpodsReadings,
    setting: AirpodsSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        AirpodsSetting::NoiseControl(_) => {
            crate::confirmed(&a.noise_control, |v| mode(*v).to_owned())
        }
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::Off => "Off",
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::Adaptive => "Adaptive",
    }
}
