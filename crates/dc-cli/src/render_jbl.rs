//! What `dcx` prints for the readings of JBL devices.

use dc_api::DeviceSnapshot;
use dc_api::jbl::{
    Equalizer, JblReadings, JblSetting, NoiseMode, PowerOff, SpatialSound, TouchSet, VoiceAware,
    balance_words,
};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(j: &JblReadings) -> Vec<(String, String)> {
    fn line<T>(
        label: &str,
        r: &Reading<WriteState<T>>,
        show: impl Fn(&T) -> String,
    ) -> (String, String) {
        (label.to_owned(), reading(r, |w| write_state(w, &show)))
    }
    vec![
        line("Noise control", &j.noise_control, |v| mode(*v).to_owned()),
        line(
            "Noise cancelling level",
            &j.noise_cancelling_level,
            u8::to_string,
        ),
        line("Equalizer", &j.equalizer, |v| preset(*v).to_owned()),
        line("Spatial sound", &j.spatial_sound, |v| sound(*v).to_owned()),
        line("Low-volume equalizer", &j.low_volume_equalizer, |v| {
            switch(*v)
        }),
        line("Balance", &j.balance, |v| balance_words(*v)),
        line("Voice prompts", &j.voice_prompts, |v| switch(*v)),
        line("VoiceAware", &j.voice_aware, |v| voice(*v).to_owned()),
        line("Automatic power off", &j.power_off, |v| power_off(*v)),
        line(
            "Adaptive noise cancelling",
            &j.adaptive_noise_cancelling,
            |v| switch(*v),
        ),
        line("Automatic compensation", &j.auto_compensation, |v| {
            switch(*v)
        }),
        line("Pause when taken off", &j.auto_play, |v| switch(*v)),
        line("Touch, left", &j.left_touch, |v| touch(*v).to_owned()),
        line("Touch, right", &j.right_touch, |v| touch(*v).to_owned()),
    ]
}

/// The line of a JBL device that is read over Fast Pair: why its own control link is not used.
pub(crate) fn over_fast_pair(s: &DeviceSnapshot) -> Option<(String, String)> {
    let reason = s.jbl.as_ref()?.link_refused.clone()?;
    let why: Reading<()> = Reading::Unsupported { reason };
    Some((
        "JBL control link".to_owned(),
        reading(&why, |()| String::new()),
    ))
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    j: &JblReadings,
    setting: JblSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        JblSetting::NoiseControl(_) => crate::confirmed(&j.noise_control, |v| mode(*v).to_owned()),
        JblSetting::NoiseCancellingLevel(_) => {
            crate::confirmed(&j.noise_cancelling_level, u8::to_string)
        }
        JblSetting::Equalizer(_) => crate::confirmed(&j.equalizer, |v| preset(*v).to_owned()),
        JblSetting::SpatialSound(_) => crate::confirmed(&j.spatial_sound, |v| sound(*v).to_owned()),
        JblSetting::LowVolumeEqualizer(_) => {
            crate::confirmed(&j.low_volume_equalizer, |v| switch(*v))
        }
        JblSetting::VoicePrompts(_) => crate::confirmed(&j.voice_prompts, |v| switch(*v)),
        JblSetting::VoiceAware(_) => crate::confirmed(&j.voice_aware, |v| voice(*v).to_owned()),
        JblSetting::Balance(_) => crate::confirmed(&j.balance, |v| balance_words(*v)),
        JblSetting::PowerOff(_) => crate::confirmed(&j.power_off, |v| power_off(*v)),
        JblSetting::AdaptiveNoiseCancelling(_) => {
            crate::confirmed(&j.adaptive_noise_cancelling, |v| switch(*v))
        }
        JblSetting::AutoCompensation(_) => crate::confirmed(&j.auto_compensation, |v| switch(*v)),
        JblSetting::AutoPlay(_) => crate::confirmed(&j.auto_play, |v| switch(*v)),
        JblSetting::LeftTouch(_) => crate::confirmed(&j.left_touch, |v| touch(*v).to_owned()),
        JblSetting::RightTouch(_) => crate::confirmed(&j.right_touch, |v| touch(*v).to_owned()),
    }
}

const fn voice(v: VoiceAware) -> &'static str {
    match v {
        VoiceAware::Off => "Off",
        VoiceAware::Low => "Low",
        VoiceAware::Mid => "Medium",
        VoiceAware::High => "High",
    }
}

fn power_off(v: PowerOff) -> String {
    match v {
        PowerOff::Never => "Never".to_owned(),
        PowerOff::After(minutes) => format!("{minutes} minutes"),
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::AmbientAware => "Ambient Aware",
        NoiseMode::TalkThru => "TalkThru",
        NoiseMode::Off => "Off",
    }
}

const fn preset(v: Equalizer) -> &'static str {
    match v {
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

const fn sound(v: SpatialSound) -> &'static str {
    match v {
        SpatialSound::Off => "Off",
        SpatialSound::Music => "Music",
        SpatialSound::Movie => "Movie",
        SpatialSound::Game => "Game",
    }
}

const fn touch(set: TouchSet) -> &'static str {
    match set {
        TouchSet::Playback => "Playback",
        TouchSet::NoiseControl => "Noise control",
        TouchSet::Volume => "Volume",
        TouchSet::Nothing => "Nothing",
        TouchSet::Other => "Something else",
    }
}
