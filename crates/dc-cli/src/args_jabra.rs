//! `dcx set <device> jabra …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::jabra::{
    EqPreset, Extra, GAIN_STEP, HearThroughLevel, JabraSetting, NoiseMode, Switch, extra_choices,
    extra_key,
};

use crate::Failure;
use crate::args::OnOff;

/// A Jabra setting to change. `dcx status` shows which of them the device has.
#[derive(Debug, Subcommand)]
pub(crate) enum JabraChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// How much outside sound `HearThrough` lets in .
    #[command(about = "How much outside sound HearThrough lets in")]
    HearThroughLevel {
        /// From 0 (the least sound) to 4 (the most).
        #[arg(value_parser = level)]
        level: HearThroughLevel,
    },
    /// The music equalizer: the curve of a preset, turned on where the device can do that.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// One band of the music equalizer; the others keep theirs.
    EqBand {
        /// From 1 (the lowest) to 5 (the highest).
        #[arg(value_parser = clap::value_parser!(u8).range(1..=5))]
        band: u8,
        /// In decibels, in steps of 0.5, as far as the device allows for this band.
        #[arg(allow_negative_numbers = true, value_parser = gain)]
        gain: i16,
    },
    /// Whether music pauses when an earbud is taken out; it needs in-ear detection.
    AutoPause {
        /// On or off.
        state: OnOff,
    },
    /// Whether an earbud that is taken out is noticed.
    InEarDetection {
        /// On or off.
        state: OnOff,
    },
    /// Whether wind noise is reduced.
    ReduceWind {
        /// On or off.
        state: OnOff,
    },
    /// Another setting that `dcx status` shows, such as sidetone, sleep-timer or announcements.
    Other {
        /// The setting.
        #[arg(value_parser = extra)]
        setting: &'static str,
        /// Its value, as the app shows it, such as on, off or "15 minutes".
        value: String,
    },
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling.
    NoiseCancelling,
    /// Lets outside sound in.
    HearThrough,
    /// No noise control.
    Off,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// No change to the sound.
    Neutral,
    /// More bass.
    BassBoost,
    /// Smooth.
    Smooth,
    /// Speech.
    Speech,
    /// More treble.
    TrebleBoost,
    /// Energize.
    Energize,
}

fn level(text: &str) -> Result<HearThroughLevel, String> {
    text.parse()
        .ok()
        .and_then(HearThroughLevel::new)
        .ok_or_else(|| {
            "the level is a whole number from 0 (the least sound) to 4 (the most)".to_owned()
        })
}

/// Decibels in steps of a half, as the sixtieths the earbuds take.
fn gain(text: &str) -> Result<i16, String> {
    let (minus, plain) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let steps = match plain.split_once('.') {
        None | Some((_, "0")) => Some(0_i16),
        Some((_, "5")) => Some(1),
        Some(_) => None,
    };
    let decibels = plain.split('.').next().and_then(|d| d.parse::<u8>().ok());
    let whole = steps
        .zip(decibels)
        .map(|(half, d)| i16::from(d).saturating_mul(2).saturating_add(half))
        .filter(|s| *s <= 24)
        .map(|s| if minus { s.saturating_neg() } else { s });
    whole
        .map(|s| s.saturating_mul(GAIN_STEP))
        .ok_or_else(|| "the gain is from -12 to 12 decibels, in steps of 0.5".to_owned())
}

/// The equalizer the device has now, in sixtieths of a decibel.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Now {
    /// The gain of each band.
    pub(crate) gains: [i16; 5],
    /// The most each band can be raised or lowered.
    pub(crate) limits: [i16; 5],
}

/// A gain without its sign, such as "7.5".
fn plain(gain: i16) -> String {
    let half = if gain % 60 == 0 { "" } else { ".5" };
    format!("{}{half}", gain / 60)
}

/// The curve the earbuds have, with one band changed.
fn own_band(now: Option<Now>, band: u8, gain: i16) -> Result<Setting, Failure> {
    let Some(now) = now else {
        let why = "The earbuds have not said their equalizer curve, so one band cannot be changed.";
        return Err(Failure::new(1, why.to_owned()));
    };
    let at = usize::from(band.saturating_sub(1));
    if let Some(limit) = now.limits.get(at).filter(|limit| gain.abs() > **limit) {
        let limit = plain(*limit);
        let why = format!("This band goes from -{limit} to {limit} decibels.");
        return Err(Failure::new(2, why));
    }
    let mut gains = now.gains;
    if let Some(own) = gains.get_mut(at) {
        *own = gain;
    }
    Ok(Setting::Jabra(JabraSetting::Curve(gains)))
}

fn word(extra: Extra) -> String {
    extra_key(extra).replace('_', "-")
}

/// The name of a setting, as `dcx status --json` has it. Two lists of values can share one: the device decides ([`place`]).
fn extra(text: &str) -> Result<&'static str, String> {
    Extra::ALL
        .into_iter()
        .find(|e| word(*e) == text)
        .map(extra_key)
        .ok_or_else(|| {
            let mut all: Vec<_> = Extra::ALL.into_iter().map(word).collect();
            all.dedup();
            all.sort();
            all.dedup();
            format!("possible values: {}", all.join(", "))
        })
}

/// The setting `key` of a device that has `these`. On one that has none of that name the first is asked for, which dc-api refuses
/// with its reason.
fn place(key: &str, value: &str, these: &[Extra]) -> Result<Setting, Failure> {
    let named = |e: &&Extra| extra_key(**e) == key;
    let Some(extra) = these
        .iter()
        .find(named)
        .or_else(|| Extra::ALL.iter().find(named))
        .copied()
    else {
        return Err(Failure::new(2, "Unknown setting.".to_owned()));
    };
    let choices = extra_choices(extra);
    let found = (0_u8..)
        .zip(choices)
        .find(|(_, word)| word.eq_ignore_ascii_case(value));
    found
        .map(|(place, _)| Setting::Jabra(JabraSetting::Extra(extra, place)))
        .ok_or_else(|| {
            let words: Vec<_> = choices.iter().map(|w| w.to_lowercase()).collect();
            Failure::new(2, format!("{} can be: {}.", word(extra), words.join(", ")))
        })
}

impl JabraChange {
    /// The setting to send to a device with this equalizer and `these` settings.
    pub(crate) fn setting(&self, now: Option<Now>, these: &[Extra]) -> Result<Setting, Failure> {
        let switch = |which, state: &OnOff| JabraSetting::Switch(which, matches!(state, OnOff::On));
        Ok(Setting::Jabra(match self {
            Self::Other { setting, value } => return place(setting, value, these),
            Self::EqBand { band, gain } => return own_band(now, *band, *gain),
            Self::AutoPause { state } => switch(Switch::AutoPause, state),
            Self::InEarDetection { state } => switch(Switch::InEarDetection, state),
            Self::ReduceWind { state } => switch(Switch::ReduceWind, state),
            Self::NoiseControl { mode } => JabraSetting::NoiseMode(match mode {
                Mode::NoiseCancelling => NoiseMode::Anc,
                Mode::HearThrough => NoiseMode::HearThrough,
                Mode::Off => NoiseMode::Off,
            }),
            Self::HearThroughLevel { level } => JabraSetting::HearThroughLevel(*level),
            Self::Equalizer { preset } => JabraSetting::Equalizer(match preset {
                Preset::Neutral => EqPreset::Neutral,
                Preset::BassBoost => EqPreset::BassBoost,
                Preset::Smooth => EqPreset::Smooth,
                Preset::Speech => EqPreset::Speech,
                Preset::TrebleBoost => EqPreset::TrebleBoost,
                Preset::Energize => EqPreset::Energize,
            }),
        }))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Line {
        #[command(subcommand)]
        change: JabraChange,
    }

    // our rule: what the app changes, `dcx` changes too
    #[test]
    fn every_switch_has_a_command() {
        let built = |words: [&str; 2]| {
            let line = ["jabra"].into_iter().chain(words);
            let change = Line::try_parse_from(line).unwrap().change;
            change.setting(None, &[]).ok().unwrap()
        };
        for (word, switch) in [
            ("in-ear-detection", Switch::InEarDetection),
            ("auto-pause", Switch::AutoPause),
            ("reduce-wind", Switch::ReduceWind),
        ] {
            for (state, on) in [("on", true), ("off", false)] {
                let want = Setting::Jabra(JabraSetting::Switch(switch, on));
                assert_eq!(built([word, state]), want, "{word}");
            }
        }
    }

    // our rule: the other bands keep theirs, and nothing is built from a curve that is not known
    #[test]
    fn one_band_is_changed_in_the_curve_the_earbuds_have() {
        let line = |band: &str, gain: &str| {
            let words = ["jabra", "eq-band", band, gain];
            Line::try_parse_from(words).map(|l| l.change)
        };
        let now = Some(Now {
            gains: [270, -118, 0, 0, 0],
            limits: [450, 360, 360, 360, 450],
        });
        let built = |band, gain| line(band, gain).unwrap().setting(now, &[]).ok();
        let curve = |gains| Some(Setting::Jabra(JabraSetting::Curve(gains)));
        assert_eq!(built("5", "-7.5"), curve([270, -118, 0, 0, -450]));
        assert_eq!(built("3", "6"), curve([270, -118, 360, 0, 0]));
        assert_eq!(built("3", "6.5"), None);
        assert!(line("1", "2").unwrap().setting(None, &[]).is_err());
        assert!(line("6", "0").is_err() && line("1", "0.3").is_err());
        assert!(line("1", "12.5").is_err());
        let refused = |band, gain| line(band, gain).unwrap().setting(now, &[]).unwrap_err();
        let words = refused("1", "8").message;
        assert_eq!(words, "This band goes from -7.5 to 7.5 decibels.");
        let words = refused("2", "-6.5").message;
        assert_eq!(words, "This band goes from -6 to 6 decibels.");
        assert_eq!(gain("-0.5"), Ok(-30));
        assert_eq!(gain("+7"), Ok(420));
        assert!(gain("--1").is_err() && gain("").is_err() && gain("1.05").is_err());
    }

    #[test]
    fn every_other_setting_takes_the_words_the_app_shows() {
        for extra in Extra::ALL {
            for (at, shown) in (0_u8..).zip(extra_choices(extra)) {
                let line = ["jabra", "other", &word(extra), &shown.to_lowercase()];
                let change = Line::try_parse_from(line).unwrap().change;
                let want = Setting::Jabra(JabraSetting::Extra(extra, at));
                assert_eq!(change.setting(None, &[extra]).ok(), Some(want), "{line:?}");
            }
            assert!(place(extra_key(extra), "something", &[]).is_err());
        }
        assert!(Line::try_parse_from(["jabra", "other", "button-layout", "on"]).is_err());
    }
}
