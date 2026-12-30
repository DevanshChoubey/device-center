//! `dcx set <device> airpods …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::airpods::{AirpodsSetting, Cycle, NoiseMode, OneWay, PressSpeed, SwipeLength, Tune};

use crate::args::OnOff;

/// An AirPods or Beats setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum AirpodsChange {
    /// The noise control mode. Off is offered only on models where it is a mode of its own.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// Lower what is playing when you talk (some AirPods).
    ConversationalAwareness {
        /// On or off.
        value: OnOff,
    },
    /// Keep noise cancelling on with one earbud in (some AirPods Pro, AirPods 4 with ANC).
    OneBudNoiseCancelling {
        /// On or off.
        value: OnOff,
    },
    /// How quickly presses have to follow each other (some AirPods).
    PressSpeed {
        /// The speed.
        speed: Speed,
    },
    /// The noise control modes press and hold steps through, at least two. The earbuds can't
    /// confirm it.
    PressAndHold {
        /// The modes, separated by commas.
        #[arg(required = true, value_delimiter = ',')]
        modes: Vec<CycleMode>,
    },
    /// Automatic ear detection (some AirPods and Beats). Off: music won't pause when you take an
    /// earbud out. The earbuds can't confirm it.
    EarDetection {
        /// On or off.
        value: OnOff,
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

/// How quickly presses have to follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Speed {
    /// The default.
    Default,
    /// Slower.
    Slower,
    /// Slowest.
    Slowest,
}

/// A mode press and hold can step through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CycleMode {
    /// No noise control.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
    /// Adaptive.
    Adaptive,
}

impl CycleMode {
    const fn mode(self) -> NoiseMode {
        match self {
            Self::Off => NoiseMode::Off,
            Self::NoiseCancelling => NoiseMode::NoiseCancelling,
            Self::Transparency => NoiseMode::Transparency,
            Self::Adaptive => NoiseMode::Adaptive,
        }
    }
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
            Self::ConversationalAwareness { value } => {
                AirpodsSetting::Tune(Tune::ConversationalAwareness(value.is_on()))
            }
            Self::OneBudNoiseCancelling { value } => {
                AirpodsSetting::Tune(Tune::OneBudNoiseCancelling(value.is_on()))
            }
            Self::PressSpeed { speed } => AirpodsSetting::Tune(Tune::PressSpeed(match speed {
                Speed::Default => PressSpeed::Default,
                Speed::Slower => PressSpeed::Slower,
                Speed::Slowest => PressSpeed::Slowest,
            })),
            Self::PressAndHold { modes } => {
                let modes: Vec<NoiseMode> = modes.iter().map(|m| m.mode()).collect();
                AirpodsSetting::Send(OneWay::PressAndHold(Cycle::of(&modes)))
            }
            Self::EarDetection { value } => {
                AirpodsSetting::Send(OneWay::EarDetection(value.is_on()))
            }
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
