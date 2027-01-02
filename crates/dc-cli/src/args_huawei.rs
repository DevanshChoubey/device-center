//! `dcx set <device> huawei …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::huawei::{
    AwarenessTime, CancellingLevel, EqPreset, HoldAction, HoldModes, HuaweiSetting, NoiseMode,
    Side, TapAction,
};

use crate::args::OnOff;
use crate::args_huawei_gestures::{Does, Gesture};

/// A Huawei or Honor setting to change. A model that does not take it says so.
#[derive(Debug, Subcommand)]
pub(crate) enum HuaweiChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The noise cancelling level, while noise cancelling is on.
    CancellingLevel {
        /// The level.
        level: Level,
    },
    /// The touch controls of the FreeBuds Studio: on, or locked.
    TouchControls {
        /// On, or off to lock them.
        state: OnOff,
    },
    /// Wearing detection: the earbuds pause the music when you take one out.
    WearDetection {
        /// On or off.
        state: OnOff,
    },
    /// Low latency.
    LowLatency {
        /// On or off.
        state: OnOff,
    },
    /// The equalizer preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// AI awareness: the earbuds go to awareness while you speak (HONOR Earbuds 3 Pro).
    AiAwareness {
        /// On or off.
        state: OnOff,
    },
    /// After how many seconds without speech AI awareness goes back (HONOR Earbuds 3 Pro).
    AiAwarenessTime {
        /// The seconds.
        #[arg(value_enum)]
        seconds: Seconds,
    },
    /// The double tap of one earbud (HONOR Earbuds 3 Pro).
    DoubleTap {
        /// The earbud.
        side: Ear,
        /// What the double tap does.
        action: Tap,
    },
    /// What press and hold does, on both earbuds alike (HONOR Earbuds 3 Pro).
    PressAndHold {
        /// What it does.
        action: HoldDoes,
    },
    /// The noise control modes press and hold steps through (HONOR Earbuds 3 Pro).
    PressAndHoldModes {
        /// The modes.
        modes: Modes,
    },
    /// What a tap, press and hold, swipe or pinch does (Huawei). `dcx status` shows those your earbuds have.
    Gesture {
        /// The gesture.
        gesture: Gesture,
        /// What it does.
        action: Does,
    },
}

/// Seconds until AI awareness goes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Seconds {
    /// 5 seconds.
    #[value(name = "5")]
    Five,
    /// 10 seconds.
    #[value(name = "10")]
    Ten,
    /// 30 seconds.
    #[value(name = "30")]
    Thirty,
}

/// An earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Ear {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// What a double tap does. The earbuds take only those they list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Tap {
    /// Play or pause.
    PlayPause,
    /// The next track.
    NextTrack,
    /// The previous track.
    PreviousTrack,
    /// The voice assistant.
    VoiceAssistant,
    /// Nothing.
    None,
}

/// What press and hold does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum HoldDoes {
    /// Steps through the noise control modes.
    NoiseControl,
    /// Nothing.
    None,
}

/// The modes press and hold steps through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Modes {
    /// Noise cancelling, awareness and off.
    All,
    /// Noise cancelling and awareness.
    NoiseCancellingAwareness,
    /// Noise cancelling and off.
    NoiseCancellingOff,
    /// Off and awareness.
    OffAwareness,
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling.
    NoiseCancelling,
    /// Awareness.
    Awareness,
    /// No noise control.
    Off,
}

/// A noise cancelling level. Each model takes only those it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Level {
    /// The earbuds choose.
    Dynamic,
    /// The earbuds choose (HONOR).
    Intelligent,
    /// Light.
    Cozy,
    /// Balanced.
    General,
    /// Balanced (HONOR).
    Moderate,
    /// Deep.
    Ultra,
}

/// An equalizer preset. Each model takes only those it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// The default sound.
    Default,
    /// More bass.
    Bass,
    /// More treble.
    Treble,
    /// Voices.
    Voice,
    /// Sport.
    Sport,
    /// Films.
    Movie,
    /// Games.
    Game,
    /// Podcasts.
    Podcast,
    /// The earbuds choose.
    Adaptive,
}

impl HuaweiChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Huawei(match self {
            Self::NoiseControl { mode } => HuaweiSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Awareness => NoiseMode::Awareness,
                Mode::Off => NoiseMode::Off,
            }),
            Self::CancellingLevel { level } => HuaweiSetting::CancellingLevel(match level {
                Level::Dynamic => CancellingLevel::Dynamic,
                Level::Cozy => CancellingLevel::Cozy,
                Level::General => CancellingLevel::General,
                Level::Intelligent => CancellingLevel::Intelligent,
                Level::Moderate => CancellingLevel::Moderate,
                Level::Ultra => CancellingLevel::Ultra,
            }),
            Self::TouchControls { state } => HuaweiSetting::TouchControls(state.is_on()),
            Self::WearDetection { state } => HuaweiSetting::WearDetection(state.is_on()),
            Self::LowLatency { state } => HuaweiSetting::LowLatency(state.is_on()),
            Self::Equalizer { preset } => HuaweiSetting::Equalizer(match preset {
                Preset::Default => EqPreset::Default,
                Preset::Bass => EqPreset::Bass,
                Preset::Treble => EqPreset::Treble,
                Preset::Voice => EqPreset::Voice,
                Preset::Sport => EqPreset::Sport,
                Preset::Movie => EqPreset::Movie,
                Preset::Game => EqPreset::Game,
                Preset::Podcast => EqPreset::Podcast,
                Preset::Adaptive => EqPreset::Adaptive,
            }),
            Self::AiAwareness { state } => HuaweiSetting::AiAwareness(state.is_on()),
            Self::AiAwarenessTime { seconds } => HuaweiSetting::AwarenessTime(match seconds {
                Seconds::Five => AwarenessTime::Seconds5,
                Seconds::Ten => AwarenessTime::Seconds10,
                Seconds::Thirty => AwarenessTime::Seconds30,
            }),
            Self::DoubleTap { side, action } => HuaweiSetting::DoubleTap(
                match side {
                    Ear::Left => Side::Left,
                    Ear::Right => Side::Right,
                },
                match action {
                    Tap::PlayPause => TapAction::PlayPause,
                    Tap::NextTrack => TapAction::Next,
                    Tap::PreviousTrack => TapAction::Previous,
                    Tap::VoiceAssistant => TapAction::Assistant,
                    Tap::None => TapAction::Nothing,
                },
            ),
            Self::PressAndHold { action } => HuaweiSetting::Hold(match action {
                HoldDoes::NoiseControl => HoldAction::NoiseControl,
                HoldDoes::None => HoldAction::Nothing,
            }),
            Self::PressAndHoldModes { modes } => HuaweiSetting::HoldModes(match modes {
                Modes::All => HoldModes::All,
                Modes::NoiseCancellingAwareness => HoldModes::CancellingAwareness,
                Modes::NoiseCancellingOff => HoldModes::CancellingOff,
                Modes::OffAwareness => HoldModes::OffAwareness,
            }),
            Self::Gesture { gesture, action } => {
                HuaweiSetting::Gesture(gesture.slot(), action.action())
            }
        })
    }
}
