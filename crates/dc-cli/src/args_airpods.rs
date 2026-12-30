//! `dcx set <device> airpods …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::airpods::{AirpodsSetting, NoiseMode, SwipeLength, Tune};

use crate::args::OnOff;

/// An AirPods or Beats setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum AirpodsChange {
    /// The noise control mode. Off is offered only on models where it is a mode of its own.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// Personalized volume (AirPods 4 with ANC, Pro 2 and Pro 3).
    PersonalizedVolume {
        /// On or off.
        value: OnOff,
    },
    /// Swiping a stem to change the volume (AirPods 5 with Wireless Charging Case, Pro 2 and Pro 3).
    VolumeSwipe {
        /// On or off.
        value: OnOff,
    },
    /// The time between two swipes (the same models).
    VolumeSwipeLength {
        /// The time.
        length: Length,
    },
}

/// The time between two swipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Length {
    /// The default.
    Default,
    /// Longer.
    Longer,
    /// Longest.
    Longest,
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
        Setting::Airpods(match self {
            Self::NoiseControl { mode } => AirpodsSetting::NoiseControl(match mode {
                Mode::Off => NoiseMode::Off,
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Transparency => NoiseMode::Transparency,
            }),
            Self::PersonalizedVolume { value } => {
                AirpodsSetting::Tune(Tune::PersonalizedVolume(value.is_on()))
            }
            Self::VolumeSwipe { value } => AirpodsSetting::Tune(Tune::VolumeSwipe(value.is_on())),
            Self::VolumeSwipeLength { length } => {
                AirpodsSetting::Tune(Tune::VolumeSwipeLength(match length {
                    Length::Default => SwipeLength::Default,
                    Length::Longer => SwipeLength::Longer,
                    Length::Longest => SwipeLength::Longest,
                }))
            }
        })
    }
}
