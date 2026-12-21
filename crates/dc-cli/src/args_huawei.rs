//! `dcx set <device> huawei …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::huawei::{CancellingLevel, EqPreset, HuaweiSetting, NoiseMode};

use crate::args::OnOff;

/// A Huawei or Honor setting to change. A model that does not take it says so.
#[derive(Debug, Subcommand)]
pub(crate) enum HuaweiChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The noise cancelling level, while noise cancelling is on.
    CancellingLevel {
        /// The level.
        level: Level,
    },
    /// Wearing detection: the earbuds pause the music when you take one out.
    WearDetection {
        /// On or off.
        state: OnOff,
    },
    /// Low latency.
    LowLatency {
        /// On or off.
        state: OnOff,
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
    /// Noise cancelling.
    NoiseCancelling,
    /// Awareness.
    Awareness,
    /// No noise control.
    Off,
}

/// A noise cancelling level. Each model takes only those it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Level {
    /// The earbuds choose.
    Dynamic,
    /// Light.
    Cozy,
    /// Balanced.
    General,
    /// Deep.
    Ultra,
}

/// An equalizer preset. Each model takes only those it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// The default sound.
    Default,
    /// More bass.
    Bass,
    /// More treble.
    Treble,
    /// Voices.
    Voice,
    /// Sport.
    Sport,
    /// Films.
    Movie,
    /// Games.
    Game,
    /// Podcasts.
    Podcast,
    /// The earbuds choose.
    Adaptive,
}

impl HuaweiChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Huawei(match self {
            Self::NoiseControl { mode } => HuaweiSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Awareness => NoiseMode::Awareness,
                Mode::Off => NoiseMode::Off,
            }),
            Self::CancellingLevel { level } => HuaweiSetting::CancellingLevel(match level {
                Level::Dynamic => CancellingLevel::Dynamic,
                Level::Cozy => CancellingLevel::Cozy,
                Level::General => CancellingLevel::General,
                Level::Ultra => CancellingLevel::Ultra,
            }),
            Self::WearDetection { state } => HuaweiSetting::WearDetection(state.is_on()),
            Self::LowLatency { state } => HuaweiSetting::LowLatency(state.is_on()),
            Self::Equalizer { preset } => HuaweiSetting::Equalizer(match preset {
                Preset::Default => EqPreset::Default,
                Preset::Bass => EqPreset::Bass,
                Preset::Treble => EqPreset::Treble,
                Preset::Voice => EqPreset::Voice,
                Preset::Sport => EqPreset::Sport,
                Preset::Movie => EqPreset::Movie,
                Preset::Game => EqPreset::Game,
                Preset::Podcast => EqPreset::Podcast,
                Preset::Adaptive => EqPreset::Adaptive,
            }),
        })
    }
}
