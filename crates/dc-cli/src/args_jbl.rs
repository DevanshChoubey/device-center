//! `dcx set <device> jbl …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::jbl::{Equalizer, JblSetting, LEVELS, NoiseMode, SpatialSound};

use crate::args::OnOff;

/// A JBL setting to change. Which of them a model takes is dc-api's answer.
#[derive(Debug, Subcommand)]
pub(crate) enum JblChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The noise cancelling level.
    NoiseCancellingLevel {
        /// 1 (weakest) to 7.
        #[arg(value_parser = clap::value_parser!(u8).range(i64::from(LEVELS.0)..=i64::from(LEVELS.1)))]
        level: u8,
    },
    /// The equalizer preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// Spatial sound.
    SpatialSound {
        /// Off, or what it is tuned for.
        sound: Sound,
    },
    /// The equalizer for low volumes.
    LowVolumeEqualizer {
        /// On or off.
        state: OnOff,
    },
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling.
    NoiseCancelling,
    /// Ambient Aware: surrounding sound is let in.
    AmbientAware,
    /// `TalkThru`: voices are let in and the music is lowered.
    #[value(name = "talkthru")]
    TalkThru,
    /// None of them.
    Off,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// Jazz.
    Jazz,
    /// Vocal.
    Vocal,
    /// Bass.
    Bass,
    /// Club.
    Club,
    /// Studio.
    Studio,
    /// Extreme bass.
    ExtremeBass,
}

/// What spatial sound is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Sound {
    /// Off.
    Off,
    /// For music.
    Music,
    /// For films.
    Movie,
    /// For games.
    Game,
}

impl JblChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Jbl(match self {
            Self::NoiseControl { mode } => JblSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::AmbientAware => NoiseMode::AmbientAware,
                Mode::TalkThru => NoiseMode::TalkThru,
                Mode::Off => NoiseMode::Off,
            }),
            Self::NoiseCancellingLevel { level } => JblSetting::NoiseCancellingLevel(*level),
            Self::Equalizer { preset } => JblSetting::Equalizer(match preset {
                Preset::Jazz => Equalizer::Jazz,
                Preset::Vocal => Equalizer::Vocal,
                Preset::Bass => Equalizer::Bass,
                Preset::Club => Equalizer::Club,
                Preset::Studio => Equalizer::Studio,
                Preset::ExtremeBass => Equalizer::ExtremeBass,
            }),
            Self::SpatialSound { sound } => JblSetting::SpatialSound(match sound {
                Sound::Off => SpatialSound::Off,
                Sound::Music => SpatialSound::Music,
                Sound::Movie => SpatialSound::Movie,
                Sound::Game => SpatialSound::Game,
            }),
            Self::LowVolumeEqualizer { state } => {
                JblSetting::LowVolumeEqualizer(matches!(state, OnOff::On))
            }
        })
    }
}
