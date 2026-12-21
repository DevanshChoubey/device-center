//! `dcx set <device> vivo …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::vivo::{EqPreset, NoiseLevel, NoiseMode, TransparencyKind, VivoSetting};

use crate::args::OnOff;

/// A setting of vivo earbuds to change. Which of them a model takes, dc-api decides.
#[derive(Debug, Subcommand)]
pub(crate) enum VivoChange {
    /// Noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// Noise cancelling level; only while noise cancelling is on.
    NoiseLevel {
        /// The level.
        level: Level,
    },
    /// What transparency lets through; only while transparency is on.
    Transparency {
        /// The kind.
        kind: Kind,
    },
    /// Equalizer preset.
    Equalizer {
        /// The preset (master-hi-fi: TWS 5 Hi-Fi only).
        preset: Preset,
    },
    /// Game mode (low latency).
    GameMode {
        /// On or off.
        state: OnOff,
    },
    /// Wear detection.
    WearDetection {
        /// On or off.
        state: OnOff,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Mode {
    Off,
    NoiseCancelling,
    Transparency,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Level {
    Adaptive,
    Mild,
    Standard,
    Deep,
    Plane,
    Metro,
    Bus,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Kind {
    Standard,
    Voice,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Preset {
    Standard,
    Vocal,
    Bass,
    Treble,
    Audiobook,
    MasterHiFi,
}

impl VivoChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Vivo(match self {
            Self::NoiseControl { mode } => VivoSetting::NoiseControl(match mode {
                Mode::Off => NoiseMode::Off,
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Transparency => NoiseMode::Transparency,
            }),
            Self::NoiseLevel { level } => VivoSetting::NoiseLevel(match level {
                Level::Adaptive => NoiseLevel::Adaptive,
                Level::Mild => NoiseLevel::Mild,
                Level::Standard => NoiseLevel::Standard,
                Level::Deep => NoiseLevel::Deep,
                Level::Plane => NoiseLevel::Plane,
                Level::Metro => NoiseLevel::Metro,
                Level::Bus => NoiseLevel::Bus,
            }),
            Self::Transparency { kind } => VivoSetting::Transparency(match kind {
                Kind::Standard => TransparencyKind::Standard,
                Kind::Voice => TransparencyKind::Voice,
            }),
            Self::Equalizer { preset } => VivoSetting::Equalizer(match preset {
                Preset::Standard => EqPreset::Standard,
                Preset::Vocal => EqPreset::Vocal,
                Preset::Bass => EqPreset::Bass,
                Preset::Treble => EqPreset::Treble,
                Preset::Audiobook => EqPreset::Audiobook,
                Preset::MasterHiFi => EqPreset::MasterHiFi,
            }),
            Self::GameMode { state } => VivoSetting::GameMode(state.is_on()),
            Self::WearDetection { state } => VivoSetting::WearDetection(state.is_on()),
        })
    }
}
