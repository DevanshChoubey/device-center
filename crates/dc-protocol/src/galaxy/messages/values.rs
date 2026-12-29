// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsConfig.js (GalaxyBudsAnc,
// GalaxyBudsEarDetectionState, EqPresets), galaxyBudsSocket.js (_recvNoiseControlCycle,
// _recvAmbientCustomization, setEqPresets) and configureWindow.js (value sets), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The value types of Galaxy Buds messages.

use super::MessageError;

/// Noise control mode (`GalaxyBudsAnc`, `galaxyBudsConfig.js:127-132`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseControl {
    /// Off (0).
    Off,
    /// Active noise cancelling (1).
    NoiseReduction,
    /// Ambient sound (2).
    Ambient,
    /// Adaptive (3).
    Adaptive,
    /// A code this firmware sent that we do not know.
    Unknown(u8),
}

impl NoiseControl {
    /// The wire code.
    pub fn code(self) -> u8 {
        match self {
            NoiseControl::Off => 0,
            NoiseControl::NoiseReduction => 1,
            NoiseControl::Ambient => 2,
            NoiseControl::Adaptive => 3,
            NoiseControl::Unknown(raw) => raw,
        }
    }

    /// Maps a wire code; unrecognised codes become [`NoiseControl::Unknown`].
    pub fn from_code(raw: u8) -> Self {
        match raw {
            0 => NoiseControl::Off,
            1 => NoiseControl::NoiseReduction,
            2 => NoiseControl::Ambient,
            3 => NoiseControl::Adaptive,
            other => NoiseControl::Unknown(other),
        }
    }
}

/// Where one earbud is (`GalaxyBudsEarDetectionState`, `galaxyBudsConfig.js:134-140`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WearState {
    /// Not connected (0).
    Disconnected,
    /// In the ear (1).
    Wearing,
    /// Out of the ear, not in the case (2).
    Idle,
    /// In the case, lid open (3).
    Case,
    /// In the case, lid closed (4).
    ClosedCase,
    /// A code we do not know.
    Unknown(u8),
}

impl WearState {
    /// Maps a wire code; unrecognised codes become [`WearState::Unknown`].
    pub fn from_code(raw: u8) -> Self {
        match raw {
            0 => WearState::Disconnected,
            1 => WearState::Wearing,
            2 => WearState::Idle,
            3 => WearState::Case,
            4 => WearState::ClosedCase,
            other => WearState::Unknown(other),
        }
    }

    /// Whether the earbud is in an ear: `None` when that is not known, which is so for an earbud
    /// that is not connected and for a code we do not know. An earbud of the 2019 Buds that is not
    /// worn reads as `Unknown(0)` (they do not say where it is), and that is a "no".
    #[must_use]
    pub fn worn(self) -> Option<bool> {
        match self {
            WearState::Wearing => Some(true),
            WearState::Idle | WearState::Case | WearState::ClosedCase => Some(false),
            state if state == super::layouts::NOT_WORN => Some(false),
            WearState::Disconnected | WearState::Unknown(_) => None,
        }
    }
}

/// The wear state of both earbuds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wear {
    /// Left earbud.
    pub left: WearState,
    /// Right earbud.
    pub right: WearState,
}

/// An equalizer preset. On the wire 0 is off and `n` is preset `n - 1` (`setEqPresets`, `:739-750`,
/// `EqPresets`, `galaxyBudsConfig.js:149-156`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GalaxyEq {
    /// No equalizer (wire 0).
    Off,
    /// Bass boost (wire 1).
    BassBoost,
    /// Soft (wire 2).
    Soft,
    /// Dynamic (wire 3).
    Dynamic,
    /// Clear (wire 4).
    Clear,
    /// Treble boost (wire 5).
    TrebleBoost,
    /// The own curve (wire 6), on the models that have one: `messages/more.rs`, `has_curve`.
    Custom,
    /// A wire value we do not know.
    Unknown(u8),
}

impl GalaxyEq {
    /// The wire value: 0 for off, preset number plus one otherwise.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for [`GalaxyEq::Unknown`].
    pub fn wire(self) -> Result<u8, MessageError> {
        match self {
            GalaxyEq::Off => Ok(0),
            GalaxyEq::BassBoost => Ok(1),
            GalaxyEq::Soft => Ok(2),
            GalaxyEq::Dynamic => Ok(3),
            GalaxyEq::Clear => Ok(4),
            GalaxyEq::TrebleBoost => Ok(5),
            GalaxyEq::Custom => Ok(6),
            GalaxyEq::Unknown(raw) => Err(MessageError::Unknown {
                what: "equalizer",
                raw,
            }),
        }
    }

    /// Maps a wire value; unrecognised values become [`GalaxyEq::Unknown`]. 6 is one of them here: only some models have an
    /// own curve, and the status of those reads it as [`GalaxyEq::Custom`].
    pub fn from_wire(raw: u8) -> Self {
        match raw {
            0 => GalaxyEq::Off,
            1 => GalaxyEq::BassBoost,
            2 => GalaxyEq::Soft,
            3 => GalaxyEq::Dynamic,
            4 => GalaxyEq::Clear,
            5 => GalaxyEq::TrebleBoost,
            other => GalaxyEq::Unknown(other),
        }
    }
}

/// How long conversation detection stays on (`configureWindow.js:249-250`, values 0, 1, 2).
///
/// Upstream folds any value above 2 into 1 (`_recvDetectConversationsDuration`, `:416-419`);
/// we keep it as [`ConversationTimeout::Unknown`] instead, so a guess is not shown as a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConversationTimeout {
    /// 5 seconds (0).
    Seconds5,
    /// 10 seconds (1).
    Seconds10,
    /// 15 seconds (2).
    Seconds15,
    /// A code we do not know.
    Unknown(u8),
}

impl ConversationTimeout {
    /// The wire code.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for [`ConversationTimeout::Unknown`].
    pub fn code(self) -> Result<u8, MessageError> {
        match self {
            ConversationTimeout::Seconds5 => Ok(0),
            ConversationTimeout::Seconds10 => Ok(1),
            ConversationTimeout::Seconds15 => Ok(2),
            ConversationTimeout::Unknown(raw) => Err(MessageError::Unknown {
                what: "conversation timeout",
                raw,
            }),
        }
    }

    /// Maps a wire code; unrecognised codes become [`ConversationTimeout::Unknown`].
    pub fn from_code(raw: u8) -> Self {
        match raw {
            0 => ConversationTimeout::Seconds5,
            1 => ConversationTimeout::Seconds10,
            2 => ConversationTimeout::Seconds15,
            other => ConversationTimeout::Unknown(other),
        }
    }
}

/// The modes one earbud's touch-and-hold cycles through.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one independent bit per mode, as on the wire"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CycleSet {
    /// Off is in the cycle.
    pub off: bool,
    /// Ambient sound is in the cycle.
    pub ambient: bool,
    /// Noise cancelling is in the cycle.
    pub anc: bool,
    /// Adaptive is in the cycle. Only the newer layout of the cycle has a bit for it.
    #[serde(default)]
    pub adaptive: bool,
}

impl CycleSet {
    /// Reads bit 0 off, bit 1 ambient, bit 2 anc (`_recvNoiseControlCycle`, `:382-406`).
    pub(super) fn from_bits(bits: u8) -> Self {
        CycleSet {
            off: bits & 1 != 0,
            ambient: bits & 2 != 0,
            anc: bits & 4 != 0,
            adaptive: false,
        }
    }

    /// Reads the newer layout, the inverse of [`CycleSet::new_bits`].
    pub(super) fn from_new_bits(bits: u8) -> Self {
        CycleSet {
            ambient: bits & 1 != 0,
            adaptive: bits & 2 != 0,
            off: bits & 4 != 0,
            anc: bits & 8 != 0,
        }
    }

    /// The newer layout: bit 0 ambient, 1 adaptive, 2 off, 3 anc (BudsLink `setNcCycle`,
    /// `galaxyBudsSocket.js:815-848`, a7fce99; GalaxyBudsClient `NoiseControlCycleModes`,
    /// `Constants.cs:380-411`, 9896f5e; PairFree `PROTOCOL.md:302-303`, 0ebba78, which read it in
    /// Samsung's plugin).
    pub(super) fn new_bits(self) -> u8 {
        u8::from(self.ambient)
            | u8::from(self.adaptive) << 1
            | u8::from(self.off) << 2
            | u8::from(self.anc) << 3
    }

    /// The three bytes of the legacy form, which has none for adaptive: noise cancelling, ambient sound, off. The sources are
    /// at `noise_cycle_per_model` (`mode_tests.rs`). BudsLink alone has them the other way round (`setNcCycleLegacy`,
    /// `galaxyBudsSocket.js:794-813`, a7fce99), one function for every older model; real Buds2 and Buds2 Pro read back
    /// what this order says.
    pub(super) fn bytes(self) -> [u8; 3] {
        [
            u8::from(self.anc),
            u8::from(self.ambient),
            u8::from(self.off),
        ]
    }
}

/// The touch-and-hold noise cycle of both earbuds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NoiseCycle {
    /// Left earbud.
    pub left: CycleSet,
    /// Right earbud.
    pub right: CycleSet,
}

/// Raw touch-and-hold values; the session maps them through the model's `TouchTable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchAndHold {
    /// Left earbud's raw value.
    pub left: u8,
    /// Right earbud's raw value.
    pub right: u8,
}

/// Custom ambient sound (`_recvAmbientCustomization`, `:474-481`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AmbientCustom {
    /// Custom ambient sound is on.
    pub enabled: bool,
    /// Left volume.
    pub left: u8,
    /// Right volume.
    pub right: u8,
    /// Tone.
    pub tone: u8,
}

/// Which parts are charging, from the charging byte (bit 4 left, bit 2 right, bit 0 case).
// derived-upstream: galaxyBudsSocket.js:_processBattery :251-293, c7d169b.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charging {
    /// The left earbud.
    pub left: bool,
    /// The right earbud.
    pub right: bool,
    /// The case.
    pub case: bool,
}

impl Charging {
    /// Reads the charging byte.
    #[must_use]
    pub const fn from_byte(b: u8) -> Self {
        Self {
            left: b & 0x10 != 0,
            right: b & 0x04 != 0,
            case: b & 0x01 != 0,
        }
    }
}
