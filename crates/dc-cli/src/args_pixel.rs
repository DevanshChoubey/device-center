//! `dcx set <device> pixel ...` subcommands for Pixel Buds, and how they become dc-api settings.
//!
//! These are a nested subcommand, not flattened into `dcx set`, so a name another brand also uses
//! (`noise-control`, `eq-preset`) cannot collide with one here.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::pixel::{
    EqBands, GestureLoop, HoldAction, NoiseMode, PixelEqPreset, PixelSetting, PixelSide,
    PixelSwitch,
};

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
    /// Set the five equalizer bands, in dB, -6 to 6 in steps of 0.5: low bass, bass, mid, treble, upper
    /// treble, separated by commas (for example 5,2.5,0,0,-2).
    EqBands {
        /// Five gains, separated by commas.
        #[arg(
            value_name = "LOW_BASS,BASS,MID,TREBLE,UPPER_TREBLE",
            allow_hyphen_values = true,
            value_parser = parse_bands
        )]
        bands: EqBands,
    },
    /// Pause when a bud is taken out of the ear, on or off.
    InEarDetection {
        /// On or off.
        state: OnOff,
    },
    /// Touch controls on or off.
    TouchControls {
        /// On or off.
        state: OnOff,
    },
    /// Stay connected to two devices at a time, on or off.
    Multipoint {
        /// On or off.
        state: OnOff,
    },
    /// Play the same sound in both buds, on or off.
    Mono {
        /// On or off.
        state: OnOff,
    },
    /// Pause and let sound in when you speak, on or off.
    ConversationDetection {
        /// On or off.
        state: OnOff,
    },
    /// The case's sounds (charging, battery), on or off.
    CaseAlerts {
        /// On or off.
        state: OnOff,
    },
    /// The sound when a bud is put back in the case, on or off.
    CaseReturnSound {
        /// On or off.
        state: OnOff,
    },
    /// Nod or shake your head to answer, on or off.
    HeadGestures {
        /// On or off.
        state: OnOff,
    },
    /// What pressing and holding one bud does.
    PressAndHold {
        /// The bud.
        side: SideArg,
        /// What it does.
        action: HoldArg,
    },
    /// The noise modes press and hold cycles through: two or more, separated by commas.
    PressAndHoldModes {
        /// The modes, for example transparency,noise-cancelling.
        #[arg(value_delimiter = ',', required = true)]
        modes: Vec<NoiseArg>,
    },
    /// The balance: -100 is only the left bud, 0 the middle, 100 only the right bud.
    Balance {
        /// -100 to 100.
        #[arg(
            allow_negative_numbers = true,
            value_parser = clap::value_parser!(i8).range(-100..=100)
        )]
        value: i8,
    },
}

/// A bud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left bud.
    Left,
    /// The right bud.
    Right,
}

/// A press-and-hold action on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum HoldArg {
    /// Go to the next noise mode.
    NoiseControl,
    /// The voice assistant.
    VoiceAssistant,
}

/// A gain such as `-1.5` as half decibels: a whole number, with `.0` or `.5` or nothing after it.
fn halves(text: &str) -> Option<i8> {
    let (whole, half) = match text.split_once('.') {
        None | Some((_, "0")) => (text.split('.').next()?, 0),
        Some((whole, "5")) => (whole, 1),
        Some(_) => return None,
    };
    let (digits, below) = whole
        .strip_prefix('-')
        .map_or((whole, false), |digits| (digits, true));
    let size: u8 = digits.parse().ok()?;
    let twice = i8::try_from(size.checked_mul(2)?.checked_add(half)?).ok()?;
    Some(if below { twice.saturating_neg() } else { twice })
}

/// The bands of `5,2.5,0,0,-2`: exactly five gains in half decibels, each -6 to 6.
fn parse_bands(text: &str) -> Result<EqBands, String> {
    let gains = text
        .split(',')
        .map(|part| {
            halves(part.trim())
                .ok_or_else(|| format!("`{part}` is not a number of dB in steps of 0.5"))
        })
        .collect::<Result<Vec<i8>, String>>()?;
    let five = <[i8; 5]>::try_from(gains.as_slice())
        .map_err(|_| format!("five gains are needed, {} given", gains.len()))?;
    EqBands::halves(five).ok_or_else(|| "every gain must be -6 to 6 dB".to_owned())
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
            Self::InEarDetection { state } => {
                PixelSetting::Switch(PixelSwitch::InEarDetection, state.is_on())
            }
            Self::TouchControls { state } => {
                PixelSetting::Switch(PixelSwitch::TouchControls, state.is_on())
            }
            Self::Multipoint { state } => {
                PixelSetting::Switch(PixelSwitch::Multipoint, state.is_on())
            }
            Self::Mono { state } => PixelSetting::Switch(PixelSwitch::Mono, state.is_on()),
            Self::ConversationDetection { state } => {
                PixelSetting::Switch(PixelSwitch::ConversationDetection, state.is_on())
            }
            Self::CaseAlerts { state } => {
                PixelSetting::Switch(PixelSwitch::CaseAlerts, state.is_on())
            }
            Self::CaseReturnSound { state } => {
                PixelSetting::Switch(PixelSwitch::CaseReturnSound, state.is_on())
            }
            Self::HeadGestures { state } => {
                PixelSetting::Switch(PixelSwitch::HeadGestures, state.is_on())
            }
            Self::PressAndHold { side, action } => PixelSetting::HoldAction(
                match side {
                    SideArg::Left => PixelSide::Left,
                    SideArg::Right => PixelSide::Right,
                },
                match action {
                    HoldArg::NoiseControl => HoldAction::NoiseControl,
                    HoldArg::VoiceAssistant => HoldAction::VoiceAssistant,
                },
            ),
            Self::PressAndHoldModes { modes } => PixelSetting::HoldModes(GestureLoop {
                active: modes.contains(&NoiseArg::NoiseCancelling),
                off: modes.contains(&NoiseArg::Off),
                aware: modes.contains(&NoiseArg::Transparency),
                adaptive: modes.contains(&NoiseArg::Adaptive),
            }),
            Self::Balance { value } => PixelSetting::Balance(*value),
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
    fn eq_bands_takes_five_gains_from_minus_six_to_six() {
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
        for wrong in ["0.3", "0.55", "1.5.0", "6.5", "--1", "", "1."] {
            let bands = format!("1,2,3,4,{wrong}");
            assert!(pixel(&["eq-bands", &bands]).is_err(), "{wrong}");
        }
        // half decibels, the step of Google's own app
        let change = pixel(&["eq-bands", "-0.5,1.5,2.0,-3.5,0"]).unwrap();
        let Ok(Setting::Pixel(PixelSetting::EqBands(bands))) = change.setting() else {
            panic!("refused");
        };
        assert_eq!(bands.tenths(), [-5, 15, 20, -35, 0]);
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

    #[test]
    fn switches_and_press_and_hold_map() {
        for (word, switch) in [
            ("in-ear-detection", PixelSwitch::InEarDetection),
            ("touch-controls", PixelSwitch::TouchControls),
            ("multipoint", PixelSwitch::Multipoint),
            ("mono", PixelSwitch::Mono),
            ("conversation-detection", PixelSwitch::ConversationDetection),
            ("case-alerts", PixelSwitch::CaseAlerts),
            ("case-return-sound", PixelSwitch::CaseReturnSound),
            ("head-gestures", PixelSwitch::HeadGestures),
        ] {
            let change = pixel(&[word, "off"]).unwrap();
            assert!(matches!(
                change.setting(),
                Ok(Setting::Pixel(PixelSetting::Switch(s, false))) if s == switch
            ));
        }
        // the loud-sound notice can be read, not changed
        assert!(pixel(&["volume-notifications", "off"]).is_err());

        let hold = pixel(&["press-and-hold", "right", "voice-assistant"]).unwrap();
        assert!(matches!(
            hold.setting(),
            Ok(Setting::Pixel(PixelSetting::HoldAction(
                PixelSide::Right,
                HoldAction::VoiceAssistant
            )))
        ));
        let modes = pixel(&["press-and-hold-modes", "transparency,noise-cancelling"]).unwrap();
        let Ok(Setting::Pixel(PixelSetting::HoldModes(modes))) = modes.setting() else {
            panic!("refused");
        };
        assert!(modes.active && modes.aware && !modes.off && !modes.adaptive);
    }

    #[test]
    fn balance_is_minus_100_to_100() {
        let left = pixel(&["balance", "-100"]).unwrap();
        assert!(matches!(
            left.setting(),
            Ok(Setting::Pixel(PixelSetting::Balance(-100)))
        ));
        assert!(pixel(&["balance", "101"]).is_err());
    }
}
