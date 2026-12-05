//! `dcx set` subcommands for Google Fast Pair devices, and how they become dc-api settings.

use clap::{Subcommand, ValueEnum};
use dc_api::{AncState, GfpsSetting, Setting};

use crate::Failure;

/// A Fast Pair setting to change.
///
/// Nested under `dcx set <device> fast-pair`, like every brand ported after Galaxy.
#[derive(Debug, Subcommand)]
pub(crate) enum GfpsChange {
    /// Fast Pair noise control: off, transparency, adaptive or anc. The device accepts only the
    /// modes it lists in `dcx status`.
    NoiseControl {
        /// The mode.
        mode: NoiseControlArg,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseControlArg {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Adaptive noise control.
    Adaptive,
    /// Noise cancelling.
    Anc,
}

impl NoiseControlArg {
    fn state(self) -> AncState {
        match self {
            Self::Off => AncState::Off,
            Self::Transparency => AncState::Transparency,
            Self::Adaptive => AncState::Adaptive,
            Self::Anc => AncState::NoiseCancelling,
        }
    }
}

impl GfpsChange {
    /// The setting to send.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the same shape as every other brand's `setting`"
    )]
    pub(crate) fn setting(&self) -> Result<Setting, Failure> {
        match self {
            Self::NoiseControl { mode } => {
                Ok(Setting::Gfps(GfpsSetting::NoiseControl(mode.state())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: gfpsSocket.js:sendAncState :167-188 (the four states a SET can carry), c7d169b
    #[test]
    fn every_word_is_one_state() {
        for (arg, state) in [
            (NoiseControlArg::Off, AncState::Off),
            (NoiseControlArg::Transparency, AncState::Transparency),
            (NoiseControlArg::Adaptive, AncState::Adaptive),
            (NoiseControlArg::Anc, AncState::NoiseCancelling),
        ] {
            assert_eq!(
                GfpsChange::NoiseControl { mode: arg }.setting().ok(),
                Some(Setting::Gfps(GfpsSetting::NoiseControl(state)))
            );
        }
    }
}
