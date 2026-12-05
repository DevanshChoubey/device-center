//! `dcx set <device> pixel ...` subcommands for Pixel Buds, and how they become dc-api settings.
//!
//! These are a nested subcommand, not flattened into `dcx set`, so a name another brand also uses
//! (`noise-control`, `eq-preset`) cannot collide with one here.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::pixel::{EqBands, NoiseMode, PixelEqPreset, PixelSetting};

use crate::Failure;
use crate::args::OnOff;

/// A Pixel Buds setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum PixelChange {
    /// Noise control: off, transparency, noise-cancelling or adaptive. Adaptive is refused when
    /// the buds do not offer it.
    NoiseControl {
        /// The mode.
        mode: NoiseArg,
    },
    /// Volume EQ on or off.
    VolumeEq {
        /// On or off.
        state: OnOff,
    },
    /// Select an equalizer preset.
    EqPreset {
        /// The preset.
        preset: PresetArg,
    },
    /// Set the five equalizer bands, in whole dB, -6 to 6: low bass, bass, mid, treble, upper
    /// treble, separated by commas (for example 5,3,0,0,-2).
    EqBands {
        /// Five gains, separated by commas.
        #[arg(
            value_name = "LOW_BASS,BASS,MID,TREBLE,UPPER_TREBLE",
            allow_hyphen_values = true,
            value_parser = parse_bands
        )]
        bands: EqBands,
    },
}

/// The bands of `5,3,0,0,-2`: exactly five whole gains, each -6 to 6.
fn parse_bands(text: &str) -> Result<EqBands, String> {
    let gains = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<i8>()
                .map_err(|_| format!("`{part}` is not a whole number of dB"))
        })
        .collect::<Result<Vec<i8>, String>>()?;
    let five = <[i8; 5]>::try_from(gains.as_slice())
        .map_err(|_| format!("five gains are needed, {} given", gains.len()))?;
    EqBands::new(five).ok_or_else(|| "every gain must be -6 to 6 dB".to_owned())
}

/// A noise mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseArg {
    /// Noise control off.
    Off,
    /// Hear your surroundings.
    Transparency,
    /// Noise cancelling.
    NoiseCancelling,
    /// Adaptive noise control.
    Adaptive,
}

impl NoiseArg {
    fn mode(self) -> NoiseMode {
        match self {
            Self::Off => NoiseMode::Off,
            Self::Transparency => NoiseMode::Transparency,
            Self::NoiseCancelling => NoiseMode::NoiseCancelling,
            Self::Adaptive => NoiseMode::Adaptive,
        }
    }
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PresetArg {
    /// Flat.
    Default,
    /// More bass.
    BassBoost,
    /// Less bass.
    BassReducer,
    /// Balanced.
    Balanced,
    /// Vocals forward.
    VocalBoost,
    /// Clarity.
    Clarity,
    /// The bands the buds last saved.
    LastSaved,
}

impl PresetArg {
    fn preset(self) -> PixelEqPreset {
        match self {
            Self::Default => PixelEqPreset::Default,
            Self::BassBoost => PixelEqPreset::BassBoost,
            Self::BassReducer => PixelEqPreset::BassReducer,
            Self::Balanced => PixelEqPreset::Balanced,
            Self::VocalBoost => PixelEqPreset::VocalBoost,
            Self::Clarity => PixelEqPreset::Clarity,
            Self::LastSaved => PixelEqPreset::LastSaved,
        }
    }
}

impl PixelChange {
    /// The setting to send. Nothing here depends on what the device last reported: the device API
    /// checks the request against its readings before it sends anything.
    #[allow(
        clippy::unnecessary_wraps,
        reason = "same shape as the other brands' `setting`"
    )]
    pub(crate) fn setting(&self) -> Result<Setting, Failure> {
        let pixel = match self {
            Self::NoiseControl { mode } => PixelSetting::NoiseControl(mode.mode()),
            Self::VolumeEq { state } => PixelSetting::VolumeEq(state.is_on()),
            Self::EqPreset { preset } => PixelSetting::EqPreset(preset.preset()),
            Self::EqBands { bands } => PixelSetting::EqBands(*bands),
        };
        Ok(Setting::Pixel(pixel))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;
    use crate::args::{Change, Cli, Command};

    fn pixel(args: &[&str]) -> Result<PixelChange, clap::Error> {
        let mut all = vec!["dcx", "set", "x", "pixel"];
        all.extend_from_slice(args);
        Cli::try_parse_from(all).map(|cli| {
            let Command::Set {
                change: Change::Pixel { change },
                ..
            } = cli.command
            else {
                panic!("not a Pixel change");
            };
            change
        })
    }

    #[test]
    fn noise_control_words_map_to_modes() {
        for (word, mode) in [
            ("off", NoiseMode::Off),
            ("transparency", NoiseMode::Transparency),
            ("noise-cancelling", NoiseMode::NoiseCancelling),
            ("adaptive", NoiseMode::Adaptive),
        ] {
            let change = pixel(&["noise-control", word]).unwrap();
            assert!(matches!(
                change.setting(),
                Ok(Setting::Pixel(PixelSetting::NoiseControl(m))) if m == mode
            ));
        }
        assert!(pixel(&["noise-control", "anc"]).is_err());
    }

    #[test]
    fn eq_presets_map() {
        for (word, preset) in [
            ("default", PixelEqPreset::Default),
            ("bass-boost", PixelEqPreset::BassBoost),
            ("bass-reducer", PixelEqPreset::BassReducer),
            ("balanced", PixelEqPreset::Balanced),
            ("vocal-boost", PixelEqPreset::VocalBoost),
            ("clarity", PixelEqPreset::Clarity),
            ("last-saved", PixelEqPreset::LastSaved),
        ] {
            let change = pixel(&["eq-preset", word]).unwrap();
            assert!(matches!(
                change.setting(),
                Ok(Setting::Pixel(PixelSetting::EqPreset(p))) if p == preset
            ));
        }
        // custom is what the buds report, not something to ask for
        assert!(pixel(&["eq-preset", "custom"]).is_err());
    }

    #[test]
    fn eq_bands_takes_five_whole_gains_from_minus_six_to_six() {
        let change = pixel(&["eq-bands", "5,3,0,0,-2"]).unwrap();
        let Ok(Setting::Pixel(PixelSetting::EqBands(bands))) = change.setting() else {
            panic!("refused");
        };
        assert_eq!(bands.tenths(), [50, 30, 0, 0, -20]);
        assert!(pixel(&["eq-bands", "1,2,3,4,5,6,0"]).is_err());
        assert!(pixel(&["eq-bands", "-6,-6,6,6,0"]).is_ok());
        // one argument, not five words
        assert!(pixel(&["eq-bands", "1", "2", "3", "4", "5"]).is_err());
        assert!(pixel(&["eq-bands", "1,2,3,4"]).is_err());
        assert!(pixel(&["eq-bands", "1,2,3,4,5,6"]).is_err());
        assert!(pixel(&["eq-bands", "1,2,3,4,7"]).is_err());
        assert!(pixel(&["eq-bands", "1,2,3,4,-7"]).is_err());
        assert!(pixel(&["eq-bands", "1,2,3,4,0.5"]).is_err());
    }

    #[test]
    fn volume_eq_takes_on_or_off() {
        let on = pixel(&["volume-eq", "on"]).unwrap();
        assert!(matches!(
            on.setting(),
            Ok(Setting::Pixel(PixelSetting::VolumeEq(true)))
        ));
        assert!(pixel(&["volume-eq", "maybe"]).is_err());
    }
}
