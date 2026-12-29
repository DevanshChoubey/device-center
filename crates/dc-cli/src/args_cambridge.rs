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
    /// Combined noise mode and strength (0 off, 1 ANC high, 2 transparency low,
    /// 3 ANC medium, 4 transparency high, 5 ANC low, 6 voice focus).
    AmbientMode {
        #[arg(value_parser = clap::value_parser!(u8).range(0..=6))]
        mode: u8,
    },
    /// Lower audio delay for games.
    GameMode { state: OnOff },
    /// Detect when the earbuds are worn.
    WearDetect { state: OnOff },
    /// Sleep mode (supported models only).
    SleepMode { state: OnOff },
    /// Dynamic equalizer (supported models only).
    Loudness { state: OnOff },
    /// Hear your own voice during calls (supported models only).
    SideTone { state: OnOff },
    /// Automatic power-off in seconds: 0, 1800, or 3600.
    AutoPowerOff { seconds: u32 },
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
            Self::AmbientMode { mode } => CambridgeSetting::AmbientMode(*mode),
            Self::GameMode { state } => CambridgeSetting::GameMode(state.is_on()),
            Self::WearDetect { state } => CambridgeSetting::WearDetect(state.is_on()),
            Self::SleepMode { state } => CambridgeSetting::SleepMode(state.is_on()),
            Self::Loudness { state } => CambridgeSetting::Loudness(state.is_on()),
            Self::SideTone { state } => CambridgeSetting::SideTone(state.is_on()),
            Self::AutoPowerOff { seconds } => CambridgeSetting::AutoPowerOff(*seconds),
            Self::Mono { state } => CambridgeSetting::Mono(state.is_on()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_commands_map_to_readback_settings() {
        assert_eq!(
            CambridgeChange::AmbientMode { mode: 5 }.setting(),
            Setting::Cambridge(CambridgeSetting::AmbientMode(5))
        );
        assert_eq!(
            CambridgeChange::AutoPowerOff { seconds: 1800 }.setting(),
            Setting::Cambridge(CambridgeSetting::AutoPowerOff(1800))
        );
    }
}
