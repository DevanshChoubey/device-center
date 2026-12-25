//! `dcx set <device> jabra …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::jabra::{EqPreset, HearThroughLevel, JabraSetting, NoiseMode, Switch};

use crate::args::OnOff;

/// A Jabra setting to change (Elite 8 Active and Elite 10; the noise mode on three more).
#[derive(Debug, Subcommand)]
pub(crate) enum JabraChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// How much outside sound `HearThrough` lets in (Elite 8 Active only).
    #[command(about = "How much outside sound HearThrough lets in (Elite 8 Active only)")]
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
    /// Whether music pauses when an earbud is taken out; it needs in-ear detection (Elite 8 Active only).
    AutoPause {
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
        Setting::Jabra(match self {
            Self::AutoPause { state } => {
                JabraSetting::Switch(Switch::AutoPause, matches!(state, OnOff::On))
            }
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
