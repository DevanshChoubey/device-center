//! What `dcx` prints for the readings of Cambridge Audio earbuds.

use dc_api::cambridge::{CambridgeReadings, CambridgeSetting, NoiseControl};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(c: &CambridgeReadings) -> Vec<(String, String)> {
    let noise = reading(&c.noise_control, |v| noise_control(*v).to_owned());
    let mono = reading(&c.mono, |w| write_state(w, |v| switch(*v)));
    let mut lines = vec![
        ("Noise control".to_owned(), noise),
        ("Mono".to_owned(), mono),
    ];
    if !matches!(c.ambient_mode, dc_core::Reading::Unsupported { .. }) {
        lines.remove(0);
        lines.insert(
            0,
            (
                "Noise control".to_owned(),
                reading(&c.ambient_mode, |w| write_state(w, |v| ambient(*v))),
            ),
        );
        lines.extend([
            (
                "Game mode".to_owned(),
                reading(&c.game_mode, |w| write_state(w, |v| switch(*v))),
            ),
            (
                "In-ear detection".to_owned(),
                reading(&c.wear_detect, |w| write_state(w, |v| switch(*v))),
            ),
            (
                "Sleep mode".to_owned(),
                reading(&c.sleep_mode, |w| write_state(w, |v| switch(*v))),
            ),
            (
                "Dynamic equalizer".to_owned(),
                reading(&c.loudness, |w| write_state(w, |v| switch(*v))),
            ),
            (
                "Hear your voice in calls".to_owned(),
                reading(&c.side_tone, |w| write_state(w, |v| switch(*v))),
            ),
            (
                "Automatic power-off".to_owned(),
                reading(&c.auto_power_off, |w| write_state(w, |v| power(*v))),
            ),
            (
                "Note".to_owned(),
                "These settings have not been tested outside Cambridge Audio's app.".to_owned(),
            ),
        ]);
    }
    lines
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
        CambridgeSetting::AmbientMode(_) => crate::confirmed(&c.ambient_mode, |v| ambient(*v)),
        CambridgeSetting::GameMode(_) => crate::confirmed(&c.game_mode, |v| switch(*v)),
        CambridgeSetting::WearDetect(_) => crate::confirmed(&c.wear_detect, |v| switch(*v)),
        CambridgeSetting::SleepMode(_) => crate::confirmed(&c.sleep_mode, |v| switch(*v)),
        CambridgeSetting::Loudness(_) => crate::confirmed(&c.loudness, |v| switch(*v)),
        CambridgeSetting::SideTone(_) => crate::confirmed(&c.side_tone, |v| switch(*v)),
        CambridgeSetting::AutoPowerOff(_) => crate::confirmed(&c.auto_power_off, |v| power(*v)),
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

fn ambient(v: u8) -> String {
    match v {
        0 => "Off",
        1 => "Noise cancelling: high",
        2 => "Transparency: low",
        3 => "Noise cancelling: medium",
        4 => "Transparency: high",
        5 => "Noise cancelling: low",
        6 => "Transparency: voice focus",
        _ => "Unknown",
    }
    .to_owned()
}
fn power(v: u32) -> String {
    match v {
        0 => "Never".to_owned(),
        1800 => "30 minutes".to_owned(),
        3600 => "1 hour".to_owned(),
        _ => format!("{v} seconds"),
    }
}
