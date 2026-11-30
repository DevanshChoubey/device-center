//! `dc set <device> cambridge …`: Cambridge Audio settings, and how they become dc-api settings.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::cambridge::{
    CambridgeSetting, EqGains, EqPreset, NoiseControl, PowerOffMinutes, Side, Toggle, TouchAction,
    VoicePrompt,
};

use crate::Failure;
use crate::args::OnOff;

/// A Cambridge Audio setting to change. LDAC is read only and has no command.
///
/// What a model accepts (the modes, the prompts, the gain range) is checked by the device API,
/// which refuses a value the model does not take before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum CambridgeChange {
    /// Noise control: off, noise cancelling or transparency.
    NoiseControl {
        /// The mode.
        mode: ModeArg,
    },
    /// Select a named equalizer preset (writes its bands to the user equalizer).
    EqPreset {
        /// The preset.
        preset: PresetArg,
    },
    /// The seven equalizer band gains in dB, one decimal each, for example `-1.7 0 +2.5`.
    EqBands {
        /// Seven gains, lowest band first.
        #[arg(num_args = 7, allow_hyphen_values = true, value_name = "DB")]
        gains: Vec<String>,
    },
    /// Dynamic EQ on or off.
    DynamicEq {
        /// On or off.
        state: OnOff,
    },
    /// Gaming mode on or off.
    GamingMode {
        /// On or off.
        state: OnOff,
    },
    /// Wear detection on or off.
    WearDetection {
        /// On or off.
        state: OnOff,
    },
    /// Mono audio on or off.
    Mono {
        /// On or off.
        state: OnOff,
    },
    /// Sleep mode on or off.
    SleepMode {
        /// On or off.
        state: OnOff,
    },
    /// The voice prompt language, tones only, or off.
    VoicePrompt {
        /// The prompt.
        prompt: PromptArg,
    },
    /// Automatic power off: never, or after 30m or 60m.
    AutoPowerOff {
        /// When to power off.
        when: PowerOffArg,
    },
    /// What one gesture on one earbud does.
    Touch {
        /// The earbud.
        #[arg(long)]
        side: SideArg,
        /// The gesture.
        #[arg(long)]
        gesture: GestureArg,
        /// The action.
        action: ActionArg,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModeArg {
    /// Noise control off.
    Off,
    /// Active noise cancelling.
    Anc,
    /// Transparency.
    Transparency,
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PresetArg {
    /// All bands flat.
    Flat,
    /// Blues.
    Blues,
    /// Electronic.
    Electronic,
    /// Natural.
    Natural,
    /// Rock.
    Rock,
    /// Voice.
    Voice,
}

/// A voice prompt on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PromptArg {
    /// Prompts off.
    Off,
    /// Tones only.
    Tones,
    /// English.
    English,
    /// German.
    German,
    /// French.
    French,
    /// Spanish.
    Spanish,
    /// Italian.
    Italian,
    /// Mandarin.
    Mandarin,
    /// Cantonese.
    Cantonese,
    /// Korean.
    Korean,
    /// Southwark.
    Southwark,
}

/// When to power off on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never.
    Never,
    /// After 30 minutes.
    #[value(name = "30m")]
    Minutes30,
    /// After 60 minutes.
    #[value(name = "60m")]
    Minutes60,
}

/// An earbud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// A gesture on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum GestureArg {
    /// One tap.
    Single,
    /// Two taps.
    Double,
    /// Three taps.
    Triple,
    /// A long press.
    Long,
}

/// A touch action on the command line. `custom` is shown by `dc status` but never offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ActionArg {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// Next track.
    Next,
    /// Previous track.
    Previous,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Cycle noise control.
    NoiseControl,
    /// The voice assistant.
    VoiceAssistant,
}

/// Tenths of a dB as the raw `i16` the device uses (1/60 dB): six raw units to a tenth.
const RAW_PER_TENTH: i16 = 6;

/// A gain in dB with at most one decimal (`-1.7`, `+2`, `0.5`) as integer tenths. Nothing is
/// rounded: a second decimal, an exponent or a stray character is refused (rule A8: no floats).
fn tenths(text: &str) -> Option<i16> {
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, text.get(1..)?),
        b'+' => (false, text.get(1..)?),
        _ => (false, text),
    };
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let decimal = match fraction {
        None => 0,
        Some(f) if f.len() == 1 && f.bytes().all(|b| b.is_ascii_digit()) => {
            f.parse::<i16>().ok()?
        }
        Some(_) => return None,
    };
    let magnitude = whole
        .parse::<i16>()
        .ok()?
        .checked_mul(10)?
        .checked_add(decimal)?;
    if negative {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}

/// The seven gains as raw device units.
fn gains(texts: &[String]) -> Result<EqGains, Failure> {
    let mut raw = [0_i16; 7];
    if texts.len() != raw.len() {
        return Err(Failure::new(1, "eq-bands takes exactly seven values"));
    }
    for (slot, text) in raw.iter_mut().zip(texts) {
        *slot = tenths(text)
            .and_then(|t| t.checked_mul(RAW_PER_TENTH))
            .ok_or_else(|| {
                Failure::new(
                    1,
                    format!(
                        "\"{text}\" is not a gain in dB with at most one decimal, for example \
                         -1.7 or 2.5."
                    ),
                )
            })?;
    }
    Ok(EqGains(raw))
}

impl ModeArg {
    fn mode(self) -> NoiseControl {
        match self {
            Self::Off => NoiseControl::Off,
            Self::Anc => NoiseControl::Anc,
            Self::Transparency => NoiseControl::Transparency,
        }
    }
}

impl PresetArg {
    fn preset(self) -> EqPreset {
        match self {
            Self::Flat => EqPreset::Flat,
            Self::Blues => EqPreset::Blues,
            Self::Electronic => EqPreset::Electronic,
            Self::Natural => EqPreset::Natural,
            Self::Rock => EqPreset::Rock,
            Self::Voice => EqPreset::Voice,
        }
    }
}

impl PromptArg {
    fn prompt(self) -> VoicePrompt {
        match self {
            Self::Off => VoicePrompt::Off,
            Self::Tones => VoicePrompt::Tones,
            Self::English => VoicePrompt::English,
            Self::German => VoicePrompt::German,
            Self::French => VoicePrompt::French,
            Self::Spanish => VoicePrompt::Spanish,
            Self::Italian => VoicePrompt::Italian,
            Self::Mandarin => VoicePrompt::Mandarin,
            Self::Cantonese => VoicePrompt::Cantonese,
            Self::Korean => VoicePrompt::Korean,
            Self::Southwark => VoicePrompt::Southwark,
        }
    }
}

impl PowerOffArg {
    fn minutes(self) -> PowerOffMinutes {
        PowerOffMinutes(match self {
            Self::Never => 0,
            Self::Minutes30 => 30,
            Self::Minutes60 => 60,
        })
    }
}

impl SideArg {
    fn side(self) -> Side {
        match self {
            Self::Left => Side::Left,
            Self::Right => Side::Right,
        }
    }
}

impl GestureArg {
    fn gesture(self) -> dc_api::cambridge::Gesture {
        use dc_api::cambridge::Gesture;
        match self {
            Self::Single => Gesture::Single,
            Self::Double => Gesture::Double,
            Self::Triple => Gesture::Triple,
            Self::Long => Gesture::Long,
        }
    }
}

impl ActionArg {
    fn action(self) -> TouchAction {
        match self {
            Self::None => TouchAction::None,
            Self::PlayPause => TouchAction::PlayPause,
            Self::Next => TouchAction::Next,
            Self::Previous => TouchAction::Previous,
            Self::VolumeUp => TouchAction::VolumeUp,
            Self::VolumeDown => TouchAction::VolumeDown,
            Self::NoiseControl => TouchAction::NoiseControl,
            Self::VoiceAssistant => TouchAction::VoiceAssistant,
        }
    }
}

impl CambridgeChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Result<Setting, Failure> {
        let setting = match self {
            Self::NoiseControl { mode } => CambridgeSetting::NoiseControl(mode.mode()),
            Self::EqPreset { preset } => CambridgeSetting::EqPreset(preset.preset()),
            Self::EqBands { gains: texts } => CambridgeSetting::EqBands(gains(texts)?),
            Self::DynamicEq { state } => CambridgeSetting::Toggle(Toggle::DynamicEq, state.is_on()),
            Self::GamingMode { state } => {
                CambridgeSetting::Toggle(Toggle::GamingMode, state.is_on())
            }
            Self::WearDetection { state } => {
                CambridgeSetting::Toggle(Toggle::WearDetection, state.is_on())
            }
            Self::Mono { state } => CambridgeSetting::Toggle(Toggle::Mono, state.is_on()),
            Self::SleepMode { state } => CambridgeSetting::Toggle(Toggle::Sleep, state.is_on()),
            Self::VoicePrompt { prompt } => CambridgeSetting::VoicePrompt(prompt.prompt()),
            Self::AutoPowerOff { when } => CambridgeSetting::AutoPowerOff(when.minutes()),
            Self::Touch {
                side,
                gesture,
                action,
            } => CambridgeSetting::Touch {
                side: side.side(),
                gesture: gesture.gesture(),
                action: action.action(),
            },
        };
        Ok(Setting::Cambridge(setting))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;
    use crate::args::{Change, Cli, Command};

    fn parsed(args: &[&str]) -> Result<CambridgeChange, clap::Error> {
        let mut all = vec!["dc", "set", "x", "cambridge"];
        all.extend_from_slice(args);
        let Command::Set {
            change: Change::Cambridge { change },
            ..
        } = Cli::try_parse_from(all)?.command
        else {
            panic!("not a Cambridge change");
        };
        Ok(change)
    }

    fn built(args: &[&str]) -> CambridgeSetting {
        match parsed(args).unwrap().setting() {
            Ok(Setting::Cambridge(setting)) => setting,
            other => panic!("{other:?}"),
        }
    }

    // derived-upstream: setEqGains multiplies a dB gain by 60 (cambridgeBudsSocket.js :313-322,
    // c7d169b); in tenths that is six raw units to a tenth, so -1.7 dB is -102 (the A100 Rock
    // preset's last band, MelomaniaA100.js :15-22).
    #[test]
    fn tenths_parse_without_floats() {
        assert_eq!(tenths("-1.7"), Some(-17));
        assert_eq!(tenths("+2.5"), Some(25));
        assert_eq!(tenths("2"), Some(20));
        assert_eq!(tenths("0"), Some(0));
        assert_eq!(tenths("-0.5"), Some(-5));
        for refused in [
            "1.25", "", "-", ".5", "1.", "1e1", "1,5", "0x1", "--1", "NaN", "99999",
        ] {
            assert_eq!(tenths(refused), None, "{refused}");
        }
    }

    #[test]
    fn bands_become_raw_units() {
        let setting = built(&["eq-bands", "1.4", "4.8", "1.1", "0.4", "1.4", "0.8", "-1.7"]);
        assert_eq!(
            setting,
            CambridgeSetting::EqBands(EqGains([84, 288, 66, 24, 84, 48, -102]))
        );
    }

    #[test]
    fn a_second_decimal_is_refused_with_exit_1() {
        let change = parsed(&["eq-bands", "1.25", "0", "0", "0", "0", "0", "0"]).unwrap();
        let failure = change.setting().unwrap_err();
        assert_eq!(failure.code, 1);
        assert!(failure.message.contains("1.25"), "{}", failure.message);
    }

    #[test]
    fn settings_parse() {
        assert_eq!(
            built(&["noise-control", "anc"]),
            CambridgeSetting::NoiseControl(NoiseControl::Anc)
        );
        assert_eq!(
            built(&["eq-preset", "rock"]),
            CambridgeSetting::EqPreset(EqPreset::Rock)
        );
        assert_eq!(
            built(&["sleep-mode", "on"]),
            CambridgeSetting::Toggle(Toggle::Sleep, true)
        );
        assert_eq!(
            built(&["mono", "off"]),
            CambridgeSetting::Toggle(Toggle::Mono, false)
        );
        assert_eq!(
            built(&["voice-prompt", "french"]),
            CambridgeSetting::VoicePrompt(VoicePrompt::French)
        );
        assert_eq!(
            built(&["auto-power-off", "never"]),
            CambridgeSetting::AutoPowerOff(PowerOffMinutes(0))
        );
        assert_eq!(
            built(&["auto-power-off", "30m"]),
            CambridgeSetting::AutoPowerOff(PowerOffMinutes(30))
        );
        assert_eq!(
            built(&[
                "touch",
                "--side",
                "left",
                "--gesture",
                "double",
                "volume-up"
            ]),
            CambridgeSetting::Touch {
                side: Side::Left,
                gesture: dc_api::cambridge::Gesture::Double,
                action: TouchAction::VolumeUp
            }
        );
    }

    #[test]
    fn custom_and_ldac_are_not_offered() {
        assert!(parsed(&["touch", "--side", "left", "--gesture", "single", "custom"]).is_err());
        assert!(parsed(&["ldac", "on"]).is_err());
        assert!(parsed(&["auto-power-off", "45m"]).is_err());
    }

    #[test]
    fn the_names_do_not_flatten_into_the_top_level_set() {
        // `dc set x noise-control anc` is the Sony command; Cambridge is always nested
        let all = ["dc", "set", "x", "mono", "on"];
        assert!(Cli::try_parse_from(all).is_err());
    }
}
