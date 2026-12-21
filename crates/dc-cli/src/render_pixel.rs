//! What `dcx` prints for Pixel Buds readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::pixel::{
    AncState, EqBands, GestureLoop, HoldAction, HoldActions, NoiseMode, PixelReadings,
    PixelSetting, PixelSwitch,
};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, write_state};

/// The Pixel lines of a status block, as (label, text).
pub(crate) fn lines(p: &PixelReadings) -> Vec<(String, String)> {
    let name = preset_name(p);
    let mut lines = vec![
        (
            "Noise control".to_owned(),
            reading(&p.noise_control, |w| write_state(w, anc)),
        ),
        (
            "Modes you can set".to_owned(),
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
        (
            "Press-and-hold modes".to_owned(),
            reading(&p.hold_modes, |w| write_state(w, |v| hold_modes(*v))),
        ),
    ];
    // On a model that is not identified none of the rest is read, all for one reason.
    if let (Reading::Unsupported { reason: a }, Reading::Unsupported { reason: b }) =
        (&p.hold_actions, &p.balance)
        && a == b
        && PixelSwitch::ALL
            .iter()
            .all(|s| matches!(p.switch(*s), Reading::Unsupported { reason } if reason == a))
    {
        let rest = reading(&p.hold_actions, |w| write_state(w, hold_actions));
        lines.push(("Other settings".to_owned(), rest));
        return lines;
    }
    lines.push((
        "Press and hold".to_owned(),
        reading(&p.hold_actions, |w| write_state(w, hold_actions)),
    ));
    lines.push((
        "Balance".to_owned(),
        reading(&p.balance, |w| write_state(w, |b| balance(*b))),
    ));
    lines.extend(PixelSwitch::ALL.map(|s| {
        (
            label(s).to_owned(),
            reading(p.switch(s), |w| write_state(w, |on| switch(*on))),
        )
    }));
    lines
}

fn label(s: PixelSwitch) -> &'static str {
    match s {
        PixelSwitch::InEarDetection => "In-ear detection",
        PixelSwitch::TouchControls => "Touch controls",
        PixelSwitch::Multipoint => "Multipoint",
        PixelSwitch::Mono => "Mono audio",
        PixelSwitch::VolumeNotifications => "Volume notifications",
        PixelSwitch::ConversationDetection => "Conversation detection",
        PixelSwitch::CaseAlerts => "Case alerts",
        PixelSwitch::CaseReturnSound => "Case return sound",
        PixelSwitch::HeadGestures => "Head gestures",
    }
}

fn hold_modes(modes: GestureLoop) -> String {
    let all = [
        (modes.off, NoiseMode::Off),
        (modes.aware, NoiseMode::Transparency),
        (modes.active, NoiseMode::NoiseCancelling),
        (modes.adaptive, NoiseMode::Adaptive),
    ];
    let on: Vec<NoiseMode> = all.iter().filter(|(on, _)| *on).map(|(_, m)| *m).collect();
    modes_list(&on)
}

fn hold_action(action: HoldAction) -> String {
    match action {
        HoldAction::NoiseControl => "noise control".to_owned(),
        HoldAction::VoiceAssistant => "voice assistant".to_owned(),
        HoldAction::Unknown(raw) => format!("unrecognised value 0x{raw:02x}"),
    }
}

fn hold_actions(both: &HoldActions) -> String {
    let (left, right) = (hold_action(both.left), hold_action(both.right));
    format!("left {left}, right {right}")
}

/// "Middle", "30 to the left" or "30 to the right".
fn balance(value: i8) -> String {
    let size = value.unsigned_abs();
    match value.signum() {
        0 => "Middle".to_owned(),
        -1 => format!("{size} to the left"),
        _ => format!("{size} to the right"),
    }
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
        PixelSetting::Switch(s, _) => confirmed(p.switch(s), |on| switch(*on)),
        PixelSetting::HoldAction(..) => confirmed(&p.hold_actions, hold_actions),
        PixelSetting::HoldModes(_) => confirmed(&p.hold_modes, |v| hold_modes(*v)),
        PixelSetting::Balance(_) => confirmed(&p.balance, |b| balance(*b)),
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
        AncState::Unavailable => "not available right now".to_owned(),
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

/// "+5 +0.3 0 0 -2 dB": a sign on every gain but zero, and a tenth only where there is one.
fn bands(b: EqBands) -> String {
    let gains = b.tenths().map(|tenths| {
        let sign = match tenths.signum() {
            1 => "+",
            -1 => "-",
            _ => "",
        };
        let size = tenths.unsigned_abs();
        match size % 10 {
            0 => format!("{sign}{}", size / 10),
            tenth => format!("{sign}{}.{tenth}", size / 10),
        }
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    // observed: Pixel Buds Pro 2, release_5.203: the phone set 0.1, 0.0, 0.3, 0.2, 0.2 dB (dc-protocol,
    // pixel/captures/pro2_android.txt)
    #[test]
    fn gains_show_their_tenths() {
        let bits = [0.1_f32, 0.0, 0.3, 0.2, 0.2].map(f32::to_bits);
        let shown = EqBands::from_bits(bits).map(bands);
        assert_eq!(shown.as_deref().ok(), Some("+0.1 0 +0.3 +0.2 +0.2 dB"));
        let whole = EqBands::new([5, 3, 0, 0, -2]).map(bands);
        assert_eq!(whole.as_deref(), Some("+5 +3 0 0 -2 dB"));
    }

    #[test]
    fn balance_names_its_side() {
        let shown = [-100, 0, 4].map(balance);
        assert_eq!(shown, ["100 to the left", "Middle", "4 to the right"]);
    }

    #[test]
    fn no_noise_mode_is_not_an_unknown_one() {
        assert_eq!(anc(&AncState::Unavailable), "not available right now");
    }
}
