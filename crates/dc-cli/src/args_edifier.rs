//! `dcx set <device> edifier …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::edifier::{EdifierSetting, NoiseMode};

/// An Edifier setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum EdifierChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling.
    NoiseCancelling,
    /// Ambient sound.
    Ambient,
    /// No noise control.
    Off,
}

impl EdifierChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        let Self::NoiseControl { mode } = self;
        Setting::Edifier(EdifierSetting::NoiseControl(match mode {
            Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
            Mode::Ambient => NoiseMode::Ambient,
            Mode::Off => NoiseMode::Off,
        }))
    }
}
