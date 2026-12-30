// The setting numbers and values are facts from librepods-org/librepods (GPL-3.0),
// steam3d/MagicPodsCore (GPL-3.0) and d4rken-org/capod (GPL-3.0); the entries of `guard.rs` and
// `docs/airpods-id-audit.md` name the lines. The code is ours.

//! The settings that can only be sent: no source shows the earbuds saying how they are set.

use serde::{Deserialize, Serialize};

use super::messages::NoiseMode;

/// One of those settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OneWayKind {
    /// The noise control modes that pressing and holding a stem or button steps through.
    PressAndHold,
    /// Whether the earbuds pause and play by themselves as they are taken out and put in.
    EarDetection,
}

/// The modes press and hold steps through, as the bits of the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cycle(u8);

/// The bit of each mode, in the order to show them.
const BITS: [(NoiseMode, u8); 4] = [
    (NoiseMode::Off, 0x01),
    (NoiseMode::Transparency, 0x04),
    (NoiseMode::NoiseCancelling, 0x02),
    (NoiseMode::Adaptive, 0x08),
];

impl Cycle {
    /// The fewest modes it may hold.
    pub const MIN: usize = 2;

    /// The cycle through `modes`.
    #[must_use]
    pub fn of(modes: &[NoiseMode]) -> Self {
        let chosen = BITS.iter().filter(|(mode, _)| modes.contains(mode));
        Self(chosen.fold(0, |mask, (_, bit)| mask | bit))
    }

    /// Its modes, in the order to show them.
    #[must_use]
    pub fn modes(self) -> Vec<NoiseMode> {
        let chosen = BITS.iter().filter(|(_, bit)| self.0 & bit != 0);
        chosen.map(|(mode, _)| *mode).collect()
    }

    /// The byte on the wire.
    #[must_use]
    pub const fn byte(self) -> u8 {
        self.0
    }
}

/// One of the settings with what to set it to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OneWay {
    /// The modes press and hold steps through.
    PressAndHold(Cycle),
    /// Automatic ear detection on or off.
    EarDetection(bool),
}

impl OneWay {
    /// Which setting it is.
    #[must_use]
    pub const fn kind(self) -> OneWayKind {
        match self {
            Self::PressAndHold(_) => OneWayKind::PressAndHold,
            Self::EarDetection(_) => OneWayKind::EarDetection,
        }
    }

    /// Its setting number on the wire.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Self::PressAndHold(_) => 0x1A,
            Self::EarDetection(_) => 0x0A,
        }
    }

    /// The value on the wire.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::PressAndHold(cycle) => cycle.byte(),
            Self::EarDetection(true) => 0x01,
            Self::EarDetection(false) => 0x02,
        }
    }
}
