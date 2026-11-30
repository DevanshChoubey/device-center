//! What `dc` prints for Xiaomi and Redmi earbud readings: every value with its freshness, or a
//! dash and the reason it has none (rules A1, A2). Labels are stable so `watch` can print only
//! what changed.

use dc_api::DeviceSnapshot;
use dc_api::xiaomi::{
    GestureAction, GestureKind, GestureTable, ModeStrength, NcLevel, NoiseMode, SidePair, Spatial,
    SpatialScene, TransparencyLevel, XiaomiEq, XiaomiNoise, XiaomiNoiseCycle, XiaomiReadings,
    XiaomiSetting,
};
use dc_core::{Freshness, ReadError, Reading, WriteState};

use crate::render::{freshness, reading, switch, unrecognised, write_state};

/// The Xiaomi lines of a status block, as (label, text). A feature the identified model lacks has
/// no line; before the model is identified every feature has one saying so.
pub(crate) fn lines(s: &DeviceSnapshot, x: &XiaomiReadings) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    if s.model.is_none() {
        lines.push((
            "Model".to_owned(),
            "not identified yet (connect the earbuds)".to_owned(),
        ));
    }
    let known = s.model.is_some();
    let mut add = |label: &str, text: Option<String>| {
        if let Some(text) = text {
            lines.push((label.to_owned(), text));
        }
    };
    // `None` when the model lacks the feature (its reading is `Unsupported` with a model known).
    let one = |present: bool, text: String| present.then_some(text);
    let shown = |r: &Reading<WriteState<bool>>| {
        let present = !(known && matches!(r, Reading::Unsupported { .. }));
        one(present, reading(r, |w| write_state(w, |v| switch(*v))))
    };
    macro_rules! line {
        ($field:expr, $show:expr) => {{
            let present = !(known && matches!($field, Reading::Unsupported { .. }));
            one(present, reading(&$field, |w| write_state(w, $show)))
        }};
    }
    add(
        "Noise control",
        line!(x.noise_control, |v: &XiaomiNoise| noise(*v)),
    );
    add("Adaptive NC", shown(&x.adaptive_nc));
    add("Equalizer", line!(x.eq_preset, |v: &XiaomiEq| eq(*v)));
    add(
        "Custom EQ",
        line!(x.custom_eq, |v: &[i8; 10]| custom_eq(*v)),
    );
    for (label, text) in gesture_lines(known, &x.gestures) {
        add(&label, Some(text));
    }
    add(
        "Noise cycle",
        line!(x.noise_cycle, |v: &SidePair<XiaomiNoiseCycle>| cycles(*v)),
    );
    add("Auto answer", shown(&x.auto_answer));
    add("Dual connection", shown(&x.dual_connection));
    add("Adaptive sound", shown(&x.adaptive_sound));
    add("Low latency", shown(&x.low_latency));
    add("Immersive", line!(x.immersive, |v: &Spatial| spatial(*v)));
    add(
        "Spatial scene",
        line!(x.spatial_scene, |v: &SpatialScene| scene(*v)),
    );
    let in_ear = !(known && matches!(x.in_ear, Reading::Unsupported { .. }));
    // The earbuds only push this when they are worn or taken off, so a read that ended without
    // one is "not reported yet", not a missing reply.
    let in_ear_text = match &x.in_ear {
        Reading::Error(ReadError::NoReply) => {
            "—  not reported yet (the earbuds send it when worn or taken off)".to_owned()
        }
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            reading(&x.in_ear, |v| in_ear_sides(*v))
        }
    };
    add("In ear", one(in_ear, in_ear_text));
    lines
}

/// One line per gesture kind ("Gesture single tap": "left play or pause, right ..."), or the one
/// line saying why the table has no value.
fn gesture_lines(known: bool, r: &Reading<WriteState<GestureTable>>) -> Vec<(String, String)> {
    match r {
        Reading::Value {
            value,
            freshness: f,
        } => {
            let note = match value {
                WriteState::Confirmed(_) => "",
                WriteState::Pending { .. } => " (a change is waiting for the device)",
                WriteState::NotConfirmed { .. } => " (a change was not confirmed)",
            };
            value
                .shown()
                .iter()
                .map(|(kind, pair)| {
                    (
                        format!("Gesture {}", gesture_kind(*kind)),
                        format!(
                            "{}{note}  {}",
                            sides(&pair.left, &pair.right, |a| gesture_action(*a)),
                            freshness(*f)
                        ),
                    )
                })
                .collect()
        }
        Reading::Unsupported { .. } if known => Vec::new(),
        Reading::Unsupported { .. } | Reading::Error(_) => {
            vec![("Gestures".to_owned(), reading(r, |_| String::new()))]
        }
    }
}

/// The last value the device confirmed for the setting asked for, as `dc set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    x: &XiaomiReadings,
    setting: XiaomiSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        XiaomiSetting::NoiseControl { .. } => confirmed(&x.noise_control, |v| noise(*v)),
        XiaomiSetting::AdaptiveNc(_) => confirmed(&x.adaptive_nc, |v| switch(*v)),
        XiaomiSetting::EqPreset(_) => confirmed(&x.eq_preset, |v| eq(*v)),
        XiaomiSetting::CustomEq(_) => confirmed(&x.custom_eq, |v| custom_eq(*v)),
        XiaomiSetting::Gesture { kind, .. } => confirmed(&x.gestures, |table| {
            table.iter().find(|(k, _)| *k == kind).map_or_else(
                || "not on this model".to_owned(),
                |(_, p)| sides(&p.left, &p.right, |a| gesture_action(*a)),
            )
        }),
        XiaomiSetting::NoiseCycle { .. } => confirmed(&x.noise_cycle, |v| cycles(*v)),
        XiaomiSetting::AutoAnswer(_) => confirmed(&x.auto_answer, |v| switch(*v)),
        XiaomiSetting::DualConnection(_) => confirmed(&x.dual_connection, |v| switch(*v)),
        XiaomiSetting::AdaptiveSound(_) => confirmed(&x.adaptive_sound, |v| switch(*v)),
        XiaomiSetting::LowLatency(_) => confirmed(&x.low_latency, |v| switch(*v)),
        XiaomiSetting::Immersive(_) => confirmed(&x.immersive, |v| spatial(*v)),
        XiaomiSetting::SpatialScene(_) => confirmed(&x.spatial_scene, |v| scene(*v)),
    }
}

fn sides<T>(left: &T, right: &T, show: impl Fn(&T) -> String) -> String {
    format!("left {}, right {}", show(left), show(right))
}

fn mode(m: NoiseMode) -> String {
    match m {
        NoiseMode::Off => "off".to_owned(),
        NoiseMode::NoiseCancelling => "noise cancelling".to_owned(),
        NoiseMode::Transparency => "transparency".to_owned(),
        NoiseMode::Unknown(raw) => unrecognised(raw),
    }
}

fn strength(s: ModeStrength) -> Option<String> {
    match s {
        ModeStrength::NotApplicable => None,
        ModeStrength::Nc(level) => Some(match level {
            NcLevel::Low => "low".to_owned(),
            NcLevel::Mid => "mid".to_owned(),
            NcLevel::High => "high".to_owned(),
            NcLevel::Adaptive => "adaptive".to_owned(),
            NcLevel::Unknown(raw) => unrecognised(raw),
        }),
        ModeStrength::NcLevel(level) => Some(format!("level {level}")),
        ModeStrength::Transparency(level) => Some(match level {
            TransparencyLevel::Regular => "regular".to_owned(),
            TransparencyLevel::Voice => "voice boost".to_owned(),
            TransparencyLevel::Ambient => "ambient".to_owned(),
            TransparencyLevel::Unknown(raw) => unrecognised(raw),
        }),
    }
}

fn noise(n: XiaomiNoise) -> String {
    match strength(n.strength) {
        Some(s) => format!("{}, {s}", mode(n.mode)),
        None => mode(n.mode),
    }
}

fn eq(e: XiaomiEq) -> String {
    match e {
        XiaomiEq::Standard => "standard".to_owned(),
        XiaomiEq::Voice => "voice".to_owned(),
        XiaomiEq::Bass => "bass".to_owned(),
        XiaomiEq::Treble => "treble".to_owned(),
        XiaomiEq::BoostVolume => "boost volume".to_owned(),
        XiaomiEq::Custom => "custom".to_owned(),
        XiaomiEq::Classic => "classic".to_owned(),
        XiaomiEq::Legendary => "legendary".to_owned(),
        XiaomiEq::SoothingBoost => "soothing boost".to_owned(),
        XiaomiEq::Harman => "Harman".to_owned(),
        XiaomiEq::HarmanMaster => "Harman master".to_owned(),
        XiaomiEq::Standard2 => "standard 2".to_owned(),
        XiaomiEq::Outdoor => "outdoor".to_owned(),
        XiaomiEq::Underwater => "underwater".to_owned(),
        XiaomiEq::Balanced => "balanced".to_owned(),
        XiaomiEq::Unknown(raw) => unrecognised(raw),
    }
}

fn custom_eq(gains: [i8; 10]) -> String {
    gains
        .iter()
        .map(|g| format!("{g:+}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn gesture_kind(k: GestureKind) -> &'static str {
    match k {
        GestureKind::Single => "single tap",
        GestureKind::Double => "double tap",
        GestureKind::Triple => "triple tap",
        GestureKind::Hold => "hold",
        GestureKind::Swipe => "swipe",
    }
}

fn gesture_action(a: GestureAction) -> String {
    match a {
        GestureAction::NoAction => "no action".to_owned(),
        GestureAction::PlayPause => "play or pause".to_owned(),
        GestureAction::SkipBack => "previous track".to_owned(),
        GestureAction::SkipForward => "next track".to_owned(),
        GestureAction::VolumeUp => "volume up".to_owned(),
        GestureAction::VolumeDown => "volume down".to_owned(),
        GestureAction::GameMode => "game mode".to_owned(),
        GestureAction::TakePhoto => "take photo".to_owned(),
        GestureAction::VoiceAssistant => "voice assistant".to_owned(),
        GestureAction::NoiseControl => "noise control".to_owned(),
        GestureAction::ChangeVolume => "change volume".to_owned(),
        GestureAction::Unknown(raw) => unrecognised(raw),
    }
}

/// The modes of one earbud's cycle, "off, transparency, noise cancelling" for those in it.
fn cycle_set(c: XiaomiNoiseCycle) -> String {
    let modes: Vec<&str> = [
        (c.off, "off"),
        (c.transparency, "transparency"),
        (c.noise_cancelling, "noise cancelling"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    if modes.is_empty() {
        "none".to_owned()
    } else {
        modes.join(", ")
    }
}

fn cycles(c: SidePair<XiaomiNoiseCycle>) -> String {
    format!("left {}; right {}", cycle_set(c.left), cycle_set(c.right))
}

fn spatial(s: Spatial) -> String {
    match s {
        Spatial::Off => "off".to_owned(),
        Spatial::On => "on".to_owned(),
        Spatial::OnWithHeadTracking => "on, head tracking".to_owned(),
        Spatial::Unknown(raw) => unrecognised(raw),
    }
}

fn scene(s: SpatialScene) -> String {
    match s {
        SpatialScene::Standard => "standard".to_owned(),
        SpatialScene::Music => "music".to_owned(),
        SpatialScene::Video => "video".to_owned(),
        SpatialScene::Game => "game".to_owned(),
        SpatialScene::Audiobooks => "audiobooks".to_owned(),
        SpatialScene::Unknown(raw) => unrecognised(raw),
    }
}

fn in_ear_sides(p: SidePair<bool>) -> String {
    let one = |on: bool| if on { "in ear" } else { "not in ear" };
    format!("left {}, right {}", one(p.left), one(p.right))
}
