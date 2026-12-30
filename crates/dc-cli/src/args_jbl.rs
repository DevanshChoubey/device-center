//! `dcx set <device> jbl …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::jbl::{
    BALANCE, Equalizer, JblSetting, LEVELS, NoiseMode, PowerOff, SpatialSound, TouchSet, VoiceAware,
};

use crate::args::OnOff;

/// A JBL setting to change. Which of them a model takes is dc-api's answer.
#[derive(Debug, Subcommand)]
pub(crate) enum JblChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The noise cancelling level.
    NoiseCancellingLevel {
        /// 1 (weakest) to 7.
        #[arg(value_parser = clap::value_parser!(u8).range(i64::from(LEVELS.0)..=i64::from(LEVELS.1)))]
        level: u8,
    },
    /// The equalizer preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// Spatial sound.
    SpatialSound {
        /// Off, or what it is tuned for.
        sound: Sound,
    },
    /// The equalizer for low volumes.
    LowVolumeEqualizer {
        /// On or off.
        state: OnOff,
    },
    /// Spoken prompts; off leaves tones.
    VoicePrompts {
        /// On or off.
        state: OnOff,
    },
    /// How much of your own voice you hear in a call.
    VoiceAware {
        /// Off, or how much.
        level: Voice,
    },
    /// The balance between left and right.
    Balance {
        /// -15 (left) to 15 (right); 0 is the middle.
        #[arg(allow_hyphen_values = true, value_parser = clap::value_parser!(i8).range(i64::from(BALANCE.0)..=i64::from(BALANCE.1)))]
        steps: i8,
    },
    /// When it turns itself off.
    AutoPowerOff {
        /// Never, or after how many minutes.
        time: Time,
    },
    /// Noise cancelling that adapts by itself.
    AdaptiveNoiseCancelling {
        /// On or off.
        state: OnOff,
    },
    /// Noise cancelling that makes up for how the device sits.
    AutoCompensation {
        /// On or off.
        state: OnOff,
    },
    /// Pause when it is taken off, and play again when it is put on.
    PauseWhenTakenOff {
        /// On or off.
        state: OnOff,
    },
    /// What the touch controls of an earbud are for.
    Touch {
        /// Which earbud.
        side: Side,
        /// What for.
        set: Touch,
    },
}

/// An earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Side {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// What the touch controls of an earbud are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Touch {
    /// Play or pause, next and previous track, voice assistant.
    Playback,
    /// The next noise control mode, `TalkThru`, voice assistant.
    NoiseControl,
    /// Louder, quieter, voice assistant.
    Volume,
    /// Nothing.
    Nothing,
}

/// A value of `VoiceAware`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Voice {
    /// Off.
    Off,
    /// A little.
    Low,
    /// More.
    Medium,
    /// The most.
    High,
}

/// A time the headphones take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Time {
    /// Never.
    Never,
    /// After 30 minutes.
    #[value(name = "30")]
    HalfHour,
    /// After 60 minutes.
    #[value(name = "60")]
    Hour,
    /// After 120 minutes.
    #[value(name = "120")]
    TwoHours,
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling.
    NoiseCancelling,
    /// Ambient Aware: surrounding sound is let in.
    AmbientAware,
    /// `TalkThru`: voices are let in and the music is lowered.
    #[value(name = "talkthru")]
    TalkThru,
    /// None of them.
    Off,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// Jazz.
    Jazz,
    /// Vocal.
    Vocal,
    /// Bass.
    Bass,
    /// Club.
    Club,
    /// Studio.
    Studio,
    /// Extreme bass.
    ExtremeBass,
}

/// What spatial sound is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Sound {
    /// Off.
    Off,
    /// For music.
    Music,
    /// For films.
    Movie,
    /// For games.
    Game,
}

impl JblChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Jbl(match self {
            Self::NoiseControl { mode } => JblSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::AmbientAware => NoiseMode::AmbientAware,
                Mode::TalkThru => NoiseMode::TalkThru,
                Mode::Off => NoiseMode::Off,
            }),
            Self::NoiseCancellingLevel { level } => JblSetting::NoiseCancellingLevel(*level),
            Self::Equalizer { preset } => JblSetting::Equalizer(match preset {
                Preset::Jazz => Equalizer::Jazz,
                Preset::Vocal => Equalizer::Vocal,
                Preset::Bass => Equalizer::Bass,
                Preset::Club => Equalizer::Club,
                Preset::Studio => Equalizer::Studio,
                Preset::ExtremeBass => Equalizer::ExtremeBass,
            }),
            Self::SpatialSound { sound } => JblSetting::SpatialSound(match sound {
                Sound::Off => SpatialSound::Off,
                Sound::Music => SpatialSound::Music,
                Sound::Movie => SpatialSound::Movie,
                Sound::Game => SpatialSound::Game,
            }),
            Self::LowVolumeEqualizer { state } => {
                JblSetting::LowVolumeEqualizer(matches!(state, OnOff::On))
            }
            Self::VoicePrompts { state } => JblSetting::VoicePrompts(matches!(state, OnOff::On)),
            Self::VoiceAware { level } => JblSetting::VoiceAware(match level {
                Voice::Off => VoiceAware::Off,
                Voice::Low => VoiceAware::Low,
                Voice::Medium => VoiceAware::Mid,
                Voice::High => VoiceAware::High,
            }),
            Self::Balance { steps } => JblSetting::Balance(*steps),
            Self::AutoPowerOff { time } => JblSetting::PowerOff(match time {
                Time::Never => PowerOff::Never,
                Time::HalfHour => PowerOff::After(30),
                Time::Hour => PowerOff::After(60),
                Time::TwoHours => PowerOff::After(120),
            }),
            Self::AdaptiveNoiseCancelling { state } => {
                JblSetting::AdaptiveNoiseCancelling(matches!(state, OnOff::On))
            }
            Self::AutoCompensation { state } => {
                JblSetting::AutoCompensation(matches!(state, OnOff::On))
            }
            Self::PauseWhenTakenOff { state } => JblSetting::AutoPlay(matches!(state, OnOff::On)),
            Self::Touch { side, set } => {
                let set = match set {
                    Touch::Playback => TouchSet::Playback,
                    Touch::NoiseControl => TouchSet::NoiseControl,
                    Touch::Volume => TouchSet::Volume,
                    Touch::Nothing => TouchSet::Nothing,
                };
                match side {
                    Side::Left => JblSetting::LeftTouch(set),
                    Side::Right => JblSetting::RightTouch(set),
                }
            }
        })
    }
}
