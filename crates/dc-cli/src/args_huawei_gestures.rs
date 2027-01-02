//! The gestures of `dcx set <device> huawei gesture …`.

use clap::ValueEnum;
use dc_api::huawei::{GestureAction, Slot};

/// A gesture. Each model has only some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Gesture {
    /// A double tap, one setting for both earbuds.
    DoubleTap,
    /// A double tap on the left earbud.
    DoubleTapLeft,
    /// A double tap on the right earbud.
    DoubleTapRight,
    /// A triple tap on the left earbud.
    TripleTapLeft,
    /// A triple tap on the right earbud.
    TripleTapRight,
    /// Press and hold, one setting.
    PressAndHold,
    /// Press and hold on the left earbud.
    PressAndHoldLeft,
    /// Press and hold on the right earbud.
    PressAndHoldRight,
    /// The noise modes press and hold steps through, one setting.
    PressAndHoldModes,
    /// Press and hold that is a choice of noise modes, one setting (FreeBuds 3i).
    PressAndHoldCycle,
    /// The noise modes press and hold on the left earbud steps through.
    PressAndHoldModesLeft,
    /// The noise modes press and hold on the right earbud steps through.
    PressAndHoldModesRight,
    /// A swipe, one setting for both earbuds.
    Swipe,
    /// A swipe on the left earbud.
    SwipeLeft,
    /// A swipe on the right earbud.
    SwipeRight,
    /// One pinch.
    PinchOnce,
    /// Two pinches.
    PinchTwice,
    /// Three pinches.
    PinchThreeTimes,
    /// Pinch and hold on the left earbud.
    PinchHoldLeft,
    /// Pinch and hold on the right earbud.
    PinchHoldRight,
}

/// What a gesture does. Each takes only what the earbuds offer for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Does {
    /// Play or pause.
    PlayPause,
    /// The next track.
    NextTrack,
    /// The previous track.
    PreviousTrack,
    /// The voice assistant.
    VoiceAssistant,
    /// Steps through the noise control modes.
    NoiseControl,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// Game mode on or off.
    GameMode,
    /// The volume, for a swipe.
    Volume,
    /// The next or previous track, for a swipe.
    Track,
    /// Modes: noise cancelling, awareness and off.
    AllModes,
    /// Modes: noise cancelling and awareness.
    NoiseCancellingAwareness,
    /// Modes: noise cancelling and off.
    NoiseCancellingOff,
    /// Modes: awareness and off.
    OffAwareness,
    /// Nothing.
    None,
}

impl Gesture {
    /// The setting it is.
    pub(crate) const fn slot(self) -> Slot {
        match self {
            Self::DoubleTap => Slot::DoubleTap,
            Self::DoubleTapLeft => Slot::DoubleTapLeft,
            Self::DoubleTapRight => Slot::DoubleTapRight,
            Self::TripleTapLeft => Slot::TripleTapLeft,
            Self::TripleTapRight => Slot::TripleTapRight,
            Self::PressAndHold => Slot::Hold,
            Self::PressAndHoldCycle => Slot::HoldCycle,
            Self::PressAndHoldLeft => Slot::HoldLeft,
            Self::PressAndHoldRight => Slot::HoldRight,
            Self::PressAndHoldModes => Slot::Steps,
            Self::PressAndHoldModesLeft => Slot::StepsLeft,
            Self::PressAndHoldModesRight => Slot::StepsRight,
            Self::Swipe => Slot::Swipe,
            Self::SwipeLeft => Slot::SwipeLeft,
            Self::SwipeRight => Slot::SwipeRight,
            Self::PinchOnce => Slot::PinchOnce,
            Self::PinchTwice => Slot::PinchTwice,
            Self::PinchThreeTimes => Slot::PinchThreeTimes,
            Self::PinchHoldLeft => Slot::PinchHoldLeft,
            Self::PinchHoldRight => Slot::PinchHoldRight,
        }
    }
}

impl Does {
    /// The action it is.
    pub(crate) const fn action(self) -> GestureAction {
        match self {
            Self::PlayPause => GestureAction::PlayPause,
            Self::NextTrack => GestureAction::Next,
            Self::PreviousTrack => GestureAction::Previous,
            Self::VoiceAssistant => GestureAction::Assistant,
            Self::NoiseControl => GestureAction::NoiseControl,
            Self::VolumeUp => GestureAction::VolumeUp,
            Self::VolumeDown => GestureAction::VolumeDown,
            Self::GameMode => GestureAction::GameMode,
            Self::Volume => GestureAction::Volume,
            Self::Track => GestureAction::Track,
            Self::AllModes => GestureAction::AllModes,
            Self::NoiseCancellingAwareness => GestureAction::CancellingAwareness,
            Self::NoiseCancellingOff => GestureAction::CancellingOff,
            Self::OffAwareness => GestureAction::OffAwareness,
            Self::None => GestureAction::Nothing,
        }
    }
}
