//! `dcx set <device> bose …`: the Bose settings, and how they become dc-api settings.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::bose::{
    AnrMode, BoseEqPreset, BoseSetting, Language, Own, Sidetone, SpatialMode, bose_action,
    bose_eq_preset_gains, bose_highest_mode, bose_own_key,
};

use crate::Failure;
use crate::args::OnOff;

/// A Bose setting to change. Values that depend on the model (which audio modes exist, which
/// languages and auto-power-off times it accepts) are checked by the device API, which refuses
/// a value the model does not accept before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum BoseChange {
    /// Active noise reduction (`QuietComfort` 35 family): off, low or high.
    Anr {
        /// The level.
        level: AnrArg,
    },
    /// Noise cancelling level, on the Noise Cancelling Headphones 700 and `QuietComfort` Earbuds
    /// (2020), and its switch, on the former. On the other models the mode sets it. The level changes
    /// only while it is on.
    #[command(group = clap::ArgGroup::new("part").required(true).multiple(true))]
    NoiseCancelling {
        /// The level, 0 to 10.
        #[arg(long, group = "part", value_parser = clap::value_parser!(u8).range(0..=10))]
        level: Option<u8>,
        /// On or off.
        #[arg(long, group = "part")]
        enabled: Option<OnOff>,
    },
    /// Select an audio mode by its number, from 0. How many there are depends on the model.
    Mode {
        /// The mode number. One the model does not have is refused and nothing is sent.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=i64::from(bose_highest_mode())))]
        index: u8,
    },
    /// Equalizer bands. A band not given keeps the value the device last reported.
    #[command(group = clap::ArgGroup::new("band").required(true).multiple(true))]
    Eq {
        /// The bass gain.
        #[arg(long, group = "band", allow_hyphen_values = true)]
        bass: Option<i8>,
        /// The mid gain.
        #[arg(long, group = "band", allow_hyphen_values = true)]
        mid: Option<i8>,
        /// The treble gain.
        #[arg(long, group = "band", allow_hyphen_values = true)]
        treble: Option<i8>,
    },
    /// Equalizer preset: sets bass, mid and treble to the preset's gains.
    EqPreset {
        /// The preset.
        preset: EqPresetArg,
    },
    /// Spatial audio: off, still or motion.
    Spatial {
        /// The mode.
        mode: SpatialArg,
    },
    /// Sidetone (hearing yourself on calls): off, low, medium or high.
    Sidetone {
        /// The level.
        level: SidetoneArg,
    },
    /// Answer calls automatically, on or off.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback when taken off, on or off.
    AutoPause {
        /// On or off.
        state: OnOff,
    },
    /// Switch to transparency automatically, on or off.
    AutoTransparency {
        /// On or off.
        state: OnOff,
    },
    /// Connect to two devices at once, on or off.
    Multipoint {
        /// On or off.
        state: OnOff,
    },
    /// Voice prompts. A part not given keeps the value the device last reported.
    #[command(group = clap::ArgGroup::new("part").required(true).multiple(true))]
    VoicePrompts {
        /// On or off.
        #[arg(long, group = "part")]
        enabled: Option<OnOff>,
        /// The language.
        #[arg(long, group = "part")]
        language: Option<LanguageArg>,
        /// Announce the battery level, on or off.
        #[arg(long, group = "part")]
        battery_announce: Option<OnOff>,
    },
    /// Automatic power off: never, or after 5m, 20m, 40m, 1h or 3h.
    AutoPowerOff {
        /// When to power off.
        when: PowerOffArg,
    },
    /// What a button does. The device says what can be chosen.
    Shortcut {
        /// The action, as the app shows it, such as "battery level", spotify or nothing.
        #[arg(value_parser = action)]
        action: u8,
        /// Which button.
        #[arg(long, value_enum, default_value_t = ButtonArg::Shortcut)]
        button: ButtonArg,
    },
    /// Another switch, such as adaptive-volume, touch-controls or keep-level. `dcx status` shows which ones the device has.
    Other {
        /// The setting.
        #[arg(value_parser = own)]
        setting: Own,
        /// On or off.
        state: OnOff,
    },
}

/// A button on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ButtonArg {
    /// The shortcut of headphones.
    Shortcut,
    /// The shortcut of the left earbud.
    Left,
    /// The shortcut of the right earbud.
    Right,
    /// The action button of the QC35 II.
    Action,
}

impl ButtonArg {
    const fn number(self) -> u8 {
        match self {
            Self::Shortcut => 128,
            Self::Left => 4,
            Self::Right => 3,
            Self::Action => 16,
        }
    }
}

fn action(text: &str) -> Result<u8, String> {
    let all = (0..=u8::MAX).filter_map(|a| Some((a, bose_action(a)?)));
    let named = |(_, word): &(u8, &str)| word.eq_ignore_ascii_case(&text.replace('-', " "));
    all.clone().find(named).map(|(a, _)| a).ok_or_else(|| {
        let words: Vec<_> = all.map(|(_, w)| w.to_lowercase()).collect();
        format!("possible values: {}", words.join(", "))
    })
}

fn own(text: &str) -> Result<Own, String> {
    let word = |own| bose_own_key(own).replace('_', "-");
    Own::ALL
        .into_iter()
        .find(|own| word(*own) == text)
        .ok_or_else(|| {
            let all: Vec<_> = Own::ALL.into_iter().map(word).collect();
            format!("possible values: {}", all.join(", "))
        })
}

/// A noise reduction level on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AnrArg {
    /// Off.
    Off,
    /// Low.
    Low,
    /// High.
    High,
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum EqPresetArg {
    /// Flat.
    Flat,
    /// Bass boost.
    BassBoost,
    /// Bass reducer.
    BassReducer,
    /// Treble boost.
    TrebleBoost,
    /// Treble reducer.
    TrebleReducer,
}

impl EqPresetArg {
    const fn preset(self) -> BoseEqPreset {
        match self {
            Self::Flat => BoseEqPreset::Flat,
            Self::BassBoost => BoseEqPreset::BassBoost,
            Self::BassReducer => BoseEqPreset::BassReducer,
            Self::TrebleBoost => BoseEqPreset::TrebleBoost,
            Self::TrebleReducer => BoseEqPreset::TrebleReducer,
        }
    }
}

/// A spatial audio mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SpatialArg {
    /// Off.
    Off,
    /// Still.
    Still,
    /// Motion.
    Motion,
}

/// A sidetone level on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SidetoneArg {
    /// Off.
    Off,
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    High,
}

/// An auto-power-off time on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never.
    Never,
    /// After 5 minutes.
    #[value(name = "5m")]
    Min5,
    /// After 20 minutes.
    #[value(name = "20m")]
    Min20,
    /// After 40 minutes.
    #[value(name = "40m")]
    Min40,
    /// After 1 hour.
    #[value(name = "1h")]
    Hour1,
    /// After 3 hours.
    #[value(name = "3h")]
    Hour3,
}

impl PowerOffArg {
    /// The time in minutes (0 is never), as the device counts it.
    const fn minutes(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::Min5 => 5,
            Self::Min20 => 20,
            Self::Min40 => 40,
            Self::Hour1 => 60,
            Self::Hour3 => 180,
        }
    }
}

/// A voice-prompt language on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum LanguageArg {
    /// English (UK).
    EnglishUk,
    /// English (US).
    EnglishUs,
    /// French.
    French,
    /// Italian.
    Italian,
    /// German.
    German,
    /// Spanish (Spain).
    SpanishEu,
    /// Spanish (Mexico).
    SpanishMx,
    /// Portuguese.
    Portuguese,
    /// Mandarin.
    Mandarin,
    /// Korean.
    Korean,
    /// Russian.
    Russian,
    /// Polish.
    Polish,
    /// Hebrew.
    Hebrew,
    /// Turkish.
    Turkish,
    /// Dutch.
    Dutch,
    /// Japanese.
    Japanese,
    /// Cantonese.
    Cantonese,
    /// Arabic.
    Arabic,
    /// Swedish.
    Swedish,
    /// Danish.
    Danish,
    /// Norwegian.
    Norwegian,
    /// Finnish.
    Finnish,
    /// Hindi.
    Hindi,
}

impl LanguageArg {
    const fn language(self) -> Language {
        match self {
            Self::EnglishUk => Language::EnglishUk,
            Self::EnglishUs => Language::EnglishUs,
            Self::French => Language::French,
            Self::Italian => Language::Italian,
            Self::German => Language::German,
            Self::SpanishEu => Language::SpanishEu,
            Self::SpanishMx => Language::SpanishMx,
            Self::Portuguese => Language::Portuguese,
            Self::Mandarin => Language::Mandarin,
            Self::Korean => Language::Korean,
            Self::Russian => Language::Russian,
            Self::Polish => Language::Polish,
            Self::Hebrew => Language::Hebrew,
            Self::Turkish => Language::Turkish,
            Self::Dutch => Language::Dutch,
            Self::Japanese => Language::Japanese,
            Self::Cantonese => Language::Cantonese,
            Self::Arabic => Language::Arabic,
            Self::Swedish => Language::Swedish,
            Self::Danish => Language::Danish,
            Self::Norwegian => Language::Norwegian,
            Self::Finnish => Language::Finnish,
            Self::Hindi => Language::Hindi,
        }
    }
}

impl BoseChange {
    /// The setting to send. A part not given is kept by the device API from the value the
    /// device reported on this link, never defaulted here.
    pub(crate) fn setting(&self) -> Result<Setting, Failure> {
        let setting = match self {
            Self::Anr { level } => BoseSetting::Anr(match level {
                AnrArg::Off => AnrMode::Off,
                AnrArg::Low => AnrMode::Low,
                AnrArg::High => AnrMode::High,
            }),
            Self::NoiseCancelling { level, enabled } => BoseSetting::NoiseCancelling {
                level: *level,
                enabled: enabled.map(OnOff::is_on),
            },
            Self::Mode { index } => BoseSetting::AudioMode(*index),
            Self::Eq { bass, mid, treble } => BoseSetting::Eq([*bass, *mid, *treble]),
            Self::EqPreset { preset } => {
                let [bass, mid, treble] =
                    bose_eq_preset_gains(preset.preset()).ok_or_else(|| {
                        Failure::new(1, "This equalizer preset has no band values in this build.")
                    })?;
                BoseSetting::Eq([Some(bass), Some(mid), Some(treble)])
            }
            Self::Spatial { mode } => BoseSetting::Spatial(match mode {
                SpatialArg::Off => SpatialMode::Off,
                SpatialArg::Still => SpatialMode::Still,
                SpatialArg::Motion => SpatialMode::Motion,
            }),
            Self::Sidetone { level } => BoseSetting::Sidetone(match level {
                SidetoneArg::Off => Sidetone::Off,
                SidetoneArg::Low => Sidetone::Low,
                SidetoneArg::Medium => Sidetone::Medium,
                SidetoneArg::High => Sidetone::High,
            }),
            Self::AutoAnswer { state } => BoseSetting::AutoAnswer(state.is_on()),
            Self::AutoPause { state } => BoseSetting::AutoPause(state.is_on()),
            Self::AutoTransparency { state } => BoseSetting::AutoTransparency(state.is_on()),
            Self::Multipoint { state } => BoseSetting::Multipoint(state.is_on()),
            Self::VoicePrompts {
                enabled,
                language,
                battery_announce,
            } => BoseSetting::VoicePrompts {
                enabled: enabled.map(OnOff::is_on),
                language: language.map(LanguageArg::language),
                battery_announce: battery_announce.map(OnOff::is_on),
            },
            Self::AutoPowerOff { when } => BoseSetting::AutoPowerOff(when.minutes()),
            Self::Shortcut { action, button } => BoseSetting::Shortcut(button.number(), *action),
            Self::Other { setting, state } => BoseSetting::Own(*setting, state.is_on()),
        };
        Ok(Setting::Bose(setting))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;
    use crate::args::{Change, Cli, Command};

    fn parse(args: &[&str]) -> Result<BoseChange, clap::Error> {
        let mut all = vec!["dc", "set", "x", "bose"];
        all.extend_from_slice(args);
        let Command::Set {
            change: Change::Bose(change),
            ..
        } = Cli::try_parse_from(all)?.command
        else {
            panic!("not a Bose change");
        };
        Ok(change)
    }

    fn built(args: &[&str]) -> BoseSetting {
        match parse(args).unwrap().setting() {
            Ok(Setting::Bose(setting)) => setting,
            other => panic!("{other:?}"),
        }
    }

    fn rejected(args: &[&str]) -> bool {
        parse(args).is_err()
    }

    #[test]
    fn switches_and_levels_parse() {
        assert_eq!(built(&["anr", "low"]), BoseSetting::Anr(AnrMode::Low));
        assert_eq!(built(&["mode", "9"]), BoseSetting::AudioMode(9));
        assert_eq!(
            built(&["spatial", "motion"]),
            BoseSetting::Spatial(SpatialMode::Motion)
        );
        assert_eq!(
            built(&["sidetone", "medium"]),
            BoseSetting::Sidetone(Sidetone::Medium)
        );
        assert_eq!(built(&["auto-answer", "on"]), BoseSetting::AutoAnswer(true));
        assert_eq!(built(&["auto-pause", "off"]), BoseSetting::AutoPause(false));
        assert_eq!(
            built(&["auto-transparency", "on"]),
            BoseSetting::AutoTransparency(true)
        );
        assert_eq!(built(&["multipoint", "on"]), BoseSetting::Multipoint(true));
        // observed: eleven modes, 0 to 10, on a 4082 and a 4062 (bosectl NOTES.md, 67386bf). Which
        // of them a model has is the device API's to check (`refusals_send_nothing`).
        assert_eq!(built(&["mode", "10"]), BoseSetting::AudioMode(10));
        assert!(rejected(&["mode", "11"]));
        assert!(rejected(&["anr", "medium"]));
    }

    #[test]
    fn noise_cancelling_needs_a_part_and_keeps_the_rest() {
        assert_eq!(
            built(&["noise-cancelling", "--level", "7"]),
            BoseSetting::NoiseCancelling {
                level: Some(7),
                enabled: None
            }
        );
        assert_eq!(
            built(&["noise-cancelling", "--enabled", "off"]),
            BoseSetting::NoiseCancelling {
                level: None,
                enabled: Some(false)
            }
        );
        assert!(rejected(&["noise-cancelling"]));
        assert!(rejected(&["noise-cancelling", "--level", "11"]));
    }

    #[test]
    fn eq_bands_and_presets() {
        assert_eq!(
            built(&["eq", "--bass", "-2", "--treble", "4"]),
            BoseSetting::Eq([Some(-2), None, Some(4)])
        );
        assert!(rejected(&["eq"]));
        // derived-upstream: QCUltraEarbuds.js eq.presets (bassReducer is -8, -2, 0), c7d169b.
        assert_eq!(
            built(&["eq-preset", "bass-reducer"]),
            BoseSetting::Eq([Some(-8), Some(-2), Some(0)])
        );
        assert!(rejected(&["eq-preset", "loud"]));
    }

    #[test]
    fn voice_prompts_need_a_part() {
        assert_eq!(
            built(&["voice-prompts", "--language", "french"]),
            BoseSetting::VoicePrompts {
                enabled: None,
                language: Some(Language::French),
                battery_announce: None
            }
        );
        assert_eq!(
            built(&[
                "voice-prompts",
                "--enabled",
                "on",
                "--battery-announce",
                "off"
            ]),
            BoseSetting::VoicePrompts {
                enabled: Some(true),
                language: None,
                battery_announce: Some(false)
            }
        );
        assert!(rejected(&["voice-prompts"]));
        assert!(rejected(&["voice-prompts", "--language", "klingon"]));
    }

    #[test]
    fn auto_power_off_times_are_minutes() {
        assert_eq!(
            built(&["auto-power-off", "never"]),
            BoseSetting::AutoPowerOff(0)
        );
        assert_eq!(
            built(&["auto-power-off", "40m"]),
            BoseSetting::AutoPowerOff(40)
        );
        assert_eq!(
            built(&["auto-power-off", "3h"]),
            BoseSetting::AutoPowerOff(180)
        );
        assert!(rejected(&["auto-power-off", "10m"]));
    }

    #[test]
    fn a_button_and_a_switch_take_the_words_of_the_app() {
        let built = |args: &[&str]| parse(args).ok().and_then(|c| c.setting().ok());
        let bose = |setting| Some(Setting::Bose(setting));
        assert_eq!(
            built(&["shortcut", "battery-level"]),
            bose(BoseSetting::Shortcut(128, 3))
        );
        assert_eq!(
            built(&["shortcut", "Voice assistant", "--button", "left"]),
            bose(BoseSetting::Shortcut(4, 1))
        );
        assert_eq!(built(&["shortcut", "switch device"]), None);
        for own in Own::ALL {
            let word = bose_own_key(own).replace('_', "-");
            assert_eq!(
                built(&["other", &word, "off"]),
                bose(BoseSetting::Own(own, false))
            );
        }
        assert_eq!(built(&["other", "le-audio", "on"]), None);
    }
}
