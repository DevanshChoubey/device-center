//! `dcx set <device> soundcore …`: the Anker Soundcore settings, and how they become dc-api
//! settings. They are nested under `soundcore` so that no brand's setting names share the flat
//! `dcx set` namespace. The volume limiter, LDAC and the host list are shown, never set (owner
//! ruling), so there is no command for them.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::soundcore::{
    AmbientMode, CycleSet, EqPreset, Flag, GestureAction, Immersive, NcMode, Press, Side,
    SoundcoreAutoPowerOff, SoundcoreSetting, TransparencyMode, TransportMode,
};

use crate::args::OnOff;

/// A Soundcore setting to change.
///
/// What a model accepts (the level range, the equalizer range, the power off times, which of the
/// gestures and switches exist) is checked by the device API, which refuses a value the model
/// does not take before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum SoundcoreChange {
    /// Noise control: noise-cancelling, transparency or normal.
    NoiseMode {
        /// The mode.
        mode: AmbientArg,
    },
    /// How noise cancelling is driven: manual, adaptive, transportation or multi-scene.
    AncType {
        /// The type.
        kind: NcArg,
    },
    /// The manual noise-cancelling level, from 1 to 5. Models with another range only show theirs.
    AncLevel {
        /// The level.
        level: u8,
    },
    /// The way of travelling or the kind of place that noise cancelling is tuned for.
    Transport {
        /// The way.
        way: TransportArg,
    },
    /// The transparency flavour: fully or vocal.
    Transparency {
        /// The flavour.
        kind: TransparencyArg,
    },
    /// Wind noise reduction on or off.
    WindNoise {
        /// On or off.
        state: OnOff,
    },
    /// Environment detection on or off.
    EnvironmentDetection {
        /// On or off.
        state: OnOff,
    },
    /// Select an equalizer preset (turns the hearing profile off).
    EqPreset {
        /// The preset.
        preset: PresetArg,
    },
    /// Set the eight custom equalizer bands in dB (turns the hearing profile off), for example 3,2,1,0,-1,-2,-3,6.
    EqCustom {
        /// Eight gains in whole dB; the range is the model's.
        #[arg(
            num_args = 1..=8,
            required = true,
            allow_negative_numbers = true,
            value_delimiter = ','
        )]
        bands: Vec<i8>,
    },
    /// What a touch gesture does.
    Gesture {
        /// The press.
        press: PressArg,
        /// The earbud.
        side: SideArg,
        /// What it does.
        action: ActionArg,
    },
    /// The modes the noise control gesture cycles through (at least two): a comma-separated
    /// list of noise-cancelling, transparency and normal.
    NoiseCycle {
        /// The modes.
        #[arg(required = true, value_delimiter = ',')]
        modes: Vec<CycleArg>,
    },
    /// Sound leak compensation on or off.
    SoundLeakCompensation {
        /// On or off.
        state: OnOff,
    },
    /// Gaming mode on or off.
    GamingMode {
        /// On or off.
        state: OnOff,
    },
    /// Touch tone on or off.
    TouchTone {
        /// On or off.
        state: OnOff,
    },
    /// Surround sound on or off.
    SurroundSound {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback when an earbud is taken out, on or off.
    AutoPlayPause {
        /// On or off.
        state: OnOff,
    },
    /// Wearing tone on or off.
    WearingTone {
        /// On or off.
        state: OnOff,
    },
    /// Touch lock on or off.
    TouchLock {
        /// On or off.
        state: OnOff,
    },
    /// Low battery prompt on or off.
    LowBatteryPrompt {
        /// On or off.
        state: OnOff,
    },
    /// The immersive experience: off, game or movie (P40i).
    Immersive {
        /// Which.
        mode: ImmersiveArg,
    },
    /// Automatic power off: off, or after a time such as 10m, 30m or 1h.
    AutoPowerOff {
        /// When to power off.
        #[arg(value_parser = parse_power_off)]
        when: SoundcoreAutoPowerOff,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AmbientArg {
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
    /// Normal.
    Normal,
}

impl AmbientArg {
    fn mode(self) -> AmbientMode {
        match self {
            Self::NoiseCancelling => AmbientMode::NoiseCancelling,
            Self::Transparency => AmbientMode::Transparency,
            Self::Normal => AmbientMode::Normal,
        }
    }
}

/// A noise-cancelling type on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NcArg {
    /// A level you pick.
    Manual,
    /// Adapts to the surroundings.
    Adaptive,
    /// Tuned for a way of travelling.
    Transportation,
    /// Tuned for a kind of place.
    MultiScene,
}

impl NcArg {
    fn mode(self) -> NcMode {
        match self {
            Self::Manual => NcMode::Manual,
            Self::Adaptive => NcMode::Adaptive,
            Self::Transportation => NcMode::Transportation,
            Self::MultiScene => NcMode::MultiScene,
        }
    }
}

/// A way of travelling on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TransportArg {
    /// Plane.
    Plane,
    /// Train.
    Train,
    /// Bus.
    Bus,
    /// Car.
    Car,
    /// Public transport.
    PublicTransport,
    /// Outdoors.
    Outdoor,
    /// Indoors.
    Indoor,
}

impl TransportArg {
    fn mode(self) -> TransportMode {
        match self {
            Self::Plane => TransportMode::Plane,
            Self::Train => TransportMode::Train,
            Self::Bus => TransportMode::Bus,
            Self::Car => TransportMode::Car,
            Self::PublicTransport => TransportMode::Transport,
            Self::Outdoor => TransportMode::Outdoor,
            Self::Indoor => TransportMode::Indoor,
        }
    }
}

/// A transparency flavour on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TransparencyArg {
    /// Everything.
    Fully,
    /// Voices.
    Vocal,
}

impl TransparencyArg {
    fn mode(self) -> TransparencyMode {
        match self {
            Self::Fully => TransparencyMode::Fully,
            Self::Vocal => TransparencyMode::Vocal,
        }
    }
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum PresetArg {
    /// Soundcore Signature.
    SoundcoreSignature,
    /// Acoustic.
    Acoustic,
    /// Bass Booster.
    BassBooster,
    /// Bass Reducer.
    BassReducer,
    /// Classical.
    Classical,
    /// Podcast.
    Podcast,
    /// Dance.
    Dance,
    /// Deep.
    Deep,
    /// Electronic.
    Electronic,
    /// Flat.
    Flat,
    /// Hip-Hop.
    HipHop,
    /// Jazz.
    Jazz,
    /// Latin.
    Latin,
    /// Lounge.
    Lounge,
    /// Piano.
    Piano,
    /// Pop.
    Pop,
    /// R&B.
    #[value(name = "rnb")]
    RnB,
    /// Rock.
    Rock,
    /// Small Speakers.
    SmallSpeakers,
    /// Spoken Word.
    SpokenWord,
    /// Treble Booster.
    TrebleBooster,
    /// Treble Reducer.
    TrebleReducer,
}

impl PresetArg {
    fn preset(self) -> EqPreset {
        match self {
            Self::SoundcoreSignature => EqPreset::SoundcoreSignature,
            Self::Acoustic => EqPreset::Acoustic,
            Self::BassBooster => EqPreset::BassBooster,
            Self::BassReducer => EqPreset::BassReducer,
            Self::Classical => EqPreset::Classical,
            Self::Podcast => EqPreset::Podcast,
            Self::Dance => EqPreset::Dance,
            Self::Deep => EqPreset::Deep,
            Self::Electronic => EqPreset::Electronic,
            Self::Flat => EqPreset::Flat,
            Self::HipHop => EqPreset::HipHop,
            Self::Jazz => EqPreset::Jazz,
            Self::Latin => EqPreset::Latin,
            Self::Lounge => EqPreset::Lounge,
            Self::Piano => EqPreset::Piano,
            Self::Pop => EqPreset::Pop,
            Self::RnB => EqPreset::RnB,
            Self::Rock => EqPreset::Rock,
            Self::SmallSpeakers => EqPreset::SmallSpeakers,
            Self::SpokenWord => EqPreset::SpokenWord,
            Self::TrebleBooster => EqPreset::TrebleBooster,
            Self::TrebleReducer => EqPreset::TrebleReducer,
        }
    }
}

/// A press on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PressArg {
    /// One tap.
    Single,
    /// Two taps.
    Double,
    /// Touch and hold.
    Long,
    /// Three taps.
    Triple,
}

impl PressArg {
    fn press(self) -> Press {
        match self {
            Self::Single => Press::Single,
            Self::Double => Press::Double,
            Self::Long => Press::Long,
            Self::Triple => Press::Triple,
        }
    }
}

/// An earbud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left earbud.
    Left,
    /// The right earbud.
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

/// What a gesture does, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ActionArg {
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Previous track.
    Previous,
    /// Next track.
    Next,
    /// Cycle the noise control mode.
    NoiseControl,
    /// The voice assistant.
    VoiceAssistant,
    /// Play or pause.
    PlayPause,
    /// Nothing.
    None,
}

impl ActionArg {
    fn action(self) -> GestureAction {
        match self {
            Self::VolumeUp => GestureAction::VolumeUp,
            Self::VolumeDown => GestureAction::VolumeDown,
            Self::Previous => GestureAction::Previous,
            Self::Next => GestureAction::Next,
            Self::NoiseControl => GestureAction::NoiseControl,
            Self::VoiceAssistant => GestureAction::VoiceAssistant,
            Self::PlayPause => GestureAction::PlayPause,
            Self::None => GestureAction::NoAction,
        }
    }
}

/// A mode in a noise cycle on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CycleArg {
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
    /// Normal.
    Normal,
}

/// The set of modes a list names. A mode named twice is the same as once.
fn cycle(modes: &[CycleArg]) -> CycleSet {
    CycleSet {
        noise_cancelling: modes.contains(&CycleArg::NoiseCancelling),
        transparency: modes.contains(&CycleArg::Transparency),
        normal: modes.contains(&CycleArg::Normal),
    }
}

/// `off`, or a time: `10m` minutes or `1h` hours. Which times a model has is the device API's
/// to say.
/// An immersive experience.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum ImmersiveArg {
    /// None.
    Off,
    /// Game mode.
    Game,
    /// Movie mode.
    Movie,
}

fn parse_power_off(text: &str) -> Result<SoundcoreAutoPowerOff, String> {
    if text.eq_ignore_ascii_case("off") {
        return Ok(SoundcoreAutoPowerOff::Off);
    }
    let bad = || format!("`{text}` is not off or a time such as 10m or 1h");
    let (digits, per_unit) = if let Some(d) = text.strip_suffix('m') {
        (d, 1_u16)
    } else if let Some(d) = text.strip_suffix('h') {
        (d, 60_u16)
    } else {
        return Err(bad());
    };
    let count: u16 = digits.parse().map_err(|_| bad())?;
    count
        .checked_mul(per_unit)
        .filter(|minutes| *minutes > 0)
        .map(SoundcoreAutoPowerOff::Minutes)
        .ok_or_else(bad)
}

impl SoundcoreChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Result<Setting, String> {
        let flag = |flag: Flag, state: &OnOff| SoundcoreSetting::Flag(flag, state.is_on());
        let soundcore = match self {
            Self::NoiseMode { mode } => SoundcoreSetting::Ambient(mode.mode()),
            Self::AncType { kind } => SoundcoreSetting::NcMode(kind.mode()),
            Self::AncLevel { level } => SoundcoreSetting::ManualLevel(*level),
            Self::Transport { way } => SoundcoreSetting::Transport(way.mode()),
            Self::Transparency { kind } => SoundcoreSetting::Transparency(kind.mode()),
            Self::WindNoise { state } => SoundcoreSetting::WindNoise(state.is_on()),
            Self::EnvironmentDetection { state } => {
                SoundcoreSetting::EnvironmentDetection(state.is_on())
            }
            Self::EqPreset { preset } => SoundcoreSetting::EqPreset(preset.preset()),
            Self::EqCustom { bands } => <[i8; 8]>::try_from(bands.as_slice())
                .map(SoundcoreSetting::EqCustom)
                .map_err(|_| "eq-custom takes exactly eight values".to_owned())?,
            Self::Gesture {
                press,
                side,
                action,
            } => SoundcoreSetting::Gesture {
                button: dc_api::soundcore::Button {
                    press: press.press(),
                    side: side.side(),
                },
                action: action.action(),
            },
            Self::NoiseCycle { modes } => SoundcoreSetting::NoiseCycle(cycle(modes)),
            Self::SoundLeakCompensation { state } => flag(Flag::SoundLeakCompensation, state),
            Self::GamingMode { state } => flag(Flag::GamingMode, state),
            Self::TouchTone { state } => flag(Flag::TouchTone, state),
            Self::SurroundSound { state } => flag(Flag::SurroundSound, state),
            Self::AutoPlayPause { state } => flag(Flag::AutoPlayPause, state),
            Self::WearingTone { state } => flag(Flag::WearingTone, state),
            Self::TouchLock { state } => flag(Flag::TouchLock, state),
            Self::LowBatteryPrompt { state } => flag(Flag::LowBatteryPrompt, state),
            Self::AutoPowerOff { when } => SoundcoreSetting::AutoPowerOff(*when),
            Self::Immersive { mode } => SoundcoreSetting::Immersive(match mode {
                ImmersiveArg::Off => Immersive::Off,
                ImmersiveArg::Game => Immersive::Game,
                ImmersiveArg::Movie => Immersive::Movie,
            }),
        };
        Ok(Setting::Soundcore(soundcore))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Debug, Parser)]
    struct Words {
        #[command(subcommand)]
        change: SoundcoreChange,
    }

    #[test]
    fn power_off_times_parse() {
        assert_eq!(parse_power_off("off"), Ok(SoundcoreAutoPowerOff::Off));
        assert_eq!(
            parse_power_off("10m"),
            Ok(SoundcoreAutoPowerOff::Minutes(10))
        );
        assert_eq!(
            parse_power_off("1h"),
            Ok(SoundcoreAutoPowerOff::Minutes(60))
        );
        for bad in ["", "10", "m", "0m", "-5m", "1.5h", "65536h", "on"] {
            assert!(parse_power_off(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cycle_names_each_mode_once() {
        let set = cycle(&[CycleArg::Normal, CycleArg::Normal, CycleArg::Transparency]);
        assert!(!set.noise_cancelling && set.transparency && set.normal);
    }

    // the words `docs/json.md` gives for these values, but for `transport`, which the command line spells out
    #[test]
    fn the_noise_cancelling_words_are_read() {
        let anc = Words::try_parse_from(["dcx", "anc-type", "multi-scene"]).unwrap();
        assert!(matches!(
            anc.change,
            SoundcoreChange::AncType {
                kind: NcArg::MultiScene
            }
        ));
        for (word, mode) in [
            ("public-transport", TransportMode::Transport),
            ("outdoor", TransportMode::Outdoor),
            ("indoor", TransportMode::Indoor),
        ] {
            let words = Words::try_parse_from(["dcx", "transport", word]).unwrap();
            let SoundcoreChange::Transport { way } = words.change else {
                panic!("{word}");
            };
            assert_eq!(way.mode(), mode, "{word}");
        }
    }
}
