// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsConfig.js
// (PayloadType :51-135), nothingBuds/nothingBudsSocket.js (_parseMessage :166-173, _parseData
// :183-273, setters :550-760) and deviceUtils.js (isValidByte, booleanFromByte), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Nothing messages: the requests we send and the replies and pushes we read.
//!
//! Pure bytes in, values out. Which byte means which noise mode or EQ preset depends on the
//! model, so [`Message::Anc`] and [`Message::Eq`] carry the raw byte; the tables are in
//! [`super::models`].

use thiserror::Error;

use super::custom_eq::{self, Bands, Curve};
use super::frame::{Frame, FrameError, encode};
use super::gesture::{self, Gesture, GestureWrite};
use super::guard;
use super::hosts::{self, RawHost};
use super::models::NothingModel;

/// The minutes the timed power off can be set to: half an hour to four hours. There is no "never" in the source.
///
/// derived-upstream: PairFree 67877f47, a reading of Nothing X 3.4.15 (`NtEarPowerTime`), `docs/nothing/PROTOCOL.md` L313-L314 and
/// `NothingSession.kt` `POWER_OFF_MINUTES`.
pub const POWER_OFF_MINUTES: [u16; 5] = [30, 60, 120, 180, 240];

/// Message types (`PayloadType`, `nothingBudsConfig.js:51-135`). Requests are `0xC0xx`, setters
/// `0xF0xx`, replies the request with bit 15 cleared, pushes `0xE0xx`.
pub mod kind {
    /// Read the protocol version.
    pub const PROTOCOL_GET: u16 = 0xC001;
    /// Select the protocol version.
    pub const PROTOCOL_SET: u16 = 0xF001;
    /// Read the model id.
    pub const MODEL_GET: u16 = 0xC01C;
    /// Model id reply.
    pub const MODEL_RET: u16 = 0x401C;
    /// Read the battery.
    pub const BATTERY_GET: u16 = 0xC007;
    /// Battery reply.
    pub const BATTERY_RET: u16 = 0x4007;
    /// Battery push.
    pub const BATTERY_PUSH: u16 = 0xE001;
    /// Read the firmware version.
    pub const FIRMWARE_GET: u16 = 0xC042;
    /// Firmware reply.
    pub const FIRMWARE_RET: u16 = 0x4042;
    /// Read the noise control mode.
    pub const ANC_GET: u16 = 0xC01E;
    /// Noise control reply.
    pub const ANC_RET: u16 = 0x401E;
    /// Noise control push.
    pub const ANC_PUSH: u16 = 0xE003;
    /// Noise control push as the Headphone (a) sends it: [`ANC_PUSH`] with bit 15 cleared. Not in
    /// upstream; the capture is in `message/tests/headphone_a.rs`.
    pub const ANC_PUSH_LOW: u16 = 0x6003;
    /// Set the noise control mode.
    pub const ANC_SET: u16 = 0xF00F;
    /// Read personalised ANC.
    pub const PERSONALIZED_ANC_GET: u16 = 0xC020;
    /// Set personalised ANC.
    pub const PERSONALIZED_ANC_SET: u16 = 0xF011;
    /// Personalised ANC reply.
    pub const PERSONALIZED_ANC_RET: u16 = 0x4020;
    /// Read the EQ preset.
    pub const EQ_GET: u16 = 0xC01F;
    /// Set the EQ preset.
    pub const EQ_SET: u16 = 0xF010;
    /// EQ preset reply.
    pub const EQ_RET: u16 = 0x401F;
    /// Read the preset of a model that keeps it under the listening-mode messages.
    pub const LISTENING_MODE_GET: u16 = 0xC050;
    /// Set that preset.
    pub const LISTENING_MODE_SET: u16 = 0xF01D;
    /// Listening-mode preset reply.
    pub const LISTENING_MODE_RET: u16 = 0x4050;
    /// Read enhanced bass.
    pub const BASS_GET: u16 = 0xC04E;
    /// Set enhanced bass.
    pub const BASS_SET: u16 = 0xF051;
    /// Enhanced bass reply.
    pub const BASS_RET: u16 = 0x404E;
    /// Enhanced bass state push.
    pub const BASS_STATE: u16 = 0x7051;
    /// Read the timed power off.
    pub const POWER_OFF_GET: u16 = 0xC011;
    /// Timed power off reply.
    pub const POWER_OFF_RET: u16 = 0x4011;
    /// Set the timed power off.
    pub const POWER_OFF_SET: u16 = 0xF00B;
    /// Read low latency.
    pub const LATENCY_GET: u16 = 0xC041;
    /// Set low latency.
    pub const LATENCY_SET: u16 = 0xF040;
    /// Low latency reply.
    pub const LATENCY_RET: u16 = 0x4041;
    /// Low latency state push.
    pub const LATENCY_STATE: u16 = 0x7040;
    /// Read in-ear detection.
    pub const IN_EAR_GET: u16 = 0xC00E;
    /// Set in-ear detection.
    pub const IN_EAR_SET: u16 = 0xF004;
    /// In-ear detection reply.
    pub const IN_EAR_RET: u16 = 0x400E;
    /// Read spatial audio.
    pub const SPATIAL_GET: u16 = 0xC04F;
    /// Set spatial audio.
    pub const SPATIAL_SET: u16 = 0xF052;
    /// Spatial audio reply.
    pub const SPATIAL_RET: u16 = 0x404F;
    /// Read dual connection.
    pub const DUAL_GET: u16 = 0xC027;
    /// Set dual connection.
    pub const DUAL_SET: u16 = 0xF01A;
    /// Dual connection reply.
    pub const DUAL_RET: u16 = 0x4027;
    /// Dual connection push.
    pub const DUAL_PUSH: u16 = 0xE006;
    /// Serial number reply (never requested; listed so the recorder can mask it).
    pub const SERIAL_RET: u16 = 0x4006;
    /// Read what each press does.
    pub const GESTURES_GET: u16 = 0xC018;
    /// Set what a press does.
    pub const GESTURES_SET: u16 = 0xF003;
    /// Gestures reply.
    pub const GESTURES_RET: u16 = 0x4018;
    /// Read the custom equalizer curve.
    pub const CUSTOM_EQ_GET: u16 = 0xC044;
    /// Set the custom equalizer curve.
    pub const CUSTOM_EQ_SET: u16 = 0xF041;
    /// Custom equalizer curve reply.
    pub const CUSTOM_EQ_RET: u16 = 0x4044;
    /// Read the paired devices.
    pub const DUAL_DEVICES_GET: u16 = 0xC028;
    /// Paired devices reply (it holds their addresses: the recorder masks it).
    pub const DUAL_DEVICES_RET: u16 = 0x4028;
    /// Connected hosts push (listed so the recorder can mask it).
    pub const DUAL_DEVICES_PUSH: u16 = 0xE00E;
    /// Connected hosts setter (never sent; listed so the recorder can mask it).
    pub const DUAL_DEVICES_SET: u16 = 0xF01B;

    /// Whether the app knows this message type (the recorder zeroes the payload of the others).
    #[must_use]
    pub fn is_listed(kind: u16) -> bool {
        LISTED.contains(&kind)
    }

    const LISTED: [u16; 55] = [
        PROTOCOL_GET,
        PROTOCOL_SET,
        MODEL_GET,
        MODEL_RET,
        BATTERY_GET,
        BATTERY_RET,
        BATTERY_PUSH,
        FIRMWARE_GET,
        FIRMWARE_RET,
        ANC_GET,
        ANC_RET,
        ANC_PUSH,
        ANC_PUSH_LOW,
        ANC_SET,
        PERSONALIZED_ANC_GET,
        PERSONALIZED_ANC_SET,
        PERSONALIZED_ANC_RET,
        EQ_GET,
        EQ_SET,
        EQ_RET,
        LISTENING_MODE_GET,
        LISTENING_MODE_SET,
        LISTENING_MODE_RET,
        BASS_GET,
        BASS_SET,
        BASS_RET,
        BASS_STATE,
        LATENCY_GET,
        LATENCY_SET,
        LATENCY_RET,
        POWER_OFF_GET,
        POWER_OFF_SET,
        POWER_OFF_RET,
        LATENCY_STATE,
        IN_EAR_GET,
        IN_EAR_SET,
        IN_EAR_RET,
        SPATIAL_GET,
        SPATIAL_SET,
        SPATIAL_RET,
        DUAL_GET,
        DUAL_SET,
        DUAL_RET,
        DUAL_PUSH,
        SERIAL_RET,
        GESTURES_GET,
        GESTURES_SET,
        GESTURES_RET,
        CUSTOM_EQ_GET,
        CUSTOM_EQ_SET,
        CUSTOM_EQ_RET,
        DUAL_DEVICES_GET,
        DUAL_DEVICES_RET,
        DUAL_DEVICES_PUSH,
        DUAL_DEVICES_SET,
    ];
}

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for the protocol version (sent first, answer not read).
    Protocol,
    /// Select the protocol version (sent second, answer not read).
    ProtocolSet,
    /// Ask for the model id.
    Model,
    /// Ask for the battery.
    Battery,
    /// Ask for the firmware version.
    Firmware,
    /// Ask for the noise control mode.
    Anc,
    /// Ask for personalised ANC.
    PersonalizedAnc,
    /// Ask for the EQ preset: through the listening-mode message on models that keep it there,
    /// through the EQ message on the others.
    Eq {
        /// Whether the model is an `eqListeningModeType` model.
        listening_mode: bool,
    },
    /// Ask for enhanced bass.
    Bass,
    /// Ask for low latency.
    Latency,
    /// Ask for the timed power off.
    PowerOff,
    /// Ask for in-ear detection.
    InEar,
    /// Ask for spatial audio.
    Spatial,
    /// Ask for dual connection.
    Dual,
    /// Ask for the custom equalizer curve.
    CustomEq,
    /// Ask what each press does.
    Gestures,
    /// Ask for the paired devices (the first packet of the list).
    PairedDevices,
    /// Set the noise control mode to this raw byte.
    SetAnc(u8),
    /// Set personalised ANC.
    SetPersonalizedAnc(bool),
    /// Set the EQ preset to this raw byte.
    SetEq {
        /// Whether the model is an `eqListeningModeType` model.
        listening_mode: bool,
        /// The model's raw byte for the preset.
        raw: u8,
    },
    /// Set enhanced bass.
    SetBass {
        /// Whether it is on.
        on: bool,
        /// The level shown to the user (the wire carries twice this).
        level: u8,
    },
    /// Set low latency.
    SetLatency(bool),
    /// Set the timed power off: one of [`POWER_OFF_MINUTES`], in the mode the device reported.
    SetPowerOff {
        /// Whether the device goes to standby, where it otherwise shuts down.
        standby: bool,
        /// After how many minutes.
        minutes: u16,
    },
    /// Set in-ear detection.
    SetInEar(bool),
    /// Set spatial audio.
    SetSpatial(bool),
    /// Set dual connection.
    SetDual(bool),
    /// Set the custom equalizer curve. It does not select the custom preset.
    SetCustomEq {
        /// The gains.
        curve: Curve,
        /// The model's frequencies.
        bands: Bands,
    },
    /// Set what a press does.
    SetGesture(GestureWrite),
}

impl Request {
    /// The message type to send.
    ///
    /// The EQ read follows upstream's parser and setter: `0xC050` on `eqListeningModeType`
    /// models (they answer with `0x4050` and are set with `0xF01D`), `0xC01F` on the others.
    /// Upstream's own request code asks the other way round (`nothingBudsSocket.js:582-583`,
    /// against the parser at `:218-224` and the setter at `:613-614`). Owner ruling 2 keeps the
    /// parser's direction and puts it first on the hardware checklist.
    #[must_use]
    pub fn kind(&self) -> u16 {
        match self {
            Self::Protocol => kind::PROTOCOL_GET,
            Self::ProtocolSet => kind::PROTOCOL_SET,
            Self::Model => kind::MODEL_GET,
            Self::Battery => kind::BATTERY_GET,
            Self::Firmware => kind::FIRMWARE_GET,
            Self::Anc => kind::ANC_GET,
            Self::PersonalizedAnc => kind::PERSONALIZED_ANC_GET,
            Self::Eq {
                listening_mode: true,
            } => kind::LISTENING_MODE_GET,
            Self::Eq {
                listening_mode: false,
            } => kind::EQ_GET,
            Self::Bass => kind::BASS_GET,
            Self::Latency => kind::LATENCY_GET,
            Self::PowerOff => kind::POWER_OFF_GET,
            Self::InEar => kind::IN_EAR_GET,
            Self::Spatial => kind::SPATIAL_GET,
            Self::Dual => kind::DUAL_GET,
            Self::CustomEq => kind::CUSTOM_EQ_GET,
            Self::Gestures => kind::GESTURES_GET,
            Self::PairedDevices => kind::DUAL_DEVICES_GET,
            Self::SetAnc(_) => kind::ANC_SET,
            Self::SetPersonalizedAnc(_) => kind::PERSONALIZED_ANC_SET,
            Self::SetEq {
                listening_mode: true,
                ..
            } => kind::LISTENING_MODE_SET,
            Self::SetEq {
                listening_mode: false,
                ..
            } => kind::EQ_SET,
            Self::SetBass { .. } => kind::BASS_SET,
            Self::SetLatency(_) => kind::LATENCY_SET,
            Self::SetPowerOff { .. } => kind::POWER_OFF_SET,
            Self::SetInEar(_) => kind::IN_EAR_SET,
            Self::SetSpatial(_) => kind::SPATIAL_SET,
            Self::SetDual(_) => kind::DUAL_SET,
            Self::SetCustomEq { .. } => kind::CUSTOM_EQ_SET,
            Self::SetGesture(_) => kind::GESTURES_SET,
        }
    }

    /// The payload to send. [`Self::frame`] shortens it where the model takes one byte.
    #[must_use]
    pub fn payload(&self) -> Vec<u8> {
        match self {
            Self::Protocol
            | Self::ProtocolSet
            | Self::Model
            | Self::Battery
            | Self::Firmware
            | Self::Anc
            | Self::PersonalizedAnc
            | Self::Eq { .. }
            | Self::Bass
            | Self::Latency
            | Self::PowerOff
            | Self::InEar
            | Self::Spatial
            | Self::Dual
            | Self::CustomEq
            | Self::Gestures => Vec::new(),
            // The number of the packet, from 0.
            Self::PairedDevices => vec![0],
            Self::SetAnc(mode) => vec![1, *mode, 0],
            Self::SetEq { raw, .. } => vec![*raw, 0],
            Self::SetBass { on, level } => vec![u8::from(*on), level.saturating_mul(2)],
            Self::SetLatency(on) => vec![if *on { 1 } else { 2 }, 0],
            Self::SetPowerOff { standby, minutes } => {
                let [low, high] = minutes.to_le_bytes();
                vec![u8::from(*standby), low, high]
            }
            Self::SetInEar(on) => vec![1, 1, u8::from(*on)],
            Self::SetPersonalizedAnc(on) | Self::SetDual(on) => vec![u8::from(*on)],
            // The second byte is head tracking, which this app does not switch.
            Self::SetSpatial(on) => vec![u8::from(*on), 0],
            Self::SetCustomEq { curve, bands } => custom_eq::payload(*curve, *bands),
            Self::SetGesture(write) => write.payload(),
        }
    }

    /// The frame to send to a device of this `model` (`None` while it is not known), checked by
    /// the wire guard. This is how a request becomes bytes for a device.
    ///
    /// # Errors
    /// [`FrameError::Refused`] when the guard refuses the command, or its feature is turned off on
    /// the model.
    pub fn frame(&self, model: Option<&NothingModel>, seq: u8) -> Result<Vec<u8>, FrameError> {
        guard::check_request(*self, model).map_err(FrameError::Refused)?;
        let mut payload = self.payload();
        if model.is_some_and(|m| guard::one_byte(m, self.kind())) {
            payload.truncate(1);
        }
        encode(self.kind(), seq, &payload)
    }

    /// The type of the reply to this request: the request with bit 15 cleared.
    #[must_use]
    pub fn reply_kind(&self) -> u16 {
        self.kind() & 0x7FFF
    }
}

/// A battery part (`02` left, `03` right, `04` case, `06` single).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// Left bud.
    Left,
    /// Right bud.
    Right,
    /// Charging case.
    Case,
    /// The one battery of a headphone or neckband.
    Single,
}

/// One battery level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryLevel {
    /// Charge, 0 to 100.
    pub percent: u8,
    /// Whether this part is charging.
    pub charging: bool,
}

/// A decoded message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The model id.
    Model(u16),
    /// The timed power off: after how many minutes, and into what.
    PowerOff {
        /// Whether into standby, where it otherwise shuts down.
        standby: bool,
        /// The minutes, as sent: not checked against [`POWER_OFF_MINUTES`].
        minutes: u16,
    },
    /// The battery parts the device listed.
    Battery(Vec<(Part, BatteryLevel)>),
    /// The firmware version text.
    Firmware(String),
    /// The raw noise control byte.
    Anc(u8),
    /// Personalised ANC.
    PersonalizedAnc(bool),
    /// The raw EQ preset byte.
    Eq(u8),
    /// Enhanced bass.
    Bass {
        /// Whether it is on.
        on: bool,
        /// The level (wire byte divided by two).
        level: u8,
    },
    /// Enhanced bass on a model whose level byte is disputed (see [`bass_switch`]).
    BassSwitch(bool),
    /// Low latency.
    Latency(bool),
    /// In-ear detection.
    InEar(bool),
    /// Spatial audio.
    Spatial(bool),
    /// Dual connection.
    Dual(bool),
    /// The custom equalizer curve.
    CustomEq(Curve),
    /// What each press does.
    Gestures(Vec<Gesture>),
    /// The paired devices.
    PairedDevices {
        /// The devices in this packet.
        list: Vec<RawHost>,
        /// Whether more packets follow.
        more: bool,
    },
    /// A type the app does not read.
    Unknown {
        /// The message type.
        kind: u16,
        /// The payload length.
        len: usize,
    },
}

/// Why a frame's payload could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload is shorter than this message type needs.
    #[error("message {kind:#06x} is too short ({len} bytes)")]
    TooShort {
        /// The message type.
        kind: u16,
        /// The payload length.
        len: usize,
    },
    /// A battery part id the app does not know.
    #[error("unknown battery part {id:#04x}")]
    UnknownPart {
        /// The part id.
        id: u8,
    },
    /// A value outside what the message allows.
    #[error("invalid value in message {kind:#06x}")]
    InvalidValue {
        /// The message type.
        kind: u16,
    },
}

/// A boolean byte: `00` or `01`; anything else is invalid (upstream drops it).
fn boolean(kind: u16, byte: Option<&u8>) -> Result<bool, MessageError> {
    match byte {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        Some(_) => Err(MessageError::InvalidValue { kind }),
        None => Err(MessageError::TooShort { kind, len: 0 }),
    }
}

/// The byte at `index`, or a too-short error naming the payload length.
fn byte_at(kind: u16, payload: &[u8], index: usize) -> Result<u8, MessageError> {
    payload.get(index).copied().ok_or(MessageError::TooShort {
        kind,
        len: payload.len(),
    })
}

fn bool_at(kind: u16, payload: &[u8], index: usize) -> Result<bool, MessageError> {
    match payload.get(index) {
        Some(_) => boolean(kind, payload.get(index)),
        None => Err(MessageError::TooShort {
            kind,
            len: payload.len(),
        }),
    }
}

fn battery(kind: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let count = usize::from(byte_at(kind, payload, 0)?);
    let need = count.saturating_mul(2).saturating_add(1);
    if payload.len() < need {
        return Err(MessageError::TooShort {
            kind,
            len: payload.len(),
        });
    }
    if payload.len() > need {
        return Err(MessageError::InvalidValue { kind });
    }
    let mut parts = Vec::with_capacity(count);
    let (pairs, _) = payload.get(1..).unwrap_or(&[]).as_chunks::<2>();
    for [id, raw] in pairs {
        let part = match id {
            2 => Part::Left,
            3 => Part::Right,
            4 => Part::Case,
            6 => Part::Single,
            other => return Err(MessageError::UnknownPart { id: *other }),
        };
        let percent = raw & 0x7F;
        if percent > 100 {
            return Err(MessageError::InvalidValue { kind });
        }
        parts.push((
            part,
            BatteryLevel {
                percent,
                charging: raw & 0x80 != 0,
            },
        ));
    }
    Ok(Message::Battery(parts))
}

fn bass(kind: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let on = bool_at(kind, payload, 0)?;
    let raw = byte_at(kind, payload, 1)?;
    if raw % 2 != 0 {
        return Err(MessageError::InvalidValue { kind });
    }
    Ok(Message::Bass { on, level: raw / 2 })
}

fn latency(kind: u16, payload: &[u8]) -> Result<Message, MessageError> {
    // The state push needs two bytes (`nothingBudsSocket.js`, LATENCY_NTFY).
    if kind == self::kind::LATENCY_STATE && payload.len() < 2 {
        return Err(MessageError::TooShort {
            kind,
            len: payload.len(),
        });
    }
    match byte_at(kind, payload, 0)? {
        1 => Ok(Message::Latency(true)),
        0 | 2 => Ok(Message::Latency(false)),
        _ => Err(MessageError::InvalidValue { kind }),
    }
}

/// The noise mode: the value of the group of type 1. The payload is `(type, value, 0)` groups in
/// any order; type 2 is the last noise cancelling level, not the mode. Upstream reads byte 1,
/// which is the level on a device that sends that group first.
fn noise(kind: u16, payload: &[u8]) -> Result<Message, MessageError> {
    byte_at(kind, payload, 1)?;
    payload
        .chunks(3)
        .find_map(|group| match group {
            [1, value, ..] => Some(Message::Anc(*value)),
            _ => None,
        })
        .ok_or(MessageError::InvalidValue { kind })
}

/// In-ear detection: the value of the feature with id 1. The payload is `count, (id, value)`
/// pairs. Upstream reads byte 2, the first pair's value whatever its id.
fn in_ear(kind: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let count = usize::from(byte_at(kind, payload, 0)?);
    let (pairs, _) = payload.get(1..).unwrap_or(&[]).as_chunks::<2>();
    let Some(pairs) = pairs.get(..count) else {
        return Err(MessageError::TooShort {
            kind,
            len: payload.len(),
        });
    };
    match pairs.iter().find(|[id, _]| *id == 1) {
        Some([_, value]) => Ok(Message::InEar(boolean(kind, Some(value))?)),
        None => Err(MessageError::InvalidValue { kind }),
    }
}

/// Reads an enhanced bass reply or push as on or off alone, for a model whose level byte is
/// disputed ([`super::guard::bass_level_disputed`]).
///
/// # Errors
/// [`MessageError`] when the payload is empty or its first byte is not 00 or 01.
pub fn bass_switch(frame: &Frame) -> Result<Message, MessageError> {
    bool_at(frame.kind, frame.payload.as_slice(), 0).map(Message::BassSwitch)
}

/// Reads the payload of a frame.
///
/// # Errors
/// [`MessageError`] when a known message type is too short or carries an invalid value.
pub fn decode(frame: &Frame) -> Result<Message, MessageError> {
    let kind = frame.kind;
    let p = frame.payload.as_slice();
    match kind {
        kind::MODEL_RET => match p {
            [lo, hi, ..] => Ok(Message::Model(u16::from_le_bytes([*lo, *hi]))),
            _ => Err(MessageError::TooShort { kind, len: p.len() }),
        },
        kind::BATTERY_RET | kind::BATTERY_PUSH => battery(kind, p),
        kind::FIRMWARE_RET => {
            if p.is_ascii() {
                Ok(Message::Firmware(String::from_utf8_lossy(p).into_owned()))
            } else {
                Err(MessageError::InvalidValue { kind })
            }
        }
        kind::ANC_RET | kind::ANC_PUSH | kind::ANC_PUSH_LOW => noise(kind, p),
        kind::PERSONALIZED_ANC_RET => Ok(Message::PersonalizedAnc(bool_at(kind, p, 0)?)),
        kind::EQ_RET | kind::LISTENING_MODE_RET => Ok(Message::Eq(byte_at(kind, p, 0)?)),
        kind::BASS_RET | kind::BASS_STATE => bass(kind, p),
        kind::LATENCY_RET | kind::LATENCY_STATE => latency(kind, p),
        // `[mode, minutes]`: 0 shut down or 1 standby, then the minutes, low byte first.
        kind::POWER_OFF_RET => match p {
            [mode @ (0 | 1), low, high] => Ok(Message::PowerOff {
                standby: *mode == 1,
                minutes: u16::from_le_bytes([*low, *high]),
            }),
            _ => Err(MessageError::InvalidValue { kind }),
        },
        kind::IN_EAR_RET => in_ear(kind, p),
        kind::SPATIAL_RET => Ok(Message::Spatial(bool_at(kind, p, 0)?)),
        kind::DUAL_RET | kind::DUAL_PUSH => Ok(Message::Dual(bool_at(kind, p, 0)?)),
        kind::CUSTOM_EQ_RET => custom_eq::parse(p)
            .map(Message::CustomEq)
            .ok_or(MessageError::InvalidValue { kind }),
        kind::GESTURES_RET => gesture::parse(p)
            .map(Message::Gestures)
            .ok_or(MessageError::InvalidValue { kind }),
        kind::DUAL_DEVICES_RET => hosts::parse(p)
            .map(|(list, more)| Message::PairedDevices { list, more })
            .ok_or(MessageError::InvalidValue { kind }),
        _ => Ok(Message::Unknown { kind, len: p.len() }),
    }
}

#[cfg(test)]
mod tests;
