// The setting numbers and values are facts from steam3d/MagicPodsCore (GPL-3.0),
// librepods-org/librepods (GPL-3.0) and d4rken-org/capod (GPL-3.0); the entries of `guard.rs` and
// `docs/airpods-id-audit.md` name the lines. The code is ours.

//! The settings the earbuds report when the accessory link opens, and not when they change.

use serde::{Deserialize, Serialize};

use super::messages::Raw;

/// One of those settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TuneKind {
    /// The volume follows the surroundings.
    PersonalizedVolume,
    /// Swiping the stem changes the volume.
    VolumeSwipe,
    /// How long to wait between two swipes.
    VolumeSwipeLength,
}

impl TuneKind {
    /// Every one of them, in the order to show them.
    pub const ALL: [Self; 3] = [
        Self::PersonalizedVolume,
        Self::VolumeSwipe,
        Self::VolumeSwipeLength,
    ];

    /// Its setting number on the wire.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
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

/// One of the settings with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tune {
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
            Self::PersonalizedVolume(_) => TuneKind::PersonalizedVolume,
            Self::VolumeSwipe(_) => TuneKind::VolumeSwipe,
            Self::VolumeSwipeLength(_) => TuneKind::VolumeSwipeLength,
        }
    }

    /// The value on the wire: `01` on and `02` off.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::PersonalizedVolume(on) | Self::VolumeSwipe(on) => {
                if on {
                    0x01
                } else {
                    0x02
                }
            }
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
        match (kind, raw) {
            (TuneKind::PersonalizedVolume, 0x01) => Ok(Self::PersonalizedVolume(true)),
            (TuneKind::PersonalizedVolume, 0x02) => Ok(Self::PersonalizedVolume(false)),
            (TuneKind::VolumeSwipe, 0x01) => Ok(Self::VolumeSwipe(true)),
            (TuneKind::VolumeSwipe, 0x02) => Ok(Self::VolumeSwipe(false)),
            (TuneKind::VolumeSwipeLength, 0x00) => {
                Ok(Self::VolumeSwipeLength(SwipeLength::Default))
            }
            (TuneKind::VolumeSwipeLength, 0x01) => Ok(Self::VolumeSwipeLength(SwipeLength::Longer)),
            (TuneKind::VolumeSwipeLength, 0x02) => {
                Ok(Self::VolumeSwipeLength(SwipeLength::Longest))
            }
            (
                TuneKind::PersonalizedVolume
                | TuneKind::VolumeSwipe
                | TuneKind::VolumeSwipeLength,
                other,
            ) => Err(other),
        }
    }
}
