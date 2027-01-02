//! What `dcx` prints for the readings of Huawei and Honor earbuds.

use dc_api::huawei::{
    AwarenessTime, CancellingLevel, EqPreset, HoldAction, HoldModes, HonorReadings, HuaweiReadings,
    HuaweiSetting, NoiseMode, Side, TapAction, gesture_said, gesture_title,
};
use dc_core::{Freshness, Part};

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(h: &HuaweiReadings) -> Vec<(String, String)> {
    let mut lines = vec![
        (
            "Noise control".to_owned(),
            reading(&h.noise_control, |w| {
                write_state(w, |v| mode(*v).to_owned())
            }),
        ),
        (
            "Noise cancelling level".to_owned(),
            reading(&h.cancelling_level, |w| write_state(w, |v| level(*v))),
        ),
    ];
    for ear in &h.in_ear {
        let label = match ear.part {
            Part::Left => "In ear, left",
            Part::Right => "In ear, right",
            Part::Case | Part::Single | Part::FirstEarbud | Part::SecondEarbud => "In ear",
        };
        let worn = reading(&ear.reading, |v| if *v { "Yes" } else { "No" }.to_owned());
        lines.push((label.to_owned(), worn));
    }
    lines.extend([
        (
            "Wearing detection".to_owned(),
            reading(&h.wear_detection, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Low latency".to_owned(),
            reading(&h.low_latency, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "Equalizer".to_owned(),
            reading(&h.eq_preset, |w| write_state(w, |v| preset(*v))),
        ),
    ]);
    // The FreeBuds Studio's alone.
    if !matches!(h.touch_controls, dc_core::Reading::Unsupported { .. }) {
        let on = reading(&h.touch_controls, |w| write_state(w, |v| switch(*v)));
        lines.push(("Touch controls".to_owned(), on));
    }
    lines.extend(honor(&h.honor));
    for one in &h.gestures {
        let does = reading(&one.reading, |w| {
            write_state(w, |v| gesture_said(one.slot, *v))
        });
        lines.push((gesture_title(one.slot).to_owned(), does));
    }
    lines
}

/// The lines only some Honor earbuds have; none for the others, whose readings are all missing.
fn honor(r: &HonorReadings) -> Vec<(String, String)> {
    if matches!(r.hold, dc_core::Reading::Unsupported { .. })
        && matches!(r.ai_awareness, dc_core::Reading::Unsupported { .. })
    {
        return Vec::new();
    }
    [
        (
            "AI awareness",
            reading(&r.ai_awareness, |w| write_state(w, |v| switch(*v))),
        ),
        (
            "AI awareness goes back after",
            reading(&r.awareness_time, |w| write_state(w, |v| time(*v))),
        ),
        (
            "Double tap, left",
            reading(&r.double_tap_left, |w| write_state(w, |v| tap(*v))),
        ),
        (
            "Double tap, right",
            reading(&r.double_tap_right, |w| write_state(w, |v| tap(*v))),
        ),
        (
            "Press and hold",
            reading(&r.hold, |w| write_state(w, |v| hold(*v))),
        ),
        (
            "Press and hold steps through",
            reading(&r.hold_modes, |w| write_state(w, |v| hold_modes(*v))),
        ),
    ]
    .map(|(label, text)| (label.to_owned(), text))
    .to_vec()
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    h: &HuaweiReadings,
    setting: HuaweiSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        HuaweiSetting::NoiseControl(_) => {
            crate::confirmed(&h.noise_control, |v| mode(*v).to_owned())
        }
        HuaweiSetting::CancellingLevel(_) => crate::confirmed(&h.cancelling_level, |v| level(*v)),
        HuaweiSetting::WearDetection(_) => crate::confirmed(&h.wear_detection, |v| switch(*v)),
        HuaweiSetting::LowLatency(_) => crate::confirmed(&h.low_latency, |v| switch(*v)),
        HuaweiSetting::TouchControls(_) => crate::confirmed(&h.touch_controls, |v| switch(*v)),
        HuaweiSetting::Equalizer(_) => crate::confirmed(&h.eq_preset, |v| preset(*v)),
        HuaweiSetting::AiAwareness(_) => crate::confirmed(&h.honor.ai_awareness, |v| switch(*v)),
        HuaweiSetting::AwarenessTime(_) => crate::confirmed(&h.honor.awareness_time, |v| time(*v)),
        HuaweiSetting::DoubleTap(Side::Left, _) => {
            crate::confirmed(&h.honor.double_tap_left, |v| tap(*v))
        }
        HuaweiSetting::DoubleTap(Side::Right, _) => {
            crate::confirmed(&h.honor.double_tap_right, |v| tap(*v))
        }
        HuaweiSetting::Hold(_) => crate::confirmed(&h.honor.hold, |v| hold(*v)),
        HuaweiSetting::HoldModes(_) => crate::confirmed(&h.honor.hold_modes, |v| hold_modes(*v)),
        HuaweiSetting::Gesture(slot, _) => {
            let one = h.gestures.iter().find(|one| one.slot == slot);
            let one = one.ok_or_else(|| "this model does not have this gesture".to_owned())?;
            crate::confirmed(&one.reading, |v| gesture_said(slot, *v))
        }
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Awareness => "Awareness",
        NoiseMode::Off => "Off",
    }
}

fn level(v: CancellingLevel) -> String {
    match v {
        CancellingLevel::Dynamic => "Dynamic".to_owned(),
        CancellingLevel::Intelligent => "Intelligent".to_owned(),
        CancellingLevel::Moderate => "Moderate".to_owned(),
        CancellingLevel::Cozy => "Cozy".to_owned(),
        CancellingLevel::General => "General".to_owned(),
        CancellingLevel::Ultra => "Ultra".to_owned(),
        CancellingLevel::Unknown(raw) => unrecognised(raw),
    }
}

fn time(v: AwarenessTime) -> String {
    match v {
        AwarenessTime::Seconds5 => "5 seconds".to_owned(),
        AwarenessTime::Seconds10 => "10 seconds".to_owned(),
        AwarenessTime::Seconds30 => "30 seconds".to_owned(),
        AwarenessTime::Unknown(raw) => unrecognised(raw),
    }
}

fn tap(v: TapAction) -> String {
    match v {
        TapAction::PlayPause => "Play or pause".to_owned(),
        TapAction::Next => "Next track".to_owned(),
        TapAction::Previous => "Previous track".to_owned(),
        TapAction::Assistant => "Voice assistant".to_owned(),
        TapAction::Nothing => "Nothing".to_owned(),
        TapAction::Unknown(raw) => unrecognised(raw),
    }
}

fn hold(v: HoldAction) -> String {
    match v {
        HoldAction::NoiseControl => "Noise control".to_owned(),
        HoldAction::Nothing => "Nothing".to_owned(),
        HoldAction::Unknown(raw) => unrecognised(raw),
    }
}

fn hold_modes(v: HoldModes) -> String {
    match v {
        HoldModes::All => "Noise cancelling, awareness and off".to_owned(),
        HoldModes::CancellingAwareness => "Noise cancelling and awareness".to_owned(),
        HoldModes::CancellingOff => "Noise cancelling and off".to_owned(),
        HoldModes::OffAwareness => "Awareness and off".to_owned(),
        HoldModes::Unknown(raw) => unrecognised(raw),
    }
}

fn preset(v: EqPreset) -> String {
    match v {
        EqPreset::Default => "Default".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::Voice => "Voice".to_owned(),
        EqPreset::Sport => "Sport".to_owned(),
        EqPreset::Movie => "Movie".to_owned(),
        EqPreset::Game => "Game".to_owned(),
        EqPreset::Podcast => "Podcast".to_owned(),
        EqPreset::Adaptive => "Adaptive".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(raw),
    }
}
