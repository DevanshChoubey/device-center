//! What `dcx` prints for the readings of Xiaomi and Redmi earbuds: every value with its
//! freshness, or a dash and the reason it has none (rules A1, A2).

use dc_api::xiaomi::{
    EqPreset, Gesture, GestureAction, GestureKind, NoiseControl, NoiseLevel, Side, XiaomiReadings,
    XiaomiSetting,
};
use dc_core::Freshness;

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(x: &XiaomiReadings) -> Vec<(String, String)> {
    let mut lines = vec![
        (
            "Noise control".to_owned(),
            reading(&x.noise_control, |w| write_state(w, |v| noise_control(*v))),
        ),
        (
            "Noise control level".to_owned(),
            reading(&x.noise_level, |w| write_state(w, |l| noise_level(*l))),
        ),
        (
            "Automatic noise cancelling".to_owned(),
            reading(&x.auto_noise, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Auto answer".to_owned(),
            reading(&x.auto_answer, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "EQ preset".to_owned(),
            reading(&x.eq_preset, |w| write_state(w, |v| eq_preset(*v))),
        ),
        (
            "Low latency".to_owned(),
            reading(&x.low_latency, |w| write_state(w, |v| switch(*v))),
        ),
    ];
    for kind in GestureKind::ALL {
        let text = reading(&x.gestures, |w| write_state(w, |g| gesture(g, kind)));
        lines.push((gesture_label(kind).to_owned(), text));
    }
    lines
}

/// The last value the earbuds reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    x: &XiaomiReadings,
    setting: XiaomiSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        XiaomiSetting::NoiseControl(_) => confirmed(&x.noise_control, |v| noise_control(*v)),
        XiaomiSetting::EqPreset(_) => confirmed(&x.eq_preset, |v| eq_preset(*v)),
        XiaomiSetting::LowLatency(_) => confirmed(&x.low_latency, |v| switch(*v)),
        XiaomiSetting::Strength(_) => confirmed(&x.noise_level, |l| noise_level(*l)),
        XiaomiSetting::AutoNoise(_) => confirmed(&x.auto_noise, |v| switch(*v)),
        XiaomiSetting::AutoAnswer(_) => confirmed(&x.auto_answer, |v| switch(*v)),
        XiaomiSetting::Gesture { kind, side, .. } => confirmed(&x.gestures, |g| {
            g.iter()
                .find(|g| g.kind == kind)
                .map_or_else(|| "not reported".to_owned(), |g| action(g.on(side)))
        }),
    }
}

/// `left: …, right: …` for one gesture, or why the earbuds did not list it.
fn gesture(gestures: &[Gesture], kind: GestureKind) -> String {
    match gestures.iter().find(|g| g.kind == kind) {
        Some(g) => format!(
            "left {}, right {}",
            action(g.on(Side::Left)),
            action(g.on(Side::Right))
        ),
        None => "not reported".to_owned(),
    }
}

const fn gesture_label(kind: GestureKind) -> &'static str {
    match kind {
        GestureKind::Single => "Single tap",
        GestureKind::Double => "Double tap",
        GestureKind::Triple => "Triple tap",
        GestureKind::Hold => "Touch and hold",
    }
}

fn action(a: GestureAction) -> String {
    match a {
        GestureAction::PlayPause => "play/pause".to_owned(),
        GestureAction::Previous => "previous track".to_owned(),
        GestureAction::Next => "next track".to_owned(),
        GestureAction::VolumeUp => "volume up".to_owned(),
        GestureAction::VolumeDown => "volume down".to_owned(),
        GestureAction::NoAction => "none".to_owned(),
        GestureAction::VoiceAssistant => "voice assistant".to_owned(),
        GestureAction::NoiseControl => "noise control".to_owned(),
        GestureAction::Unknown(raw) => unrecognised(raw),
    }
}

fn noise_control(mode: NoiseControl) -> String {
    match mode {
        NoiseControl::Off => "Off".to_owned(),
        NoiseControl::NoiseCancelling => "Noise Cancelling".to_owned(),
        NoiseControl::Transparency => "Transparency".to_owned(),
        NoiseControl::Unknown(raw) => unrecognised(raw),
    }
}

fn noise_level(level: NoiseLevel) -> String {
    match level {
        NoiseLevel::Light => "Light".to_owned(),
        NoiseLevel::Balanced => "Balanced".to_owned(),
        NoiseLevel::Deep => "Deep".to_owned(),
        NoiseLevel::Step { step, of } => format!("{step} of {of}"),
        NoiseLevel::Regular => "Regular".to_owned(),
        NoiseLevel::Voices => "Voices".to_owned(),
        NoiseLevel::Surroundings => "Surroundings".to_owned(),
        NoiseLevel::Unknown(raw) => unrecognised(raw),
    }
}

fn eq_preset(p: EqPreset) -> String {
    match p {
        EqPreset::Standard => "Standard".to_owned(),
        EqPreset::Voice => "Voice".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::BoostVolume => "Boost volume".to_owned(),
        EqPreset::Custom => "Custom".to_owned(),
        EqPreset::Harman => "Harman".to_owned(),
        EqPreset::HarmanMaster => "Harman Master".to_owned(),
        EqPreset::Balanced => "Balanced".to_owned(),
        EqPreset::Classic => "Classic".to_owned(),
        EqPreset::Audiophile => "Audiophile".to_owned(),
        EqPreset::LessBass => "Less bass".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(raw),
    }
}
