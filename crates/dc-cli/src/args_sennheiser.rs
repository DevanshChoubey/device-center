//! `dcx set <device> sennheiser …`, and how it becomes a dc-api setting.

use clap::Subcommand;
use dc_api::Setting;
use dc_api::sennheiser::SennheiserSetting;

use crate::args::OnOff;

/// A Sennheiser setting to change (Momentum 4 only).
#[derive(Debug, Subcommand)]
pub(crate) enum SennheiserChange {
    /// Noise cancelling.
    NoiseCancelling {
        /// On or off.
        state: OnOff,
    },
    /// Adaptive noise cancelling.
    Adaptive {
        /// On or off.
        state: OnOff,
    },
}

impl SennheiserChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Sennheiser(match self {
            Self::NoiseCancelling { state } => SennheiserSetting::NoiseCancelling(state.is_on()),
            Self::Adaptive { state } => SennheiserSetting::Adaptive(state.is_on()),
        })
    }
}
