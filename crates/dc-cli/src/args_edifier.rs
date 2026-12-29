//! `dcx set <device> edifier …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::edifier::{EdifierSetting, EqPreset, NoiseMode, SoundMode};

/// An Edifier setting to change. What a model does not have is refused.
#[derive(Debug, Subcommand)]
pub(crate) enum EdifierChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The sound mode (game mode).
    SoundMode {
        /// The mode.
        mode: Sound,
    },
    /// The equalizer preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling, on a model with one strength.
    NoiseCancelling,
    /// Deep noise cancelling.
    Deep,
    /// Comfort noise cancelling.
    Comfort,
    /// Light noise cancelling.
    Light,
    /// Broadband noise cancelling.
    Broadband,
    /// Noise cancelling whose strength the earbuds choose.
    Adaptive,
    /// Wind noise reduction.
    Wind,
    /// Ambient sound.
    Ambient,
    /// No noise control.
    Off,
}

/// A sound mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Sound {
    /// The normal mode; game mode is off.
    Music,
    /// Game mode.
    Game,
    /// Spatial sound.
    Spatial,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// The maker's own sound.
    Classic,
    /// Pop.
    Pop,
    /// Classical music.
    Classical,
    /// Rock.
    Rock,
}

impl EdifierChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Edifier(match self {
            Self::NoiseControl { mode } => EdifierSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Deep => NoiseMode::Deep,
                Mode::Comfort => NoiseMode::Comfort,
                Mode::Light => NoiseMode::Light,
                Mode::Broadband => NoiseMode::Broadband,
                Mode::Adaptive => NoiseMode::Adaptive,
                Mode::Wind => NoiseMode::Wind,
                Mode::Ambient => NoiseMode::Ambient,
                Mode::Off => NoiseMode::Off,
            }),
            Self::SoundMode { mode } => EdifierSetting::SoundMode(match mode {
                Sound::Music => SoundMode::Music,
                Sound::Game => SoundMode::Game,
                Sound::Spatial => SoundMode::Spatial,
            }),
            Self::Equalizer { preset } => EdifierSetting::Equalizer(match preset {
                Preset::Classic => EqPreset::Classic,
                Preset::Pop => EqPreset::Pop,
                Preset::Classical => EqPreset::Classical,
                Preset::Rock => EqPreset::Rock,
            }),
        })
    }
}
