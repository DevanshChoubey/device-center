//! What `dcx` prints for the readings of vivo and iQOO earbuds.

use dc_api::vivo::{
    EqPreset, NoiseLevel, NoiseMode, Place, Places, TransparencyKind, VivoReadings, VivoSetting,
    model_of, settings_not_tried,
};
use dc_api::{DeviceSnapshot, SettingsSupport};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text). Earbuds that are sent nothing have one line with
/// the reason.
pub(crate) fn lines(s: &DeviceSnapshot, v: &VivoReadings) -> Vec<(String, String)> {
    fn setting<T>(r: &Reading<WriteState<T>>, show: impl Fn(&T) -> String) -> String {
        reading(r, |w| write_state(w, &show))
    }
    if s.settings == SettingsSupport::NotSupported {
        return vec![(
            "Settings".to_owned(),
            setting(&v.noise_control, |v| mode(*v)),
        )];
    }
    let not_tried = model_of(s).and_then(settings_not_tried);
    [
        ("Noise control", setting(&v.noise_control, |v| mode(*v))),
        (
            "Noise cancelling level",
            setting(&v.noise_level, |v| level(*v)),
        ),
        ("Transparency", setting(&v.transparency, |v| kind(*v))),
        ("Equalizer", setting(&v.equalizer, |v| preset(*v))),
        ("Game mode", setting(&v.game_mode, |on| switch(*on))),
        (
            "Wear detection",
            setting(&v.wear_detection, |on| switch(*on)),
        ),
        ("Wear", reading(&v.places, |v| places(*v))),
    ]
    .into_iter()
    .map(|(label, text)| (label.to_owned(), text))
    .chain(not_tried.map(|text| ("Changes".to_owned(), text)))
    .collect()
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    v: &VivoReadings,
    setting: VivoSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        VivoSetting::NoiseControl(_) => crate::confirmed(&v.noise_control, |v| mode(*v)),
        VivoSetting::NoiseLevel(_) => crate::confirmed(&v.noise_level, |v| level(*v)),
        VivoSetting::Transparency(_) => crate::confirmed(&v.transparency, |v| kind(*v)),
        VivoSetting::Equalizer(_) => crate::confirmed(&v.equalizer, |v| preset(*v)),
        VivoSetting::GameMode(_) => crate::confirmed(&v.game_mode, |on| switch(*on)),
        VivoSetting::WearDetection(_) => crate::confirmed(&v.wear_detection, |on| switch(*on)),
    }
}

fn mode(v: NoiseMode) -> String {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Off => "Off",
        NoiseMode::Transparency => "Transparency",
    }
    .to_owned()
}

fn level(v: NoiseLevel) -> String {
    match v {
        NoiseLevel::Adaptive => "Adaptive".to_owned(),
        NoiseLevel::Mild => "Mild".to_owned(),
        NoiseLevel::Standard => "Standard".to_owned(),
        NoiseLevel::Deep => "Deep".to_owned(),
        NoiseLevel::Plane => "Plane".to_owned(),
        NoiseLevel::Metro => "Metro".to_owned(),
        NoiseLevel::Bus => "Bus".to_owned(),
        NoiseLevel::Unknown(raw) => unrecognised(raw),
    }
}

fn kind(v: TransparencyKind) -> String {
    match v {
        TransparencyKind::Standard => "Standard".to_owned(),
        TransparencyKind::Voice => "Voice".to_owned(),
        TransparencyKind::Unknown(raw) => unrecognised(raw),
    }
}

fn preset(v: EqPreset) -> String {
    match v {
        EqPreset::Standard => "Standard".to_owned(),
        EqPreset::Vocal => "Vocal".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::Audiobook => "Audiobook".to_owned(),
        EqPreset::MasterHiFi => "Master Hi-Fi".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(raw),
    }
}

fn places(v: Places) -> String {
    let word = |p| match p {
        Place::Worn => "in the ear",
        Place::InCase => "in the case",
        Place::Out => "out",
    };
    format!("left {}, right {}", word(v.left), word(v.right))
}
