//! `dcx set <device> xiaomi …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::xiaomi::{
    EqPreset, GestureAction, GestureKind, NoiseControl, NoiseLevel, Side, XiaomiSetting, model_of,
    strengths,
};
use dc_api::{DeviceSnapshot, Setting};

use crate::args::OnOff;

/// A Xiaomi or Redmi setting to change. A model that does not take it says so.
#[derive(Debug, Subcommand)]
pub(crate) enum XiaomiChange {
    /// Noise control. Noise cancelling may need both earbuds in your ears.
    Noise {
        /// The mode.
        mode: NoiseArg,
    },
    /// The equalizer preset.
    Eq {
        /// The preset.
        preset: PresetArg,
    },
    /// Low latency (game mode).
    LowLatency {
        /// On or off.
        state: OnOff,
    },
    /// How strong noise cancelling is, while it is on: light, balanced or deep, or a number from 1 (the lightest) on the models that
    /// count.
    NoiseLevel {
        /// The level.
        #[arg(value_parser = parse_level)]
        level: LevelArg,
    },
    /// Type of transparency, while transparency is on.
    TransparencyType {
        /// Regular, voices, or surroundings.
        kind: TransparencyArg,
    },
    /// Automatic noise cancelling: the earbuds set the level by the noise around you.
    AutoNoise {
        /// On or off.
        state: OnOff,
    },
    /// Auto answer: the earbuds answer calls without a press. The caller can hear you at once.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// What a touch gesture does on one earbud; the other earbud keeps its own.
    Gesture {
        /// The gesture.
        gesture: GestureArg,
        /// The earbud.
        side: SideArg,
        /// The action. Each gesture of a model takes only those it has.
        action: ActionArg,
    },
}

/// How strong noise cancelling is, on the command line. Each model takes only the levels it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelArg {
    /// One of the names.
    Named(NoiseLevel),
    /// A number, from 1.
    Step(u8),
}

fn parse_level(text: &str) -> Result<LevelArg, String> {
    match text {
        "light" => Ok(LevelArg::Named(NoiseLevel::Light)),
        "balanced" => Ok(LevelArg::Named(NoiseLevel::Balanced)),
        "deep" => Ok(LevelArg::Named(NoiseLevel::Deep)),
        other => match other.parse::<u8>() {
            Ok(step) if step > 0 => Ok(LevelArg::Step(step)),
            Ok(_) | Err(_) => Err("expected light, balanced, deep or a number from 1".to_owned()),
        },
    }
}

/// A type of transparency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TransparencyArg {
    /// Regular transparency.
    Regular,
    /// Enhance voices.
    Voices,
    /// Enhance surroundings.
    Surroundings,
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseArg {
    /// Off.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
}

/// An equalizer preset on the command line. Each model takes only those it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PresetArg {
    /// Standard.
    Standard,
    /// Voice.
    Voice,
    /// Bass.
    Bass,
    /// Treble.
    Treble,
    /// Boost volume.
    BoostVolume,
    /// The earbuds' own curve, as set in the Xiaomi app.
    Custom,
    /// Harman.
    Harman,
    /// Harman Master.
    HarmanMaster,
    /// Balanced.
    Balanced,
    /// Classic.
    Classic,
    /// Audiophile.
    Audiophile,
    /// Less bass.
    LessBass,
}

/// A touch gesture on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum GestureArg {
    /// Single tap.
    SingleTap,
    /// Double tap.
    DoubleTap,
    /// Triple tap.
    TripleTap,
    /// Touch and hold.
    TouchAndHold,
}

/// An earbud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// A gesture action on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ActionArg {
    /// Play or pause.
    PlayPause,
    /// Previous track.
    PreviousTrack,
    /// Next track.
    NextTrack,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Nothing.
    None,
    /// Start the voice assistant.
    VoiceAssistant,
    /// Go to the next noise control mode.
    NoiseControl,
}

impl XiaomiChange {
    /// The setting to send.
    pub(crate) fn setting(&self, s: &DeviceSnapshot) -> Setting {
        Setting::Xiaomi(match self {
            Self::Noise { mode } => XiaomiSetting::NoiseControl(match mode {
                NoiseArg::Off => NoiseControl::Off,
                NoiseArg::NoiseCancelling => NoiseControl::NoiseCancelling,
                NoiseArg::Transparency => NoiseControl::Transparency,
            }),
            Self::Eq { preset } => XiaomiSetting::EqPreset(match preset {
                PresetArg::Standard => EqPreset::Standard,
                PresetArg::Voice => EqPreset::Voice,
                PresetArg::Bass => EqPreset::Bass,
                PresetArg::Treble => EqPreset::Treble,
                PresetArg::BoostVolume => EqPreset::BoostVolume,
                PresetArg::Custom => EqPreset::Custom,
                PresetArg::Harman => EqPreset::Harman,
                PresetArg::HarmanMaster => EqPreset::HarmanMaster,
                PresetArg::Balanced => EqPreset::Balanced,
                PresetArg::Classic => EqPreset::Classic,
                PresetArg::Audiophile => EqPreset::Audiophile,
                PresetArg::LessBass => EqPreset::LessBass,
            }),
            Self::LowLatency { state } => XiaomiSetting::LowLatency(state.is_on()),
            Self::NoiseLevel { level } => XiaomiSetting::Strength(match level {
                LevelArg::Named(level) => *level,
                // Of how many is the model's; on a model that does not count, the device API refuses the number.
                LevelArg::Step(step) => {
                    let steps = model_of(s).map_or_default(strengths);
                    NoiseLevel::Step {
                        step: *step,
                        of: u8::try_from(steps.len()).unwrap_or(u8::MAX),
                    }
                }
            }),
            Self::TransparencyType { kind } => XiaomiSetting::Strength(match kind {
                TransparencyArg::Regular => NoiseLevel::Regular,
                TransparencyArg::Voices => NoiseLevel::Voices,
                TransparencyArg::Surroundings => NoiseLevel::Surroundings,
            }),
            Self::AutoNoise { state } => XiaomiSetting::AutoNoise(state.is_on()),
            Self::AutoAnswer { state } => XiaomiSetting::AutoAnswer(state.is_on()),
            Self::Gesture {
                gesture,
                side,
                action,
            } => XiaomiSetting::Gesture {
                kind: match gesture {
                    GestureArg::SingleTap => GestureKind::Single,
                    GestureArg::DoubleTap => GestureKind::Double,
                    GestureArg::TripleTap => GestureKind::Triple,
                    GestureArg::TouchAndHold => GestureKind::Hold,
                },
                side: match side {
                    SideArg::Left => Side::Left,
                    SideArg::Right => Side::Right,
                },
                action: match action {
                    ActionArg::PlayPause => GestureAction::PlayPause,
                    ActionArg::PreviousTrack => GestureAction::Previous,
                    ActionArg::NextTrack => GestureAction::Next,
                    ActionArg::VolumeUp => GestureAction::VolumeUp,
                    ActionArg::VolumeDown => GestureAction::VolumeDown,
                    ActionArg::None => GestureAction::NoAction,
                    ActionArg::VoiceAssistant => GestureAction::VoiceAssistant,
                    ActionArg::NoiseControl => GestureAction::NoiseControl,
                },
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_is_a_name_or_a_number_of_the_model() {
        for bad in ["", "0", "-1", "256", "strong"] {
            assert!(parse_level(bad).is_err(), "{bad}");
        }
        let change = |text| XiaomiChange::NoiseLevel {
            level: parse_level(text).unwrap(),
        };
        let mut s = DeviceSnapshot::not_connected(
            dc_core::DeviceId::from_bytes([1; 16]),
            None,
            Some("Redmi Buds 6 Pro"),
            None,
        );
        let step = NoiseLevel::Step { step: 12, of: 20 };
        assert_eq!(
            change("12").setting(&s),
            Setting::Xiaomi(XiaomiSetting::Strength(step))
        );
        s.model = Some("Redmi Buds 5");
        assert_eq!(
            change("deep").setting(&s),
            Setting::Xiaomi(XiaomiSetting::Strength(NoiseLevel::Deep))
        );
    }
}
