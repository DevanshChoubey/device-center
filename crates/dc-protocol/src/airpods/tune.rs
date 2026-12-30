// The setting numbers and values are facts from steam3d/MagicPodsCore (GPL-3.0),
// librepods-org/librepods (GPL-3.0) and d4rken-org/capod (GPL-3.0); the entries of `guard.rs` and
// `docs/airpods-id-audit.md` name the lines. The code is ours.

//! The settings the earbuds report when the accessory link opens, and not when they change.

use serde::{Deserialize, Serialize};

use super::messages::Raw;

/// One of those settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TuneKind {
    /// Lowers what is playing when the wearer talks.
    ConversationalAwareness,
    /// Noise cancelling stays on with one earbud in.
    OneBudNoiseCancelling,
    /// How quickly the presses of a stem or button have to follow each other.
    PressSpeed,
    /// The volume follows the surroundings.
    PersonalizedVolume,
    /// Swiping the stem changes the volume.
    VolumeSwipe,
    /// How long to wait between two swipes.
    VolumeSwipeLength,
}

impl TuneKind {
    /// Every one of them, in the order to show them.
    pub const ALL: [Self; 6] = [
        Self::ConversationalAwareness,
        Self::OneBudNoiseCancelling,
        Self::PressSpeed,
        Self::PersonalizedVolume,
        Self::VolumeSwipe,
        Self::VolumeSwipeLength,
    ];

    /// Its setting number on the wire.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Self::ConversationalAwareness => 0x28,
            Self::OneBudNoiseCancelling => 0x1B,
            Self::PressSpeed => 0x17,
            Self::PersonalizedVolume => 0x26,
            Self::VolumeSwipe => 0x25,
            Self::VolumeSwipeLength => 0x23,
        }
    }

    /// The setting of this number, if it is one of them.
    #[must_use]
    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// The time to wait between two swipes of the stem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwipeLength {
    /// The default.
    Default,
    /// Longer.
    Longer,
    /// Longest.
    Longest,
}

/// How quickly presses have to follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PressSpeed {
    /// The default.
    Default,
    /// Slower.
    Slower,
    /// Slowest.
    Slowest,
}

/// One of the settings with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tune {
    /// Conversational awareness on or off.
    ConversationalAwareness(bool),
    /// Noise cancelling with one earbud on or off.
    OneBudNoiseCancelling(bool),
    /// The speed of presses.
    PressSpeed(PressSpeed),
    /// Personalized volume on or off.
    PersonalizedVolume(bool),
    /// Volume swipe on or off.
    VolumeSwipe(bool),
    /// The time between two swipes.
    VolumeSwipeLength(SwipeLength),
}

impl Tune {
    /// Which setting it is.
    #[must_use]
    pub const fn kind(self) -> TuneKind {
        match self {
            Self::ConversationalAwareness(_) => TuneKind::ConversationalAwareness,
            Self::OneBudNoiseCancelling(_) => TuneKind::OneBudNoiseCancelling,
            Self::PressSpeed(_) => TuneKind::PressSpeed,
            Self::PersonalizedVolume(_) => TuneKind::PersonalizedVolume,
            Self::VolumeSwipe(_) => TuneKind::VolumeSwipe,
            Self::VolumeSwipeLength(_) => TuneKind::VolumeSwipeLength,
        }
    }

    /// The value on the wire: `01` on and `02` off.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::ConversationalAwareness(on)
            | Self::OneBudNoiseCancelling(on)
            | Self::PersonalizedVolume(on)
            | Self::VolumeSwipe(on) => {
                if on {
                    0x01
                } else {
                    0x02
                }
            }
            Self::PressSpeed(PressSpeed::Default) => 0x00,
            Self::PressSpeed(PressSpeed::Slower) => 0x01,
            Self::PressSpeed(PressSpeed::Slowest) => 0x02,
            Self::VolumeSwipeLength(SwipeLength::Default) => 0x00,
            Self::VolumeSwipeLength(SwipeLength::Longer) => 0x01,
            Self::VolumeSwipeLength(SwipeLength::Longest) => 0x02,
        }
    }

    /// The value `raw` of the setting `kind`.
    ///
    /// # Errors
    /// The byte itself, when it is not a value we know.
    pub const fn of(kind: TuneKind, raw: u8) -> Raw<Self> {
        match kind {
            TuneKind::ConversationalAwareness => match on_off(raw) {
                Ok(on) => Ok(Self::ConversationalAwareness(on)),
                Err(raw) => Err(raw),
            },
            TuneKind::OneBudNoiseCancelling => match on_off(raw) {
                Ok(on) => Ok(Self::OneBudNoiseCancelling(on)),
                Err(raw) => Err(raw),
            },
            TuneKind::PersonalizedVolume => match on_off(raw) {
                Ok(on) => Ok(Self::PersonalizedVolume(on)),
                Err(raw) => Err(raw),
            },
            TuneKind::VolumeSwipe => match on_off(raw) {
                Ok(on) => Ok(Self::VolumeSwipe(on)),
                Err(raw) => Err(raw),
            },
            TuneKind::PressSpeed => match raw {
                0x00 => Ok(Self::PressSpeed(PressSpeed::Default)),
                0x01 => Ok(Self::PressSpeed(PressSpeed::Slower)),
                0x02 => Ok(Self::PressSpeed(PressSpeed::Slowest)),
                other => Err(other),
            },
            TuneKind::VolumeSwipeLength => match raw {
                0x00 => Ok(Self::VolumeSwipeLength(SwipeLength::Default)),
                0x01 => Ok(Self::VolumeSwipeLength(SwipeLength::Longer)),
                0x02 => Ok(Self::VolumeSwipeLength(SwipeLength::Longest)),
                other => Err(other),
            },
        }
    }
}

/// `01` on, `02` off.
const fn on_off(raw: u8) -> Raw<bool> {
    match raw {
        0x01 => Ok(true),
        0x02 => Ok(false),
        other => Err(other),
    }
}
