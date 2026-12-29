//! The Pixel Buds of 2020 and the A-Series.
//!
//! derived-doc: PairFree 67877f47, `docs/pixel/PROTOCOL.md` sections 2.2 (the frame), 3 (the opening), 4 (the messages), 5.2 and
//! 5.3 (the settings) and 7 (the device types), read from Google's Pixel Buds app 1.0.990706425. shu-vro/openbuds db6d2ca reads
//! the same app the same way. No recording of a real pair is known to anyone.
//!
//! A message is a group, a code, a length (2) and a protobuf. Group 135 has the settings. Here a command is the code and, for a
//! setting, its number; a question, and the value that answers it, have the same.

use dc_core::Part;

use super::frame::Frame;
use super::{Ask, Cell, Heard, Protocol, What, level};
use crate::pixel::messages::{decode_firmware, pick_firmware};
use crate::pixel::proto::{WireValue, fields, find_bytes, find_varint, put_bytes, put_varint};

/// The group of the device and its settings. The others are updates, crash reports and statistics.
pub(super) const GROUP: u8 = 135;
/// The longest message, as Google's app has it.
pub(super) const MOST: usize = 1024;

/// Opens the conversation; what the earbuds then say of themselves ends with the batteries, so those have its number here.
pub(super) const START: u16 = 0x0400;
pub(super) const SOFTWARE: u16 = 0x0200;
/// The device type, and the serial numbers beside it: only the type is taken out.
pub(super) const HARDWARE: u16 = 0x0500;
const HARDWARE_CODE: u8 = 5;
const RUNTIME_CODE: u8 = 6;
const READ_CODE: u8 = 8;
const WRITE_CODE: u8 = 9;
const VALUE_CODE: u8 = 10;
/// The place of the attention alerts among the settings of the 2020 model: a message of its own.
const ALERTS: u8 = 9;
/// Its fields.
const ALERT_FIELDS: [(What, u8); 4] = [
    (What::Alerts, 1),
    (What::AlertBaby, 2),
    (What::AlertDog, 3),
    (What::AlertSiren, 4),
];

/// Under which number each model's settings stand in a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    /// The Pixel Buds of 2020.
    First = 2,
    /// The A-Series.
    Second = 3,
}

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(START)]
}

const fn of_code(code: u8, setting: u8) -> u16 {
    u16::from_be_bytes([code, setting])
}

/// The command and the values of a message, from its code and its protobuf.
pub(super) fn read(slot: Slot, code: u8, body: &[u8]) -> Option<(u16, Vec<u8>)> {
    let outer = || fields(body).ok();
    Some(match code {
        // A question: only the number of the setting.
        READ_CODE => {
            let number = find_varint(&outer()?, slot as u32)?;
            (of_code(READ_CODE, u8::try_from(number).ok()?), Vec::new())
        }
        WRITE_CODE | VALUE_CODE => {
            let outer = outer()?;
            let inner = fields(find_bytes(&outer, slot as u32)?).ok()?;
            let [one] = inner.as_slice() else {
                return None;
            };
            let number = u8::try_from(one.number).ok()?;
            let code = if code == WRITE_CODE {
                WRITE_CODE
            } else {
                READ_CODE
            };
            let values = match one.value {
                WireValue::Varint(value) => vec![u8::try_from(value).unwrap_or(u8::MAX)],
                WireValue::Bytes(message) => pairs(message)?,
                WireValue::Fixed32(_) => return None,
            };
            (of_code(code, number), values)
        }
        RUNTIME_CODE => (START, body.to_vec()),
        other => (of_code(other, 0), body.to_vec()),
    })
}

/// The fields of a small message, each as its number and its value.
fn pairs(message: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for field in fields(message).ok()? {
        let WireValue::Varint(value) = field.value else {
            return None;
        };
        out.push(u8::try_from(field.number).ok()?);
        out.push(u8::try_from(value).ok()?);
    }
    Some(out)
}

/// The bytes of a question or a change.
pub(super) fn assemble(slot: Slot, command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let [code, number] = command.to_be_bytes();
    let mut body = Vec::new();
    match (code, payload) {
        (4, []) => {}
        (READ_CODE, []) => put_varint(&mut body, slot as u32, u32::from(number)),
        (WRITE_CODE, values) => {
            let mut setting = Vec::new();
            match values {
                [value] => put_varint(&mut setting, u32::from(number), u32::from(*value)),
                [_, _, ..] if values.len().is_multiple_of(2) => {
                    let mut message = Vec::new();
                    for [field, value] in values.as_chunks::<2>().0 {
                        put_varint(&mut message, u32::from(*field), u32::from(*value));
                    }
                    put_bytes(&mut setting, u32::from(number), &message);
                }
                _ => return None,
            }
            put_bytes(&mut body, slot as u32, &setting);
        }
        _ => return None,
    }
    let mut out = vec![GROUP, code];
    out.extend(u16::try_from(body.len()).ok()?.to_be_bytes());
    out.extend(body);
    Some(out)
}

pub(super) fn heard(command: u16, payload: &[u8]) -> Vec<Heard> {
    match command {
        START => batteries(payload).unwrap_or_default(),
        SOFTWARE => firmware(payload).into_iter().collect(),
        // Only the type is read; what stands beside it goes no further.
        HARDWARE => fields(payload)
            .ok()
            .and_then(|all| find_varint(&all, 1))
            .map(|kind| Heard::Model(kind.to_string()))
            .into_iter()
            .collect(),
        _ => setting(command, payload),
    }
}

fn firmware(payload: &[u8]) -> Option<Heard> {
    let versions = decode_firmware(payload).ok()?;
    Some(Heard::Version(pick_firmware(&versions)?.to_owned()))
}

/// The case, the left and the right earbud, each with its level and whether it charges (2) or not (1).
fn batteries(payload: &[u8]) -> Option<Vec<Heard>> {
    let outer = fields(payload).ok()?;
    let all = fields(find_bytes(&outer, 6).or_else(|| find_bytes(&outer, 4))?).ok()?;
    let cell = |number, part| {
        let one = fields(find_bytes(&all, number)?).ok()?;
        let raw = find_varint(&one, 1)?;
        Some(Heard::Battery(Cell {
            part,
            level: u8::try_from(raw).ok().and_then(level),
            charging: match find_varint(&one, 2) {
                Some(1) => Some(false),
                Some(2) => Some(true),
                _ => None,
            },
        }))
    };
    let parts = [(2, Part::Left), (3, Part::Right), (1, Part::Case)];
    Some(
        parts
            .into_iter()
            .filter_map(|(number, part)| cell(number, part))
            .collect(),
    )
}

fn setting(command: u16, payload: &[u8]) -> Vec<Heard> {
    let [READ_CODE, number] = command.to_be_bytes() else {
        return Vec::new();
    };
    if number == ALERTS {
        let known = payload
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|[field, value]| {
                let (what, _) = ALERT_FIELDS.iter().find(|(_, n)| n == field)?;
                Some(Heard::Setting(*what, *value))
            });
        return known.collect();
    }
    let what = match number {
        1 => What::InEar,
        5 => What::AdaptiveSound,
        6 => What::Sharing,
        11 => What::Touch,
        12 => What::Bass,
        13 => What::Loudness,
        14 => What::BassLevel,
        _ => return Vec::new(),
    };
    let byte = payload.first().copied();
    byte.map(|b| Heard::Setting(what, b)).into_iter().collect()
}

/// One kind of alert goes with the alerts on, as Google's app sends it.
pub(super) fn change(what: What, byte: u8) -> Vec<u8> {
    match ALERT_FIELDS.iter().find(|(known, _)| *known == what) {
        Some((What::Alerts, field)) => vec![*field, byte],
        Some((_, field)) => vec![1, 1, *field, byte],
        None => vec![byte],
    }
}

/// The message about the device with the device type alone, for a recording: the serial numbers stand beside it.
pub(super) fn only_the_model(protocol: Protocol, raw: &[u8]) -> Option<Vec<u8>> {
    let is_pixel = matches!(protocol, Protocol::Pixel2020 | Protocol::PixelA);
    let [GROUP, HARDWARE_CODE, _, _, body @ ..] = raw else {
        return None;
    };
    let kind = find_varint(&fields(body).ok().filter(|_| is_pixel)?, 1)?;
    let mut only = Vec::new();
    put_varint(&mut only, 1, u32::from(u8::try_from(kind).ok()?));
    let mut out = vec![GROUP, HARDWARE_CODE];
    out.extend(u16::try_from(only.len()).ok()?.to_be_bytes());
    out.extend(only);
    Some(out)
}

/// Whether a message is the batteries, each a level and a state, or the small numbers of a setting.
pub(super) fn only_numbers(frame: &Frame) -> bool {
    if frame.command != START {
        return frame.payload.len() <= 8 && !frame.payload.contains(&u8::MAX);
    }
    let small = |message: &[u8]| {
        fields(message).is_ok_and(|all| {
            all.iter()
                .all(|f| matches!(f.value, WireValue::Varint(value) if value <= 100))
        })
    };
    // The batteries have a message for each part; whether an earbud is in the case is a number beside them.
    fields(&frame.payload).is_ok_and(|outer| {
        outer.iter().all(|f| match f.value {
            WireValue::Bytes(message) => {
                small(message)
                    || fields(message).is_ok_and(|parts| {
                        parts
                            .iter()
                            .all(|p| matches!(p.value, WireValue::Bytes(part) if small(part)))
                    })
            }
            WireValue::Varint(value) => value <= 100,
            WireValue::Fixed32(_) => false,
        })
    })
}
