//! The settings of a JBL device on its device page (gap G143): noise control and its level, the
//! equalizer presets, spatial sound and the low-volume equalizer. Mock: `design/mock/brands/jbl.js`.
//!
//! What a model takes is dc-api's answer (`dc_api::jbl`): a setting that is not verified on it has
//! no row, and a mode that is not verified is no segment. A device whose own control link is not
//! used has the Fast Pair page, and under it the reason.

use dc_api::jbl::{
    Equalizer, JblReadings, JblSetting, LEVELS, MODES_NOT_PROVEN, NoiseMode, OFF_NOT_PROVEN,
    SETTABLE_PRESETS, SPATIAL_SOUNDS, SpatialSound, settable_modes,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Reading, WriteState};

use super::fastpair;
use crate::view::kit::{Face, Field, Group, Kit, Page, Range, Row, Segment, has};
use crate::view::time::Now;
use crate::writes::Writes;

/// The row's title and its group's.
const NOISE: &str = "Noise control";
/// The group that says why the device's own control link is not used.
const JBL_CONTROLS: &str = "JBL controls";
/// The line under the low-volume equalizer.
const LOW_VOLUME: &str = "Changes the sound at low volume";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let j = s.jbl.as_ref()?;
    if let Some(page) = fastpair::page(s, writes, now) {
        return Some(with_reason(page, j));
    }
    let mut k = Kit::new(s, writes, now);
    k.group(NOISE);
    noise(&mut k, s, j);
    k.group("Sound");
    if has(&j.equalizer) {
        k.choice(
            "Equalizer",
            &j.equalizer,
            &SETTABLE_PRESETS.map(|p| (preset(p), p)),
            |p| preset(*p).to_owned(),
            |p| Setting::Jbl(JblSetting::Equalizer(p)),
        );
    }
    if has(&j.spatial_sound) {
        k.choice(
            "Spatial sound",
            &j.spatial_sound,
            &SPATIAL_SOUNDS.map(|v| (sound(v), v)),
            |v| sound(*v).to_owned(),
            |v| Setting::Jbl(JblSetting::SpatialSound(v)),
        );
    }
    if has(&j.low_volume_equalizer) {
        k.switch("Low-volume equalizer", &j.low_volume_equalizer, |on| {
            Setting::Jbl(JblSetting::LowVolumeEqualizer(on))
        })
        .sub(LOW_VOLUME);
    }
    Some(k.finish())
}

/// The noise control rows.
fn noise(k: &mut Kit<'_>, s: &DeviceSnapshot, j: &JblReadings) {
    let modes = settable_modes(s);
    if modes.is_empty() {
        k.value(NOISE, with_sentence(&j.noise_control), |m| {
            words(*m).to_owned()
        });
        if has(&j.noise_control) {
            k.values_only(sentence(MODES_NOT_PROVEN));
        }
        return;
    }
    let segments: Vec<Segment<NoiseMode>> = modes.iter().map(|m| segment(*m)).collect();
    k.modes(
        NOISE,
        with_sentence(&j.noise_control),
        &segments,
        |m| words(*m).to_owned(),
        |m| Setting::Jbl(JblSetting::NoiseControl(m)),
    );
    if j.noise_control.value().is_some() && !modes.contains(&NoiseMode::Off) {
        k.reason(sentence(OFF_NOT_PROVEN));
    }
    if has(&j.noise_cancelling_level) {
        let (low, high) = LEVELS;
        k.slider(
            "Noise cancelling level",
            &j.noise_cancelling_level,
            Range::new(low.into(), high.into()),
            |v| format!("{v} of {high}"),
            |v| {
                // Within the slider's range, so always a level.
                let level = u8::try_from(v).unwrap_or(low);
                Setting::Jbl(JblSetting::NoiseCancellingLevel(level))
            },
        );
    }
}

/// The Fast Pair page, and why the device's own control link is not used.
fn with_reason(mut page: Page, j: &JblReadings) -> Page {
    if let (Page::Groups { groups, .. }, Some(reason)) = (&mut page, &j.link_refused) {
        groups.push(Group {
            title: JBL_CONTROLS.to_owned(),
            rows: vec![Row::Reason(sentence(reason))],
            note: None,
        });
    }
    page
}

fn segment(mode: NoiseMode) -> Segment<NoiseMode> {
    let (face, label) = match mode {
        NoiseMode::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        // Both let sound in; TalkThru lowers the music as well.
        NoiseMode::AmbientAware => (Face::Transparency, "Ambient Aware"),
        NoiseMode::TalkThru => (Face::Transparency, "TalkThru"),
        NoiseMode::Off => (Face::Off, "Off"),
    };
    Segment::new(face, label, mode)
}

/// A mode in a sentence, as `dcx` words it.
fn words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::AmbientAware => "Ambient Aware",
        NoiseMode::TalkThru => "TalkThru",
        NoiseMode::Off => "Off",
    }
}

fn preset(preset: Equalizer) -> &'static str {
    match preset {
        Equalizer::Off => "Off",
        Equalizer::Jazz => "Jazz",
        Equalizer::Vocal => "Vocal",
        Equalizer::Bass => "Bass",
        Equalizer::Club => "Club",
        Equalizer::Studio => "Studio",
        Equalizer::ExtremeBass => "Extreme bass",
        Equalizer::Custom => "Custom",
    }
}

fn sound(sound: SpatialSound) -> &'static str {
    match sound {
        SpatialSound::Off => "Off",
        SpatialSound::Music => "Music",
        SpatialSound::Movie => "Movie",
        SpatialSound::Game => "Game",
    }
}

/// The reading, with dc-api's reason as a sentence.
fn with_sentence(reading: &Reading<WriteState<NoiseMode>>) -> Field<NoiseMode> {
    match reading {
        Reading::Unsupported { reason } => Field::from(&Reading::Unsupported {
            reason: sentence(reason),
        }),
        Reading::Value { .. } | Reading::Error(_) => Field::from(reading),
    }
}

/// dc-api's reason (lower case, the program's name as the command line writes it) as a sentence
/// on a page.
fn sentence(reason: &str) -> String {
    let named = reason.replace("device-center", "Device Center");
    let mut chars = named.chars();
    let mut text: String = chars
        .next()
        .map(|first| first.to_uppercase().collect())
        .unwrap_or_default();
    text.push_str(chars.as_str());
    if !text.ends_with('.') {
        text.push('.');
    }
    text
}

#[cfg(test)]
mod tests;
