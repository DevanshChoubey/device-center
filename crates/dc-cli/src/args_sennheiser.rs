//! `dc set <device> sennheiser …` subcommands, and how they become dc-api settings.
//!
//! None of these is a sensitive action (rule A4): each changes a listening or comfort setting
//! the owner can change back, so none asks for a confirmation.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::sennheiser::{AntiWind, AudioMode, AutoPowerOff, Crossfeed, SennheiserSetting};

use crate::args::OnOff;

/// The largest equaliser gain either way, in tenths of a dB.
const MAX_GAIN_TENTHS: i16 = 60;

/// A Sennheiser setting to change. Which of them a model has is checked by the device API, which
/// refuses one the model lacks before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum SennheiserChange {
    /// Noise cancelling on or off.
    Anc {
        /// On or off.
        state: OnOff,
    },
    /// Adaptive noise cancelling on or off.
    Adaptive {
        /// On or off.
        state: OnOff,
    },
    /// Anti-wind: off, max or auto.
    AntiWind {
        /// The mode.
        mode: AntiWindArg,
    },
    /// The noise-cancelling level, 0 to 100.
    NoiseLevel {
        /// The level.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        level: u8,
    },
    /// The audio mode: off, eq, podcast or personalized.
    AudioMode {
        /// The mode.
        mode: AudioModeArg,
    },
    /// The gain of one equaliser band, in dB with at most one decimal (-6 to 6).
    EqBand {
        /// The band, 1 to 5, from the lowest.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=5))]
        band: u8,
        /// The gain in dB, for example -2.5.
        #[arg(allow_negative_numbers = true, value_parser = parse_tenths)]
        gain: i8,
    },
    /// Bass boost on or off.
    BassBoost {
        /// On or off.
        state: OnOff,
    },
    /// Crossfeed: off, low or high.
    Crossfeed {
        /// The level.
        level: CrossfeedArg,
    },
    /// The sidetone level, 0 to 4.
    Sidetone {
        /// The level.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=4))]
        level: u8,
    },
    /// Comfort calls on or off.
    ComfortCall {
        /// On or off.
        state: OnOff,
    },
    /// Pause on transparency on or off.
    PauseOnTransparency {
        /// On or off.
        state: OnOff,
    },
    /// On-head detection on or off.
    OnHeadDetection {
        /// On or off.
        state: OnOff,
    },
    /// Smart pause on or off.
    SmartPause {
        /// On or off.
        state: OnOff,
    },
    /// Auto answer on or off.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// Auto power off: never, or after 15, 30 or 60 minutes.
    AutoPowerOff {
        /// When to power off.
        when: PowerOffArg,
    },
}

/// An anti-wind mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AntiWindArg {
    /// Off.
    Off,
    /// Maximum.
    Max,
    /// Automatic.
    Auto,
}

/// An audio mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AudioModeArg {
    /// Off.
    Off,
    /// The equaliser.
    Eq,
    /// Podcast.
    Podcast,
    /// Personalized.
    Personalized,
}

/// A crossfeed level on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CrossfeedArg {
    /// Off.
    Off,
    /// Low.
    Low,
    /// High.
    High,
}

/// An auto power off delay on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never.
    Never,
    /// After 15 minutes.
    #[value(name = "15")]
    Min15,
    /// After 30 minutes.
    #[value(name = "30")]
    Min30,
    /// After 60 minutes.
    #[value(name = "60")]
    Min60,
}

/// A gain in dB with at most one decimal, as tenths of a dB. No floating point: the text is the
/// number, so `-2.5` is exactly -25 and `-2.55` is refused rather than rounded.
fn parse_tenths(text: &str) -> Result<i8, String> {
    const FORM: &str = "give the gain in dB with at most one decimal, for example -2.5";
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, tenth) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(tenth) || tenth.len() != 1 {
        return Err(FORM.to_owned());
    }
    let whole: i16 = whole.parse().map_err(|_| FORM.to_owned())?;
    let tenth: i16 = tenth.parse().map_err(|_| FORM.to_owned())?;
    let magnitude = whole
        .checked_mul(10)
        .and_then(|tenths| tenths.checked_add(tenth))
        .filter(|tenths| *tenths <= MAX_GAIN_TENTHS)
        .ok_or_else(|| "the gain is at most 6 dB either way".to_owned())?;
    let signed = if negative {
        0i16.checked_sub(magnitude)
    } else {
        Some(magnitude)
    };
    signed
        .and_then(|tenths| i8::try_from(tenths).ok())
        .ok_or_else(|| FORM.to_owned())
}

impl SennheiserChange {
    /// The dc-api setting this asks for.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Sennheiser(match self {
            Self::Anc { state } => SennheiserSetting::Anc(state.is_on()),
            Self::Adaptive { state } => SennheiserSetting::Adaptive(state.is_on()),
            Self::AntiWind { mode } => SennheiserSetting::AntiWind(match mode {
                AntiWindArg::Off => AntiWind::Off,
                AntiWindArg::Max => AntiWind::Max,
                AntiWindArg::Auto => AntiWind::Auto,
            }),
            Self::NoiseLevel { level } => SennheiserSetting::NoiseLevel(*level),
            Self::AudioMode { mode } => SennheiserSetting::AudioMode(match mode {
                AudioModeArg::Off => AudioMode::Off,
                AudioModeArg::Eq => AudioMode::Eq,
                AudioModeArg::Podcast => AudioMode::Podcast,
                AudioModeArg::Personalized => AudioMode::Personalized,
            }),
            Self::EqBand { band, gain } => SennheiserSetting::EqBand {
                // the command line counts bands from 1, the device from 0
                index: band.saturating_sub(1),
                gain_tenths: *gain,
            },
            Self::BassBoost { state } => SennheiserSetting::BassBoost(state.is_on()),
            Self::Crossfeed { level } => SennheiserSetting::Crossfeed(match level {
                CrossfeedArg::Off => Crossfeed::Off,
                CrossfeedArg::Low => Crossfeed::Low,
                CrossfeedArg::High => Crossfeed::High,
            }),
            Self::Sidetone { level } => SennheiserSetting::Sidetone(*level),
            Self::ComfortCall { state } => SennheiserSetting::ComfortCall(state.is_on()),
            Self::PauseOnTransparency { state } => {
                SennheiserSetting::PauseOnTransparency(state.is_on())
            }
            Self::OnHeadDetection { state } => SennheiserSetting::OnHeadDetection(state.is_on()),
            Self::SmartPause { state } => SennheiserSetting::SmartPause(state.is_on()),
            Self::AutoAnswer { state } => SennheiserSetting::AutoAnswer(state.is_on()),
            Self::AutoPowerOff { when } => SennheiserSetting::AutoPowerOff(match when {
                PowerOffArg::Never => AutoPowerOff::Never,
                PowerOffArg::Min15 => AutoPowerOff::Min15,
                PowerOffArg::Min30 => AutoPowerOff::Min30,
                PowerOffArg::Min60 => AutoPowerOff::Min60,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_are_read_as_tenths_without_floating_point() {
        // our rule: the text is the number (no rounding): two decimals are refused
        assert_eq!(parse_tenths("-2.5"), Ok(-25));
        assert_eq!(parse_tenths("2.5"), Ok(25));
        assert_eq!(parse_tenths("+0.5"), Ok(5));
        assert_eq!(parse_tenths("0"), Ok(0));
        assert_eq!(parse_tenths("-0.0"), Ok(0));
        assert_eq!(parse_tenths("6"), Ok(60));
        assert_eq!(parse_tenths("-6.0"), Ok(-60));
        for refused in [
            "-2.55", "6.1", "-6.1", "7", "2.", ".5", "", "-", "1e1", "two",
        ] {
            assert!(parse_tenths(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn band_one_is_index_zero_on_the_wire() {
        let Setting::Sennheiser(SennheiserSetting::EqBand { index, gain_tenths }) =
            (SennheiserChange::EqBand { band: 1, gain: -25 }).setting()
        else {
            panic!("not a band");
        };
        assert_eq!((index, gain_tenths), (0, -25));
    }
}
