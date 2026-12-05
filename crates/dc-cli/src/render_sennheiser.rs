//! What `dcx` prints for the readings of Sennheiser headphones and earbuds.

use dc_api::sennheiser::{AntiWind, SennheiserReadings, SennheiserSetting};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(h: &SennheiserReadings) -> Vec<(String, String)> {
    let setting = |r| reading(r, |w| write_state(w, |v| switch(*v)));
    vec![
        ("Noise cancelling".to_owned(), setting(&h.noise_cancelling)),
        ("Adaptive".to_owned(), setting(&h.adaptive)),
        (
            "Anti-wind".to_owned(),
            reading(&h.anti_wind, |v| anti_wind(*v).to_owned()),
        ),
    ]
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    h: &SennheiserReadings,
    setting: SennheiserSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => {
            crate::confirmed(&h.noise_cancelling, |v| switch(*v))
        }
        SennheiserSetting::Adaptive(_) => crate::confirmed(&h.adaptive, |v| switch(*v)),
    }
}

const fn anti_wind(v: AntiWind) -> &'static str {
    match v {
        AntiWind::Off => "Off",
        AntiWind::Max => "Max",
        AntiWind::Auto => "Auto",
    }
}
