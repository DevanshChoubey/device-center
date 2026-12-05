//! `dcx set <device> airpods …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::airpods::{AirpodsSetting, NoiseMode};

/// An AirPods or Beats setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum AirpodsChange {
    /// The noise control mode. Off is offered only on models where it is a mode of its own.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
}

/// A noise control mode this app sets. Adaptive is read, never set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// No noise control.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
}

impl AirpodsChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        let Self::NoiseControl { mode } = self;
        Setting::Airpods(AirpodsSetting::NoiseControl(match mode {
            Mode::Off => NoiseMode::Off,
            Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
            Mode::Transparency => NoiseMode::Transparency,
        }))
    }
}
