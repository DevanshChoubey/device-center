//! What `dcx` prints for the readings of Cambridge Audio earbuds.

use dc_api::cambridge::{CambridgeReadings, CambridgeSetting, NoiseControl};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(c: &CambridgeReadings) -> Vec<(String, String)> {
    let noise = reading(&c.noise_control, |v| noise_control(*v).to_owned());
    let mono = reading(&c.mono, |w| write_state(w, |v| switch(*v)));
    vec![
        ("Noise control".to_owned(), noise),
        ("Mono".to_owned(), mono),
    ]
}

/// The last value the earbuds reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    c: &CambridgeReadings,
    setting: CambridgeSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        CambridgeSetting::NoiseControl(_) => match &c.noise_control {
            dc_core::Reading::Value { value, freshness } => {
                Ok((noise_control(*value).to_owned(), *freshness))
            }
            dc_core::Reading::Unsupported { reason } => Err(reason.clone()),
            dc_core::Reading::Error(e) => Err(e.to_string()),
        },
        CambridgeSetting::Mono(_) => crate::confirmed(&c.mono, |v| switch(*v)),
    }
}

const fn noise_control(mode: NoiseControl) -> &'static str {
    match mode {
        NoiseControl::Off => "Off",
        NoiseControl::NoiseCancelling => "Noise Cancelling",
        NoiseControl::Transparency => "Transparency",
    }
}
