//! What `dcx` prints for the readings of Edifier earbuds.

use dc_api::edifier::{EdifierReadings, EdifierSetting, NoiseMode};
use dc_core::Freshness;

use crate::render::{reading, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(e: &EdifierReadings) -> Vec<(String, String)> {
    vec![(
        "Noise control".to_owned(),
        reading(&e.noise_control, |w| {
            write_state(w, |v| mode(*v).to_owned())
        }),
    )]
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    e: &EdifierReadings,
    setting: EdifierSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        EdifierSetting::NoiseControl(_) => {
            crate::confirmed(&e.noise_control, |v| mode(*v).to_owned())
        }
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Ambient => "Ambient sound",
        NoiseMode::Off => "Off",
    }
}
