// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js (`Cmd`
// :19-101, `FeatureId` :118-129, `DefaultBroadcastEvents` :162-175) and opoBuds/opoBudsSocket.js
// (`postConnectInitialization` :41-84, `_parseData` :317-418, `_parseNotificationEvent` :420-505,
// `_parseFirmwareVersion` :507-520, `_parseBatteryEntries` :536-565, EQ :567-592, bass :605-640,
// ANC :761-856, features :858-985), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! OPPO-family requests and messages.
//!
//! A reply carries its request's command with bit `0x8000` set and its sequence number. A push
//! is a command the earbuds send on their own (`0x0204` with an event code first, `0x0503`,
//! `0x0504`, `0x0508`). Anything else decodes to [`Message::Unknown`], which keeps the command and
//! the length only (rule A9).
//!
//! Deviations from upstream (plan calls 5 and 7): a battery list shorter than its count is
//! [`MessageError::TooShort`] (upstream keeps the partial list); a reply with a non-zero status
//! is [`MessageError::Status`] (upstream ignores it, or reads on); a bass reply whose values do
//! not form a range around the current level is invalid.

use thiserror::Error;

use super::frame::{Frame, FrameError, encode};
use super::models::Feature;

/// The events we subscribe to (`DefaultBroadcastEvents`, opoBudsConfig.js:162-175).
pub const BROADCAST_EVENTS: [u8; 12] = [
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0D, 0x0E, 0x0F, 0x10, 0xF1, 0xF2,
];

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// `0x0100`.
    Handshake,
    /// `0x0205` with [`BROADCAST_EVENTS`].
    RegisterNotification,
    /// `0x0103`.
    ProductId,
    /// `0x0105`.
    Version,
    /// `0x0106`.
    Battery,
    /// `0x010C [01 01]`: the current noise mode.
    NoiseControl,
    /// `0x010D`: the listed feature switches.
    FeatureSwitches(&'static [Feature]),
    /// `0x010F`.
    EqPreset,
    /// `0x0124`.
    BassLevel,
    /// `0x0404 [01 01, set bytes…]`.
    SetNoiseControl(&'static [u8]),
    /// `0x0403 [id, on]`.
    SetFeatureSwitch(Feature, bool),
    /// `0x041E [on]`: the spatial audio type, sent after the spatial audio switch.
    SetSpatial(bool),
    /// `0x0406 [id]`.
    SetEqPreset(u8),
    /// `0x041B [fb 05 level]`.
    SetBassLevel(i8),
}

impl Request {
    /// The command.
    #[must_use]
    pub const fn command(&self) -> u16 {
        match self {
            Request::Handshake => 0x0100,
            Request::ProductId => 0x0103,
            Request::Version => 0x0105,
            Request::Battery => 0x0106,
            Request::NoiseControl => 0x010C,
            Request::FeatureSwitches(_) => 0x010D,
            Request::EqPreset => 0x010F,
            Request::BassLevel => 0x0124,
            Request::RegisterNotification => 0x0205,
            Request::SetFeatureSwitch(..) => 0x0403,
            Request::SetNoiseControl(_) => 0x0404,
            Request::SetEqPreset(_) => 0x0406,
            Request::SetBassLevel(_) => 0x041B,
            Request::SetSpatial(_) => 0x041E,
        }
    }

    /// The command the earbuds answer this request with.
    #[must_use]
    pub const fn reply_command(&self) -> u16 {
        self.command() | 0x8000
    }

    /// The payload.
    #[must_use]
    pub fn payload(&self) -> Vec<u8> {
        match self {
            Request::Handshake
            | Request::ProductId
            | Request::Version
            | Request::Battery
            | Request::EqPreset
            | Request::BassLevel => Vec::new(),
            Request::RegisterNotification => {
                let mut p = vec![u8::try_from(BROADCAST_EVENTS.len()).unwrap_or(0)];
                p.extend_from_slice(&BROADCAST_EVENTS);
                p
            }
            Request::NoiseControl => vec![0x01, 0x01],
            Request::FeatureSwitches(features) => {
                let mut p = vec![u8::try_from(features.len()).unwrap_or(0)];
                p.extend(features.iter().map(|f| f.id()));
                p
            }
            Request::SetNoiseControl(set) => {
                let mut p = vec![0x01, 0x01];
                p.extend_from_slice(set);
                p
            }
            Request::SetFeatureSwitch(feature, on) => vec![feature.id(), u8::from(*on)],
            Request::SetSpatial(on) => vec![u8::from(*on)],
            Request::SetEqPreset(id) => vec![*id],
            Request::SetBassLevel(level) => vec![BASS_MIN_BYTE, BASS_MAX_BYTE, level_byte(*level)],
        }
    }

    /// The frame to send, with this sequence number.
    ///
    /// # Errors
    /// [`FrameError::PayloadTooLong`] never happens for a request of this crate; it is kept so no
    /// request is sent unchecked.
    pub fn encode(&self, seq: u8) -> Result<Vec<u8>, FrameError> {
        encode(self.command(), seq, &self.payload())
    }
}

/// The wire byte of a signed level (two's complement).
const fn level_byte(level: i8) -> u8 {
    u8::from_ne_bytes(level.to_ne_bytes())
}

/// Upstream's `setBassLevel` always writes `-5` and `5` as the range (opoBudsSocket.js:633-634).
const BASS_MIN_BYTE: u8 = 0xFB;
const BASS_MAX_BYTE: u8 = 0x05;

/// One battery entry: component 1 left, 2 right, 3 case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryEntry {
    /// The component id.
    pub component: u8,
    /// The level, the low seven bits of the byte.
    pub level: u8,
    /// The top bit of the byte.
    pub charging: bool,
}

/// What a frame means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// `0x8100`.
    HandshakeAck,
    /// `0x8205`.
    NotificationAck,
    /// The product id (`0x8103`).
    ProductId {
        /// The 3-byte id.
        id: u32,
    },
    /// The firmware version (`0x8105`): the dotted part of the version string, else its first.
    Version {
        /// The text.
        text: String,
    },
    /// Batteries (`0x8106`, or event `01`).
    Battery(Vec<BatteryEntry>),
    /// The noise mode as the earbuds report it (`0x810C`, or event `03`).
    NoiseControl {
        /// The event bytes.
        event: Vec<u8>,
    },
    /// Feature switches `(id, value)` (`0x810D`, or `0x0503`).
    FeatureSwitches(Vec<(u8, u8)>),
    /// The EQ preset id (`0x810F`, or `0x0504`).
    EqPreset(u8),
    /// The bass level (`0x8124`, or `0x0508`).
    BassLevel {
        /// The lowest level.
        min: i8,
        /// The highest level.
        max: i8,
        /// The current level.
        current: i8,
    },
    /// Game mode changed (event `05`).
    GameMode(bool),
    /// Spatial audio changed (event `0F`).
    Spatial(bool),
    /// High-res audio changed (event `10`).
    HighRes(bool),
    /// The response to a SET (`0x84xx`). The payload is not read upstream; the first byte is kept
    /// when there is one.
    WriteAck {
        /// The SET's command.
        command: u16,
        /// The first payload byte, if any.
        status: Option<u8>,
    },
    /// A command we do not handle: its number and payload length only.
    Unknown {
        /// The command.
        command: u16,
        /// The payload length.
        len: usize,
    },
}

/// Why a frame did not decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageError {
    /// The payload is shorter than the message needs.
    #[error("message {command:#06x} too short")]
    TooShort {
        /// The frame's command.
        command: u16,
    },
    /// The earbuds answered with a non-zero status.
    #[error("message {command:#06x} reports status {status:#04x}")]
    Status {
        /// The frame's command.
        command: u16,
        /// The status byte.
        status: u8,
    },
    /// A value outside what the message allows.
    #[error("message {command:#06x} carries an invalid {what}")]
    Invalid {
        /// The frame's command.
        command: u16,
        /// What is invalid.
        what: &'static str,
        /// The raw value.
        raw: u32,
    },
}

impl MessageError {
    /// The command of the frame that failed.
    #[must_use]
    pub const fn command(&self) -> u16 {
        match self {
            MessageError::TooShort { command }
            | MessageError::Status { command, .. }
            | MessageError::Invalid { command, .. } => *command,
        }
    }
}

/// The payload after a zero status byte.
fn after_status(command: u16, payload: &[u8]) -> Result<&[u8], MessageError> {
    match payload {
        [] => Err(MessageError::TooShort { command }),
        [0x00, rest @ ..] => Ok(rest),
        [status, ..] => Err(MessageError::Status {
            command,
            status: *status,
        }),
    }
}

/// Decodes one frame.
///
/// # Errors
/// [`MessageError`] when a frame of a command we read is too short, reports a non-zero status or
/// carries a value outside its range.
pub fn decode(frame: &Frame) -> Result<Message, MessageError> {
    let command = frame.command;
    let payload = frame.payload.as_slice();
    match command {
        0x8100 => Ok(Message::HandshakeAck),
        0x8205 => Ok(Message::NotificationAck),
        0x8103 => product_id(command, payload),
        0x8105 => version(command, payload),
        0x8106 => battery(command, after_status(command, payload)?),
        0x810C => noise_reply(command, payload),
        0x810D => {
            let rest = after_status(command, payload)?;
            feature_pairs(command, rest)
        }
        0x0503 => feature_pairs(command, payload),
        0x810F => {
            let rest = after_status(command, payload)?;
            match rest {
                [id, ..] => Ok(Message::EqPreset(*id)),
                [] => Err(MessageError::TooShort { command }),
            }
        }
        0x0504 => match payload {
            [] => Err(MessageError::TooShort { command }),
            [0x00, id, ..] | [id, ..] => Ok(Message::EqPreset(*id)),
        },
        0x8124 | 0x0508 => bass(command, payload),
        0x0204 => event(command, payload),
        _ if command & 0xFF00 == 0x8400 => Ok(Message::WriteAck {
            command: command & 0x7FFF,
            status: payload.first().copied(),
        }),
        _ => Ok(Message::Unknown {
            command,
            len: payload.len(),
        }),
    }
}

fn product_id(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    match payload {
        [0x00, a, b, c, ..] => Ok(Message::ProductId {
            id: u32::from(*a) | u32::from(*b) << 8 | u32::from(*c) << 16,
        }),
        [0x00, ..] | [] => Err(MessageError::TooShort { command }),
        [status, ..] => Err(MessageError::Status {
            command,
            status: *status,
        }),
    }
}

/// Whether `part` looks like `\d+(\.\d+){1,3}` (opoBudsSocket.js:517).
fn is_dotted_version(part: &str) -> bool {
    let groups: Vec<&str> = part.split('.').collect();
    (2..=4).contains(&groups.len())
        && groups
            .iter()
            .all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()))
}

/// The version text of a `0x8105` payload after its status byte: the bytes after one more byte,
/// trailing NULs removed, split on `,`, the first dotted part, else the first part.
pub(crate) fn version_text(after_status: &[u8]) -> Option<String> {
    let [_, text @ ..] = after_status else {
        return None;
    };
    let text = String::from_utf8_lossy(text);
    let text = text.trim_end_matches('\0');
    let parts: Vec<&str> = text.split(',').collect();
    let chosen = parts
        .iter()
        .find(|p| is_dotted_version(p))
        .or_else(|| parts.first())
        .copied()
        .unwrap_or("");
    (!chosen.is_empty()).then(|| chosen.to_owned())
}

fn version(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let rest = after_status(command, payload)?;
    if rest.is_empty() {
        return Err(MessageError::TooShort { command });
    }
    version_text(rest)
        .map(|text| Message::Version { text })
        .ok_or(MessageError::Invalid {
            command,
            what: "firmware version",
            raw: 0,
        })
}

fn battery(command: u16, bytes: &[u8]) -> Result<Message, MessageError> {
    let [count, entries @ ..] = bytes else {
        return Err(MessageError::TooShort { command });
    };
    let want = usize::from(*count);
    let list: Vec<BatteryEntry> = entries
        .as_chunks::<2>()
        .0
        .iter()
        .take(want)
        .map(|[component, raw]| BatteryEntry {
            component: *component,
            level: raw & 0x7F,
            charging: raw & 0x80 != 0,
        })
        .collect();
    if list.len() < want {
        return Err(MessageError::TooShort { command });
    }
    Ok(Message::Battery(list))
}

fn noise_reply(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let rest = after_status(command, payload)?;
    match rest {
        [0x01, _, mode @ ..] if !mode.is_empty() => {
            // `payload.length >= 4 ? slice(3) : [payload[2]]`, with the status byte gone: the
            // bytes after the action and one more byte; a single byte is the mode itself.
            Ok(Message::NoiseControl {
                event: mode.to_vec(),
            })
        }
        [0x01, last] => Ok(Message::NoiseControl { event: vec![*last] }),
        [0x01] | [] => Err(MessageError::TooShort { command }),
        [_, ..] => Ok(Message::Unknown {
            command,
            len: payload.len(),
        }),
    }
}

/// Feature pairs `(id, value)`; the first byte is the count.
fn feature_pairs(command: u16, bytes: &[u8]) -> Result<Message, MessageError> {
    let [count, pairs @ ..] = bytes else {
        return Err(MessageError::TooShort { command });
    };
    let want = usize::from(*count);
    let list: Vec<(u8, u8)> = pairs
        .as_chunks::<2>()
        .0
        .iter()
        .take(want)
        .map(|[id, value]| (*id, *value))
        .collect();
    if list.len() < want {
        return Err(MessageError::TooShort { command });
    }
    Ok(Message::FeatureSwitches(list))
}

fn bass(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    // opoBudsSocket.js:613: `offset = len >= 4 && payload[0] === 0 ? 1 : 0`.
    let bytes = match payload {
        [0x00, rest @ ..] if payload.len() >= 4 => rest,
        _ => payload,
    };
    let [min, max, current, ..] = bytes else {
        return Err(MessageError::TooShort { command });
    };
    let signed = |v: u8| i8::from_le_bytes([v]);
    let (min, max, current) = (signed(*min), signed(*max), signed(*current));
    if min > max || current < min || current > max {
        return Err(MessageError::Invalid {
            command,
            what: "bass level",
            raw: u32::from(level_byte(current)),
        });
    }
    Ok(Message::BassLevel { min, max, current })
}

fn event(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let [code, data @ ..] = payload else {
        return Err(MessageError::TooShort { command });
    };
    let flag = |what: &'static str, make: fn(bool) -> Message| match data {
        [0x00, ..] => Ok(make(false)),
        [0x01, ..] => Ok(make(true)),
        [raw, ..] => Err(MessageError::Invalid {
            command,
            what,
            raw: u32::from(*raw),
        }),
        [] => Err(MessageError::TooShort { command }),
    };
    match code {
        0x01 => battery(command, data),
        0x03 => match data {
            // `[action, _, mode…]`: the bytes from index 2, or the last byte when shorter.
            [0x01, _, mode @ ..] if !mode.is_empty() => Ok(Message::NoiseControl {
                event: mode.to_vec(),
            }),
            [0x01, last] => Ok(Message::NoiseControl { event: vec![*last] }),
            [0x01] | [] => Err(MessageError::TooShort { command }),
            [_, ..] => Ok(Message::Unknown {
                command,
                len: payload.len(),
            }),
        },
        0x05 => flag("game mode", Message::GameMode),
        0x0F => flag("spatial audio", Message::Spatial),
        0x10 => flag("high-res audio", Message::HighRes),
        _ => Ok(Message::Unknown {
            command,
            len: payload.len(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oppo::models::{OPPO_MODELS, model_by_product_id};
    use proptest::prelude::*;

    fn fr(command: u16, payload: &[u8]) -> Frame {
        Frame {
            command,
            seq: 0,
            payload: payload.to_vec(),
        }
    }

    fn msg(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
        decode(&fr(command, payload))
    }

    fn feats(id: u32) -> &'static [Feature] {
        model_by_product_id(id).unwrap().features
    }

    // derived-upstream: opoBudsSocket.js `_parseData` PRODUCT_ID_RSP (:321-329), c7d169b, bytes
    // computed by hand from the algorithm (`p[1] | p[2] << 8 | p[3] << 16`).
    #[test]
    fn product_id_reply() {
        assert_eq!(
            msg(0x8103, &[0x00, 0x12, 0x48, 0x06]),
            Ok(Message::ProductId { id: 0x06_4812 })
        );
        assert_eq!(
            msg(0x8103, &[0x00, 0x14, 0x54, 0x06]),
            Ok(Message::ProductId { id: 0x06_5414 })
        );
        assert_eq!(
            msg(0x8103, &[0x00, 0x05, 0x00, 0x20]),
            Ok(Message::ProductId { id: 0x20_0005 })
        );
    }

    // Deviation, plan call 7: upstream ignores a non-zero status (:322).
    #[test]
    fn product_id_bad_status() {
        assert_eq!(
            msg(0x8103, &[0x01, 0x12, 0x48, 0x06]),
            Err(MessageError::Status {
                command: 0x8103,
                status: 1
            })
        );
        assert_eq!(
            msg(0x8103, &[0x00, 0x12]),
            Err(MessageError::TooShort { command: 0x8103 })
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseFirmwareVersion` (:507-520), c7d169b: the text
    // after two bytes, trailing NULs removed, split on ',', first dotted part.
    #[test]
    fn version_selects_dotted_part() {
        let mut payload = vec![0x00, 0x00];
        payload.extend_from_slice(b"BT,1.2.3.4\0\0");
        assert_eq!(
            msg(0x8105, &payload),
            Ok(Message::Version {
                text: "1.2.3.4".to_owned()
            })
        );
    }

    #[test]
    fn version_falls_back_to_first_part() {
        let mut payload = vec![0x00, 0x00];
        payload.extend_from_slice(b"abc,def");
        assert_eq!(
            msg(0x8105, &payload),
            Ok(Message::Version {
                text: "abc".to_owned()
            })
        );
        assert!(matches!(
            msg(0x8105, &[0x00, 0x00]),
            Err(MessageError::Invalid { .. })
        ));
    }

    // derived-upstream: opoBudsSocket.js `_parseBatteryResponse` / `_parseBatteryEntries`
    // (:526-565), c7d169b, bytes computed by hand: 0x48 = 72, 0xc1 = 0x80 | 65, 0x28 = 40.
    #[test]
    fn battery_reply() {
        let want = Ok(Message::Battery(vec![
            BatteryEntry {
                component: 1,
                level: 72,
                charging: false,
            },
            BatteryEntry {
                component: 2,
                level: 65,
                charging: true,
            },
            BatteryEntry {
                component: 3,
                level: 40,
                charging: false,
            },
        ]));
        assert_eq!(
            msg(0x8106, &[0x00, 0x03, 0x01, 0x48, 0x02, 0xc1, 0x03, 0x28]),
            want
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseNotificationEvent` BATTERY (:428-430), c7d169b.
    #[test]
    fn battery_push() {
        let got = msg(0x0204, &[0x01, 0x03, 0x01, 0x47, 0x02, 0x41, 0x03, 0x28]).unwrap();
        let Message::Battery(list) = got else {
            panic!("not a battery message")
        };
        let levels: Vec<(u8, u8, bool)> = list
            .iter()
            .map(|e| (e.component, e.level, e.charging))
            .collect();
        assert_eq!(levels, vec![(1, 71, false), (2, 65, false), (3, 40, false)]);
    }

    // Deviation, plan call 5: upstream keeps the partial list (:541-547).
    #[test]
    fn battery_short_list_is_too_short() {
        assert_eq!(
            msg(0x8106, &[0x00, 0x03, 0x01, 0x48, 0x02, 0xc1]),
            Err(MessageError::TooShort { command: 0x8106 })
        );
    }

    // derived-upstream: opoBudsSocket.js `_getNoiseControl` (:761-764), c7d169b, frame computed
    // by hand from `_encode` and re-derived with a scratch encoder.
    #[test]
    fn noise_get_payload() {
        assert_eq!(
            Request::NoiseControl.encode(6).unwrap(),
            [
                0xaa, 0x09, 0x00, 0x00, 0x0c, 0x01, 0x06, 0x02, 0x00, 0x01, 0x01
            ]
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseAncResponse` (:783-813), c7d169b: with a payload
    // of four or more bytes the mode bytes are `payload.slice(3)`, else `[payload[2]]`.
    #[test]
    fn noise_reply_uses_bytes_from_3() {
        assert_eq!(
            msg(0x810C, &[0x00, 0x01, 0x01, 0x08]),
            Ok(Message::NoiseControl { event: vec![0x08] })
        );
        assert_eq!(
            msg(0x810C, &[0x00, 0x01, 0x01, 0x10, 0x00]),
            Ok(Message::NoiseControl {
                event: vec![0x10, 0x00]
            })
        );
    }

    #[test]
    fn noise_reply_short_uses_byte_2() {
        assert_eq!(
            msg(0x810C, &[0x00, 0x01, 0x08]),
            Ok(Message::NoiseControl { event: vec![0x08] })
        );
        assert_eq!(
            msg(0x810C, &[0x00, 0x01]),
            Err(MessageError::TooShort { command: 0x810C })
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseAncEvent` (:815-840): action 1, `eventData`
    // length >= 3 gives `eventData.slice(2)`, c7d169b.
    #[test]
    fn noise_push() {
        assert_eq!(
            msg(0x0204, &[0x03, 0x01, 0x00, 0x08, 0x00]),
            Ok(Message::NoiseControl {
                event: vec![0x08, 0x00]
            })
        );
    }

    // derived-upstream: opoBudsSocket.js `setNoiseControl` (:842-856), c7d169b: payload
    // `[01 01, …set]`; frame computed by hand.
    #[test]
    fn set_noise_transparency_air7() {
        assert_eq!(
            Request::SetNoiseControl(&[0x02]).encode(7).unwrap(),
            [
                0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x07, 0x03, 0x00, 0x01, 0x01, 0x02
            ]
        );
    }

    // derived-upstream: opoBudsSocket.js `_getFeatureSwitches` (:858-873), c7d169b, frame computed
    // by hand. Find my phone (0x26) is not asked for (owner ruling 3): upstream's list for this
    // model has ten ids, ours nine.
    #[test]
    fn feature_get_lists_model_features_only() {
        assert_eq!(
            Request::FeatureSwitches(feats(0x06_4812))
                .encode(7)
                .unwrap(),
            [
                0xaa, 0x11, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x0a, 0x00, 0x09, 0x04, 0x06, 0x11, 0x1a,
                0x09, 0x1b, 0x18, 0x1d, 0x08
            ]
        );
        assert_eq!(
            Request::FeatureSwitches(feats(0x06_5414))
                .encode(7)
                .unwrap(),
            [
                0xaa, 0x0e, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x07, 0x00, 0x06, 0x04, 0x06, 0x11, 0x1b,
                0x18, 0x1d
            ]
        );
        assert_eq!(
            Request::FeatureSwitches(feats(0x20_0005))
                .encode(7)
                .unwrap(),
            [
                0xaa, 0x0b, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x04, 0x00, 0x03, 0x06, 0x1b, 0x1d
            ]
        );
        for m in &OPPO_MODELS {
            let p = Request::FeatureSwitches(m.features).payload();
            assert!(!p.contains(&0x26), "{}", m.name);
        }
    }

    // derived-upstream: opoBudsSocket.js `_parseFeatureSwitchResponse` (:875-882) and
    // `_parseFeatureSwitchEvent` (:884-891), c7d169b.
    #[test]
    fn feature_reply() {
        assert_eq!(
            msg(0x810D, &[0x00, 0x02, 0x04, 0x01, 0x06, 0x00]),
            Ok(Message::FeatureSwitches(vec![(0x04, 1), (0x06, 0)]))
        );
    }

    #[test]
    fn feature_push_0503() {
        assert_eq!(
            msg(0x0503, &[0x02, 0x04, 0x01, 0x06, 0x00]),
            Ok(Message::FeatureSwitches(vec![(0x04, 1), (0x06, 0)]))
        );
        assert_eq!(
            msg(0x0503, &[0x02, 0x04, 0x01]),
            Err(MessageError::TooShort { command: 0x0503 })
        );
    }

    // derived-upstream: opoBudsSocket.js `setFeatureSwitch` (:911-915) and `setSpatialAudio`
    // (:954-961), c7d169b; frames computed by hand.
    #[test]
    fn set_feature() {
        assert_eq!(
            Request::SetFeatureSwitch(Feature::GameMode, true)
                .encode(7)
                .unwrap(),
            [
                0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x07, 0x02, 0x00, 0x06, 0x01
            ]
        );
        assert_eq!(
            Request::SetFeatureSwitch(Feature::SpatialAudio, true).payload(),
            [0x1b, 0x01]
        );
    }

    #[test]
    fn set_spatial() {
        assert_eq!(
            Request::SetSpatial(true).encode(7).unwrap(),
            [0xaa, 0x08, 0x00, 0x00, 0x1e, 0x04, 0x07, 0x01, 0x00, 0x01]
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseEqResponse` (:571-578), `_parseEqNotify`
    // (:580-587), c7d169b.
    #[test]
    fn eq_reply() {
        assert_eq!(msg(0x810F, &[0x00, 0x01]), Ok(Message::EqPreset(1)));
        assert_eq!(
            msg(0x810F, &[0x00]),
            Err(MessageError::TooShort { command: 0x810F })
        );
    }

    #[test]
    fn eq_push_0504() {
        assert_eq!(msg(0x0504, &[0x00, 0x02]), Ok(Message::EqPreset(2)));
        assert_eq!(msg(0x0504, &[0x03]), Ok(Message::EqPreset(3)));
    }

    // derived-upstream: opoBudsSocket.js `_parseDynamicBassOpo` (:609-629) and `setBassLevel`
    // (:631-640), c7d169b, bytes computed by hand (0xfb = -5).
    #[test]
    fn bass_reply() {
        assert_eq!(
            msg(0x8124, &[0x00, 0xfb, 0x05, 0x02]),
            Ok(Message::BassLevel {
                min: -5,
                max: 5,
                current: 2
            })
        );
    }

    #[test]
    fn bass_push_no_status() {
        assert_eq!(
            msg(0x0508, &[0xfb, 0x05, 0xff]),
            Ok(Message::BassLevel {
                min: -5,
                max: 5,
                current: -1
            })
        );
        assert!(matches!(
            msg(0x0508, &[0xfb, 0x05, 0x09]),
            Err(MessageError::Invalid { .. })
        ));
        assert_eq!(
            msg(0x0508, &[0xfb, 0x05]),
            Err(MessageError::TooShort { command: 0x0508 })
        );
    }

    #[test]
    fn set_bass() {
        assert_eq!(Request::SetBassLevel(2).payload(), [0xfb, 0x05, 0x02]);
        assert_eq!(Request::SetBassLevel(-3).payload(), [0xfb, 0x05, 0xfd]);
        assert_eq!(
            Request::SetBassLevel(2).encode(7).unwrap(),
            [
                0xaa, 0x0a, 0x00, 0x00, 0x1b, 0x04, 0x07, 0x03, 0x00, 0xfb, 0x05, 0x02
            ]
        );
    }

    #[test]
    fn set_eq() {
        assert_eq!(
            Request::SetEqPreset(1).encode(7).unwrap(),
            [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x07, 0x01, 0x00, 0x01]
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseNotificationEvent` GAME_MODE (:436-439), 0x0F
    // (:453-456), 0x10 (:458-461), c7d169b.
    #[test]
    fn game_mode_event() {
        assert_eq!(msg(0x0204, &[0x05, 0x01]), Ok(Message::GameMode(true)));
        assert_eq!(msg(0x0204, &[0x0f, 0x00]), Ok(Message::Spatial(false)));
        assert_eq!(msg(0x0204, &[0x10, 0x01]), Ok(Message::HighRes(true)));
        assert!(matches!(
            msg(0x0204, &[0x05, 0x07]),
            Err(MessageError::Invalid { raw: 7, .. })
        ));
    }

    // derived-upstream: opoBudsSocket.js `_handleMessage` (:262-270): a `0x84xx` response only
    // completes the request; its payload is not read.
    #[test]
    fn write_ack() {
        assert_eq!(
            msg(0x8404, &[0x00]),
            Ok(Message::WriteAck {
                command: 0x0404,
                status: Some(0)
            })
        );
        assert_eq!(
            msg(0x8403, &[]),
            Ok(Message::WriteAck {
                command: 0x0403,
                status: None
            })
        );
    }

    // derived-upstream: opoBudsSocket.js `_parseData` default (:413-416), c7d169b (rule A9).
    #[test]
    fn unknown_command_is_unknown() {
        assert_eq!(
            msg(0x8112, &[1, 2, 3]),
            Ok(Message::Unknown {
                command: 0x8112,
                len: 3
            })
        );
    }

    #[test]
    fn unknown_event_code_is_unknown() {
        assert_eq!(
            msg(0x0204, &[0x0e, 0x01, 0x02]),
            Ok(Message::Unknown {
                command: 0x0204,
                len: 3
            })
        );
    }

    #[test]
    fn handshake_and_registration_acks() {
        assert_eq!(msg(0x8100, &[]), Ok(Message::HandshakeAck));
        assert_eq!(msg(0x8205, &[0x00]), Ok(Message::NotificationAck));
    }

    #[test]
    fn requests_name_their_reply() {
        assert_eq!(Request::Battery.reply_command(), 0x8106);
        assert_eq!(Request::SetNoiseControl(&[1]).reply_command(), 0x8404);
    }

    proptest! {
        #[test]
        fn decode_never_panics(
            command in any::<u16>(),
            payload in proptest::collection::vec(any::<u8>(), 0..64),
        ) {
            let _ = decode(&Frame { command, seq: 0, payload });
        }
    }
}
