//! `dcx set <device> jabra …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::jabra::{EqPreset, HearThroughLevel, JabraSetting, NoiseMode, Switch};

use crate::args::OnOff;

/// A Jabra setting to change (Elite 8 Active and Elite 10; some on three more).
#[derive(Debug, Subcommand)]
pub(crate) enum JabraChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// How much outside sound `HearThrough` lets in (Elite 8 Active and Elite 10).
    #[command(about = "How much outside sound HearThrough lets in (Elite 8 Active and Elite 10)")]
    HearThroughLevel {
        /// From 0 (the least sound) to 4 (the most).
        #[arg(value_parser = level)]
        level: HearThroughLevel,
    },
    /// The music equalizer: turned on, with the curve of a preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// Whether music pauses when an earbud is taken out; it needs in-ear detection (Elite 8 Active and Elite 10).
    AutoPause {
        /// On or off.
        state: OnOff,
    },
    /// Whether an earbud that is taken out is noticed (Elite 8 Active only).
    InEarDetection {
        /// On or off.
        state: OnOff,
    },
    /// Whether wind noise is reduced (Elite 8 Active only).
    ReduceWind {
        /// On or off.
        state: OnOff,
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

impl JabraChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        let switch = |which, state: &OnOff| JabraSetting::Switch(which, matches!(state, OnOff::On));
        Setting::Jabra(match self {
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
        })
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
            Line::try_parse_from(line).unwrap().change.setting()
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
}
