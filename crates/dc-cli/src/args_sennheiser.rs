//! `dcx set <device> sennheiser …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::sennheiser::{AntiWind, PowerOff, SennheiserSetting, Switch};

use crate::args::OnOff;

/// A Sennheiser setting to change. A model without it says so.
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
    /// Anti-wind.
    AntiWind {
        /// Off, max or auto.
        mode: AntiWindArg,
    },
    /// How much outside sound comes through. On headphones 0 is full noise cancelling, 50 neutral
    /// and 100 full transparency, and it changes only while adaptive is off.
    TransparencyLevel {
        /// The level, 0 to 100.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        level: u8,
    },
    /// Turn off after this long without use.
    AutoPowerOff {
        /// The time.
        time: PowerOffArg,
    },
    /// One band of the five-band equalizer (Momentum 4 Wireless only). The others keep theirs.
    /// It is heard only while the sound mode is the equalizer.
    EqBand {
        /// The band, 1 (lowest) to 5.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=5))]
        band: u8,
        /// The gain in tenths of a decibel, -60 to 60.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-60..=60))]
        gain: i8,
    },
    /// Transparency: hear what is around you.
    Transparency {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback while transparency is on.
    PauseInTransparency {
        /// On or off.
        state: OnOff,
    },
    /// On-head detection. Off, smart pause, auto answer and auto power off may stop working too.
    OnHeadDetection {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback when the headphones are taken off.
    SmartPause {
        /// On or off.
        state: OnOff,
    },
    /// Answer calls when the headphones are put on.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// Comfort call.
    ComfortCall {
        /// On or off.
        state: OnOff,
    },
    /// Bass boost.
    BassBoost {
        /// On or off.
        state: OnOff,
    },
}

/// An anti-wind setting on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AntiWindArg {
    /// Off.
    Off,
    /// Always at its strongest.
    Max,
    /// Automatic.
    Auto,
}

/// An auto-power-off time on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never.
    Never,
    /// After 15 minutes.
    #[value(name = "15m")]
    Min15,
    /// After 30 minutes.
    #[value(name = "30m")]
    Min30,
    /// After 1 hour.
    #[value(name = "1h")]
    Hour1,
}

impl SennheiserChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Sennheiser(match self {
            Self::NoiseCancelling { state } => SennheiserSetting::NoiseCancelling(state.is_on()),
            Self::Adaptive { state } => SennheiserSetting::Adaptive(state.is_on()),
            Self::AntiWind { mode } => SennheiserSetting::AntiWind(match mode {
                AntiWindArg::Off => AntiWind::Off,
                AntiWindArg::Max => AntiWind::Max,
                AntiWindArg::Auto => AntiWind::Auto,
            }),
            Self::TransparencyLevel { level } => SennheiserSetting::TransparencyLevel(*level),
            Self::AutoPowerOff { time } => SennheiserSetting::AutoPowerOff(match time {
                PowerOffArg::Never => PowerOff::Never,
                PowerOffArg::Min15 => PowerOff::Minutes15,
                PowerOffArg::Min30 => PowerOff::Minutes30,
                PowerOffArg::Hour1 => PowerOff::Minutes60,
            }),
            Self::EqBand { band, gain } => SennheiserSetting::EqualizerBand {
                band: band.saturating_sub(1),
                gain: *gain,
            },
            Self::Transparency { state } => {
                SennheiserSetting::Switch(Switch::Transparency, state.is_on())
            }
            Self::PauseInTransparency { state } => {
                SennheiserSetting::Switch(Switch::PauseInTransparency, state.is_on())
            }
            Self::OnHeadDetection { state } => {
                SennheiserSetting::Switch(Switch::OnHead, state.is_on())
            }
            Self::SmartPause { state } => {
                SennheiserSetting::Switch(Switch::SmartPause, state.is_on())
            }
            Self::AutoAnswer { state } => {
                SennheiserSetting::Switch(Switch::AutoAnswer, state.is_on())
            }
            Self::ComfortCall { state } => {
                SennheiserSetting::Switch(Switch::ComfortCall, state.is_on())
            }
            Self::BassBoost { state } => {
                SennheiserSetting::Switch(Switch::BassBoost, state.is_on())
            }
        })
    }
}
