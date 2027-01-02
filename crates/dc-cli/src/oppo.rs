//! `dcx set <device> oppo …` subcommands for OPPO-family earbuds, and how
//! they become dc-api settings. One is sensitive: starting find my earbuds asks for a confirmation
//! first ([`mod@crate::find`], rule A4); stopping it does not. None of the others asks (rule B3 lists
//! the sensitive actions; owner ruling 3 removed find-my-phone). The hearing profile only turns on
//! or off the record the earbuds already hold; no hearing test is run.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::oppo::{
    AncLevel, CustomCurve, Feature, FindAction, Gesture, GestureAction, MAX_CUSTOM_BANDS,
    NoiseMode, OppoEqPreset, OppoSetting, Side, Tone,
};

use crate::args::OnOff;

/// An OPPO-family setting to change.
///
/// What a model has (noise levels, bass, each switch) is checked by the device API, which
/// refuses a value the model does not accept before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum OppoChange {
    /// Noise control: off, transparency, noise cancelling (with a level) or adaptive.
    NoiseControl {
        /// The mode.
        mode: NoiseArg,
    },
    /// Select an equaliser preset.
    EqPreset {
        /// The preset: balanced, deep-bass, vocal, clear-bass, bass, bold, ultimate-sound, hd-clarity,
        /// thundering-bass, dynaudio, bass-boost, natural-inspiration, classic, dynamic-bass, clear,
        /// vibrant, crisp-highs, dynaudio-original, dynaudio-high-res, default,
        /// dynaudio-simple-clear, dynaudio-warm-soft, gentle, reno-dawn, reno-sunrise-glow,
        /// reno-purple-galaxy or galactic-monologue, as the model has them; or, for a preset that
        /// has no agreed name, its number, as `dcx status` shows it.
        #[arg(value_parser = preset_arg)]
        preset: OppoEqPreset,
    },
    /// Bass level, on most models -5 to 5 (needs dynamic bass on and an EQ preset in use).
    BassLevel {
        /// The level.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-10..=10))]
        level: i8,
    },
    /// One of the three bass levels, on most models -5 to 5 (needs dynamic bass on and an EQ preset in use).
    BassTone {
        /// The tones the level is for.
        tone: ToneArg,
        /// The level.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-10..=10))]
        level: i8,
    },
    /// In-ear detection on or off.
    InEarDetection {
        /// On or off.
        state: OnOff,
    },
    /// Low-latency game mode on or off.
    GameMode {
        /// On or off.
        state: OnOff,
    },
    /// Dual connection on or off; changing it can disconnect your other device (read only where no
    /// owner confirmation names it: says why).
    DualConnection {
        /// On or off.
        state: OnOff,
    },
    /// Wind noise reduction on or off.
    WindNoise {
        /// On or off.
        state: OnOff,
    },
    /// Vocal enhancement on or off.
    VocalEnhancement {
        /// On or off.
        state: OnOff,
    },
    /// Spatial audio on or off.
    SpatialAudio {
        /// On or off.
        state: OnOff,
    },
    /// High-res audio (read only: says why).
    HighRes {
        /// On or off.
        state: OnOff,
    },
    /// Dynamic bass on or off.
    DynamicBass {
        /// On or off.
        state: OnOff,
    },
    /// Auto answer on or off. On, the earbuds answer calls without a press: the caller can hear you at once.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// The hearing profile on or off: whether the earbuds apply the hearing record they already
    /// hold. No hearing test is run.
    HearingProfile {
        /// On or off.
        state: OnOff,
    },
    /// Change a curve the earbuds already keep: one gain per band in the order `dcx status` lists
    /// them, in the earbuds' own steps. The curve is also selected. What it was before the first
    /// change is kept on this computer and shown by `dcx status` with the command that puts it back.
    /// No curve is added or deleted. As far as we know, nobody has tried this on these earbuds.
    EqCustom {
        /// The preset's id, as `dcx status` shows it.
        preset: u8,
        /// The gains, one per band.
        #[arg(allow_negative_numbers = true, required = true, num_args = 1..=MAX_CUSTOM_BANDS)]
        gains: Vec<i8>,
        /// These gains are the ones `dcx status` shows as kept from before: send them only onto the curve they were kept
        /// from, by number and name.
        #[arg(long)]
        back: bool,
    },
    /// Find my earbuds: both earbuds play a tone (start, after a confirmation) or stop.
    Find {
        /// Start or stop.
        action: FindArg,
        /// Which earbud. Only both: the earbuds have no command for one (says why).
        #[arg(long, value_enum, default_value_t = PartArg::Both)]
        part: PartArg,
    },
    /// What one gesture of one bud does. Only an action the model offers for that gesture is
    /// sent; `dcx status` shows what each gesture does now.
    Gesture {
        /// The bud.
        side: SideArg,
        /// The gesture.
        gesture: GestureArg,
        /// What it does.
        action: ActionArg,
    },
}

impl OppoChange {
    /// The dc-api setting this subcommand asks for.
    ///
    /// # Errors
    /// A custom curve with no gain or more than [`MAX_CUSTOM_BANDS`]; find my earbuds for one
    /// earbud.
    pub(crate) fn setting(&self) -> Result<Setting, String> {
        let switch = |feature: Feature, state: OnOff| {
            Setting::Oppo(OppoSetting::Switch(feature, state.is_on()))
        };
        Ok(match self {
            Self::NoiseControl { mode } => Setting::Oppo(OppoSetting::NoiseControl(mode.mode())),
            Self::EqPreset { preset } => Setting::Oppo(OppoSetting::EqPreset(*preset)),
            Self::BassLevel { level } => Setting::Oppo(OppoSetting::BassLevel(*level)),
            Self::BassTone { tone, level } => {
                Setting::Oppo(OppoSetting::BassTone(tone.tone(), *level))
            }
            Self::InEarDetection { state } => switch(Feature::InEarDetection, *state),
            Self::GameMode { state } => switch(Feature::GameMode, *state),
            Self::DualConnection { state } => switch(Feature::DualConnection, *state),
            Self::WindNoise { state } => switch(Feature::WindNoise, *state),
            Self::VocalEnhancement { state } => switch(Feature::VocalEnhancement, *state),
            Self::SpatialAudio { state } => switch(Feature::SpatialAudio, *state),
            Self::HighRes { state } => switch(Feature::HighRes, *state),
            Self::DynamicBass { state } => switch(Feature::DynamicBass, *state),
            Self::AutoAnswer { state } => switch(Feature::AutoAnswer, *state),
            Self::HearingProfile { state } => switch(Feature::HearingProfile, *state),
            Self::EqCustom {
                preset,
                gains,
                back,
            } => {
                let curve = CustomCurve::new(*preset, gains)
                    .ok_or_else(|| format!("a custom curve has 1 to {MAX_CUSTOM_BANDS} gains"))?;
                let curve = if *back { curve.put_back() } else { curve };
                Setting::Oppo(OppoSetting::CustomEq(curve))
            }
            Self::Find { action, part } => {
                if *part != PartArg::Both {
                    return Err(ONE_BUD.to_owned());
                }
                Setting::Oppo(OppoSetting::Find(action.action()))
            }
            Self::Gesture {
                side,
                gesture,
                action,
            } => Setting::Oppo(OppoSetting::Gesture(
                side.side(),
                gesture.gesture(),
                action.action(),
            )),
        })
    }
}

/// Why find my earbuds is not sent for one earbud: the command has no side byte, so both always
/// ring together (derived-private: PN-OPPO-420). Nothing is sent.
pub(crate) const ONE_BUD: &str = "find my earbuds rings both earbuds together; these earbuds have \
     no command to ring only one, so nothing was sent. Leave out --part, or give --part both";

/// Find my earbuds on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum FindArg {
    /// Both earbuds start playing a tone (asks first).
    Start,
    /// Both earbuds stop it.
    Stop,
}

impl FindArg {
    pub(crate) fn action(self) -> FindAction {
        match self {
            Self::Start => FindAction::Start,
            Self::Stop => FindAction::Stop,
        }
    }
}

/// Which earbud find my earbuds is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PartArg {
    /// Both earbuds.
    Both,
    /// The left earbud (refused: says why).
    Left,
    /// The right earbud (refused: says why).
    Right,
}

/// The tones a bass level is for, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ToneArg {
    /// Low tones.
    Low,
    /// Middle tones.
    Middle,
    /// High tones.
    High,
}

impl ToneArg {
    pub(crate) fn tone(self) -> Tone {
        match self {
            Self::Low => Tone::Low,
            Self::Middle => Tone::Middle,
            Self::High => Tone::High,
        }
    }
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseArg {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Noise cancelling, on a model with no levels.
    Anc,
    /// Noise cancelling, level chosen by the earbuds.
    AncAuto,
    /// Noise cancelling, low.
    AncLow,
    /// Noise cancelling, medium.
    AncMid,
    /// Noise cancelling, high.
    AncHigh,
    /// Adaptive noise control.
    Adaptive,
}

impl NoiseArg {
    fn mode(self) -> NoiseMode {
        let anc = |level| NoiseMode::NoiseCancelling { level };
        match self {
            Self::Off => NoiseMode::Off,
            Self::Transparency => NoiseMode::Transparency,
            Self::Anc => anc(None),
            Self::AncAuto => anc(Some(AncLevel::Auto)),
            Self::AncLow => anc(Some(AncLevel::Low)),
            Self::AncMid => anc(Some(AncLevel::Mid)),
            Self::AncHigh => anc(Some(AncLevel::High)),
            Self::Adaptive => NoiseMode::Adaptive,
        }
    }
}

/// An equaliser preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum PresetArg {
    /// Balanced.
    Balanced,
    /// Deep bass.
    DeepBass,
    /// Vocal.
    Vocal,
    /// Clear bass.
    ClearBass,
    /// Bass.
    Bass,
    /// Bold.
    Bold,
    /// Ultimate sound.
    UltimateSound,
    /// HD clarity.
    HdClarity,
    /// Thundering bass.
    ThunderingBass,
    /// Dynaudio featured.
    Dynaudio,
    /// Bass boost.
    BassBoost,
    /// Natural Inspiration.
    NaturalInspiration,
    /// Classic.
    Classic,
    /// Dynamic bass.
    DynamicBass,
    /// Clear.
    Clear,
    /// Vibrant.
    Vibrant,
    /// Crisp highs.
    CrispHighs,
    /// Dynaudio original sound.
    DynaudioOriginal,
    /// Dynaudio high-resolution.
    DynaudioHighRes,
    /// Default.
    Default,
    /// Dynaudio Simple & Clear.
    DynaudioSimpleClear,
    /// Dynaudio Warm & Soft.
    DynaudioWarmSoft,
    /// Gentle.
    Gentle,
    /// Reno Featured (Dawn).
    RenoDawn,
    /// Reno Featured (Sunrise Glow).
    RenoSunriseGlow,
    /// Reno Featured (Purple Galaxy).
    RenoPurpleGalaxy,
    /// Galactic Monologue.
    GalacticMonologue,
}

impl PresetArg {
    fn preset(self) -> OppoEqPreset {
        match self {
            Self::Balanced => OppoEqPreset::Balanced,
            Self::DeepBass => OppoEqPreset::DeepBass,
            Self::Vocal => OppoEqPreset::Vocal,
            Self::ClearBass => OppoEqPreset::ClearBass,
            Self::Bass => OppoEqPreset::Bass,
            Self::Bold => OppoEqPreset::Bold,
            Self::UltimateSound => OppoEqPreset::UltimateSound,
            Self::HdClarity => OppoEqPreset::HdClarity,
            Self::ThunderingBass => OppoEqPreset::ThunderingBass,
            Self::Dynaudio => OppoEqPreset::Dynaudio,
            Self::BassBoost => OppoEqPreset::BassBoost,
            Self::NaturalInspiration => OppoEqPreset::NaturalInspiration,
            Self::Classic => OppoEqPreset::Classic,
            Self::DynamicBass => OppoEqPreset::DynamicBass,
            Self::Clear => OppoEqPreset::Clear,
            Self::Vibrant => OppoEqPreset::Vibrant,
            Self::CrispHighs => OppoEqPreset::CrispHighs,
            Self::DynaudioOriginal => OppoEqPreset::DynaudioOriginal,
            Self::DynaudioHighRes => OppoEqPreset::DynaudioHighRes,
            Self::Default => OppoEqPreset::Default,
            Self::DynaudioSimpleClear => OppoEqPreset::DynaudioSimpleClear,
            Self::DynaudioWarmSoft => OppoEqPreset::DynaudioWarmSoft,
            Self::Gentle => OppoEqPreset::Gentle,
            Self::RenoDawn => OppoEqPreset::RenoDawn,
            Self::RenoSunriseGlow => OppoEqPreset::RenoSunriseGlow,
            Self::RenoPurpleGalaxy => OppoEqPreset::RenoPurpleGalaxy,
            Self::GalacticMonologue => OppoEqPreset::GalacticMonologue,
        }
    }
}

/// An equaliser preset by its name, or by its number where it has no agreed name. Whether the
/// model has that number, and whether it may be sent, is checked by the device API.
fn preset_arg(word: &str) -> Result<OppoEqPreset, String> {
    if let Ok(named) = PresetArg::from_str(word, false) {
        return Ok(named.preset());
    }
    word.parse().map(OppoEqPreset::Unknown).map_err(|_| {
        let names: Vec<String> = PresetArg::value_variants()
            .iter()
            .filter_map(|v| Some(v.to_possible_value()?.get_name().to_owned()))
            .collect();
        format!("expected {} or a preset number", names.join(", "))
    })
}

/// A bud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left bud.
    Left,
    /// The right bud.
    Right,
}

impl SideArg {
    fn side(self) -> Side {
        match self {
            Self::Left => Side::Left,
            Self::Right => Side::Right,
        }
    }
}

/// A gesture on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum GestureArg {
    /// One tap.
    SingleTap,
    /// Two taps.
    DoubleTap,
    /// Three taps.
    TripleTap,
    /// Touch and hold.
    LongPress,
}

impl GestureArg {
    fn gesture(self) -> Gesture {
        match self {
            Self::SingleTap => Gesture::SingleTap,
            Self::DoubleTap => Gesture::DoubleTap,
            Self::TripleTap => Gesture::TripleTap,
            Self::LongPress => Gesture::LongPress,
        }
    }
}

/// What a gesture does, on the command line. A function this app has no name for cannot be asked
/// for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ActionArg {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// The phone's voice assistant (read only: says why).
    VoiceAssistant,
    /// The previous track.
    PreviousTrack,
    /// The next track.
    NextTrack,
    /// Cycle noise control (a hold).
    NoiseControlCycle,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Game mode on or off.
    GameMode,
}

impl ActionArg {
    fn action(self) -> GestureAction {
        match self {
            Self::None => GestureAction::None,
            Self::PlayPause => GestureAction::PlayPause,
            Self::VoiceAssistant => GestureAction::VoiceAssistant,
            Self::PreviousTrack => GestureAction::PreviousTrack,
            Self::NextTrack => GestureAction::NextTrack,
            Self::NoiseControlCycle => GestureAction::NoiseControlCycle,
            Self::VolumeUp => GestureAction::VolumeUp,
            Self::VolumeDown => GestureAction::VolumeDown,
            Self::GameMode => GestureAction::GameMode,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The names of docs/json.md, typed out: each is a preset, the help and the error name each, and no other word is one.
    #[test]
    fn a_preset_is_taken_by_the_name_the_json_has() {
        use clap::CommandFactory as _;
        let names = [
            ("balanced", OppoEqPreset::Balanced),
            ("dynaudio", OppoEqPreset::Dynaudio),
            ("bass-boost", OppoEqPreset::BassBoost),
            ("natural-inspiration", OppoEqPreset::NaturalInspiration),
            ("classic", OppoEqPreset::Classic),
            ("dynamic-bass", OppoEqPreset::DynamicBass),
            ("clear", OppoEqPreset::Clear),
            ("vibrant", OppoEqPreset::Vibrant),
            ("crisp-highs", OppoEqPreset::CrispHighs),
            ("dynaudio-original", OppoEqPreset::DynaudioOriginal),
            ("dynaudio-high-res", OppoEqPreset::DynaudioHighRes),
            ("default", OppoEqPreset::Default),
            ("dynaudio-simple-clear", OppoEqPreset::DynaudioSimpleClear),
            ("dynaudio-warm-soft", OppoEqPreset::DynaudioWarmSoft),
            ("gentle", OppoEqPreset::Gentle),
            ("reno-dawn", OppoEqPreset::RenoDawn),
            ("reno-sunrise-glow", OppoEqPreset::RenoSunriseGlow),
            ("reno-purple-galaxy", OppoEqPreset::RenoPurpleGalaxy),
            ("galactic-monologue", OppoEqPreset::GalacticMonologue),
        ];
        let error = preset_arg("loud").unwrap_err();
        let cli = crate::args::Cli::command();
        let help = cli
            .find_subcommand("set")
            .and_then(|s| s.find_subcommand("oppo"))
            .and_then(|s| s.find_subcommand("eq-preset"))
            .and_then(|c| c.get_arguments().find(|a| a.get_id() == "preset"))
            .and_then(|a| a.get_help())
            .map_or_else(String::new, ToString::to_string);
        for (name, preset) in names {
            assert_eq!(preset_arg(name), Ok(preset));
            assert!(error.contains(name) && help.contains(name), "{name}");
        }
        assert_eq!(preset_arg("4"), Ok(OppoEqPreset::Unknown(4)));
    }

    // Each subcommand's help is its own: find is not described as a gesture, and gesture keeps its
    // text (the wording is this file's doc comments).
    #[test]
    fn find_and_gesture_have_their_own_help() {
        use clap::CommandFactory as _;
        let cli = crate::args::Cli::command();
        let oppo = cli
            .find_subcommand("set")
            .and_then(|s| s.find_subcommand("oppo"))
            .unwrap();
        let about = |name: &str| {
            oppo.find_subcommand(name)
                .and_then(|c| c.get_about())
                .map_or_else(String::new, ToString::to_string)
        };
        assert!(
            about("find").starts_with("Find my earbuds"),
            "{}",
            about("find")
        );
        assert!(
            about("gesture").starts_with("What one gesture"),
            "{}",
            about("gesture")
        );
    }

    #[test]
    fn noise_words_map_to_modes() {
        assert_eq!(
            NoiseArg::Anc.mode(),
            NoiseMode::NoiseCancelling { level: None }
        );
        assert_eq!(
            NoiseArg::AncHigh.mode(),
            NoiseMode::NoiseCancelling {
                level: Some(AncLevel::High)
            }
        );
    }
}
