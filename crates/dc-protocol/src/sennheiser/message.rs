// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js and senhBudsConfig.js (c7d169b),
// GPL-3.0-or-later.
// Deviation: payload lengths are exact; upstream checks minimums (`senhBudsSocket.js:606`, `:632`,
// `:736`, ...).
// Deviation: a reply to a SET is an acknowledgement and nothing else; upstream feeds some of them
// to the value parsers (`:248-251`, `:292-298`).
// Deviation: auto power off accepts exactly 0, 900, 1800 or 3600 s; upstream floors to minutes
// (`:1219`).
// Not decoded: serial number (`:196-200`), paired-device list and info, EQ config, parametric EQ,
// type 1 transparency. They decode to `Message::Unknown` and their payloads are dropped.

//! Decoding of frames from the device into typed messages.

use thiserror::Error;

use super::frame::Frame;
use super::request::{MAX_EQ_TENTHS, MAX_NOISE_LEVEL, MAX_SIDETONE, gain_raw};
use super::values::{AntiWind, AudioMode, AutoPowerOff, ChargeState, Codec, Crossfeed, Wear};

/// Sennheiser vendor id (`senhBudsConfig.js:21-24`).
pub const VENDOR_SENH: u16 = 0x0495;
/// Qualcomm vendor id (`senhBudsConfig.js:21-24`).
pub const VENDOR_QCOM: u16 = 0x001d;

/// Command bit set on a reply (`senhBudsSocket.js:96`).
const REPLY_BIT: u16 = 0x0100;
/// Command bit set on a notification (GET `| 0x80`, `senhBudsConfig.js:41-43`).
const NOTI_BIT: u16 = 0x0080;
/// Both bits: an error reply (`senhBudsSocket.js:97`).
const ERROR_BITS: u16 = REPLY_BIT | NOTI_BIT;

/// Whether a message answers a request or arrived on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A reply (or an error reply, or something we did not ask for).
    Reply,
    /// A notification the device sent after we registered.
    Notification,
}

/// A decoded message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The model-id reply, the raw ASCII bytes.
    ModelId(Vec<u8>),
    /// The firmware version, major, minor, patch.
    Firmware([u8; 3]),
    /// Battery levels in percent: one for a headset, three (left, right, case) for earbuds. A
    /// bud that is not reporting sends 0, which is kept as 0 here.
    BatteryLevel(Vec<u8>),
    /// Charging state per battery, as many as the levels.
    BatteryStatus(Vec<ChargeState>),
    /// In-ear state: one for a headset, two (left, right) for earbuds.
    InEarState(Vec<Wear>),
    /// Noise cancelling on or off.
    Anc(bool),
    /// The noise-control mode settings.
    AncMode {
        /// Anti-wind.
        wind: AntiWind,
        /// Comfort (read, not shown).
        comfort: bool,
        /// Adaptive noise cancelling.
        adaptive: bool,
    },
    /// Noise level, 0 to 100.
    NoiseLevel(u8),
    /// Audio mode.
    AudioMode(AudioMode),
    /// Equaliser gains in tenths of a dB.
    EqBands([i8; 5]),
    /// Bass boost.
    BassBoost(bool),
    /// Crossfeed.
    Crossfeed(Crossfeed),
    /// Sidetone level, 0 to 4.
    Sidetone(u8),
    /// Comfort calls.
    ComfortCall(bool),
    /// Pause on transparency.
    PauseOnTransparency(bool),
    /// On-head detection.
    OnHeadDetection(bool),
    /// Smart pause.
    SmartPause(bool),
    /// Auto answer.
    AutoAnswer(bool),
    /// Auto power off.
    AutoPowerOff(AutoPowerOff),
    /// The active codec.
    Codec(Codec),
    /// The device acknowledged a SET. It says nothing about the value.
    SetAck {
        /// The SET command acknowledged.
        request: u16,
    },
    /// The device refused a request.
    ErrorReply {
        /// Vendor of the frame.
        vendor: u16,
        /// The request command that was refused.
        request: u16,
    },
    /// A command this app does not read. Its payload is dropped.
    Unknown {
        /// Vendor of the frame.
        vendor: u16,
        /// Command of the frame.
        command: u16,
    },
}

/// Why a frame could not be turned into a message, or a request into bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload has the wrong number of bytes for this command.
    #[error("command {command:#06x} has a payload of {len} bytes")]
    WrongLength {
        /// The command.
        command: u16,
        /// The payload length.
        len: usize,
    },
    /// A value is outside what the command allows.
    #[error("command {command:#06x}: {what} value {raw} is not valid")]
    InvalidValue {
        /// The command.
        command: u16,
        /// What the value is.
        what: &'static str,
        /// The raw value.
        raw: u16,
    },
    /// The frame would be longer than the frame codec allows.
    #[error("the frame is too long")]
    TooLong,
}

/// The SET commands whose replies are acknowledgements (`senhBudsConfig.js:31-209`, each `*_SET`
/// and the reply that is the SET with `0x0100`).
const SET_COMMANDS: [u16; 15] = [
    0x0007, 0x1a04, 0x1a00, 0x1a02, 0x0803, 0x1001, 0x1008, 0x2e00, 0x0805, 0x0814, 0x1800, 0x0400,
    0x080c, 0x080a, 0x0600,
];

fn wrong_length(command: u16, payload: &[u8]) -> MessageError {
    MessageError::WrongLength {
        command,
        len: payload.len(),
    }
}

fn invalid(command: u16, what: &'static str, raw: u8) -> MessageError {
    MessageError::InvalidValue {
        command,
        what,
        raw: u16::from(raw),
    }
}

/// A payload of exactly one byte.
fn one(command: u16, payload: &[u8]) -> Result<u8, MessageError> {
    match payload {
        [byte] => Ok(*byte),
        _ => Err(wrong_length(command, payload)),
    }
}

/// `booleanFromByte` (`deviceUtils.js:9-18`): 0 or 1, nothing else.
fn boolean(command: u16, what: &'static str, payload: &[u8]) -> Result<bool, MessageError> {
    flag(command, what, one(command, payload)?)
}

fn flag(command: u16, what: &'static str, byte: u8) -> Result<bool, MessageError> {
    match byte {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid(command, what, other)),
    }
}

fn battery_level(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    if !(1..=3).contains(&payload.len()) {
        return Err(wrong_length(command, payload));
    }
    if let Some(&over) = payload.iter().find(|&&level| level > 100) {
        return Err(invalid(command, "battery level", over));
    }
    Ok(Message::BatteryLevel(payload.to_vec()))
}

fn anc_mode(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let [t1, wind, t2, comfort, t3, adaptive] = *payload else {
        return Err(wrong_length(command, payload));
    };
    for (expected, tag) in [(1, t1), (2, t2), (3, t3)] {
        if tag != expected {
            return Err(invalid(command, "anc mode tag", tag));
        }
    }
    Ok(Message::AncMode {
        wind: AntiWind::from_byte(wind),
        comfort: flag(command, "comfort", comfort)?,
        adaptive: flag(command, "adaptive", adaptive)?,
    })
}

fn eq_bands(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let Ok(bytes) = <[u8; 5]>::try_from(payload) else {
        return Err(wrong_length(command, payload));
    };
    let mut gains = [0i8; 5];
    for (slot, byte) in gains.iter_mut().zip(bytes) {
        let gain = i8::from_ne_bytes([byte]);
        if !(-MAX_EQ_TENTHS..=MAX_EQ_TENTHS).contains(&gain) {
            return Err(MessageError::InvalidValue {
                command,
                what: "eq gain",
                raw: gain_raw(gain),
            });
        }
        *slot = gain;
    }
    Ok(Message::EqBands(gains))
}

fn bounded(command: u16, what: &'static str, payload: &[u8], max: u8) -> Result<u8, MessageError> {
    let value = one(command, payload)?;
    if value > max {
        return Err(invalid(command, what, value));
    }
    Ok(value)
}

fn auto_power_off(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let [_, hi, lo] = *payload else {
        return Err(wrong_length(command, payload));
    };
    let seconds = u16::from_be_bytes([hi, lo]);
    AutoPowerOff::from_seconds(seconds)
        .map(Message::AutoPowerOff)
        .ok_or(MessageError::InvalidValue {
            command,
            what: "auto power off",
            raw: seconds,
        })
}

fn kind_of(command: u16) -> Kind {
    if command & ERROR_BITS == NOTI_BIT {
        Kind::Notification
    } else {
        Kind::Reply
    }
}

/// Decodes one frame.
///
/// A command this app does not read decodes to [`Message::Unknown`] with no payload kept; the
/// serial number and the paired-device list are personal.
///
/// # Errors
/// [`MessageError`] when the command is one we read and its payload does not fit it. The error
/// carries the command, so the caller can mark the matching reading as invalid.
pub fn decode(frame: &Frame) -> Result<(Kind, Message), MessageError> {
    let (vendor, command, payload) = (frame.vendor, frame.command, &frame.payload[..]);
    let unknown = Message::Unknown { vendor, command };
    if vendor != VENDOR_SENH {
        return Ok((kind_of(command), unknown));
    }
    if command & ERROR_BITS == ERROR_BITS {
        let request = command & !ERROR_BITS;
        return Ok((Kind::Reply, Message::ErrorReply { vendor, request }));
    }
    if command & REPLY_BIT != 0 && SET_COMMANDS.contains(&(command & !REPLY_BIT)) {
        let request = command & !REPLY_BIT;
        return Ok((Kind::Reply, Message::SetAck { request }));
    }
    let message = match command {
        0x1306 if payload.is_empty() => return Err(wrong_length(command, payload)),
        0x1306 => Message::ModelId(payload.to_vec()),
        0x1302 => match *payload {
            [major, minor, patch, _, _, _] => Message::Firmware([major, minor, patch]),
            _ => return Err(wrong_length(command, payload)),
        },
        0x0703 | 0x0683 => battery_level(command, payload)?,
        0x0702 | 0x0682 => {
            if !(1..=3).contains(&payload.len()) {
                return Err(wrong_length(command, payload));
            }
            Message::BatteryStatus(payload.iter().map(|&b| ChargeState::from_byte(b)).collect())
        }
        0x0502 | 0x0482 => {
            if !(1..=2).contains(&payload.len()) {
                return Err(wrong_length(command, payload));
            }
            Message::InEarState(payload.iter().map(|&b| Wear::from_byte(b)).collect())
        }
        0x1b05 | 0x1a85 => Message::Anc(boolean(command, "anc status", payload)?),
        0x1b01 | 0x1a81 => anc_mode(command, payload)?,
        0x1b03 | 0x1a83 => {
            Message::NoiseLevel(bounded(command, "noise level", payload, MAX_NOISE_LEVEL)?)
        }
        0x0904 | 0x0884 => match *payload {
            [_, mode] => Message::AudioMode(AudioMode::from_byte(mode)),
            _ => return Err(wrong_length(command, payload)),
        },
        0x1102 | 0x1082 => eq_bands(command, payload)?,
        0x1109 | 0x1089 => Message::BassBoost(boolean(command, "bass boost", payload)?),
        0x2f01 | 0x2e81 => Message::Crossfeed(Crossfeed::from_byte(one(command, payload)?)),
        0x0906 => Message::Sidetone(bounded(command, "sidetone", payload, MAX_SIDETONE)?),
        0x0915 => Message::ComfortCall(boolean(command, "comfort call", payload)?),
        0x1901 => Message::PauseOnTransparency(boolean(command, "pause on transparency", payload)?),
        0x0501 => Message::OnHeadDetection(boolean(command, "on-head detection", payload)?),
        0x090d => Message::SmartPause(boolean(command, "smart pause", payload)?),
        0x090b => Message::AutoAnswer(boolean(command, "auto answer", payload)?),
        0x0701 => auto_power_off(command, payload)?,
        0x0900 | 0x0880 => Message::Codec(Codec::from_byte(one(command, payload)?)),
        _ => unknown,
    };
    Ok((kind_of(command), message))
}

#[cfg(test)]
mod tests;
