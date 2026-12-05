//! `dcx set <device> oppo …` subcommands for OPPO-family earbuds, and how
//! they become dc-api settings. None of these settings is sensitive, so none asks for a
//! confirmation (rule B3 lists the sensitive actions; owner ruling 3 removed find-my-phone).

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::oppo::{AncLevel, Feature, NoiseMode, OppoEqPreset, OppoSetting};

use crate::args::OnOff;

/// An OPPO-family setting to change.
///
/// What a model has (noise levels, bass, each switch) is checked by the device API, which
/// refuses a value the model does not accept before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum OppoChange {
    /// Noise control: off, transparency, noise cancelling (with a level) or adaptive.
    NoiseControl {
        /// The mode.
        mode: NoiseArg,
    },
    /// Select an equaliser preset.
    EqPreset {
        /// The preset.
        preset: PresetArg,
    },
    /// Bass level, -5 to 5 (needs dynamic bass on).
    BassLevel {
        /// The level.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-5..=5))]
        level: i8,
    },
    /// In-ear detection on or off.
    InEarDetection {
        /// On or off.
        state: OnOff,
    },
    /// Low-latency game mode on or off.
    GameMode {
        /// On or off.
        state: OnOff,
    },
    /// Dual connection (read only: says why).
    DualConnection {
        /// On or off.
        state: OnOff,
    },
    /// Wind noise reduction on or off.
    WindNoise {
        /// On or off.
        state: OnOff,
    },
    /// Vocal enhancement on or off.
    VocalEnhancement {
        /// On or off.
        state: OnOff,
    },
    /// Spatial audio on or off.
    SpatialAudio {
        /// On or off.
        state: OnOff,
    },
    /// High-res audio (read only: says why).
    HighRes {
        /// On or off.
        state: OnOff,
    },
    /// Dynamic bass on or off.
    DynamicBass {
        /// On or off.
        state: OnOff,
    },
    /// Auto answer on or off.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
}

impl OppoChange {
    /// The dc-api setting this subcommand asks for.
    pub(crate) fn setting(&self) -> Setting {
        let switch = |feature: Feature, state: OnOff| {
            Setting::Oppo(OppoSetting::Switch(feature, state.is_on()))
        };
        match self {
            Self::NoiseControl { mode } => Setting::Oppo(OppoSetting::NoiseControl(mode.mode())),
            Self::EqPreset { preset } => Setting::Oppo(OppoSetting::EqPreset(preset.preset())),
            Self::BassLevel { level } => Setting::Oppo(OppoSetting::BassLevel(*level)),
            Self::InEarDetection { state } => switch(Feature::InEarDetection, *state),
            Self::GameMode { state } => switch(Feature::GameMode, *state),
            Self::DualConnection { state } => switch(Feature::DualConnection, *state),
            Self::WindNoise { state } => switch(Feature::WindNoise, *state),
            Self::VocalEnhancement { state } => switch(Feature::VocalEnhancement, *state),
            Self::SpatialAudio { state } => switch(Feature::SpatialAudio, *state),
            Self::HighRes { state } => switch(Feature::HighRes, *state),
            Self::DynamicBass { state } => switch(Feature::DynamicBass, *state),
            Self::AutoAnswer { state } => switch(Feature::AutoAnswer, *state),
        }
    }
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseArg {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Noise cancelling, on a model with no levels.
    Anc,
    /// Noise cancelling, level chosen by the earbuds.
    AncAuto,
    /// Noise cancelling, low.
    AncLow,
    /// Noise cancelling, medium.
    AncMid,
    /// Noise cancelling, high.
    AncHigh,
    /// Adaptive noise control.
    Adaptive,
}

impl NoiseArg {
    fn mode(self) -> NoiseMode {
        let anc = |level| NoiseMode::NoiseCancelling { level };
        match self {
            Self::Off => NoiseMode::Off,
            Self::Transparency => NoiseMode::Transparency,
            Self::Anc => anc(None),
            Self::AncAuto => anc(Some(AncLevel::Auto)),
            Self::AncLow => anc(Some(AncLevel::Low)),
            Self::AncMid => anc(Some(AncLevel::Mid)),
            Self::AncHigh => anc(Some(AncLevel::High)),
            Self::Adaptive => NoiseMode::Adaptive,
        }
    }
}

/// An equaliser preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum PresetArg {
    /// Balanced.
    Balanced,
    /// Deep bass.
    DeepBass,
    /// Vocal.
    Vocal,
    /// Clear bass.
    ClearBass,
    /// Bass.
    Bass,
}

impl PresetArg {
    fn preset(self) -> OppoEqPreset {
        match self {
            Self::Balanced => OppoEqPreset::Balanced,
            Self::DeepBass => OppoEqPreset::DeepBass,
            Self::Vocal => OppoEqPreset::Vocal,
            Self::ClearBass => OppoEqPreset::ClearBass,
            Self::Bass => OppoEqPreset::Bass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_words_map_to_modes() {
        assert_eq!(
            NoiseArg::Anc.mode(),
            NoiseMode::NoiseCancelling { level: None }
        );
        assert_eq!(
            NoiseArg::AncHigh.mode(),
            NoiseMode::NoiseCancelling {
                level: Some(AncLevel::High)
            }
        );
    }
}
