//! Command-line arguments.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use dc_api::{EqPreset, ListeningMode};

/// dc: your Bluetooth headphones from the command line (device-center).
///
/// Every value is shown with how fresh it is; a change counts only once the device confirms it.
#[derive(Debug, Parser)]
#[command(name = "dc", version)]
pub(crate) struct Cli {
    /// Replay a recorded fixture instead of using Bluetooth (repeat for several devices).
    #[arg(long, global = true, value_name = "FIXTURE")]
    pub(crate) replay: Vec<PathBuf>,
    /// Print every raw frame to stderr. Frames can contain personal data.
    #[arg(long, global = true)]
    pub(crate) trace_frames: bool,
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// One line per paired device: short id, name, model, link.
    List,
    /// Battery, noise control, equalizer and firmware of one device, with their freshness.
    Status {
        /// Id prefix (at least 4 hex characters, see `dc list`) or exact name.
        device: String,
    },
    /// Change a setting; waits for the device to confirm it.
    Set {
        /// Id prefix (at least 4 hex characters, see `dc list`) or exact name.
        device: String,
        #[command(subcommand)]
        change: Change,
    },
    /// Print a line on every change until Ctrl-C.
    Watch {
        /// Id prefix (at least 4 hex characters, see `dc list`) or exact name.
        device: String,
    },
    /// Like watch, and write every frame in both directions to a fixture file.
    Record {
        /// Id prefix (at least 4 hex characters, see `dc list`) or exact name.
        device: String,
        /// The fixture file to write (it is replaced).
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
    },
}

/// A setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum Change {
    /// Noise control. A level or voice setting not given keeps the device's current one.
    Mode {
        /// The listening mode.
        mode: ModeArg,
        /// Ambient sound level, 0 to 20.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=20))]
        level: Option<u8>,
        /// Focus on voice.
        #[arg(long)]
        voice: Option<OnOff>,
    },
    /// Select an equalizer preset.
    Eq {
        /// The preset.
        preset: PresetArg,
    },
    /// Set the six equalizer bands of the current preset, each -10 to 10.
    EqBands {
        /// Six gains, -10 to 10.
        #[arg(
            num_args = 6,
            required = true,
            allow_negative_numbers = true,
            value_parser = clap::value_parser!(i8).range(-10..=10)
        )]
        bands: Vec<i8>,
    },
}

/// A listening mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModeArg {
    /// Noise cancelling.
    Nc,
    /// Ambient sound.
    Ambient,
    /// Wind-noise reduction.
    Wind,
    /// Noise control off.
    Off,
}

impl ModeArg {
    pub(crate) fn mode(self) -> ListeningMode {
        match self {
            Self::Nc => ListeningMode::NoiseCancelling,
            Self::Ambient => ListeningMode::Ambient,
            Self::Wind => ListeningMode::Wind,
            Self::Off => ListeningMode::Off,
        }
    }
}

/// On or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OnOff {
    /// On.
    On,
    /// Off.
    Off,
}

impl OnOff {
    pub(crate) fn is_on(self) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
        }
    }
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub(crate) enum PresetArg {
    /// Flat.
    Off,
    /// Bright.
    Bright,
    /// Excited.
    Excited,
    /// Mellow.
    Mellow,
    /// Relaxed.
    Relaxed,
    /// Vocal.
    Vocal,
    /// Treble boost.
    TrebleBoost,
    /// Bass boost.
    BassBoost,
    /// Speech.
    Speech,
    /// Manual bands.
    Manual,
    /// Custom slot 1.
    Custom1,
    /// Custom slot 2.
    Custom2,
}

impl PresetArg {
    pub(crate) fn preset(self) -> EqPreset {
        match self {
            Self::Off => EqPreset::Off,
            Self::Bright => EqPreset::Bright,
            Self::Excited => EqPreset::Excited,
            Self::Mellow => EqPreset::Mellow,
            Self::Relaxed => EqPreset::Relaxed,
            Self::Vocal => EqPreset::Vocal,
            Self::TrebleBoost => EqPreset::TrebleBoost,
            Self::BassBoost => EqPreset::BassBoost,
            Self::Speech => EqPreset::Speech,
            Self::Manual => EqPreset::Manual,
            Self::Custom1 => EqPreset::Custom1,
            Self::Custom2 => EqPreset::Custom2,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn eq_preset_names_use_underscores() {
        let cli = Cli::try_parse_from(["dc", "set", "x", "eq", "bass_boost"]).unwrap();
        let Command::Set {
            change: Change::Eq { preset },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(preset.preset(), EqPreset::BassBoost);
    }

    #[test]
    fn eq_bands_take_six_values_from_minus_10_to_10() {
        let cli = Cli::try_parse_from([
            "dc", "set", "x", "eq-bands", "-10", "0", "1", "2", "3", "10",
        ])
        .unwrap();
        let Command::Set {
            change: Change::EqBands { bands },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(bands, vec![-10, 0, 1, 2, 3, 10]);
        assert!(
            Cli::try_parse_from(["dc", "set", "x", "eq-bands", "0", "0", "0", "0", "0"]).is_err()
        );
        assert!(
            Cli::try_parse_from(["dc", "set", "x", "eq-bands", "0", "0", "0", "0", "0", "11"])
                .is_err()
        );
    }

    #[test]
    fn level_is_0_to_20() {
        assert!(
            Cli::try_parse_from(["dc", "set", "x", "mode", "ambient", "--level", "20"]).is_ok()
        );
        assert!(
            Cli::try_parse_from(["dc", "set", "x", "mode", "ambient", "--level", "21"]).is_err()
        );
    }
}
