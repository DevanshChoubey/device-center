//! The settings of vivo earbuds on their device page (gap G145): noise control with its level and
//! kind of transparency, the equalizer preset, game mode, and in-ear detection with where the earbuds
//! are.
//!
//! Which of them a model has, what it offers and why something cannot be changed now are dc-api's
//! (`dc_api::vivo`). Devices that are sent nothing have no page here: a model without its control
//! service, one that reports another model than its name says, and a model of the maker's list whose
//! earbuds name a message version that is not spoken.
//! The mock is `design/mock/brands/vivo.js`, approved 2026-12-21 by the coordinator, under the owner's
//! delegation.

use dc_api::vivo::{
    Body, EqPreset, NOISE_LEVELS, NoiseLevel, NoiseMode, Place, Places, Profile,
    TRANSPARENCY_KINDS, TransparencyKind, VivoModel, VivoReadings, VivoSetting, equalizer_refused,
    model_of, noise_control_refused, noise_level_refused, settings_not_tried, transparency_refused,
};
use dc_api::{DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{Reading, WriteState};

use crate::view::kit::{CONFIRMED_NOTE, Face, Field, Kit, Page, Segment, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// The line under the game mode switch (the approved one of the OPPO page).
const GAME_LINE: &str = "Less audio delay, for games";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let readings = s.vivo.as_ref()?;
    if s.settings == SettingsSupport::NotSupported {
        return None;
    }
    let model = model_of(s)?;
    let profile = model.profile;
    let mut k = Kit::new(s, writes, now);
    if let Some(not_tried) = settings_not_tried(model) {
        k.footnote(format!("{CONFIRMED_NOTE} {not_tried}"));
    }
    if profile.noise {
        noise(&mut k, &profile, readings);
    }
    if !profile.presets.is_empty() || profile.game_mode {
        sound(&mut k, model, &profile, readings);
    }
    if profile.wear {
        k.group("Controls");
        k.switch("In-ear detection", &readings.wear_detection, |on| {
            Setting::Vivo(VivoSetting::WearDetection(on))
        });
        if model.body == Body::Earbuds {
            k.value("Earbuds", Field::reported(&readings.places), |p| {
                places_words(*p)
            });
        }
    }
    Some(k.finish())
}

fn noise(k: &mut Kit<'_>, profile: &Profile, r: &VivoReadings) {
    k.group("Noise control");
    let mode = shown(&r.noise_control);
    let mode_lock = match (shown(&r.noise_level), shown(&r.transparency)) {
        (Some(level), Some(kind)) => noise_control_refused(level, kind),
        (Some(_) | None, None) | (None, Some(_)) => None,
    };
    k.modes(
        "Noise control",
        &r.noise_control,
        &[
            Segment::new(Face::Off, "Off", NoiseMode::Off),
            Segment::new(Face::Transparency, "Transparency", NoiseMode::Transparency),
            Segment::new(
                Face::NoiseCancelling,
                "Noise Cancelling",
                NoiseMode::NoiseCancelling,
            ),
        ],
        |m| mode_words(*m).to_owned(),
        |m| Setting::Vivo(VivoSetting::NoiseControl(m)),
    )
    .locked(mode_lock.map(sentence));
    if !profile.levels {
        return;
    }
    k.choice(
        "Noise cancelling level",
        &r.noise_level,
        &NOISE_LEVELS.map(|l| (level_words(l), l)),
        |l| level_words(*l),
        |l| Setting::Vivo(VivoSetting::NoiseLevel(l)),
    )
    .locked(mode.and_then(noise_level_refused).map(sentence));
    k.choice(
        "Transparency lets in",
        &r.transparency,
        &TRANSPARENCY_KINDS.map(|t| (kind_words(t), t)),
        |t| kind_words(*t),
        |t| Setting::Vivo(VivoSetting::Transparency(t)),
    )
    .locked(mode.and_then(transparency_refused).map(sentence));
}

fn sound(k: &mut Kit<'_>, model: &VivoModel, profile: &Profile, r: &VivoReadings) {
    k.group("Sound");
    if !profile.presets.is_empty() {
        let options: Vec<(String, EqPreset)> =
            profile.presets.iter().map(|p| (eq_words(*p), *p)).collect();
        k.choice(
            "EQ preset",
            &r.equalizer,
            &options,
            |p| eq_words(*p),
            |p| Setting::Vivo(VivoSetting::Equalizer(p)),
        )
        .locked(
            shown(&r.equalizer)
                .and_then(|p| equalizer_refused(model, p))
                .map(sentence),
        );
    }
    if profile.game_mode {
        k.switch("Game mode", &r.game_mode, |on| {
            Setting::Vivo(VivoSetting::GameMode(on))
        })
        .sub(GAME_LINE);
    }
}

fn shown<T: Copy>(reading: &Reading<WriteState<T>>) -> Option<T> {
    reading.value().map(|w| *w.shown())
}

/// dc-api's sentence fragment as a sentence, with the app's name as the app writes it.
fn sentence(reason: &str) -> String {
    let text = reason.replace("device-center", "Device Center");
    let mut chars = text.chars();
    let first: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}.", chars.as_str())
}

const fn mode_words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Off => "Off",
        NoiseMode::Transparency => "Transparency",
    }
}

fn level_words(level: NoiseLevel) -> String {
    match level {
        NoiseLevel::Adaptive => "Adaptive".to_owned(),
        NoiseLevel::Mild => "Mild".to_owned(),
        NoiseLevel::Standard => "Standard".to_owned(),
        NoiseLevel::Deep => "Deep".to_owned(),
        NoiseLevel::Plane => "Plane".to_owned(),
        NoiseLevel::Metro => "Metro".to_owned(),
        NoiseLevel::Bus => "Bus".to_owned(),
        NoiseLevel::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn kind_words(kind: TransparencyKind) -> String {
    match kind {
        TransparencyKind::Standard => "Everything".to_owned(),
        TransparencyKind::Voice => "Voices".to_owned(),
        TransparencyKind::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn eq_words(preset: EqPreset) -> String {
    match preset {
        EqPreset::Standard => "Standard".to_owned(),
        EqPreset::Vocal => "Vocal".to_owned(),
        EqPreset::Bass => "Bass".to_owned(),
        EqPreset::Treble => "Treble".to_owned(),
        EqPreset::Audiobook => "Audiobook".to_owned(),
        EqPreset::MasterHiFi => "Master Hi-Fi".to_owned(),
        EqPreset::Unknown(raw) => unrecognised(u32::from(raw)),
    }
}

fn places_words(places: Places) -> String {
    let word = |place| match place {
        Place::Worn => "in the ear",
        Place::InCase => "in the case",
        Place::Out => "out",
    };
    if places.left == places.right {
        format!("Both {}", word(places.left))
    } else {
        format!("Left {}, right {}", word(places.left), word(places.right))
    }
}

#[cfg(test)]
mod tests;
