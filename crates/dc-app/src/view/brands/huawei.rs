//! The settings of Huawei and Honor earbuds on their device page (docs/m2-mock-gaps.md, G144;
//! design/mock/brands/huawei.js).
//!
//! What a model has and takes comes from `dc_api::huawei`. A model with none of these readings
//! (only its batteries and firmware are read, or it is known by name only) has no page of settings.

mod gestures;

use dc_api::huawei::{
    AWARENESS_TIMES, AwarenessTime, CancellingLevel, EqPreset, Feature, HOLD_ACTIONS, HOLD_MODES,
    HoldAction, HoldModes, HuaweiModel, HuaweiReadings, HuaweiSetting, NoiseMode, Side, TapAction,
    model_of, no_way_back, presets, refuses, settable_modes, settings_not_tried, strength_note,
    tap_no_way_back, taps, worn_only_note,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Part, PartReading};

use crate::view::kit::{CONFIRMED_NOTE, Face, Field, Kit, Page, Segment, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// The line under wearing detection.
const WEAR_SUB: &str = "The earbuds pause the music when you take one out";

/// The line under AI awareness.
const AI_AWARENESS_SUB: &str = "The earbuds go to awareness while you speak";
/// Why the time is off with AI awareness.
const TIME_OFF: &str = "Available while AI awareness is on.";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.huawei.as_ref()?;
    let model = model_of(s)?;
    // By the model, not the reading: a reading refused on this link keeps its row and says why.
    let has = |feature| model.nothing_sent().is_none() && model.lacks(feature).is_none();
    if !ROWS.into_iter().any(has) {
        return None;
    }
    let mut k = Kit::new(s, writes, now);
    let more: Vec<String> = settings_not_tried(model)
        .into_iter()
        .chain(strength_note(model).map(str::to_owned))
        .collect();
    if !more.is_empty() {
        k.footnote(format!("{CONFIRMED_NOTE} {}", more.join(" ")));
    }

    k.group("Noise control");
    if has(Feature::NoiseControl) {
        noise_control(&mut k, s, model, r);
    }
    if has(Feature::CancellingLevel) {
        let levels: Vec<(String, CancellingLevel)> =
            model.levels.iter().map(|l| (level(*l), *l)).collect();
        k.choice(
            "Noise cancelling level",
            &r.cancelling_level,
            &levels,
            |l| level(*l),
            |l| Setting::Huawei(HuaweiSetting::CancellingLevel(l)),
        )
        .locked(no_way_back(model, Feature::CancellingLevel, r).map(plain))
        .read_only(refuses(model, Feature::CancellingLevel));
    }
    if has(Feature::AiAwareness) {
        ai_awareness(&mut k, model, r);
    }

    k.group("Sound");
    if has(Feature::Equalizer) {
        let presets: Vec<(String, EqPreset)> = presets(model, r)
            .into_iter()
            .map(|p| (preset(p), p))
            .collect();
        k.choice(
            "Equalizer",
            &r.eq_preset,
            &presets,
            |p| preset(*p),
            |p| Setting::Huawei(HuaweiSetting::Equalizer(p)),
        )
        .locked(no_way_back(model, Feature::Equalizer, r).map(plain))
        .read_only(refuses(model, Feature::Equalizer));
    }
    if has(Feature::LowLatency) {
        k.switch("Low latency", &r.low_latency, |on| {
            Setting::Huawei(HuaweiSetting::LowLatency(on))
        })
        .read_only(refuses(model, Feature::LowLatency));
    }

    k.group("Gestures");
    if has(Feature::TouchControls) {
        touch_controls(&mut k, model, r);
    }
    if has(Feature::DoubleTap) {
        gestures(&mut k, model, r);
    }
    gestures::rows(&mut k, model, r);

    k.group("Wearing");
    if has(Feature::WearDetection) {
        k.switch("Wearing detection", &r.wear_detection, |on| {
            Setting::Huawei(HuaweiSetting::WearDetection(on))
        })
        .sub(WEAR_SUB)
        .read_only(refuses(model, Feature::WearDetection));
    }
    // Sent only when an earbud goes in or out, so there is no row until the first time.
    for ear in &r.in_ear {
        if let Some(title) = worn_title(ear) {
            k.value(title, Field::reported(&ear.reading), |worn| {
                if *worn { "Yes" } else { "No" }.to_owned()
            });
        }
    }
    Some(k.finish())
}

/// The noise control modes, and what is said where earbuds that must be worn did not confirm one.
fn noise_control(k: &mut Kit<'_>, s: &DeviceSnapshot, model: &HuaweiModel, r: &HuaweiReadings) {
    k.modes(
        "Noise control",
        &r.noise_control,
        &segments(model),
        |m| mode(*m).to_owned(),
        |m| Setting::Huawei(HuaweiSetting::NoiseControl(m)),
    )
    .read_only(refuses(model, Feature::NoiseControl));
    if let Some(note) = worn_only_note(s) {
        k.reason(note);
    }
}

/// AI awareness, and how long it lasts while it is on.
fn ai_awareness(k: &mut Kit<'_>, model: &HuaweiModel, r: &HuaweiReadings) {
    k.switch("AI awareness", &r.honor.ai_awareness, |on| {
        Setting::Huawei(HuaweiSetting::AiAwareness(on))
    })
    .sub(AI_AWARENESS_SUB)
    .read_only(refuses(model, Feature::AiAwareness));
    let times: Vec<(String, AwarenessTime)> =
        AWARENESS_TIMES.iter().map(|t| (time(*t), *t)).collect();
    let on = r.honor.ai_awareness.value().is_some_and(|on| *on.shown());
    let held = no_way_back(model, Feature::AwarenessTime, r).map(plain);
    k.choice(
        "Goes back after",
        &r.honor.awareness_time,
        &times,
        |t| time(*t),
        |t| Setting::Huawei(HuaweiSetting::AwarenessTime(t)),
    )
    .locked(held.or_else(|| (!on).then(|| TIME_OFF.to_owned())))
    .read_only(refuses(model, Feature::AwarenessTime));
}

/// The double tap of each earbud, and press and hold, which both share.
fn gestures(k: &mut Kit<'_>, model: &HuaweiModel, r: &HuaweiReadings) {
    let offered: Vec<(String, TapAction)> = taps(r).into_iter().map(|t| (tap(t), t)).collect();
    for (title, side, reading) in [
        ("Double tap, left", Side::Left, &r.honor.double_tap_left),
        ("Double tap, right", Side::Right, &r.honor.double_tap_right),
    ] {
        k.choice(
            title,
            reading,
            &offered,
            |t| tap(*t),
            |t| Setting::Huawei(HuaweiSetting::DoubleTap(side, t)),
        )
        .locked(tap_no_way_back(r, side).map(plain))
        .read_only(refuses(model, Feature::DoubleTap));
    }
    let actions: Vec<(String, HoldAction)> = HOLD_ACTIONS.iter().map(|a| (hold(*a), *a)).collect();
    k.choice(
        "Press and hold",
        &r.honor.hold,
        &actions,
        |a| hold(*a),
        |a| Setting::Huawei(HuaweiSetting::Hold(a)),
    )
    .locked(no_way_back(model, Feature::Hold, r).map(plain))
    .read_only(refuses(model, Feature::Hold));
    let choices: Vec<(String, HoldModes)> = HOLD_MODES.iter().map(|m| (steps(*m), *m)).collect();
    k.choice(
        "Noise modes to step through",
        &r.honor.hold_modes,
        &choices,
        |m| steps(*m),
        |m| Setting::Huawei(HuaweiSetting::HoldModes(m)),
    )
    .locked(no_way_back(model, Feature::HoldModes, r).map(plain))
    .read_only(refuses(model, Feature::HoldModes));
}

/// The switch that locks the touch controls.
fn touch_controls(k: &mut Kit<'_>, model: &HuaweiModel, r: &HuaweiReadings) {
    k.switch("Touch controls", &r.touch_controls, |on| {
        Setting::Huawei(HuaweiSetting::TouchControls(on))
    })
    .sub("Off locks them: a touch on the headphones does nothing")
    .read_only(refuses(model, Feature::TouchControls));
}

/// dc-api's words, with the app's name as the app writes it.
fn plain(reason: &str) -> String {
    reason.replace("device-center", "Device Center")
}

/// The features with a row of their own on every model that has them.
const ROWS: [Feature; 9] = [
    Feature::NoiseControl,
    Feature::CancellingLevel,
    Feature::Equalizer,
    Feature::LowLatency,
    Feature::TouchControls,
    Feature::WearDetection,
    Feature::AiAwareness,
    Feature::DoubleTap,
    Feature::Gestures,
];

fn segments(model: &HuaweiModel) -> Vec<Segment<NoiseMode>> {
    settable_modes(model)
        .iter()
        .map(|m| {
            let face = match m {
                NoiseMode::NoiseCancelling => Face::NoiseCancelling,
                NoiseMode::Awareness => Face::Transparency,
                NoiseMode::Off => Face::Off,
            };
            let label = match m {
                NoiseMode::NoiseCancelling => "Noise Cancelling",
                NoiseMode::Awareness => "Awareness",
                NoiseMode::Off => "Off",
            };
            Segment::new(face, label, *m)
        })
        .collect()
}

fn worn_title(ear: &PartReading<bool>) -> Option<&'static str> {
    ear.reading.value()?;
    match ear.part {
        Part::Left => Some("Left earbud in your ear"),
        Part::Right => Some("Right earbud in your ear"),
        Part::Case | Part::Single | Part::FirstEarbud | Part::SecondEarbud => None,
    }
}

fn mode(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Awareness => "Awareness",
        NoiseMode::Off => "Off",
    }
}

fn level(l: CancellingLevel) -> String {
    match l {
        CancellingLevel::Dynamic => "Dynamic".to_owned(),
        CancellingLevel::Intelligent => "Intelligent".to_owned(),
        CancellingLevel::Moderate => "Moderate".to_owned(),
        CancellingLevel::Cozy => "Cozy".to_owned(),
        CancellingLevel::General => "General".to_owned(),
        CancellingLevel::Ultra => "Ultra".to_owned(),
        CancellingLevel::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn time(t: AwarenessTime) -> String {
    match t {
        AwarenessTime::Seconds5 => "5 seconds".to_owned(),
        AwarenessTime::Seconds10 => "10 seconds".to_owned(),
        AwarenessTime::Seconds30 => "30 seconds".to_owned(),
        AwarenessTime::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn tap(t: TapAction) -> String {
    match t {
        TapAction::PlayPause => "Play or pause".to_owned(),
        TapAction::Next => "Next track".to_owned(),
        TapAction::Previous => "Previous track".to_owned(),
        TapAction::Assistant => "Voice assistant".to_owned(),
        TapAction::Nothing => "Nothing".to_owned(),
        TapAction::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn hold(a: HoldAction) -> String {
    match a {
        HoldAction::NoiseControl => "Noise control".to_owned(),
        HoldAction::Nothing => "Nothing".to_owned(),
        HoldAction::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn steps(m: HoldModes) -> String {
    match m {
        HoldModes::All => "Noise cancelling, awareness and off".to_owned(),
        HoldModes::CancellingAwareness => "Noise cancelling and awareness".to_owned(),
        HoldModes::CancellingOff => "Noise cancelling and off".to_owned(),
        HoldModes::OffAwareness => "Awareness and off".to_owned(),
        HoldModes::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn preset(p: EqPreset) -> String {
    match p {
        EqPreset::Default => "Default".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::Voice => "Voice".to_owned(),
        EqPreset::Sport => "Sport".to_owned(),
        EqPreset::Movie => "Movie".to_owned(),
        EqPreset::Game => "Game".to_owned(),
        EqPreset::Podcast => "Podcast".to_owned(),
        EqPreset::Adaptive => "Adaptive".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

#[cfg(test)]
mod tests;
