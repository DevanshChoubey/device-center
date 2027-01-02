//! Value types of the Soundcore messages. Each unknown wire value is kept as `Unknown(raw)`: it is
//! shown as unknown and never sent (rule A1).

use std::fmt;

use super::{ActionIds, MessageError};
use crate::soundcore::guard::Refusal;
use crate::soundcore::models::{Press, Side, SoundcoreModel};

/// The ambient sound mode (`AmbientMode`, `soundcoreConfig.js:49-53`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AmbientMode {
    /// Noise cancelling (0).
    NoiseCancelling,
    /// Transparency (1).
    Transparency,
    /// Normal (2).
    Normal,
    /// A value outside 0 to 2.
    Unknown(u8),
}

/// The immersive experience of a model that has it: off, or the kind of material.
///
/// derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L1051, a reading of Soundcore 5.0.35 (`CmmBtCmdService.Z`,
/// `HomeImmersiveItemBinder.r`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Immersive {
    /// Off.
    Off,
    /// Game mode.
    Game,
    /// Movie mode.
    Movie,
    /// A value the app does not have.
    Unknown(u8),
}

impl Immersive {
    /// The status that the high four bits of the state byte hold; the low four are the last mode.
    #[must_use]
    pub fn of_state(byte: u8) -> Self {
        match byte >> 4 {
            0 => Self::Off,
            1 => Self::Game,
            2 => Self::Movie,
            other => Self::Unknown(other),
        }
    }

    /// The byte of `12 81`, or `None` for a value that is not sent.
    #[must_use]
    pub fn wire(self) -> Option<u8> {
        match self {
            Self::Off => Some(0),
            Self::Game => Some(1),
            Self::Movie => Some(2),
            Self::Unknown(_) => None,
        }
    }
}

/// How noise cancelling is driven (`NcMode`, `soundcoreConfig.js:55-59`). The byte of each is in the
/// model's [`super::modes::ModesFormat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NcMode {
    /// A level the user picks.
    Manual,
    /// Adaptive to the surroundings.
    Adaptive,
    /// Tuned for a way of travelling.
    Transportation,
    /// Tuned for a kind of place ([`TransportMode::Transport`], outdoor or indoor).
    MultiScene,
    /// Tuned for outdoors, on a model that has the kinds of place as types.
    Outdoor,
    /// Tuned for indoors, on such a model.
    Indoor,
    /// A value the model's table lacks.
    Unknown(u8),
}

/// Transparency flavour (`TransparencyMode`, `soundcoreConfig.js:61-64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TransparencyMode {
    /// Everything (0).
    Fully,
    /// Voices (1).
    Vocal,
    /// A value outside 0 to 1.
    Unknown(u8),
}

/// The way of travelling for transportation noise cancelling (`TransportMode`,
/// `soundcoreConfig.js:66-71`), or the kind of place for multi scene noise cancelling. The byte of each is
/// in the model's [`super::modes::ModesFormat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TransportMode {
    /// Plane.
    Plane,
    /// Train.
    Train,
    /// Bus.
    Bus,
    /// Car.
    Car,
    /// Public transport, as a kind of place.
    Transport,
    /// Outdoors.
    Outdoor,
    /// Indoors.
    Indoor,
    /// A value the model's table lacks.
    Unknown(u8),
}

impl AmbientMode {
    pub(super) fn from_wire(raw: u8) -> Self {
        match raw {
            0 => AmbientMode::NoiseCancelling,
            1 => AmbientMode::Transparency,
            2 => AmbientMode::Normal,
            other => AmbientMode::Unknown(other),
        }
    }

    pub(super) fn wire(self) -> Result<u8, MessageError> {
        match self {
            AmbientMode::NoiseCancelling => Ok(0),
            AmbientMode::Transparency => Ok(1),
            AmbientMode::Normal => Ok(2),
            AmbientMode::Unknown(raw) => Err(unknown("ambient mode", raw)),
        }
    }
}

impl TransparencyMode {
    pub(super) fn from_wire(raw: u8) -> Self {
        match raw {
            0 => TransparencyMode::Fully,
            1 => TransparencyMode::Vocal,
            other => TransparencyMode::Unknown(other),
        }
    }

    pub(super) fn wire(self) -> Result<u8, MessageError> {
        match self {
            TransparencyMode::Fully => Ok(0),
            TransparencyMode::Vocal => Ok(1),
            TransparencyMode::Unknown(raw) => Err(unknown("transparency mode", raw)),
        }
    }
}

fn unknown(what: &'static str, raw: u8) -> MessageError {
    MessageError::Unknown { what, raw }
}

impl Press {
    /// The press id the set command carries (`ButtonId`, `soundcoreConfig.js:145-150`).
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Press::Double => 0,
            Press::Long => 1,
            Press::Single => 2,
            Press::Triple => 5,
        }
    }
}

impl Side {
    /// The side id the set command carries (`ButtonSide`, `soundcoreConfig.js:152-155`).
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Side::Left => 0,
            Side::Right => 1,
        }
    }
}

/// What a touch gesture does (`TouchActionId`, `soundcoreConfig.js:158-167`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GestureAction {
    /// Volume up (0).
    VolumeUp,
    /// Volume down (1).
    VolumeDown,
    /// Previous track (2).
    Previous,
    /// Next track (3).
    Next,
    /// Cycle the noise control mode (4).
    NoiseControl,
    /// Voice assistant (5).
    VoiceAssistant,
    /// Play or pause (6).
    PlayPause,
    /// Gaming mode on or off (9, on the models that have it).
    GamingMode,
    /// The gesture does nothing (`0xF`, `ActionDisabled`).
    NoAction,
    /// An id the table lacks.
    Unknown(u8),
}

/// The "disabled" action nibble.
const ACTION_DISABLED: u8 = 0x0F;

impl GestureAction {
    /// The action in a gesture byte's low nibble (the nibble for earbuds out of the case).
    #[must_use]
    pub fn from_byte(raw: u8) -> Self {
        match raw & 0x0F {
            0 => GestureAction::VolumeUp,
            1 => GestureAction::VolumeDown,
            2 => GestureAction::Previous,
            3 => GestureAction::Next,
            4 => GestureAction::NoiseControl,
            5 => GestureAction::VoiceAssistant,
            6 => GestureAction::PlayPause,
            ACTION_DISABLED => GestureAction::NoAction,
            other => GestureAction::Unknown(other),
        }
    }

    /// The action id for a set command to `model`.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for [`GestureAction::Unknown`]. [`GestureAction::GamingMode`] is [`MessageError::Refused`] on a model
    /// that has it ([`ActionIds::WithGamingMode`]) and [`MessageError::NotOnModel`] on the others.
    pub fn wire(self, model: &SoundcoreModel) -> Result<u8, MessageError> {
        let has_gaming_mode = model
            .layout
            .buttons
            .is_some_and(|(_, format)| matches!(format.ids, ActionIds::WithGamingMode));
        match self {
            GestureAction::VolumeUp => Ok(0),
            GestureAction::VolumeDown => Ok(1),
            GestureAction::Previous => Ok(2),
            GestureAction::Next => Ok(3),
            GestureAction::NoiseControl => Ok(4),
            GestureAction::VoiceAssistant => Ok(5),
            GestureAction::PlayPause => Ok(6),
            // one source only, so it is shown and not set
            GestureAction::GamingMode if has_gaming_mode => {
                Err(MessageError::Refused(Refusal::Disabled {
                    reason: "not confirmed on this model yet, so Device Center does not set it",
                }))
            }
            GestureAction::GamingMode => Err(MessageError::NotOnModel {
                what: "gaming mode as a touch control",
            }),
            GestureAction::NoAction => Ok(ACTION_DISABLED),
            GestureAction::Unknown(raw) => Err(unknown("gesture action", raw)),
        }
    }
}

/// A gesture as reported: the action and the whole byte. Its low nibble is the action for both
/// earbuds in use and its high nibble the one for a single earbud, which a write carries back unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gesture {
    /// The action that applies now.
    pub action: GestureAction,
    /// The whole byte as reported.
    pub raw: u8,
    /// One earbud is in use without the other, and the action is the one for that: the high nibble.
    pub alone: bool,
}

/// Which ambient modes the noise control gesture cycles through (`updateAmbientCycle`,
/// `soundcoreDevice.js:520-530`; the mask, `soundcoreSocket.js:308-310`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CycleSet {
    /// Noise cancelling (bit 0).
    pub noise_cancelling: bool,
    /// Transparency (bit 1).
    pub transparency: bool,
    /// Normal (bit 2).
    pub normal: bool,
}

impl CycleSet {
    /// The set in a state byte's low nibble.
    #[must_use]
    pub fn from_byte(raw: u8) -> Self {
        Self {
            noise_cancelling: raw & 1 != 0,
            transparency: raw & 2 != 0,
            normal: raw & 4 != 0,
        }
    }

    /// The three-bit mask.
    #[must_use]
    pub fn mask(self) -> u8 {
        u8::from(self.noise_cancelling)
            | (u8::from(self.transparency) << 1)
            | (u8::from(self.normal) << 2)
    }

    /// How many modes are in the set.
    #[must_use]
    pub fn count(self) -> u8 {
        u8::from(self.noise_cancelling)
            .saturating_add(u8::from(self.transparency))
            .saturating_add(u8::from(self.normal))
    }
}

/// The auto power off setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SoundcoreAutoPowerOff {
    /// Never powers off.
    Off,
    /// Powers off after this many minutes.
    Minutes(u16),
    /// Bytes the table does not cover: the enable byte and the duration index as reported.
    Unknown {
        /// The enable byte.
        enabled: u8,
        /// The duration index byte.
        index: u8,
    },
}

/// How often the volume limiter reads the level (`configureWindow.js:199-201`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RefreshRate {
    /// Real time (0).
    RealTime,
    /// Every 10 seconds (1).
    Seconds10,
    /// Every minute (2).
    Minute1,
    /// A value outside 0 to 2.
    Unknown(u8),
}

impl RefreshRate {
    /// The rate for a state byte.
    #[must_use]
    pub fn from_wire(raw: u8) -> Self {
        match raw {
            0 => RefreshRate::RealTime,
            1 => RefreshRate::Seconds10,
            2 => RefreshRate::Minute1,
            other => RefreshRate::Unknown(other),
        }
    }
}

/// The volume limiter. Read-only in this port (owner ruling 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VolumeLimit {
    /// The limiter is on.
    pub enabled: bool,
    /// The limit in dB, as reported.
    pub db: u8,
    /// The refresh rate.
    pub refresh: RefreshRate,
}

/// A device the earbuds remember for dual connection. The Bluetooth address of the entry is
/// dropped when it is decoded (cross-brand call 11): it never reaches this type.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SoundcoreHost {
    /// The name the earbuds hold for the device.
    pub name: String,
    /// The device is connected to the earbuds now.
    pub connected: bool,
}

impl fmt::Debug for SoundcoreHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoundcoreHost")
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .finish()
    }
}
