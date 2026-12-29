//! What `dcx` prints for the readings of Sennheiser headphones and earbuds.

use dc_api::DeviceSnapshot;
use dc_api::sennheiser::{
    AntiWind, Body, NoiseMode, Pick, PowerOff, Prompts, SennheiserHost, SennheiserReadings,
    SennheiserSetting, SoundMode, Switch, TapSensitivity, model_of, pick_choices, pick_title,
    tap_title, tap_words,
};
use dc_core::{Freshness, Reading};

use crate::render::{reading, switch, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(s: &DeviceSnapshot, h: &SennheiserReadings) -> Vec<(String, String)> {
    let setting = |r| reading(r, |w| write_state(w, |v| switch(*v)));
    // Where transparency wins over noise cancelling, the mode comes first and the line of the
    // noise cancelling switch does not read as if it were heard.
    let mode = model_of(s).and_then(|m| h.noise_mode(m));
    let covered = mode.as_ref().and_then(Reading::value) == Some(&NoiseMode::Transparency);
    let mut noise = setting(&h.noise_cancelling);
    if covered && h.noise_cancelling.value().is_some_and(|w| *w.shown()) {
        noise.push_str("  not heard: transparency is on");
    }
    // On the headphones the level is one dial, on the earbuds it is transparency's own.
    let mut dial = reading(&h.transparency_level, |w| write_state(w, |v| level(*v)));
    if h.transparency_level.value().is_some()
        && let Some(model) = model_of(s).filter(|m| m.body == Body::Headband)
    {
        dial.push_str(if model.neutral_middle() {
            "  (0% is full noise cancelling, 50% neutral, 100% full transparency)"
        } else {
            "  (0% is full noise cancelling, 100% full transparency)"
        });
    }
    let line = |m| {
        let text = reading(m, |v: &NoiseMode| noise_mode(*v).to_owned());
        ("Noise mode".to_owned(), text)
    };
    let mut out: Vec<(String, String)> = mode.iter().map(line).collect();
    out.extend([
        ("Noise cancelling".to_owned(), noise),
        ("Adaptive".to_owned(), setting(&h.adaptive)),
        (
            "Anti-wind".to_owned(),
            reading(&h.anti_wind, |w| {
                write_state(w, |v| anti_wind(*v).to_owned())
            }),
        ),
        ("Transparency level".to_owned(), dial),
    ]);
    out.extend(Switch::ALL.map(|s| (label(s).to_owned(), setting(h.switch(s)))));
    out.extend([
        (
            "Auto power off".to_owned(),
            reading(&h.auto_power_off, |w| write_state(w, |v| power_off(*v))),
        ),
        (
            "Sidetone".to_owned(),
            reading(&h.sidetone, |w| write_state(w, |v| sidetone(*v))),
        ),
        (
            "Sound mode".to_owned(),
            reading(&h.sound_mode, |w| {
                write_state(w, |v| sound_mode(*v).to_owned())
            }),
        ),
        (
            "Equalizer".to_owned(),
            reading(&h.equalizer, |w| write_state(w, |v| gains(v))),
        ),
        (
            "Voice prompts".to_owned(),
            reading(&h.voice_prompts, |w| {
                write_state(w, |v| prompts(*v).to_owned())
            }),
        ),
        (
            "Tap sensitivity".to_owned(),
            reading(&h.tap_sensitivity, |w| {
                write_state(w, |v| tap(*v).to_owned())
            }),
        ),
        (
            "Codec".to_owned(),
            reading(&h.codec, |v| v.name().to_owned()),
        ),
        (
            "Paired devices".to_owned(),
            reading(&h.paired_devices, |v| paired(v)),
        ),
    ]);
    out.extend(taps(h));
    out.extend(picks(h));
    out
}

/// A line for each setting with a list of choices.
fn picks(h: &SennheiserReadings) -> impl Iterator<Item = (String, String)> {
    h.picks.iter().map(|(pick, r)| {
        let text = reading(r, |w| write_state(w, |v| choice(*pick, *v)));
        (pick_title(*pick).to_owned(), text)
    })
}

fn choice(pick: Pick, place: u8) -> String {
    pick_choices(pick)
        .get(usize::from(place))
        .map_or_else(|| unrecognised(place), |word| (*word).to_owned())
}

/// A line for each tap the model has.
fn taps(h: &SennheiserReadings) -> impl Iterator<Item = (String, String)> {
    h.taps.iter().map(|(press, r)| {
        let text = reading(r, |w| write_state(w, |v| tap_words(*v).to_owned()));
        (tap_title(*press).to_owned(), text)
    })
}

const fn noise_mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::Off => "Off",
    }
}

const fn label(s: Switch) -> &'static str {
    match s {
        Switch::Transparency => "Transparency",
        Switch::PauseInTransparency => "Pause in transparency",
        Switch::OnHead => "On-head detection",
        Switch::SmartPause => "Smart pause",
        Switch::AutoAnswer => "Auto answer",
        Switch::ComfortCall => "Comfort call",
        Switch::BassBoost => "Bass boost",
        Switch::Touch => "Touch controls",
        Switch::BatteryProtection => "Battery protection",
        Switch::LowLatency => "Low latency",
        Switch::Immersive => "Immersive audio",
        Switch::HeadTracking => "Head tracking",
    }
}

fn level(v: u8) -> String {
    format!("{v}%")
}

fn power_off(v: PowerOff) -> String {
    match v {
        PowerOff::Never => "Never".to_owned(),
        PowerOff::Minutes15 | PowerOff::Minutes30 => format!("After {} minutes", v.minutes()),
        PowerOff::Minutes60 => "After 1 hour".to_owned(),
    }
}

fn sidetone(v: u8) -> String {
    match v {
        0 => "Off".to_owned(),
        level => format!("Level {level}"),
    }
}

const fn sound_mode(v: SoundMode) -> &'static str {
    match v {
        SoundMode::Off => "Off",
        SoundMode::Equalizer => "Equalizer",
        SoundMode::SpeechClarity => "Speech clarity",
        SoundMode::Personal => "A mode of the Sennheiser app",
    }
}

/// The gains in decibels, lowest band first.
fn gains(v: &[i8]) -> String {
    let bands: Vec<String> = v
        .iter()
        .map(|g| {
            let sign = match g {
                ..0 => "-",
                0 => "",
                1.. => "+",
            };
            let tenths = g.unsigned_abs();
            format!("{sign}{}.{}", tenths / 10, tenths % 10)
        })
        .collect();
    format!("{} dB", bands.join(", "))
}

fn paired(hosts: &[SennheiserHost]) -> String {
    if hosts.is_empty() {
        return "None".to_owned();
    }
    let names: Vec<String> = hosts
        .iter()
        .map(|h| {
            let name = if h.name.is_empty() {
                "no name"
            } else {
                &h.name
            };
            if h.connected {
                format!("{name} (connected)")
            } else {
                name.to_owned()
            }
        })
        .collect();
    names.join(", ")
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    h: &SennheiserReadings,
    setting: SennheiserSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        SennheiserSetting::NoiseCancelling(_) => {
            crate::confirmed(&h.noise_cancelling, |v| switch(*v))
        }
        SennheiserSetting::Adaptive(_) => crate::confirmed(&h.adaptive, |v| switch(*v)),
        SennheiserSetting::AntiWind(_) => {
            crate::confirmed(&h.anti_wind, |v| anti_wind(*v).to_owned())
        }
        SennheiserSetting::Switch(s, _) => crate::confirmed(h.switch(s), |v| switch(*v)),
        SennheiserSetting::TransparencyLevel(_) => {
            crate::confirmed(&h.transparency_level, |v| level(*v))
        }
        SennheiserSetting::AutoPowerOff(_) => {
            crate::confirmed(&h.auto_power_off, |v| power_off(*v))
        }
        SennheiserSetting::Sidetone(_) => crate::confirmed(&h.sidetone, |v| sidetone(*v)),
        SennheiserSetting::SoundMode(_) => {
            crate::confirmed(&h.sound_mode, |v| sound_mode(*v).to_owned())
        }
        SennheiserSetting::Prompts(_) => {
            crate::confirmed(&h.voice_prompts, |v| prompts(*v).to_owned())
        }
        SennheiserSetting::TapSensitivity(_) => {
            crate::confirmed(&h.tap_sensitivity, |v| tap(*v).to_owned())
        }
        SennheiserSetting::Tap(press, _) => match h.taps.get(&press) {
            Some(r) => crate::confirmed(r, |v| tap_words(*v).to_owned()),
            None => Err("this model does not have this tap".to_owned()),
        },
        SennheiserSetting::Pick(pick, _) => match h.picks.get(&pick) {
            Some(r) => crate::confirmed(r, |v| choice(pick, *v)),
            None => Err("this model does not have this setting".to_owned()),
        },
        SennheiserSetting::EqualizerBand { .. } => crate::confirmed(&h.equalizer, |v| gains(v)),
    }
}

const fn prompts(v: Prompts) -> &'static str {
    match v {
        Prompts::Off => "Off",
        Prompts::Tones => "Tones",
        Prompts::Voice => "Voice and tones",
    }
}

const fn tap(v: TapSensitivity) -> &'static str {
    match v {
        TapSensitivity::High => "High",
        TapSensitivity::Medium => "Medium",
        TapSensitivity::Low => "Low",
    }
}

const fn anti_wind(v: AntiWind) -> &'static str {
    match v {
        AntiWind::Off => "Off",
        AntiWind::Max => "Max",
        AntiWind::Auto => "Auto",
    }
}
