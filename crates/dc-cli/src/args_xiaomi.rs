//! `dcx set <device> xiaomi …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::xiaomi::{EqPreset, GestureAction, GestureKind, Side, XiaomiSetting};

use crate::args::OnOff;

/// A Xiaomi or Redmi setting to change (Redmi Buds 6 Play only; other models are read only).
#[derive(Debug, Subcommand)]
pub(crate) enum XiaomiChange {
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
    /// What a touch gesture does on one earbud; the other earbud keeps its own.
    Gesture {
        /// The gesture.
        gesture: GestureArg,
        /// The earbud.
        side: SideArg,
        /// The action. `none` only for the taps: the sources disagree on it for touch and hold.
        action: ActionArg,
    },
}

/// An equalizer preset on the command line: the five of the Redmi Buds 6 Play.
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
}

impl XiaomiChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Xiaomi(match self {
            Self::Eq { preset } => XiaomiSetting::EqPreset(match preset {
                PresetArg::Standard => EqPreset::Standard,
                PresetArg::Voice => EqPreset::Voice,
                PresetArg::Bass => EqPreset::Bass,
                PresetArg::Treble => EqPreset::Treble,
                PresetArg::BoostVolume => EqPreset::BoostVolume,
            }),
            Self::LowLatency { state } => XiaomiSetting::LowLatency(state.is_on()),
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
                },
            },
        })
    }
}
