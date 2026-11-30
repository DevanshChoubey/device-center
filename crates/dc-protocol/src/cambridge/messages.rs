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
        0x0105 => Ok(Message::AppVersion(ascii(payload))),
        0x1B01 => {
            if !payload.len().is_multiple_of(2) {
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
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        text.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    fn frame_of(text: &str) -> Frame {
        let mut d = super::super::frame::Decoder::new();
        let mut frames = d.push(&hex(text));
        assert_eq!(frames.len(), 1, "{text}");
        frames.remove(0).unwrap()
    }

    fn decoded(text: &str) -> Result<Message, MessageError> {
        decode(&frame_of(text))
    }

    fn bytes(r: &Request) -> Vec<u8> {
        super::super::frame::encode(&r.frame()).unwrap()
    }

    const ROCK_REPLY: &str = "ff 04 00 33 00 1d 0b 05 00 06 00 00 00 00 00 00 54 01 00 00 00 00 01 20 02 00 00 00 \
         00 00 42 03 00 00 00 00 00 18 04 00 00 00 00 00 54 05 00 00 00 00 00 30 06 00 00 00 \
         00 ff 9a";

    // derived-upstream: cambridgeBudsSocket.js postConnectInitialization (:37-63) and _buildFrame
    // (:65-72), c7d169b, computed by hand from the algorithm (independent script).
    #[test]
    fn encodes_every_init_request() {
        let mut init = vec![Request::CsrHello, Request::SetTransportInfo];
        init.extend(NOTIFICATION_FEATURES.map(Request::RegisterNotification));
        init.extend([
            Request::GetAppVersion,
            Request::GetBattery,
            Request::GetEqSlot,
            Request::GetEqBands,
        ]);
        init.extend(
            [
                Gesture::Single,
                Gesture::Triple,
                Gesture::Double,
                Gesture::Long,
            ]
            .map(Request::GetGesture),
        );
        init.extend([
            Request::GetNoiseControl,
            Request::GetVoicePrompt,
            Request::GetAutoPowerOff,
            Request::GetDynamicEq,
            Request::GetGamingMode,
            Request::GetWearDetection,
            Request::GetMono,
            Request::GetSleep,
            Request::GetCodecs,
        ]);
        let expected = [
            "ff 01 00 00 00 0a 03 00",
            "ff 03 00 05 00 1d 00 0d 07 00 00 00 04",
            "ff 03 00 01 00 1d 00 07 00",
            "ff 03 00 01 00 1d 00 07 0d",
            "ff 03 00 01 00 1d 00 07 0c",
            "ff 03 00 01 00 1d 00 07 0b",
            "ff 03 00 01 00 1d 00 07 05",
            "ff 03 00 01 00 1d 00 07 08",
            "ff 03 00 01 00 1d 00 07 01",
            "ff 03 00 01 00 1d 00 07 06",
            "ff 03 00 01 00 1d 00 07 07",
            "ff 04 00 00 00 1d 00 05",
            "ff 04 00 04 00 1d 1a 01 03 01 02 00",
            "ff 04 00 00 00 1d 0a 02",
            "ff 04 00 02 00 1d 0a 05 00 06",
            "ff 04 00 02 00 1d 16 04 00 00",
            "ff 04 00 02 00 1d 16 04 01 00",
            "ff 04 00 02 00 1d 16 04 05 00",
            "ff 04 00 02 00 1d 16 04 06 00",
            "ff 04 00 00 0b 9e 00 0d",
            "ff 04 00 00 0b 9e 00 06",
            "ff 04 00 00 0b 9e 00 09",
            "ff 04 00 00 0b 9e 00 15",
            "ff 04 00 00 0b 9e 02 01",
            "ff 04 00 00 0b 9e 02 07",
            "ff 04 00 00 0b 9e 02 09",
            "ff 04 00 00 0b 9e 02 0b",
            "ff 04 00 00 0b 9e 04 01",
        ];
        assert_eq!(init.len(), 28);
        for (request, text) in init.iter().zip(expected) {
            assert_eq!(bytes(request), hex(text), "{text}");
        }
    }

    // derived-upstream: cambridgeBudsSocket.js setters (:272-322), c7d169b, computed by hand.
    #[test]
    fn encodes_writes() {
        let rock = EqGains([84, 288, 66, 24, 84, 48, -102]);
        let cases: Vec<(Request, &str)> = vec![
            (
                Request::SetEqBands(rock),
                "ff 04 00 10 00 1d 0a 06 00 06 00 54 01 20 00 42 00 18 00 54 00 30 ff 9a",
            ),
            (
                Request::SetEqSlot(EqSlot::User),
                "ff 04 00 01 00 1d 0a 03 3f",
            ),
            (
                Request::SetNoiseControl(NoiseControl::Anc),
                "ff 04 00 01 0b 9e 00 0e 01",
            ),
            (
                Request::SetAutoPowerOff(PowerOffMinutes(30)),
                "ff 04 00 03 0b 9e 00 08 00 1e 00",
            ),
            (
                Request::SetToggle(Toggle::Mono, true),
                "ff 04 00 01 0b 9e 02 08 01",
            ),
            (Request::SetLdac(false), "ff 04 00 02 0b 9e 04 00 00 01"),
            (
                Request::SetGesture(Gesture::Double, vec![0x4083, 0x8010]),
                "ff 04 00 06 00 1d 16 05 05 00 40 83 80 10",
            ),
        ];
        for (request, text) in cases {
            assert_eq!(bytes(&request), hex(text), "{text}");
        }
    }

    // The same frames the task text lists for the other writes: voice prompt, the remaining
    // toggles and LDAC on, from the setters (socket :288-298) and `CaCmd` (config :60-81).
    #[test]
    fn encodes_the_remaining_writes() {
        assert_eq!(
            bytes(&Request::SetVoicePrompt(VoicePrompt::Off)),
            hex("ff 04 00 01 0b 9e 00 07 ff")
        );
        assert_eq!(
            bytes(&Request::SetToggle(Toggle::DynamicEq, false)),
            hex("ff 04 00 01 0b 9e 00 14 00")
        );
        assert_eq!(
            bytes(&Request::SetToggle(Toggle::Sleep, true)),
            hex("ff 04 00 01 0b 9e 02 0a 01")
        );
        assert_eq!(
            bytes(&Request::SetLdac(true)),
            hex("ff 04 00 06 0b 9e 04 00 00 01 02 03 04 09")
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:194-205 (gain = bytes 5-6 of each 7-byte record,
    // two's complement). The header and record bytes 0-4 are synthetic (Global Constraints).
    #[test]
    fn decodes_eq_bands_reply() {
        assert_eq!(
            decoded(ROCK_REPLY),
            Ok(Message::EqBands(EqGains([84, 288, 66, 24, 84, 48, -102])))
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:196-203 accepts only 7 records; plan call 9 makes
    // the length exact.
    #[test]
    fn eq_bands_reply_of_other_length_is_bad_length() {
        let mut f = frame_of(ROCK_REPLY);
        f.payload.pop();
        assert_eq!(
            decode(&f),
            Err(MessageError::BadLength {
                command: 0x0B05,
                len: 50
            })
        );
        f.payload.extend([0, 0]);
        assert_eq!(
            decode(&f),
            Err(MessageError::BadLength {
                command: 0x0B05,
                len: 52
            })
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:156-164, c7d169b; synthetic levels.
    #[test]
    fn decodes_battery_reply() {
        assert_eq!(
            decoded("ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff"),
            Ok(Message::Battery(vec![
                (BatteryId::Case, 40),
                (BatteryId::Left, 72),
                (BatteryId::Right, 65),
                (BatteryId::Single, 255),
            ]))
        );
    }

    #[test]
    fn odd_battery_reply_is_bad_length() {
        assert_eq!(
            decoded("ff 04 00 03 00 1d 1b 01 03 28 01"),
            Err(MessageError::BadLength {
                command: 0x1B01,
                len: 3
            })
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:212-216 (levels at payload 4, 5, 6); bytes 0-3
    // synthetic.
    #[test]
    fn decodes_status_push() {
        assert_eq!(
            decoded("ff 04 00 07 0b 9e 01 03 00 00 00 00 47 41 28"),
            Ok(Message::StatusBattery {
                left: 71,
                right: 65,
                case: 40
            })
        );
    }

    #[test]
    fn short_status_push_is_bad_length() {
        assert_eq!(
            decoded("ff 04 00 06 0b 9e 01 03 00 00 00 00 47 41"),
            Err(MessageError::BadLength {
                command: 0x0103,
                len: 6
            })
        );
    }

    // derived-upstream: cambridgeBudsConfig.js:83-96 (`CaRsp`) with `CaCmd` (:60-81): a reply id
    // is its request id + 0x0100. Not the array order, which is numeric.
    #[test]
    fn get_and_set_replies_are_told_apart() {
        let cases: [(u16, u16, &str); 8] = [
            (0x0106, 0x0107, "voice"),
            (0x0109, 0x0108, "power"),
            (0x010D, 0x010E, "noise"),
            (0x0115, 0x0114, "dyn"),
            (0x0301, 0x0300, "gaming"),
            (0x0307, 0x0306, "wear"),
            (0x0309, 0x0308, "mono"),
            (0x030B, 0x030A, "sleep"),
        ];
        let ops = |command: u16| {
            let payload = if command == 0x0108 || command == 0x0109 {
                vec![0, 30, 0]
            } else {
                vec![1]
            };
            let f = Frame {
                version: Version::V4,
                vendor: Vendor::CAMBRIDGE,
                command,
                payload,
            };
            match decode(&f) {
                Ok(
                    Message::NoiseControl { reply_to, .. }
                    | Message::VoicePrompt { reply_to, .. }
                    | Message::AutoPowerOff { reply_to, .. }
                    | Message::Toggle { reply_to, .. },
                ) => Some(reply_to),
                Ok(_) | Err(_) => None,
            }
        };
        for (get, set, what) in cases {
            assert_eq!(ops(get), Some(Op::Get), "{what}");
            assert_eq!(ops(set), Some(Op::Set), "{what}");
        }
    }

    // derived-upstream: cambridgeBudsSocket.js:240 (a toggle is 0 or 1; anything else dropped).
    #[test]
    fn toggle_byte_02_is_not_a_toggle() {
        assert_eq!(
            decoded("ff 04 00 01 0b 9e 03 09 02"),
            Ok(Message::Toggle {
                toggle: Toggle::Mono,
                value: Err(ValueError::NotAToggle(2)),
                reply_to: Op::Get
            })
        );
    }

    // derived-upstream: cambridgeBudsConfig.js:132-137 (bytesToAutoPowerOff), c7d169b; worked by hand.
    #[test]
    fn auto_power_off_rounds_seconds() {
        let minutes = |text: &str| match decoded(text) {
            Ok(Message::AutoPowerOff { minutes, .. }) => Some(minutes.0),
            Ok(_) | Err(_) => None,
        };
        assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 01 00 00"), Some(60));
        assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 00 1e 1d"), Some(30));
        assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 00 1e 1e"), Some(31));
        assert_eq!(
            decoded("ff 04 00 02 0b 9e 01 09 00 1e"),
            Err(MessageError::BadLength {
                command: 0x0109,
                len: 2
            })
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:218-221 and CodecListLdacOn/Off (config :104-106).
    #[test]
    fn codecs_with_09_is_ldac_on() {
        assert_eq!(
            decoded("ff 04 00 06 0b 9e 05 01 00 01 02 03 04 09"),
            Ok(Message::Ldac(true))
        );
        assert_eq!(
            decoded("ff 04 00 02 0b 9e 05 01 00 01"),
            Ok(Message::Ldac(false))
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:152-154 (String.fromCharCode); plan call 9.
    #[test]
    fn firmware_text() {
        assert_eq!(
            decoded("ff 04 00 05 00 1d 01 05 31 2e 32 2e 30"),
            Ok(Message::AppVersion(Ok("1.2.0".to_owned())))
        );
        assert_eq!(
            decoded("ff 04 00 02 00 1d 01 05 31 07"),
            Ok(Message::AppVersion(Err(ValueError::NotAscii)))
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:178-187 (odd length, entries big-endian pairs).
    #[test]
    fn gesture_reply() {
        assert_eq!(
            decoded("ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80"),
            Ok(Message::Gesture {
                gesture: Gesture::Single,
                entries: vec![0x8100, 0x8080, 0x4100, 0x4080]
            })
        );
        assert_eq!(
            decoded("ff 04 00 01 00 1d 17 04 01"),
            Ok(Message::Gesture {
                gesture: Gesture::Triple,
                entries: vec![]
            })
        );
        assert_eq!(
            decoded("ff 04 00 02 00 1d 17 04 00 81"),
            Err(MessageError::BadLength {
                command: 0x1704,
                len: 2
            })
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:173-176 and :189-192 (notifications re-read).
    #[test]
    fn notifications() {
        assert_eq!(
            decoded("ff 04 00 00 00 1d 0a 82"),
            Ok(Message::EqBandsChanged)
        );
        assert_eq!(
            decoded("ff 04 00 01 00 1d 16 80 05"),
            Ok(Message::GestureChanged(Gesture::Double))
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:143-148 (only Qualcomm and Cambridge handled).
    #[test]
    fn csr_and_unknown_frames_are_unknown() {
        assert_eq!(
            decoded("ff 01 00 01 00 0a 03 00 99"),
            Ok(Message::Unknown {
                vendor: 0x000A,
                command: 0x0300,
                len: 1
            })
        );
        assert_eq!(
            decoded("ff 04 00 02 0b 9e 09 99 01 02"),
            Ok(Message::Unknown {
                vendor: 0x0B9E,
                command: 0x0999,
                len: 2
            })
        );
    }
}
