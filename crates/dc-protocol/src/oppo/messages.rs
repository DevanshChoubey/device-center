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
//! not form a range around the current level is invalid; events `0F` and `10` are not read
//! (upstream takes them for spatial and high-res audio, another source for something else).

use thiserror::Error;

use super::bass::{BassRange, Tone, Tones};
use super::custom_eq::{self, CustomPreset};
use super::frame::Frame;
use super::gestures::{Gesture, GestureEntry, Side};
use super::guard::{self, Refusal};
use super::hosts::{self, Host};
use super::models::Feature;

/// The events we subscribe to: battery, wearing and noise control, as the maker's app does. Upstream's
/// list (`DefaultBroadcastEvents`, opoBudsConfig.js:162-175) also has F1 and F2, which carry the
/// addresses and names of other devices.
pub const BROADCAST_EVENTS: [u8; 3] = [0x01, 0x02, 0x03];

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
    /// `0x0124`: the one bass level.
    BassLevel,
    /// `0x012C`: the three levels.
    BassTones,
    /// `0x0108`: the gesture table (derived-private: PN-OPPO-248).
    Gestures,
    /// `0x0122`: the custom equalizer presets (derived-private: PN-OPPO-368).
    CustomEqList,
    /// `0x0112`: the dual connection device list (derived-private: PN-OPPO-415).
    Hosts,
    /// `0x0400 [01|00]`: find my earbuds, start (`true`) or stop, both buds; no side byte exists
    /// (derived-private: PN-OPPO-420).
    Find(bool),
    /// `0x0404 [01 01, set bytes…]`.
    SetNoiseControl(&'static [u8]),
    /// `0x0403 [id, on]`.
    SetFeatureSwitch(Feature, bool),
    /// `0x0406 [id]`.
    SetEqPreset(u8),
    /// `0x0406 [id]` for the model with this product id, whose preset ids go above 3
    /// ([`guard::PRESETS_BY_MODEL`]).
    SetModelEqPreset(u32, u8),
    /// `0x041B [lowest, highest, level]`, and the tone behind them for one of the three levels: the range the earbuds
    /// reported goes with every change.
    SetBass {
        /// The range the earbuds reported.
        range: BassRange,
        /// The new level.
        level: i8,
        /// Which of three levels; `None` for the one.
        tone: Option<Tone>,
    },
    /// `0x0401 [count, (dev, button, act, function)…]`: `side`'s `gesture` does `function`, one
    /// entry for each button in `buttons` (bit `n` for button `n`, ascending; PN-OPPO-248).
    SetGesture {
        /// The bud.
        side: Side,
        /// The gesture.
        gesture: Gesture,
        /// The buttons that hold the gesture in the table read on the link.
        buttons: u8,
        /// The function byte.
        function: u8,
    },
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
            Request::Gestures => 0x0108,
            Request::NoiseControl => 0x010C,
            Request::FeatureSwitches(_) => 0x010D,
            Request::Hosts => 0x0112,
            Request::EqPreset => 0x010F,
            Request::CustomEqList => 0x0122,
            Request::BassLevel => 0x0124,
            Request::BassTones => 0x012C,
            Request::RegisterNotification => 0x0205,
            Request::Find(_) => 0x0400,
            Request::SetGesture { .. } => 0x0401,
            Request::SetFeatureSwitch(..) => 0x0403,
            Request::SetNoiseControl(_) => 0x0404,
            Request::SetEqPreset(_) | Request::SetModelEqPreset(..) => 0x0406,
            Request::SetBass { .. } => 0x041B,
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
            | Request::BassLevel
            | Request::BassTones
            | Request::Gestures
            | Request::CustomEqList
            | Request::Hosts => Vec::new(),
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
            Request::SetEqPreset(id) | Request::SetModelEqPreset(_, id) => vec![*id],
            Request::Find(on) => vec![u8::from(*on)],
            Request::SetBass { range, level, tone } => {
                let mut p = vec![
                    level_byte(range.min()),
                    level_byte(range.max()),
                    level_byte(*level),
                ];
                p.extend(tone.map(Tone::wire));
                p
            }
            Request::SetGesture {
                side,
                gesture,
                buttons,
                function,
            } => {
                let entries: Vec<u8> = (0..8_u8)
                    .filter(|b| buttons >> b & 1 == 1)
                    .flat_map(|button| [side.dev(), button, gesture.act(), *function])
                    .collect();
                let mut p = vec![u8::try_from(entries.len() / 4).unwrap_or(0)];
                p.extend(entries);
                p
            }
        }
    }

    /// The frame to send, with this sequence number.
    ///
    /// # Errors
    /// [`Refusal`] when the wire guard does not let it out.
    pub fn encode(&self, seq: u8) -> Result<Vec<u8>, Refusal> {
        if let Request::SetModelEqPreset(model, id) = self {
            return guard::encode_model_preset(*model, seq, *id);
        }
        guard::encode(self.command(), seq, &self.payload())
    }
}

/// The wire byte of a signed level (two's complement).
const fn level_byte(level: i8) -> u8 {
    u8::from_ne_bytes(level.to_ne_bytes())
}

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
    /// The firmware version (`0x8105`): the dotted part of the version string, else the versions of
    /// left, right and case joined with a dot, else its first part.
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
    /// The three levels (`0x812C`).
    BassTones {
        /// Their range, the same for all three.
        range: BassRange,
        /// The levels.
        tones: Tones,
    },
    /// One of the three levels changed (`0x0508` with a tone).
    BassTone {
        /// Which.
        tone: Tone,
        /// Its level.
        level: i8,
    },
    /// Game mode changed (event `05`).
    GameMode(bool),
    /// The gesture table (`0x8108`), in the earbuds' order (PN-OPPO-248).
    Gestures(Vec<GestureEntry>),
    /// The custom equalizer presets (`0x8122`), in the earbuds' order (PN-OPPO-368).
    CustomEq(Vec<CustomPreset>),
    /// The other devices listed for dual connection (`0x8112`, or event `06`), in the earbuds'
    /// order, without their addresses (derived-private: PN-OPPO-415).
    Hosts(Vec<Host>),
    /// The response to a SET (`0x84xx`): a status, 0 when the earbuds took it. Upstream does not read
    /// it.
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
        0x812C => bass_tones(command, after_status(command, payload)?),
        0x0508 if payload.len() == 4 => bass_tone(command, payload),
        0x8124 | 0x0508 => bass(command, payload),
        0x8108 => gestures(command, after_status(command, payload)?),
        0x8122 => {
            custom_eq::presets(command, after_status(command, payload)?).map(Message::CustomEq)
        }
        0x8112 => hosts::hosts(command, after_status(command, payload)?).map(Message::Hosts),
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

/// The version of a text made of `<component>,<kind>,<version>` records, as the maker's app shows it:
/// the kind 2 versions of left (1), right (2) and case (3), in that order, joined with a dot. `None`
/// when `parts` are not such records, or none of them is of kind 2.
fn record_version(parts: &[&str]) -> Option<String> {
    let (records, []) = parts.as_chunks::<3>() else {
        return None;
    };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !records.iter().flatten().all(|field| number(field)) {
        return None;
    }
    let of = |side: &str| {
        records
            .iter()
            .find(|[component, kind, _]| *component == side && *kind == "2")
            .map(|[_, _, version]| *version)
    };
    let shown: Vec<&str> = ["1", "2", "3"].into_iter().filter_map(of).collect();
    (!shown.is_empty()).then(|| shown.join("."))
}

/// The version text of a `0x8105` payload after its status byte: the bytes after one more byte,
/// trailing NULs removed, split on `,`, the first dotted part, else the version its records give
/// ([`record_version`]), else the first part.
pub(crate) fn version_text(after_status: &[u8]) -> Option<String> {
    let [_, text @ ..] = after_status else {
        return None;
    };
    let text = String::from_utf8_lossy(text);
    let text = text.trim_end_matches('\0');
    let parts: Vec<&str> = text.split(',').collect();
    let chosen = match parts.iter().find(|p| is_dotted_version(p)) {
        Some(dotted) => (*dotted).to_owned(),
        None => record_version(&parts)
            .or_else(|| parts.first().map(|p| (*p).to_owned()))
            .unwrap_or_default(),
    };
    (!chosen.is_empty()).then_some(chosen)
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
        [0x01, 0x01, mode @ ..] if !mode.is_empty() => {
            // `payload.length >= 4 ? slice(3) : [payload[2]]`, with the status byte gone: the
            // bytes after `01 01`; a single byte is the mode itself.
            Ok(Message::NoiseControl {
                event: mode.to_vec(),
            })
        }
        [0x01, last] => Ok(Message::NoiseControl { event: vec![*last] }),
        [0x01] | [] => Err(MessageError::TooShort { command }),
        [action, ..] => Err(MessageError::Invalid {
            command,
            what: "noise control action",
            raw: u32::from(*action),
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

/// Gesture entries; the first byte is the count.
fn gestures(command: u16, bytes: &[u8]) -> Result<Message, MessageError> {
    let [count, entries @ ..] = bytes else {
        return Err(MessageError::TooShort { command });
    };
    let want = usize::from(*count);
    let list: Vec<GestureEntry> = entries
        .as_chunks::<4>()
        .0
        .iter()
        .take(want)
        .map(|[dev, button, act, function]| GestureEntry {
            dev: *dev,
            button: *button,
            act: *act,
            function: *function,
        })
        .collect();
    if list.len() < want {
        return Err(MessageError::TooShort { command });
    }
    Ok(Message::Gestures(list))
}

/// `count`, then `lowest, highest, level, tone` for each (derived-doc: PairFree 629c134 `docs/oneplus/PROTOCOL.md` L255). Only the
/// three tones, each once, with one range and a level inside it, are an answer.
fn bass_tones(command: u16, rest: &[u8]) -> Result<Message, MessageError> {
    let invalid = |what, raw: u8| MessageError::Invalid {
        command,
        what,
        raw: u32::from(raw),
    };
    let [count, entries @ ..] = rest else {
        return Err(MessageError::TooShort { command });
    };
    if *count != 3 {
        return Err(invalid("number of bass levels", *count));
    }
    let (entries, more) = entries.as_chunks::<4>();
    if entries.len() < 3 {
        return Err(MessageError::TooShort { command });
    }
    if entries.len() > 3 || !more.is_empty() {
        return Err(invalid("bytes after the bass levels", *count));
    }
    let mut found: [Option<i8>; 3] = [None; 3];
    let mut range = None;
    for [min, max, level, raw] in entries {
        let own = BassRange::new(signed(*min), signed(*max)).ok_or(invalid("bass range", *max))?;
        if *range.get_or_insert(own) != own {
            return Err(invalid("bass range", *max));
        }
        let level_now = signed(*level);
        if !own.contains(level_now) {
            return Err(invalid("bass level", *level));
        }
        let tone = Tone::from_wire(*raw).ok_or(invalid("bass tone", *raw))?;
        let place = Tone::ALL.into_iter().position(|t| t == tone);
        let slot = place
            .and_then(|at| found.get_mut(at))
            .filter(|slot| slot.is_none())
            .ok_or(invalid("bass tone", *raw))?;
        *slot = Some(level_now);
    }
    match (range, found) {
        (Some(range), [Some(low), Some(middle), Some(high)]) => Ok(Message::BassTones {
            range,
            tones: Tones { low, middle, high },
        }),
        _ => Err(MessageError::TooShort { command }),
    }
}

/// One of the three levels, told by the earbuds: `lowest, highest, level, tone`, no status.
fn bass_tone(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    let [min, max, level, raw] = payload else {
        return Err(MessageError::TooShort { command });
    };
    let level = signed(*level);
    let range = BassRange::new(signed(*min), signed(*max));
    match (Tone::from_wire(*raw), range) {
        (Some(tone), Some(range)) if range.contains(level) => Ok(Message::BassTone { tone, level }),
        _ => Err(MessageError::Invalid {
            command,
            what: "bass tone",
            raw: u32::from(*raw),
        }),
    }
}

/// A signed level's wire byte, read.
const fn signed(raw: u8) -> i8 {
    i8::from_ne_bytes([raw])
}

fn bass(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    // opoBudsSocket.js:613: `offset = len >= 4 && payload[0] === 0 ? 1 : 0`.
    let bytes = match payload {
        [0x00, rest @ ..] if payload.len() >= 4 => rest,
        _ => payload,
    };
    let (min, max, current) = match bytes {
        [min, max, current] => (min, max, current),
        // A band number follows on models with three bass levels: this is not the one level.
        [_, _, _, band, ..] => {
            return Err(MessageError::Invalid {
                command,
                what: "bass band",
                raw: u32::from(*band),
            });
        }
        _ => return Err(MessageError::TooShort { command }),
    };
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
    match code {
        0x01 => battery(command, data),
        0x03 => match data {
            // `[01, 01, mode…]`. Any other pair is not the mode: 04 01 is the strength Auto chose, 02 is the
            // press-and-hold list (docs/oppo-id-audit.md).
            [0x01, 0x01, mode @ ..] if !mode.is_empty() => Ok(Message::NoiseControl {
                event: mode.to_vec(),
            }),
            [0x01, last] => Ok(Message::NoiseControl { event: vec![*last] }),
            [0x01] | [] => Err(MessageError::TooShort { command }),
            [_, ..] => Ok(Message::Unknown {
                command,
                len: payload.len(),
            }),
        },
        0x05 => match data {
            [0x00, ..] => Ok(Message::GameMode(false)),
            [0x01, ..] => Ok(Message::GameMode(true)),
            [raw, ..] => Err(MessageError::Invalid {
                command,
                what: "game mode",
                raw: u32::from(*raw),
            }),
            [] => Err(MessageError::TooShort { command }),
        },
        0x06 => hosts::hosts(command, data).map(Message::Hosts),
        _ => Ok(Message::Unknown {
            command,
            len: payload.len(),
        }),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod air5_tests;
