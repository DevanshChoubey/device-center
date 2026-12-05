//! Value types of the Soundcore messages. Each unknown wire value is kept as `Unknown(raw)`: it is
//! shown as unknown and never sent (rule A1).

use std::fmt;

use super::MessageError;
use crate::soundcore::models::{Press, Side};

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

/// How noise cancelling is driven (`NcMode`, `soundcoreConfig.js:55-59`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NcMode {
    /// A level the user picks (0).
    Manual,
    /// Adaptive to the surroundings (1).
    Adaptive,
    /// Tuned for a way of travelling (2).
    Transportation,
    /// A value outside 0 to 2.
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
/// `soundcoreConfig.js:66-71`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TransportMode {
    /// Plane (0).
    Plane,
    /// Train (1).
    Train,
    /// Bus (2).
    Bus,
    /// Car (3).
    Car,
    /// A value outside 0 to 3.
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

    fn wire(self) -> Result<u8, MessageError> {
        match self {
            AmbientMode::NoiseCancelling => Ok(0),
            AmbientMode::Transparency => Ok(1),
            AmbientMode::Normal => Ok(2),
            AmbientMode::Unknown(raw) => Err(unknown("ambient mode", raw)),
        }
    }
}

impl NcMode {
    pub(super) fn from_wire(raw: u8) -> Self {
        match raw {
            0 => NcMode::Manual,
            1 => NcMode::Adaptive,
            2 => NcMode::Transportation,
            other => NcMode::Unknown(other),
        }
    }

    fn wire(self) -> Result<u8, MessageError> {
        match self {
            NcMode::Manual => Ok(0),
            NcMode::Adaptive => Ok(1),
            NcMode::Transportation => Ok(2),
            NcMode::Unknown(raw) => Err(unknown("noise cancelling mode", raw)),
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

    fn wire(self) -> Result<u8, MessageError> {
        match self {
            TransparencyMode::Fully => Ok(0),
            TransparencyMode::Vocal => Ok(1),
            TransparencyMode::Unknown(raw) => Err(unknown("transparency mode", raw)),
        }
    }
}

impl TransportMode {
    pub(super) fn from_wire(raw: u8) -> Self {
        match raw {
            0 => TransportMode::Plane,
            1 => TransportMode::Train,
            2 => TransportMode::Bus,
            3 => TransportMode::Car,
            other => TransportMode::Unknown(other),
        }
    }

    fn wire(self) -> Result<u8, MessageError> {
        match self {
            TransportMode::Plane => Ok(0),
            TransportMode::Train => Ok(1),
            TransportMode::Bus => Ok(2),
            TransportMode::Car => Ok(3),
            TransportMode::Unknown(raw) => Err(unknown("transport mode", raw)),
        }
    }
}

fn unknown(what: &'static str, raw: u8) -> MessageError {
    MessageError::Unknown { what, raw }
}

/// Length of the sound modes field.
pub const SOUND_MODES_LENGTH: usize = 7;

/// The seven sound mode bytes (`decodeSoundModes`, `soundcoreConfig.js:89-99`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundModes {
    /// The ambient mode.
    pub ambient: AmbientMode,
    /// Manual noise cancelling level, the high nibble of byte 1.
    pub manual_level: u8,
    /// Adaptive noise cancelling level, the low nibble of byte 1.
    pub adaptive_level: u8,
    /// The transparency flavour.
    pub transparency: TransparencyMode,
    /// How noise cancelling is driven.
    pub nc_mode: NcMode,
    /// Wind noise reduction (`byte == 1`).
    pub wind_noise: bool,
    /// Environment detection (`byte == 1`).
    pub environment_detection: bool,
    /// The way of travelling.
    pub transport: TransportMode,
    /// The bytes as reported.
    pub raw: [u8; SOUND_MODES_LENGTH],
}

impl SoundModes {
    /// Reads the seven bytes; `None` if `bytes` is shorter.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let raw: [u8; SOUND_MODES_LENGTH] = bytes.get(..SOUND_MODES_LENGTH)?.try_into().ok()?;
        let [
            ambient,
            levels,
            transparency,
            nc_mode,
            wind,
            environment,
            transport,
        ] = raw;
        Some(Self {
            ambient: AmbientMode::from_wire(ambient),
            manual_level: levels >> 4,
            adaptive_level: levels & 0x0F,
            transparency: TransparencyMode::from_wire(transparency),
            nc_mode: NcMode::from_wire(nc_mode),
            wind_noise: wind == 1,
            environment_detection: environment == 1,
            transport: TransportMode::from_wire(transport),
            raw,
        })
    }

    /// The set body (`encodeSoundModes`, `soundcoreConfig.js:102-113`).
    ///
    /// A field the device reported is carried back as reported: a manual level equal to the
    /// reported nibble is sent whatever it is (upstream sends its stored modes back unchanged,
    /// `_toggle1ButtonClicked`, `soundcoreDevice.js:325-334`), and a wind noise or environment
    /// detection byte the device reported as neither 0 nor 1 is sent as it was while its flag
    /// still agrees with it. A level that differs from the reported one is a new value and must
    /// be 1 to 5.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for an unknown value, [`MessageError::OutOfRange`] for a new
    /// manual level outside 1 to 5 or a level that does not fit its nibble.
    pub fn encode(&self) -> Result<[u8; SOUND_MODES_LENGTH], MessageError> {
        let carried = |index: usize| self.raw.get(index).copied().unwrap_or(0);
        let reported_level = carried(1) >> 4;
        if self.manual_level != reported_level && !(1..=5).contains(&self.manual_level) {
            return Err(MessageError::OutOfRange {
                what: "manual noise cancelling level",
                raw: self.manual_level,
            });
        }
        if self.manual_level > 0x0F {
            return Err(MessageError::OutOfRange {
                what: "manual noise cancelling level",
                raw: self.manual_level,
            });
        }
        if self.adaptive_level > 0x0F {
            return Err(MessageError::OutOfRange {
                what: "adaptive noise cancelling level",
                raw: self.adaptive_level,
            });
        }
        let flag = |on: bool, index: usize| {
            let reported = carried(index);
            if (reported == 1) == on {
                reported
            } else {
                u8::from(on)
            }
        };
        Ok([
            self.ambient.wire()?,
            (self.manual_level << 4) | self.adaptive_level,
            self.transparency.wire()?,
            self.nc_mode.wire()?,
            flag(self.wind_noise, 4),
            flag(self.environment_detection, 5),
            self.transport.wire()?,
        ])
    }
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

    /// The action id for a set command.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for [`GestureAction::Unknown`].
    pub fn wire(self) -> Result<u8, MessageError> {
        match self {
            GestureAction::VolumeUp => Ok(0),
            GestureAction::VolumeDown => Ok(1),
            GestureAction::Previous => Ok(2),
            GestureAction::Next => Ok(3),
            GestureAction::NoiseControl => Ok(4),
            GestureAction::VoiceAssistant => Ok(5),
            GestureAction::PlayPause => Ok(6),
            GestureAction::NoAction => Ok(ACTION_DISABLED),
            GestureAction::Unknown(raw) => Err(unknown("gesture action", raw)),
        }
    }
}

/// A gesture as reported: the action and the whole byte (its high nibble is the action when the
/// earbuds are in the case, and is carried back unchanged by a write).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gesture {
    /// The action for earbuds out of the case.
    pub action: GestureAction,
    /// The whole byte as reported.
    pub raw: u8,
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
