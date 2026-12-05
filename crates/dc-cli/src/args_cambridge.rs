//! `dcx set <device> cambridge …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::cambridge::{CambridgeSetting, NoiseControl};

use crate::args::OnOff;

/// A Cambridge Audio setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum CambridgeChange {
    /// Noise control. The earbuds confirm a change, but never say which mode is on.
    NoiseControl {
        /// The mode.
        mode: NoiseArg,
    },
    /// Play both channels in both earbuds.
    Mono {
        /// On or off.
        state: OnOff,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseArg {
    /// Neither.
    Off,
    /// Noise cancelling.
    Anc,
    /// Transparency.
    Transparency,
}

impl CambridgeChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Cambridge(match self {
            Self::NoiseControl { mode } => CambridgeSetting::NoiseControl(match mode {
                NoiseArg::Off => NoiseControl::Off,
                NoiseArg::Anc => NoiseControl::NoiseCancelling,
                NoiseArg::Transparency => NoiseControl::Transparency,
            }),
            Self::Mono { state } => CambridgeSetting::Mono(state.is_on()),
        })
    }
}
