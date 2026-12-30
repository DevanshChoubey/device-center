//! The settings of a JBL device on its device page (gap G143): noise control and its level, the
//! equalizer presets, spatial sound and the low-volume equalizer. Mock: `design/mock/brands/jbl.js`.
//!
//! What a model takes is dc-api's answer (`dc_api::jbl`): a setting that is not verified on it has
//! no row, and a mode that is not verified is no segment. A device whose own control link is not
//! used has the Fast Pair page, and under it the reason.

use dc_api::jbl::{
    BALANCE, Equalizer, JblReadings, JblSetting, LEVELS, NoiseMode, POWER_OFF_MINUTES, PowerOff,
    SETTABLE_PRESETS, SPATIAL_SOUNDS, SpatialSound, TOUCH_KEPT, TOUCH_SETS, TouchSet, VOICE_AWARE,
    VoiceAware, balance_words, not_tried, settable_modes, takes_changes,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{Reading, WriteState};

use super::fastpair;
use crate::view::kit::{
    CONFIRMED_NOTE, Face, Group, Kit, Page, Range, Row, Segment, has, sentence,
};
use crate::view::time::Now;
use crate::writes::Writes;

/// The row's title and its group's.
const NOISE: &str = "Noise control";
/// The group that says why the device's own control link is not used.
const JBL_CONTROLS: &str = "JBL controls";
/// The line under the low-volume equalizer.
const LOW_VOLUME: &str = "Changes the sound at low volume";

/// The footnote of a model on which nothing can be changed. The maker's app is called this in both
/// app stores (read 2026-12-21).
const ONLY_SHOWN: &str = "Device Center only shows the settings of this model. \
                          Change them in the JBL Headphones app.";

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
    if has(&j.balance) {
        let (low, high) = BALANCE;
        k.slider(
            "Balance",
            &j.balance,
            Range::new(low.into(), high.into()),
            |v| i8::try_from(*v).map_or_else(|_| v.to_string(), balance_words),
            |v| Setting::Jbl(JblSetting::Balance(i8::try_from(v).unwrap_or(0))),
        );
    }
    k.group("Touch controls");
    touch(&mut k, "Left earbud", &j.left_touch, JblSetting::LeftTouch);
    touch(
        &mut k,
        "Right earbud",
        &j.right_touch,
        JblSetting::RightTouch,
    );
    more(&mut k, j);
    if let Some(untried) = not_tried(s) {
        k.footnote(format!("{CONFIRMED_NOTE} {untried}"));
    }
    Some(k.finish())
}

/// What the touch controls of one earbud are for, and under it what each gesture does then.
fn touch(
    k: &mut Kit<'_>,
    title: &str,
    set: &Reading<WriteState<TouchSet>>,
    to: fn(TouchSet) -> JblSetting,
) {
    if !has(set) {
        return;
    }
    let shown = set.value().map(|w| *w.shown());
    let lock = (shown == Some(TouchSet::Other)).then_some(TOUCH_KEPT);
    let row = k.choice(
        title,
        set,
        &TOUCH_SETS.map(|v| (touch_words(v), v)),
        |v| touch_words(*v).to_owned(),
        |v| Setting::Jbl(to(v)),
    );
    if let Some(gestures) = shown.and_then(gestures) {
        row.sub(gestures);
    }
    row.locked(lock);
}

const fn touch_words(set: TouchSet) -> &'static str {
    match set {
        TouchSet::Playback => "Playback",
        TouchSet::NoiseControl => "Noise control",
        TouchSet::Volume => "Volume",
        TouchSet::Nothing => "Nothing",
        TouchSet::Other => "Something else",
    }
}

/// What one tap, two and three taps and holding do. The assistant is left out where the earbuds may not have it there.
const fn gestures(set: TouchSet) -> Option<&'static str> {
    match set {
        TouchSet::Playback => Some(
            "One tap plays or pauses, two go to the next track, three to the previous one. Hold for the voice assistant",
        ),
        TouchSet::NoiseControl => {
            Some("One tap goes to the next noise control mode, two turn TalkThru on or off")
        }
        TouchSet::Volume => Some("One tap is louder, two are quieter"),
        TouchSet::Nothing | TouchSet::Other => None,
    }
}

/// The settings that are not about the sound of music.
fn more(k: &mut Kit<'_>, j: &JblReadings) {
    k.group("More settings");
    if has(&j.voice_aware) {
        k.choice(
            "VoiceAware",
            &j.voice_aware,
            &VOICE_AWARE.map(|v| (voice(v), v)),
            |v| voice(*v).to_owned(),
            |v| Setting::Jbl(JblSetting::VoiceAware(v)),
        )
        .sub("How much of your own voice you hear in a call");
    }
    if has(&j.auto_play) {
        k.switch("Pause when taken off", &j.auto_play, |on| {
            Setting::Jbl(JblSetting::AutoPlay(on))
        })
        .sub("Playback goes on when you put them on again");
    }
    if has(&j.voice_prompts) {
        k.switch("Voice prompts", &j.voice_prompts, |on| {
            Setting::Jbl(JblSetting::VoicePrompts(on))
        })
        .sub("Off leaves tones");
    }
    if has(&j.power_off) {
        let times: Vec<(String, PowerOff)> = std::iter::once(PowerOff::Never)
            .chain(POWER_OFF_MINUTES.map(PowerOff::After))
            .map(|v| (time(v), v))
            .collect();
        k.choice(
            "Automatic power off",
            &j.power_off,
            &times,
            |v| time(*v),
            |v| Setting::Jbl(JblSetting::PowerOff(v)),
        );
    }
}

fn voice(v: VoiceAware) -> &'static str {
    match v {
        VoiceAware::Off => "Off",
        VoiceAware::Low => "Low",
        VoiceAware::Mid => "Medium",
        VoiceAware::High => "High",
    }
}

fn time(v: PowerOff) -> String {
    match v {
        PowerOff::Never => "Never".to_owned(),
        PowerOff::After(60) => "1 hour".to_owned(),
        PowerOff::After(120) => "2 hours".to_owned(),
        PowerOff::After(minutes) => format!("{minutes} minutes"),
    }
}

/// The noise control rows.
fn noise(k: &mut Kit<'_>, s: &DeviceSnapshot, j: &JblReadings) {
    let modes = settable_modes(s);
    if modes.is_empty() {
        // Without the control link the row has the reason; a model without noise control has no row.
        if has(&j.noise_control) || j.link_refused.is_some() {
            k.value(NOISE, &j.noise_control, |m| words(*m).to_owned());
            if !takes_changes(s) {
                k.values_only(ONLY_SHOWN);
            }
        }
        cancelling(k, j);
        return;
    }
    let segments: Vec<Segment<NoiseMode>> = modes.iter().map(|m| segment(*m)).collect();
    k.modes(
        NOISE,
        &j.noise_control,
        &segments,
        |m| words(*m).to_owned(),
        |m| Setting::Jbl(JblSetting::NoiseControl(m)),
    );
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
    cancelling(k, j);
}

/// What noise cancelling does by itself.
fn cancelling(k: &mut Kit<'_>, j: &JblReadings) {
    if has(&j.adaptive_noise_cancelling) {
        k.switch(
            "Adaptive noise cancelling",
            &j.adaptive_noise_cancelling,
            |on| Setting::Jbl(JblSetting::AdaptiveNoiseCancelling(on)),
        );
    }
    if has(&j.auto_compensation) {
        k.switch("Automatic compensation", &j.auto_compensation, |on| {
            Setting::Jbl(JblSetting::AutoCompensation(on))
        })
        .sub("Makes up for how they sit");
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
    let segment = Segment::new(face, label, mode);
    match mode {
        NoiseMode::AmbientAware => segment.short("Ambient"),
        NoiseMode::NoiseCancelling | NoiseMode::TalkThru | NoiseMode::Off => segment,
    }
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

#[cfg(test)]
mod tests;
