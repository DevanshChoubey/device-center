// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js
// (`_handleAuthentication` :236-282, `_requestDeviceInfo` :311-315, `_decodeDeviceInfo` :431-462,
// `_decodeDeviceUpdate` :497-526, `_decodeGetConfig` :562-640, `_getConfig` and `_setConfig`
// :642-652, `_parseBatteryInfo` :366-392, `_parseFirmware` :394-403), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// The layouts are checked against thetriu/OpenXia and creeperkafasi/redmi-buds-linux, read
// 2026-12-05 (derived-doc).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Xiaomi messages: the requests this app sends and the replies and reports the earbuds send.
//!
//! Values stay raw bytes here where their meaning is per model; `dc-api` names them.

use super::frame::{Frame, is_request};
use super::guard::{Refusal, encode};

/// The kind of a request from us (command, answer wanted, earphone app).
pub const PHONE_REQUEST: u8 = 0xC4;
/// The kind of our answer to a request from the earbuds.
pub const PHONE_RESPONSE: u8 = 0x04;

/// The bit of a request's kind that asks for an answer.
const ANSWER_WANTED: u8 = 0x40;

/// Target info.
pub const OP_TARGET_INFO: u8 = 0x02;
/// Change target info: only the noise control mode.
pub const OP_SET_INFO: u8 = 0x08;
/// The earbuds' unsolicited status report.
pub const OP_REPORT: u8 = 0x0E;
/// Challenge.
pub const OP_CHALLENGE: u8 = 0x50;
/// The verdict on a challenge.
pub const OP_VERDICT: u8 = 0x51;
/// Change a setting.
pub const OP_SET: u8 = 0xF2;
/// Read settings.
pub const OP_GET: u8 = 0xF3;
/// A setting changed (the earbuds tell).
pub const OP_PUSH: u8 = 0xF4;

/// A setting this app reads, by its config id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Config {
    /// The touch gestures (`0x0002`).
    Gestures,
    /// Auto answer (`0x0003`).
    AutoAnswer,
    /// The equalizer preset (`0x0007`).
    EqPreset,
    /// The noise control mode and its level (`0x000B`).
    NoiseControl,
    /// Automatic noise cancelling (`0x0025`).
    AutoNoise,
    /// Low latency (`0x002F`).
    LowLatency,
}

impl Config {
    /// Every one, in id order.
    pub const ALL: [Config; 6] = [
        Config::Gestures,
        Config::AutoAnswer,
        Config::EqPreset,
        Config::NoiseControl,
        Config::AutoNoise,
        Config::LowLatency,
    ];

    /// The config id on the wire.
    #[must_use]
    pub fn id(self) -> u16 {
        match self {
            Config::Gestures => 0x0002,
            Config::AutoAnswer => 0x0003,
            Config::EqPreset => 0x0007,
            Config::NoiseControl => 0x000B,
            Config::AutoNoise => 0x0025,
            Config::LowLatency => 0x002F,
        }
    }

    /// The setting with this id, if this app reads it.
    #[must_use]
    pub fn from_id(id: u16) -> Option<Config> {
        Config::ALL.into_iter().find(|c| c.id() == id)
    }
}

/// A gesture slot (the first byte of a gesture group).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GestureKind {
    /// Single tap (`04`).
    Single,
    /// Double tap (`01`).
    Double,
    /// Triple tap (`02`).
    Triple,
    /// Touch and hold (`03`).
    Hold,
}

impl GestureKind {
    /// Every slot, in the order the earbuds report them.
    pub const ALL: [GestureKind; 4] = [
        GestureKind::Single,
        GestureKind::Double,
        GestureKind::Triple,
        GestureKind::Hold,
    ];

    /// The byte on the wire.
    #[must_use]
    pub fn wire(self) -> u8 {
        match self {
            GestureKind::Double => 0x01,
            GestureKind::Triple => 0x02,
            GestureKind::Hold => 0x03,
            GestureKind::Single => 0x04,
        }
    }

    /// The slot of a wire byte, if it is one of the four.
    #[must_use]
    pub fn from_wire(raw: u8) -> Option<GestureKind> {
        GestureKind::ALL.into_iter().find(|k| k.wire() == raw)
    }
}

/// A change to a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigSet {
    /// The noise control mode: `0` off, `1` noise cancelling, `2` transparency. Sent as target
    /// info attribute 4, which the earbuds mirror into config `0x000B`; writing that config itself
    /// is stored and changes no sound.
    NoiseControl(u8),
    /// The equalizer preset.
    EqPreset(u8),
    /// Low latency on or off.
    LowLatency(bool),
    /// How strong noise cancelling is, while it is the mode in use ([`super::levels`]).
    Strength(u8),
    /// Type of transparency while transparency is active.
    TransparencyType(u8),
    /// Automatic noise cancelling on or off.
    AutoNoise(bool),
    /// Auto answer on or off.
    AutoAnswer(bool),
    /// One gesture of one earbud: `left` and `right` are actions, `0xFF` leaves that side alone.
    Gesture {
        /// The slot.
        kind: GestureKind,
        /// The left earbud's action, or `0xFF`.
        left: u8,
        /// The right earbud's action, or `0xFF`.
        right: u8,
    },
}

impl ConfigSet {
    /// The setting it changes.
    #[must_use]
    pub fn config(&self) -> Config {
        match self {
            ConfigSet::NoiseControl(_)
            | ConfigSet::Strength(_)
            | ConfigSet::TransparencyType(_) => Config::NoiseControl,
            ConfigSet::EqPreset(_) => Config::EqPreset,
            ConfigSet::LowLatency(_) => Config::LowLatency,
            ConfigSet::AutoNoise(_) => Config::AutoNoise,
            ConfigSet::AutoAnswer(_) => Config::AutoAnswer,
            ConfigSet::Gesture { .. } => Config::Gestures,
        }
    }

    fn value(self) -> Vec<u8> {
        match self {
            ConfigSet::NoiseControl(value) | ConfigSet::EqPreset(value) => vec![value],
            // The mode in use, 1, and its level.
            ConfigSet::Strength(level) => vec![0x01, level],
            ConfigSet::TransparencyType(level) => vec![0x02, level],
            ConfigSet::LowLatency(on) | ConfigSet::AutoNoise(on) | ConfigSet::AutoAnswer(on) => {
                vec![u8::from(on)]
            }
            ConfigSet::Gesture { kind, left, right } => vec![kind.wire(), left, right],
        }
    }
}

/// A request this app sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Our challenge to the earbuds.
    Challenge([u8; 16]),
    /// Our verdict on their answer: they passed.
    Verdict,
    /// Our answer to the earbuds' challenge, in reply to their request number `seq`.
    Answer {
        /// The number of their request.
        seq: u8,
        /// The response to their challenge.
        response: [u8; 16],
    },
    /// The acknowledgement of the earbuds' verdict, request number `seq`.
    VerdictAck {
        /// The number of their request.
        seq: u8,
    },
    /// The answer to a report the earbuds sent on their own ([`report_answer`]).
    ReportAnswer {
        /// The report's opcode.
        opcode: u8,
        /// The number of the report.
        seq: u8,
    },
    /// Every target info attribute.
    TargetInfo,
    /// Read these settings.
    Get(Vec<Config>),
    /// Change a setting.
    Set(ConfigSet),
}

impl Request {
    /// The frame of the request, numbered `seq` (answers carry the earbuds' number instead).
    #[must_use]
    pub fn frame(&self, seq: u8) -> Frame {
        let request = |opcode, payload| Frame {
            kind: PHONE_REQUEST,
            opcode,
            status: None,
            seq,
            payload,
        };
        let answer = |opcode, seq, payload| Frame {
            kind: PHONE_RESPONSE,
            opcode,
            status: Some(0),
            seq,
            payload,
        };
        match self {
            Request::Challenge(challenge) => {
                let mut payload = vec![0x01];
                payload.extend_from_slice(challenge);
                request(OP_CHALLENGE, payload)
            }
            Request::Verdict => request(OP_VERDICT, vec![0x01, 0x00]),
            Request::Answer { seq, response } => {
                let mut payload = vec![0x01];
                payload.extend_from_slice(response);
                answer(OP_CHALLENGE, *seq, payload)
            }
            Request::VerdictAck { seq } => answer(OP_VERDICT, *seq, vec![0x01]),
            Request::ReportAnswer { opcode, seq } => answer(*opcode, *seq, Vec::new()),
            Request::TargetInfo => request(OP_TARGET_INFO, vec![0xFF; 4]),
            Request::Get(configs) => {
                let ids = configs.iter().flat_map(|c| c.id().to_be_bytes());
                request(OP_GET, ids.collect())
            }
            Request::Set(ConfigSet::NoiseControl(mode)) => {
                request(OP_SET_INFO, vec![0x02, 0x04, *mode])
            }
            Request::Set(set) => {
                let value = set.value();
                // The length counts the two id bytes and the value; it is always small.
                let len = u8::try_from(value.len().saturating_add(2)).unwrap_or(u8::MAX);
                let mut payload = vec![len];
                payload.extend_from_slice(&set.config().id().to_be_bytes());
                payload.extend_from_slice(&value);
                request(OP_SET, payload)
            }
        }
    }

    /// The bytes to send, through the guard.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request through.
    pub fn encode(&self, seq: u8) -> Result<Vec<u8>, Refusal> {
        encode(&self.frame(seq))
    }
}

/// One battery byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// A level, and whether the part is charging.
    Level {
        /// Percent.
        percent: u8,
        /// Charging.
        charging: bool,
    },
    /// `0xFF`: the part is not reported (a case while the buds are out of it).
    NotReported,
    /// A level above 100.
    Invalid(u8),
}

impl Cell {
    /// The meaning of a battery byte: bit 7 charging, the rest the level (`DeviceElectricInfo` in
    /// the vendor app, as quoted by both second sources; BudsLink `_parseBatteryInfo`).
    #[must_use]
    pub fn of(raw: u8) -> Cell {
        let percent = raw & 0x7F;
        match raw {
            0xFF => Cell::NotReported,
            _ if percent > 100 => Cell::Invalid(raw),
            _ => Cell::Level {
                percent,
                charging: raw & 0x80 != 0,
            },
        }
    }
}

/// What a target info reply says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetInfo {
    /// Attribute 1, the firmware version (4 bytes).
    pub firmware: Option<[u8; 4]>,
    /// Attribute 3, the vendor and product id.
    pub ids: Option<(u16, u16)>,
    /// Attribute 7, one byte per part.
    pub battery: Option<Vec<u8>>,
}

/// One setting in a reply or a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigValue {
    /// The config id.
    pub id: u16,
    /// Its value.
    pub value: Vec<u8>,
}

/// A message from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Their answer to our challenge.
    ChallengeAnswer {
        /// Status, `0` when accepted.
        status: u8,
        /// The response, when it has the right length.
        response: Option<[u8; 16]>,
    },
    /// They acknowledged our verdict.
    VerdictAcked {
        /// Status, `0` when accepted.
        status: u8,
    },
    /// Their challenge to us.
    Challenge {
        /// The number of their request.
        seq: u8,
        /// The challenge.
        challenge: [u8; 16],
    },
    /// Their verdict on our answer.
    Verdict {
        /// The number of their request.
        seq: u8,
        /// `0` when we passed.
        result: u8,
    },
    /// The reply to a target info request.
    TargetInfo {
        /// The number of our request.
        seq: u8,
        /// Status, `0` when the request was accepted.
        status: u8,
        /// What it says.
        info: TargetInfo,
    },
    /// An unsolicited battery report (`0x0E`, attribute 0).
    Battery(Vec<u8>),
    /// The reply to a settings read.
    Config {
        /// The number of our request.
        seq: u8,
        /// Status, `0` when the request was accepted.
        status: u8,
        /// The settings in it.
        values: Vec<ConfigValue>,
    },
    /// A setting changed (unsolicited).
    Pushed(Vec<ConfigValue>),
    /// The reply to a change.
    SetAck {
        /// The number of our request.
        seq: u8,
        /// Status: `0` taken (which does not mean it changed), anything else refused.
        status: u8,
    },
    /// A message whose layout does not hold together.
    Malformed {
        /// Its opcode.
        opcode: u8,
    },
    /// Anything else (logged by opcode only).
    Other,
}

/// `len (u8) | type (u8) | value (len - 1)` attributes of a target info reply or a report.
fn attributes(data: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut out = Vec::new();
    let mut rest = data;
    while let [len, tail @ ..] = rest {
        let len = usize::from(*len);
        let (attr, after) = (tail.get(..len)?, tail.get(len..)?);
        let (kind, value) = attr.split_first()?;
        out.push((*kind, value));
        rest = after;
    }
    Some(out)
}

/// `len (u8) | id (u16 BE) | value (len - 2)` settings of a reply or a report.
fn settings(data: &[u8]) -> Option<Vec<ConfigValue>> {
    let mut out = Vec::new();
    let mut rest = data;
    while let [len, tail @ ..] = rest {
        let len = usize::from(*len);
        let (setting, after) = (tail.get(..len)?, tail.get(len..)?);
        let [hi, lo, value @ ..] = setting else {
            return None;
        };
        out.push(ConfigValue {
            id: u16::from_be_bytes([*hi, *lo]),
            value: value.to_vec(),
        });
        rest = after;
    }
    Some(out)
}

fn target_info(data: &[u8]) -> Option<TargetInfo> {
    let mut info = TargetInfo::default();
    for (kind, value) in attributes(data)? {
        match (kind, value) {
            (0x01, [a, b, c, d]) => info.firmware = Some([*a, *b, *c, *d]),
            (0x03, [a, b, c, d]) => {
                info.ids = Some((u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d])));
            }
            (0x07, cells) => info.battery = Some(cells.to_vec()),
            (0x01 | 0x03, _) => return None,
            // The name, colour and the rest are not read.
            _ => {}
        }
    }
    Some(info)
}

/// A report: its battery attribute (`0x00`), anything else is not read.
fn report(data: &[u8]) -> Message {
    let Some(attrs) = attributes(data) else {
        return Message::Malformed { opcode: OP_REPORT };
    };
    attrs
        .into_iter()
        .find(|(kind, _)| *kind == 0x00)
        .map_or(Message::Other, |(_, cells)| {
            Message::Battery(cells.to_vec())
        })
}

/// The answer a frame from the earbuds asks for, when it is one of their reports: without it they send
/// the report again. `None` for any other frame, and for a report that asks for no answer.
#[must_use]
pub fn report_answer(frame: &Frame) -> Option<Request> {
    let report = matches!(frame.opcode, OP_REPORT | OP_PUSH) && is_request(frame.kind);
    (report && frame.kind & ANSWER_WANTED != 0).then_some(Request::ReportAnswer {
        opcode: frame.opcode,
        seq: frame.seq,
    })
}

/// What a frame from the earbuds says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    let request = is_request(frame.kind);
    let malformed = Message::Malformed {
        opcode: frame.opcode,
    };
    let status = frame.status.unwrap_or(0);
    let payload = frame.payload.as_slice();
    match (frame.opcode, request) {
        (OP_CHALLENGE, false) => Message::ChallengeAnswer {
            status,
            response: match payload {
                [0x01, rest @ ..] => <[u8; 16]>::try_from(rest).ok(),
                _ => None,
            },
        },
        (OP_CHALLENGE, true) => match payload {
            [0x01, rest @ ..] => match <[u8; 16]>::try_from(rest) {
                Ok(challenge) => Message::Challenge {
                    seq: frame.seq,
                    challenge,
                },
                Err(_) => malformed,
            },
            _ => malformed,
        },
        (OP_VERDICT, false) => Message::VerdictAcked { status },
        (OP_VERDICT, true) => match payload {
            [0x01, result] => Message::Verdict {
                seq: frame.seq,
                result: *result,
            },
            _ => malformed,
        },
        (OP_TARGET_INFO, false) => match target_info(payload) {
            Some(info) => Message::TargetInfo {
                seq: frame.seq,
                status,
                info,
            },
            None => malformed,
        },
        (OP_REPORT, true) => report(payload),
        (OP_GET, false) => match settings(payload) {
            Some(values) => Message::Config {
                seq: frame.seq,
                status,
                values,
            },
            None => malformed,
        },
        (OP_PUSH, true) => match settings(payload) {
            Some(values) => Message::Pushed(values),
            None => malformed,
        },
        (OP_SET | OP_SET_INFO, false) => Message::SetAck {
            seq: frame.seq,
            status,
        },
        _ => Message::Other,
    }
}

/// The firmware version as the vendor app shows it: the nibbles of the first two bytes
/// (`_parseFirmware`; `20 22 20 22` is 2.0.2.2 in both second sources).
#[must_use]
pub fn firmware_text(fw: [u8; 4]) -> String {
    let [a, b, _, _] = fw;
    format!("{}.{}.{}.{}", a >> 4, a & 0xF, b >> 4, b & 0xF)
}

#[cfg(test)]
mod tests;
