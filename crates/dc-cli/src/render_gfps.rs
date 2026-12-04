//! What `dcx` prints for Fast Pair readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::{AncState, GfpsReadings, GfpsSetting};
use dc_core::Freshness;

use crate::render::{reading, unrecognised, write_state};

/// The Fast Pair lines of a status block, as (label, text). The battery and the firmware are the
/// shared lines.
pub(crate) fn lines(g: &GfpsReadings) -> Vec<(String, String)> {
    vec![
        (
            "Noise control".to_owned(),
            reading(&g.noise_control, |w| write_state(w, |v| anc_state(*v))),
        ),
        (
            "Noise control modes".to_owned(),
            reading(&g.noise_modes, |modes| modes_list(modes)),
        ),
        (
            "Fast Pair model ID".to_owned(),
            reading(&g.model_id, |id| format!("0x{id:06X}")),
        ),
    ]
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    g: &GfpsReadings,
    setting: GfpsSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        GfpsSetting::NoiseControl(_) => crate::confirmed(&g.noise_control, |v| anc_state(*v)),
    }
}

fn anc_state(state: AncState) -> String {
    match state {
        AncState::Off => "Off".to_owned(),
        AncState::Transparency => "Transparency".to_owned(),
        AncState::Adaptive => "Adaptive".to_owned(),
        AncState::NoiseCancelling => "Noise Cancelling".to_owned(),
        AncState::Unknown(raw) => unrecognised(raw),
    }
}

fn modes_list(modes: &[AncState]) -> String {
    if modes.is_empty() {
        return "none".to_owned();
    }
    modes
        .iter()
        .map(|m| anc_state(*m))
        .collect::<Vec<_>>()
        .join(", ")
}
