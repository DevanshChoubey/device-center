// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js (init :37-63, handlers :143-265, setters :267-322) and cambridgeBuds/cambridgeBudsConfig.js (command and reply ids :23-96), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Cambridge messages: the requests we send and the replies and pushes we decode.
//!
//! Lengths are exact where upstream's layout is known (plan call 9). A reply that does not fit is
//! a [`MessageError::BadLength`] and is never partly applied. A frame nobody handles, or from
//! another vendor, is [`Message::Unknown`], which keeps vendor, command and length only.

use thiserror::Error;

use super::frame::{Frame, Vendor, Version};
use super::values::{
    BatteryId, EqGains, EqSlot, Gesture, NoiseControl, PowerOffMinutes, VoicePrompt,
};

/// How many EQ bands the A100's records hold; the record count of a reply must equal it.
const EQ_BANDS: usize = 7;
/// Bytes of an EQ bands reply: two header bytes and seven 7-byte records.
const EQ_REPLY_LEN: usize = 2 + EQ_BANDS * 7;
/// The codec id that means LDAC (`LdacCodecId`).
const LDAC_CODEC_ID: u8 = 0x09;
/// The codec list that turns LDAC on (`CodecListLdacOn`).
const CODECS_LDAC_ON: [u8; 6] = [0x00, 0x01, 0x02, 0x03, 0x04, 0x09];
/// The codec list that turns LDAC off (`CodecListLdacOff`).
const CODECS_LDAC_OFF: [u8; 2] = [0x00, 0x01];
/// The notification features registered at init (`QcNotificationFeatures`).
pub const NOTIFICATION_FEATURES: [u8; 9] = [0x00, 0x0D, 0x0C, 0x0B, 0x05, 0x08, 0x01, 0x06, 0x07];

/// A two-state setting of the Cambridge vendor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    /// Dynamic EQ.
    DynamicEq,
    /// Gaming mode.
    GamingMode,
    /// Wear detection.
    WearDetection,
    /// Mono audio.
    Mono,
    /// Sleep mode.
    Sleep,
}

impl Toggle {
    /// `(GET request, SET request)` command ids (`CaCmd`, cambridgeBudsConfig.js:60-81).
    fn commands(self) -> (u16, u16) {
        match self {
            Self::DynamicEq => (0x0015, 0x0014),
            Self::GamingMode => (0x0201, 0x0200),
            Self::WearDetection => (0x0207, 0x0206),
            Self::Mono => (0x0209, 0x0208),
            Self::Sleep => (0x020B, 0x020A),
        }
    }

    fn of_reply(command: u16) -> Option<(Self, Op)> {
        for toggle in [
            Self::DynamicEq,
            Self::GamingMode,
            Self::WearDetection,
            Self::Mono,
            Self::Sleep,
        ] {
            let (get, set) = toggle.commands();
            if command == reply_id(get) {
                return Some((toggle, Op::Get));
            }
            if command == reply_id(set) {
                return Some((toggle, Op::Set));
            }
        }
        None
    }
}

/// A reply id is its request id plus 0x0100 (`CaRsp` against `CaCmd`).
fn reply_id(request: u16) -> u16 {
    request.saturating_add(0x0100)
}

/// Which request a reply id answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// The reply to a GET request.
    Get,
    /// The reply to a SET request.
    Set,
}

/// A request we send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// The CSR hello, the first init frame.
    CsrHello,
    /// The transport info, the second init frame.
    SetTransportInfo,
    /// Register for one notification feature.
    RegisterNotification(u8),
    /// Ask for the firmware text.
    GetAppVersion,
    /// Ask for the battery levels (case, left, right, single).
    GetBattery,
    /// Ask which EQ is selected.
    GetEqSlot,
    /// Ask for the user EQ bands.
    GetEqBands,
    /// Ask for the entries of one gesture.
    GetGesture(Gesture),
    /// Select an EQ.
    SetEqSlot(EqSlot),
    /// Write the user EQ bands.
    SetEqBands(EqGains),
    /// Write the entries of one gesture.
    SetGesture(Gesture, Vec<u16>),
    /// Ask for the noise control mode.
    GetNoiseControl,
    /// Ask for the voice prompt.
    GetVoicePrompt,
    /// Ask for the auto power off time.
    GetAutoPowerOff,
    /// Ask for dynamic EQ.
    GetDynamicEq,
    /// Ask for gaming mode.
    GetGamingMode,
    /// Ask for wear detection.
    GetWearDetection,
    /// Ask for mono.
    GetMono,
    /// Ask for sleep mode.
    GetSleep,
    /// Ask for the codec list (LDAC).
    GetCodecs,
    /// Set the noise control mode.
    SetNoiseControl(NoiseControl),
    /// Set the voice prompt.
    SetVoicePrompt(VoicePrompt),
    /// Set the auto power off time.
    SetAutoPowerOff(PowerOffMinutes),
    /// Set a two-state setting.
    SetToggle(Toggle, bool),
    /// Set LDAC. Encoded for completeness; dc-api never sends it (plan ruling: LDAC is read only).
    SetLdac(bool),
}

impl Request {
    /// The frame for this request.
    pub fn frame(&self) -> Frame {
        let qc = |command: u16, payload: Vec<u8>| Frame {
            version: Version::V4,
            vendor: Vendor::QUALCOMM,
            command,
            payload,
        };
        let ca = |command: u16, payload: Vec<u8>| Frame {
            version: Version::V4,
            vendor: Vendor::CAMBRIDGE,
            command,
            payload,
        };
        match self {
            Self::CsrHello => Frame {
                version: Version::Legacy,
                vendor: Vendor::CSR,
                command: 0x0300,
                payload: Vec::new(),
            },
            Self::SetTransportInfo => Frame {
                version: Version::V3,
                vendor: Vendor::QUALCOMM,
                command: 0x000D,
                payload: vec![0x07, 0x00, 0x00, 0x00, 0x04],
            },
            Self::RegisterNotification(feature) => Frame {
                version: Version::V3,
                vendor: Vendor::QUALCOMM,
                command: 0x0007,
                payload: vec![*feature],
            },
            Self::GetAppVersion => qc(0x0005, Vec::new()),
            Self::GetBattery => qc(0x1A01, vec![0x03, 0x01, 0x02, 0x00]),
            Self::GetEqSlot => qc(0x0A02, Vec::new()),
            Self::GetEqBands => qc(0x0A05, vec![0x00, band_count_byte()]),
            Self::GetGesture(g) => qc(0x1604, vec![g.raw(), 0x00]),
            Self::SetEqSlot(slot) => qc(0x0A03, vec![slot.raw()]),
            Self::SetEqBands(gains) => {
                let mut payload = vec![0x00, band_count_byte()];
                for gain in gains.0 {
                    payload.extend_from_slice(&gain.to_be_bytes());
                }
                qc(0x0A06, payload)
            }
            Self::SetGesture(g, entries) => {
                let mut payload = vec![g.raw(), 0x00];
                for entry in entries {
                    payload.extend_from_slice(&entry.to_be_bytes());
                }
                qc(0x1605, payload)
            }
            Self::GetNoiseControl => ca(0x000D, Vec::new()),
            Self::GetVoicePrompt => ca(0x0006, Vec::new()),
            Self::GetAutoPowerOff => ca(0x0009, Vec::new()),
            Self::GetDynamicEq => ca(Toggle::DynamicEq.commands().0, Vec::new()),
            Self::GetGamingMode => ca(Toggle::GamingMode.commands().0, Vec::new()),
            Self::GetWearDetection => ca(Toggle::WearDetection.commands().0, Vec::new()),
            Self::GetMono => ca(Toggle::Mono.commands().0, Vec::new()),
            Self::GetSleep => ca(Toggle::Sleep.commands().0, Vec::new()),
            Self::GetCodecs => ca(0x0401, Vec::new()),
            Self::SetNoiseControl(mode) => ca(0x000E, vec![mode.raw()]),
            Self::SetVoicePrompt(prompt) => ca(0x0007, vec![prompt.raw()]),
            Self::SetAutoPowerOff(minutes) => ca(0x0008, minutes.to_bytes().to_vec()),
            Self::SetToggle(toggle, on) => ca(toggle.commands().1, vec![u8::from(*on)]),
            Self::SetLdac(on) => ca(
                0x0400,
                if *on {
                    CODECS_LDAC_ON.to_vec()
                } else {
                    CODECS_LDAC_OFF.to_vec()
                },
            ),
        }
    }
}

/// `bands - 1` as the request carries it.
fn band_count_byte() -> u8 {
    u8::try_from(EQ_BANDS.saturating_sub(1)).unwrap_or(0)
}

/// Why a value in a reply is not usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    /// A toggle byte other than 00 or 01.
    #[error("toggle byte {0:#04x} is not 0 or 1")]
    NotAToggle(u8),
    /// Firmware text that is not printable ASCII.
    #[error("text is not printable ASCII")]
    NotAscii,
}

/// Why a frame did not decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload length does not fit the command's layout.
    #[error("command {command:#06x} has a payload of {len} bytes, which does not fit")]
    BadLength {
        /// The command id.
        command: u16,
        /// The payload length.
        len: usize,
    },
}

/// A decoded reply or push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The firmware text, or why it is not text.
    AppVersion(Result<String, ValueError>),
    /// A battery reply: `(id, level)` pairs in the order sent. 0xFF means "not reported".
    Battery(Vec<(BatteryId, u8)>),
    /// The Cambridge status push: raw levels, left, right, case.
    StatusBattery {
        /// Left level.
        left: u8,
        /// Right level.
        right: u8,
        /// Case level.
        case: u8,
    },
    /// The selected EQ.
    EqSlot(EqSlot),
    /// The user EQ bands.
    EqBands(EqGains),
    /// Notification: the user EQ bands changed.
    EqBandsChanged,
    /// The entries of one gesture.
    Gesture {
        /// Which gesture.
        gesture: Gesture,
        /// Its entries.
        entries: Vec<u16>,
    },
    /// Notification: this gesture's entries changed.
    GestureChanged(Gesture),
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: NoiseControl,
        /// Which request this answers.
        reply_to: Op,
    },
    /// The voice prompt.
    VoicePrompt {
        /// The prompt.
        value: VoicePrompt,
        /// Which request this answers.
        reply_to: Op,
    },
    /// The auto power off time.
    AutoPowerOff {
        /// The minutes.
        minutes: PowerOffMinutes,
        /// Which request this answers.
        reply_to: Op,
    },
    /// A two-state setting.
    Toggle {
        /// Which setting.
        toggle: Toggle,
        /// Its value, or why it is not one.
        value: Result<bool, ValueError>,
        /// Which request this answers.
        reply_to: Op,
    },
    /// Whether LDAC is among the codecs.
    Ldac(bool),
    /// A frame nobody handles: vendor, command and payload length only (rule A9, D7).
    Unknown {
        /// The vendor id.
        vendor: u16,
        /// The command id.
        command: u16,
        /// The payload length.
        len: usize,
    },
}

/// Decodes a received frame.
///
/// # Errors
/// [`MessageError::BadLength`] when the payload does not fit the command's layout (plan call 9).
pub fn decode(frame: &Frame) -> Result<Message, MessageError> {
    let command = frame.command;
    let payload = frame.payload.as_slice();
    let bad = || MessageError::BadLength {
        command,
        len: payload.len(),
    };
    let unknown = Message::Unknown {
        vendor: frame.vendor.0,
        command,
        len: payload.len(),
    };
    if frame.vendor == Vendor::QUALCOMM {
        decode_qualcomm(command, payload, unknown, bad)
    } else if frame.vendor == Vendor::CAMBRIDGE {
        decode_cambridge(command, payload, unknown, bad)
    } else {
        Ok(unknown)
    }
}

fn decode_qualcomm(
    command: u16,
    payload: &[u8],
    unknown: Message,
    bad: impl Fn() -> MessageError,
) -> Result<Message, MessageError> {
    match command {
        // An empty text is no version (fix round 1 ruling: an empty payload is `BadLength`).
        0x0105 if payload.is_empty() => Err(bad()),
        0x0105 => Ok(Message::AppVersion(ascii(payload))),
        0x1B01 => {
            if payload.is_empty() || !payload.len().is_multiple_of(2) {
                return Err(bad());
            }
            Ok(Message::Battery(
                payload
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|[id, level]| (BatteryId::from_raw(*id), *level))
                    .collect(),
            ))
        }
        0x0B02 => match payload {
            [slot, ..] => Ok(Message::EqSlot(EqSlot::from_raw(*slot))),
            [] => Err(bad()),
        },
        0x0B05 => eq_bands(payload).map(Message::EqBands).ok_or_else(bad),
        0x1704 => match payload {
            [g, rest @ ..] if rest.len().is_multiple_of(2) => match Gesture::from_raw(*g) {
                Some(gesture) => Ok(Message::Gesture {
                    gesture,
                    entries: rest
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| u16::from_be_bytes(*p))
                        .collect(),
                }),
                None => Ok(unknown),
            },
            _ => Err(bad()),
        },
        0x0A82 => Ok(Message::EqBandsChanged),
        0x1680 => match payload {
            [g, ..] => Ok(Gesture::from_raw(*g).map_or(unknown, Message::GestureChanged)),
            [] => Ok(unknown),
        },
        _ => Ok(unknown),
    }
}

fn decode_cambridge(
    command: u16,
    payload: &[u8],
    unknown: Message,
    bad: impl Fn() -> MessageError,
) -> Result<Message, MessageError> {
    if command == 0x0103 {
        return match payload {
            [_, _, _, _, left, right, case, ..] => Ok(Message::StatusBattery {
                left: *left,
                right: *right,
                case: *case,
            }),
            _ => Err(bad()),
        };
    }
    if command == 0x0501 {
        if payload.is_empty() {
            return Err(bad());
        }
        return Ok(Message::Ldac(payload.contains(&LDAC_CODEC_ID)));
    }
    let first = payload.first().copied();
    // Each of the single-value settings: GET reply, SET reply.
    if let Some(reply_to) = op_of(command, 0x000D, 0x000E) {
        let raw = first.ok_or_else(bad)?;
        return Ok(Message::NoiseControl {
            mode: NoiseControl::from_raw(raw),
            reply_to,
        });
    }
    if let Some(reply_to) = op_of(command, 0x0006, 0x0007) {
        let raw = first.ok_or_else(bad)?;
        return Ok(Message::VoicePrompt {
            value: VoicePrompt::from_raw(raw),
            reply_to,
        });
    }
    if let Some(reply_to) = op_of(command, 0x0009, 0x0008) {
        let minutes = PowerOffMinutes::from_bytes(payload).ok_or_else(bad)?;
        return Ok(Message::AutoPowerOff { minutes, reply_to });
    }
    if let Some((toggle, reply_to)) = Toggle::of_reply(command) {
        let raw = first.ok_or_else(bad)?;
        let value = match raw {
            0x00 => Ok(false),
            0x01 => Ok(true),
            other => Err(ValueError::NotAToggle(other)),
        };
        return Ok(Message::Toggle {
            toggle,
            value,
            reply_to,
        });
    }
    Ok(unknown)
}

/// Whether `command` is the reply to the GET or the SET request `get` / `set`.
fn op_of(command: u16, get: u16, set: u16) -> Option<Op> {
    if command == reply_id(get) {
        Some(Op::Get)
    } else if command == reply_id(set) {
        Some(Op::Set)
    } else {
        None
    }
}

/// Printable ASCII text, or the reason it is not.
fn ascii(bytes: &[u8]) -> Result<String, ValueError> {
    if bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
        Ok(bytes.iter().map(|b| char::from(*b)).collect())
    } else {
        Err(ValueError::NotAscii)
    }
}

/// The gains of an EQ bands reply: exactly 2 + 7 records of 7 bytes, gain in bytes 5 and 6 of
/// each record (:194-205). The two header bytes and bytes 0-4 of a record have no known meaning.
fn eq_bands(payload: &[u8]) -> Option<EqGains> {
    if payload.len() != EQ_REPLY_LEN {
        return None;
    }
    let records = payload.get(2..)?;
    let mut gains = [0i16; EQ_BANDS];
    for (slot, record) in gains.iter_mut().zip(records.as_chunks::<7>().0) {
        let [_, _, _, _, _, hi, lo] = *record;
        *slot = i16::from_be_bytes([hi, lo]);
    }
    Some(EqGains(gains))
}

#[cfg(test)]
mod tests;
