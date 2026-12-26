//! The settings of Huawei and Honor earbuds on their device page (docs/m2-mock-gaps.md, G144;
//! design/mock/brands/huawei.js).
//!
//! What a model has and takes comes from `dc_api::huawei`. A model with none of these readings
//! (only its batteries and firmware are read, or it is known by name only) has no page of settings.

use dc_api::huawei::{
    CancellingLevel, EqPreset, Feature, HuaweiModel, HuaweiSetting, NoiseMode, model_of,
    no_way_back, presets, refuses, settable_modes, settings_not_tried,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Part, PartReading};

use crate::view::kit::{CONFIRMED_NOTE, Face, Field, Kit, Page, Segment, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// The line under wearing detection.
const WEAR_SUB: &str = "The earbuds pause the music when you take one out";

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
    if let Some(not_tried) = settings_not_tried(model) {
        k.footnote(format!("{CONFIRMED_NOTE} {not_tried}"));
    }

    k.group("Noise control");
    if has(Feature::NoiseControl) {
        k.modes(
            "Noise control",
            &r.noise_control,
            &segments(model),
            |m| mode(*m).to_owned(),
            |m| Setting::Huawei(HuaweiSetting::NoiseControl(m)),
        )
        .read_only(refuses(model, Feature::NoiseControl));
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

/// dc-api's words, with the app's name as the app writes it.
fn plain(reason: &str) -> String {
    reason.replace("device-center", "Device Center")
}

/// The features with a row of their own on every model that has them.
const ROWS: [Feature; 5] = [
    Feature::NoiseControl,
    Feature::CancellingLevel,
    Feature::Equalizer,
    Feature::LowLatency,
    Feature::WearDetection,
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
        Part::Case | Part::Single => None,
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
        CancellingLevel::Cozy => "Cozy".to_owned(),
        CancellingLevel::General => "General".to_owned(),
        CancellingLevel::Ultra => "Ultra".to_owned(),
        CancellingLevel::Unknown(raw) => unrecognised(u32::from(raw)),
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
