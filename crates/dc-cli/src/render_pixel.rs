//! What `dcx` prints for Pixel Buds readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::pixel::{AncState, EqBands, NoiseMode, PixelReadings, PixelSetting};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, write_state};

/// The Pixel lines of a status block, as (label, text).
pub(crate) fn lines(p: &PixelReadings) -> Vec<(String, String)> {
    let name = preset_name(p);
    vec![
        (
            "Noise control".to_owned(),
            reading(&p.noise_control, |w| write_state(w, anc)),
        ),
        (
            "Noise control modes".to_owned(),
            reading(&p.noise_modes, |modes| modes_list(modes)),
        ),
        (
            "Volume EQ".to_owned(),
            reading(&p.volume_eq, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Equalizer".to_owned(),
            reading(&p.eq, |w| eq_state(w, name.as_deref())),
        ),
        (
            "Last saved equalizer".to_owned(),
            reading(&p.last_saved_eq, |b| bands(*b)),
        ),
    ]
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    p: &PixelReadings,
    setting: PixelSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        PixelSetting::NoiseControl(_) => confirmed(&p.noise_control, anc),
        PixelSetting::VolumeEq(_) => confirmed(&p.volume_eq, |v| switch(*v)),
        PixelSetting::EqBands(_) | PixelSetting::EqPreset(_) => {
            let name = preset_name(p);
            confirmed(&p.eq, |b| named(*b, name.as_deref()))
        }
    }
}

/// The name of the current EQ, when the device's last report of it has one.
fn preset_name(p: &PixelReadings) -> Option<String> {
    match &p.eq_preset {
        Reading::Value { value, .. } => Some(value.label().to_owned()),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

fn mode(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::Off => "Off",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Adaptive => "Adaptive",
    }
}

fn anc(state: &AncState) -> String {
    match state {
        AncState::Known(m) => mode(*m).to_owned(),
        AncState::Unknown(raw) => format!("unrecognised value 0x{raw:02x}"),
    }
}

fn modes_list(modes: &[NoiseMode]) -> String {
    if modes.is_empty() {
        return "none".to_owned();
    }
    modes
        .iter()
        .map(|m| mode(*m))
        .collect::<Vec<_>>()
        .join(", ")
}

/// "+5 +3 0 0 -2 dB": whole dB, a sign on every gain but zero.
fn bands(b: EqBands) -> String {
    let gains: Vec<String> = b
        .bands()
        .iter()
        .map(|g| {
            if *g > 0 {
                format!("+{g}")
            } else {
                g.to_string()
            }
        })
        .collect();
    format!("{} dB", gains.join(" "))
}

/// "Bass Boost (+5 +3 0 0 0 dB)", or the bands alone when the EQ has no name.
fn named(b: EqBands, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{name} ({})", bands(b)),
        None => bands(b),
    }
}

/// An EQ with its write state. The name is the confirmed EQ's; a requested one is shown as bands
/// (the device has not said what it is).
fn eq_state(w: &WriteState<EqBands>, name: Option<&str>) -> String {
    match w {
        WriteState::Confirmed(b) => named(*b, name),
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } => format!(
            "{} (change to {} waiting for the device)",
            named(*last_confirmed, name),
            bands(*requested)
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => format!(
            "{} (change to {} not confirmed)",
            named(*last_confirmed, name),
            bands(*requested)
        ),
    }
}
