//! What `dcx` prints for the readings of Edifier devices.

use dc_api::POWER_OFF_WHILE_PLAYING;
use dc_api::edifier::{EdifierReadings, EdifierSetting, EqPreset, Ldac, NoiseMode, SoundMode};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, write_state};

/// The lines of a status block, as (label, text). What only some models have is listed on those.
pub(crate) fn lines(e: &EdifierReadings) -> Vec<(String, String)> {
    let mut lines = vec![(
        "Noise control".to_owned(),
        reading(&e.noise_control, |w| {
            write_state(w, |v| mode(*v).to_owned())
        }),
    )];
    if !matches!(e.sound_mode, Reading::Unsupported { .. }) {
        lines.push((
            "Sound mode".to_owned(),
            reading(&e.sound_mode, |w| write_state(w, |v| sound(*v).to_owned())),
        ));
    }
    if !matches!(e.equalizer, Reading::Unsupported { .. }) {
        lines.push((
            "Equalizer".to_owned(),
            reading(&e.equalizer, |w| write_state(w, |v| preset(*v).to_owned())),
        ));
    }
    if !matches!(e.ldac, Reading::Unsupported { .. }) {
        lines.push(("LDAC".to_owned(), reading(&e.ldac, |v| ldac(*v).to_owned())));
    }
    if !matches!(e.power_off, Reading::Unsupported { .. }) {
        let says = reading(&e.power_off, |w| write_state(w, |v| timer(*v)));
        let says = match e.power_off_before {
            Some(before) => format!("{says} (before the first change: {})", timer(before)),
            None => says,
        };
        let says = format!("{says}  ({POWER_OFF_WHILE_PLAYING})");
        lines.push(("Power-off timer".to_owned(), says));
    }
    for one in &e.touch {
        let does = reading(&one.reading, |w| write_state(w, |v| v.words().to_owned()));
        let does = match one.before {
            Some(before) => format!("{does} (before the first change: {})", before.words()),
            None => does,
        };
        lines.push((one.gesture.words().to_owned(), does));
    }
    lines
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    e: &EdifierReadings,
    setting: EdifierSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        EdifierSetting::NoiseControl(_) => {
            crate::confirmed(&e.noise_control, |v| mode(*v).to_owned())
        }
        EdifierSetting::SoundMode(_) => crate::confirmed(&e.sound_mode, |v| sound(*v).to_owned()),
        EdifierSetting::Equalizer(_) => crate::confirmed(&e.equalizer, |v| preset(*v).to_owned()),
        EdifierSetting::PowerOffTimer(_) | EdifierSetting::PutBackPowerOffTimer => {
            crate::confirmed(&e.power_off, |v| timer(*v))
        }
        EdifierSetting::Touch(gesture, _) | EdifierSetting::PutBackTouch(gesture) => {
            e.touch.iter().find(|t| t.gesture == gesture).map_or_else(
                || Err("these earbuds have not said what their taps do".to_owned()),
                |one| crate::confirmed(&one.reading, |v| v.words().to_owned()),
            )
        }
    }
}

/// What a change of the power-off timer that was not confirmed says; `None` for every other setting.
pub(crate) fn timer_not_confirmed(e: &EdifierReadings, setting: dc_api::Setting) -> Option<String> {
    let put_back = dc_api::Setting::Edifier(EdifierSetting::PutBackPowerOffTimer);
    let of_the_timer = matches!(
        setting,
        dc_api::Setting::Edifier(EdifierSetting::PowerOffTimer(_))
    ) || setting == put_back;
    let Some(WriteState::NotConfirmed { last_confirmed, .. }) = e.power_off.value() else {
        return None;
    };
    of_the_timer.then(|| {
        format!(
            "Not confirmed: the earbuds report {}.",
            timer(*last_confirmed)
        )
    })
}

fn timer(minutes: u16) -> String {
    if minutes == 0 {
        "Never".to_owned()
    } else {
        format!("{minutes} minutes")
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Ambient => "Ambient sound",
        NoiseMode::Off => "Off",
        NoiseMode::Deep => "Deep noise cancelling",
        NoiseMode::Comfort => "Comfort noise cancelling",
        NoiseMode::Light => "Light noise cancelling",
        NoiseMode::Broadband => "Broadband noise cancelling",
        NoiseMode::Adaptive => "Adaptive noise cancelling",
        NoiseMode::Wind => "Wind noise reduction",
    }
}

const fn sound(v: SoundMode) -> &'static str {
    match v {
        SoundMode::Music => "Music",
        SoundMode::Game => "Game",
        SoundMode::Spatial => "Spatial sound",
    }
}

const fn preset(v: EqPreset) -> &'static str {
    match v {
        EqPreset::Classic => "Classic",
        EqPreset::Pop => "Pop",
        EqPreset::Classical => "Classical",
        EqPreset::Rock => "Rock",
        EqPreset::Dynamic => "Dynamic",
        EqPreset::Vocal => "Vocal",
        EqPreset::Bass => "Bass",
        EqPreset::Treble => "Treble",
        EqPreset::Custom => "Custom",
    }
}

const fn ldac(v: Ldac) -> &'static str {
    match v {
        Ldac::Off => "Off",
        Ldac::Khz48 => "Up to 48 kHz",
        Ldac::Khz96 => "Up to 96 kHz",
    }
}
