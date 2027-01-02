//! The wire formats. Each cuts a stream into frames with a command and a payload.
//!
//! - GAIA ([`crate::gaia`]): `FF`, version, flags, length, vendor (2), command (2), payload. SOUNDPEATS and `EarFun` answer
//!   `03xx` with `83xx`; the top bit is taken off here, so an answer has the number of its question. Requests have
//!   version 4 (`docs/earbuds-id-audit.md`).
//! - 1MORE: `11 01`, command (2), length (2), sequence (2), the XOR of these eight, payload; answers begin with `01`.
//! - Moondrop: the same GAIA frames, vendor `001D`. The number has two bits of kind: question, report, answer, error. Here
//!   an answer has the number of its question again, and so have the reports that repeat one.
//! - Motorola: `HEAD`, length (2, lowest first), command (2), type, result, length of the payload (2) and sequence (2, both lowest
//!   first), payload, CRC-32 of all before it, `TAIL`.
//! - Baseus: `BA` asks and `AA` answers; then a number and a payload whose length only the number tells.
//! - Technics: `05`, type, length (2), command (2), payload, the lowest byte first. `5A` asks, `5B` answers and `5D` reports.
//! - Haylou: `AA BB CC`, type, operation, length (2), an answer's status, sequence, values, `DD EE FF`. A command here is the
//!   operation and the number of the value.
//! - QCY's `JieLi` models: `FE DC BA`, flags, operation, length (2), an answer's status, sequence, values, `EF`. A command here
//!   says item (`FE` asks, `FF` changes) or attribute (`C1` asks, `C0` changes), and its number.
//! - QCY's other models: `FF`, length, then items (number, length, value); beside them the messages of the three characteristics
//!   of their own ([`crate::address::Aside`]): number, length, value.
//! - TOZO: command (2), length, payload, the sum of the payload.
//! - The older Pixel Buds: group, code, length (2), a protobuf. A command here is the code and the number of the setting
//!   (`pixel`).
//! - JBL's models with Airoha's chips: as Technics.
//! - Beats: `FF B2`, length of the whole (2), sequence (1 to 255), command (2), payload, CRC-32 (4), each with the lowest byte first.
//! - `EarFun`'s own: `EF`, command (2), length, payload, the sum of length and payload, `FE`.

use super::{Protocol, baseus, guard, haylou, jbl, moondrop, motorola, pixel, qcy, shokz, tozo};
use crate::gaia;
use crate::pixel::hdlc::crc32;

/// The vendor of the settings in GAIA frames.
const VENDOR: u16 = 0x000A;
/// The frame version both makers' apps send.
const VERSION: u8 = 0x04;
/// Moondrop's settings, and the equalizer bands of the Qualcomm models, have the chip maker's own vendor number; only
/// Moondrop's greeting has [`VENDOR`].
const MOONDROP_VENDOR: u16 = 0x001D;
/// The bits that say question, report, answer or error.
const KIND: u16 = 0x0180;
const KIND_REPORT: u16 = 0x0080;
const EARFUN_START: u8 = 0xEF;
const EARFUN_END: u8 = 0xFE;
const RACE_START: u8 = 0x05;
const RACE_ASK: u8 = 0x5A;
const RACE_ANSWER: u8 = 0x5B;
const RACE_REPORT: u8 = 0x5D;
/// Longer than anything a Technics device says to what we ask.
const RACE_MOST: usize = 1024;
/// No message of these earbuds is longer; more without a frame is dropped.
const MOST_HELD: usize = 4096;

/// A received message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The command; an answer has that of its question.
    pub command: u16,
    /// The payload.
    pub payload: Vec<u8>,
}

/// A piece of a stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// Bytes outside any frame, or a frame that is damaged or of another vendor.
    Other(Vec<u8>),
    /// A frame, its bytes, and where the payload is in them.
    Frame {
        frame: Frame,
        raw: Vec<u8>,
        payload_at: usize,
    },
}

/// Takes the next whole piece off the front of `pending`.
pub(super) fn take(protocol: Protocol, pending: &mut Vec<u8>) -> Option<Piece> {
    match protocol {
        Protocol::Soundpeats | Protocol::EarfunGaia => match gaia::take(pending)? {
            gaia::Piece::Junk(junk) => Some(Piece::Other(junk)),
            gaia::Piece::Frame {
                raw,
                payload_at,
                checksum,
            } => {
                let frame = gaia::parse(&raw, payload_at);
                Some(match frame {
                    Some(f) if f.vendor == VENDOR && !checksum => Piece::Frame {
                        frame: Frame {
                            command: f.command & 0x7FFF,
                            payload: f.payload,
                        },
                        raw,
                        payload_at,
                    },
                    Some(_) | None => Piece::Other(raw),
                })
            }
        },
        Protocol::Moondrop => moondrop(pending),
        Protocol::Motorola => motorola(pending),
        Protocol::Baseus => baseus(pending),
        Protocol::BaseusWrapped => baseus_wrapped(pending),
        Protocol::Earfun => earfun(pending),
        Protocol::OneMore => onemore(pending),
        Protocol::Technics | Protocol::TozoAiroha | Protocol::SkullcandyRail => race(pending),
        Protocol::Haylou => haylou_frame(pending),
        Protocol::Qcy | Protocol::QcyNew => rcsp(pending),
        Protocol::QcyItems | Protocol::QcyItemsOld => qcy_items(pending),
        Protocol::Tozo => tozo_frame(pending),
        Protocol::Pixel2020 => pixel_frame(pixel::Slot::First, pending),
        Protocol::PixelA => pixel_frame(pixel::Slot::Second, pending),
        Protocol::Beats => beats_frame(pending),
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz_frame(pending),
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => {
            jbl_frame(pending)
        }
    }
}

/// The start of a Shokz frame, and the bytes before the value.
const SHOKZ_START: [u8; 2] = [0xA5, 0x5A];
const SHOKZ_HEAD: usize = 52;
/// Longer than any value these models send to what we ask.
const SHOKZ_MOST: usize = 512;
const SHOKZ_SET: u32 = 1;
const SHOKZ_GET: u32 = 2;
const SHOKZ_NOTIFY: u32 = 3;

/// CRC-16/MAXIM: polynomial 8005 reflected, starting at 0, inverted at the end.
pub(super) fn shokz_crc(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    !crc
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(four.try_into().ok()?))
}

/// `A5 5A`, the length of the whole less 8, `01 00 00 00`, the length of what follows the CRC, the CRC of it, and ten words
/// among which the direction (28), the command (40) and the length of the value (48).
fn shokz_frame(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(other) = before(pending, &SHOKZ_START) {
        return Some(other);
    }
    let [_, _, low, high, ..] = *pending.as_slice() else {
        return None;
    };
    let total = usize::from(u16::from_le_bytes([low, high])).saturating_add(8);
    if !(SHOKZ_HEAD..=SHOKZ_HEAD.saturating_add(SHOKZ_MOST)).contains(&total) {
        // Not a frame: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    if pending.len() < total {
        return None;
    }
    let raw: Vec<u8> = pending.drain(..total).collect();
    let decoded = shokz_value(&raw);
    Some(match decoded {
        Some(frame) => Piece::Frame {
            frame,
            raw,
            payload_at: SHOKZ_HEAD,
        },
        None => Piece::Other(raw),
    })
}

fn shokz_value(raw: &[u8]) -> Option<Frame> {
    let crc = u16::from_le_bytes([*raw.get(10)?, *raw.get(11)?]);
    if crc != shokz_crc(raw.get(12..)?) {
        return None;
    }
    let (direction, command) = (word(raw, 28)?, word(raw, 40)?);
    let length = usize::try_from(word(raw, 48)?).ok()?;
    let value = raw.get(SHOKZ_HEAD..SHOKZ_HEAD.checked_add(length)?)?;
    if SHOKZ_HEAD.checked_add(length)? != raw.len() {
        return None;
    }
    // A reply has the command with bit 15; what is reported has none.
    let id = u16::try_from(command).ok()? & 0x7FFF;
    let command = match direction {
        SHOKZ_GET => id,
        SHOKZ_SET => id | shokz::CHANGE,
        SHOKZ_NOTIFY => id | shokz::REPORTED,
        _ => return None,
    };
    Some(Frame {
        command,
        payload: value.to_vec(),
    })
}

/// A request: a change has bit 14 in its number.
fn shokz_bytes(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let (direction, id) = if command & shokz::CHANGE == 0 {
        (SHOKZ_GET, command)
    } else {
        (SHOKZ_SET, command & !shokz::CHANGE)
    };
    let n = u32::try_from(payload.len()).ok()?;
    let mut body = Vec::new();
    for field in [
        1,
        n.checked_add(32)?,
        2,
        4,
        direction,
        3,
        4,
        u32::from(id),
        4,
        n,
    ] {
        body.extend(field.to_le_bytes());
    }
    body.extend(payload);
    let mut out = SHOKZ_START.to_vec();
    out.extend(u16::try_from(n.checked_add(44)?).ok()?.to_le_bytes());
    out.extend([1, 0, 0, 0]);
    out.extend(u16::try_from(n.checked_add(40)?).ok()?.to_le_bytes());
    out.extend(shokz_crc(&body).to_le_bytes());
    out.extend(body);
    Some(out)
}

/// Nothing marks where one starts, so after a length that cannot be right all that has come is given up.
fn pixel_frame(slot: pixel::Slot, pending: &mut Vec<u8>) -> Option<Piece> {
    let [group, code, high, low, ..] = *pending.as_slice() else {
        return None;
    };
    let len = usize::from(u16::from_be_bytes([high, low]));
    if len > pixel::MOST {
        return Some(Piece::Other(std::mem::take(pending)));
    }
    let total = len.saturating_add(4);
    let body = pending.get(4..total)?;
    let read = (group == pixel::GROUP)
        .then(|| pixel::read(slot, code, body))
        .flatten();
    let raw = pending.drain(..total).collect();
    Some(match read {
        Some((command, payload)) => Piece::Frame {
            frame: Frame { command, payload },
            raw,
            payload_at: 4,
        },
        None => Piece::Other(raw),
    })
}

const BEATS_START: [u8; 2] = [0xFF, 0xB2];
/// What a frame has beside its payload.
const BEATS_AROUND: usize = 11;
const BEATS_MOST: usize = 1024;

/// CRC-32 with the highest bit first, from 0, turned round at the end.
pub(super) fn beats_crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(0_u32, |crc, byte| {
        (0..8).fold(crc ^ (u32::from(*byte) << 24), |c, _| {
            let over = c & 0x8000_0000 != 0;
            let next = c << 1;
            if over { next ^ 0x04C1_1DB7 } else { next }
        })
    })
}

fn beats_frame(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(other) = before(pending, &BEATS_START) {
        return Some(other);
    }
    let [_, _, short, long, _, low, high, ..] = *pending.as_slice() else {
        return None;
    };
    let total = usize::from(u16::from_le_bytes([short, long]));
    let fits = (BEATS_AROUND..=BEATS_MOST).contains(&total);
    if fits && pending.len() < total {
        return None;
    }
    let whole = pending.get(..total).filter(|_| fits);
    let payload = whole.and_then(|w| {
        let (checked, crc) = w.split_at_checked(total.saturating_sub(4))?;
        (beats_crc(checked).to_le_bytes() == crc).then(|| checked.get(7..))?
    });
    let Some(payload) = payload.map(<[u8]>::to_vec) else {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    };
    let frame = Frame {
        // An answer has the odd number after its question's.
        command: u16::from_le_bytes([low, high]) & !1,
        payload,
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..total).collect(),
        payload_at: 7,
    })
}

fn moondrop(pending: &mut Vec<u8>) -> Option<Piece> {
    let (raw, payload_at, checksum) = match gaia::take(pending)? {
        gaia::Piece::Junk(junk) => return Some(Piece::Other(junk)),
        gaia::Piece::Frame {
            raw,
            payload_at,
            checksum,
        } => (raw, payload_at, checksum),
    };
    let Some(f) = gaia::parse(&raw, payload_at).filter(|_| !checksum) else {
        return Some(Piece::Other(raw));
    };
    let (command, payload) = match (f.vendor, f.command & KIND) {
        (VENDOR, _) => (f.command & 0x7FFF, f.payload),
        (MOONDROP_VENDOR, KIND_REPORT) => {
            let told = moondrop::REPORTS.iter().find(|(r, _)| *r == f.command);
            (told.map_or(f.command, |(_, asked)| *asked), f.payload)
        }
        // What follows an error is its reason, and no value.
        (MOONDROP_VENDOR, KIND) => (f.command & !KIND, Vec::new()),
        (MOONDROP_VENDOR, _) => (f.command & !KIND, f.payload),
        (_, _) => return Some(Piece::Other(raw)),
    };
    Some(Piece::Frame {
        frame: Frame { command, payload },
        raw,
        payload_at,
    })
}

const HEAD: [u8; 4] = *b"HEAD";
const TAIL: [u8; 4] = *b"TAIL";
/// The type of a request that wants an answer.
const MOTOROLA_ASK: u8 = 0x80;
const MOTOROLA_MOST: usize = 1024;

fn motorola(pending: &mut Vec<u8>) -> Option<Piece> {
    let found = pending.windows(HEAD.len()).position(|w| *w == HEAD);
    // The start of a frame may still be cut off at the end.
    let start = found.unwrap_or_else(|| {
        let cut = (1..HEAD.len())
            .rev()
            .find(|n| pending.ends_with(HEAD.get(..*n).unwrap_or(&[])));
        pending.len().saturating_sub(cut.unwrap_or(0))
    });
    if start > 0 {
        return Some(Piece::Other(pending.drain(..start).collect()));
    }
    let [_, _, _, _, short, long, high, low, kind, result, ..] = *pending.as_slice() else {
        return None;
    };
    let len = usize::from(u16::from_le_bytes([short, long]));
    // The body, and around it HEAD, the length, the CRC and TAIL.
    let total = len.saturating_add(14);
    let fits = (8..=MOTOROLA_MOST).contains(&len);
    if fits && pending.len() < total {
        return None;
    }
    let body_end = len.saturating_add(6);
    let whole = pending.get(..total).filter(|_| fits).filter(|w| {
        let crc = crc32(w.get(..body_end).unwrap_or(&[])).to_le_bytes();
        w.get(body_end..) == Some([crc, TAIL].concat().as_slice())
    });
    let Some(payload) = whole.and_then(|w| w.get(14..body_end)) else {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    };
    let asked = u16::from_be_bytes([high, low]);
    let report = matches!(kind, 0x40 | 0xC0);
    let told = motorola::REPORTS
        .iter()
        .find(|(r, _)| report && *r == asked);
    let frame = Frame {
        command: told.map_or(asked, |(_, question)| *question),
        // What a refusal carries is no value.
        payload: if result == 0 {
            payload.to_vec()
        } else {
            Vec::new()
        },
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..total).collect(),
        payload_at: 14,
    })
}

const BASEUS_ASK: u8 = 0xBA;
const BASEUS_ANSWER: u8 = 0xAA;

fn baseus(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| matches!(*b, BASEUS_ASK | BASEUS_ANSWER))
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Other(pending.drain(..start).collect()));
    }
    let (way, number) = (*pending.first()?, u16::from(*pending.get(1)?));
    let size = baseus::SIZES.iter().find(|(n, _)| *n == number);
    let Some((_, size)) = size.filter(|_| way == BASEUS_ANSWER) else {
        // Nobody knows where it ends, so all that has come is given up.
        return Some(Piece::Other(std::mem::take(pending)));
    };
    let total = size.saturating_add(2);
    let frame = Frame {
        command: number,
        payload: pending.get(2..total)?.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..total).collect(),
        payload_at: 2,
    })
}

/// The start of a wrapped Baseus message.
const BASEUS_WRAP: [u8; 2] = [0x78, 0x9C];
/// No message of these is longer.
const BASEUS_WRAPPED_MOST: usize = 1024;
/// The number of a whole wrapped message, before it is taken apart.
const BASEUS_WHOLE: u16 = 0x789C;
/// The writes; every other number that is sent is a read. The app's classifier (`data/baseus/opcodes.json`) has the category of
/// each (`TRANSPORT.md`, "Wrapped RFCOMM").
const BASEUS_WRITES: [u8; 3] = [0x24, 0x34, 0x54];

/// CRC-16/MODBUS: polynomial 8005 reflected, starting at ffff.
pub(super) fn modbus_crc(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    crc
}

/// `78 9C`, the length of the whole, `02`, a category, the length of the message, the message, and the CRC of all before it,
/// high byte first.
fn baseus_wrapped_bytes(command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    let category = if BASEUS_WRITES.contains(&command) {
        3
    } else {
        1
    };
    let length = u8::try_from(payload.len().checked_add(1)?).ok()?;
    let total = u16::try_from(usize::from(length).checked_add(9)?).ok()?;
    let mut out = BASEUS_WRAP.to_vec();
    out.extend(total.to_be_bytes());
    out.extend([2, category, length, command]);
    out.extend(payload);
    out.extend(modbus_crc(&out).to_be_bytes());
    Some(out)
}

fn baseus_wrapped(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(other) = before(pending, &BASEUS_WRAP) {
        return Some(other);
    }
    let [_, _, high, low, ..] = *pending.as_slice() else {
        return None;
    };
    let total = usize::from(u16::from_be_bytes([high, low]));
    if !(8..=BASEUS_WRAPPED_MOST).contains(&total) {
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    if pending.len() < total {
        return None;
    }
    let raw: Vec<u8> = pending.drain(..total).collect();
    let (body, crc) = raw.split_at_checked(total.saturating_sub(2))?;
    if crc != modbus_crc(body).to_be_bytes() {
        return Some(Piece::Other(raw));
    }
    let frame = Frame {
        command: BASEUS_WHOLE,
        payload: body.get(4..)?.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw,
        payload_at: 4,
    })
}

fn earfun(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| *b == EARFUN_START)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Other(pending.drain(..start).collect()));
    }
    let len = usize::from(*pending.get(3)?);
    let total = len.saturating_add(6);
    let whole = pending.get(..total)?;
    let (body, end) = whole.split_at_checked(total.saturating_sub(2))?;
    if end != [sum(body.get(3..)?), EARFUN_END] {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    let frame = Frame {
        command: u16::from_be_bytes([*whole.get(1)?, *whole.get(2)?]),
        payload: body.get(4..)?.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..total).collect(),
        payload_at: 4,
    })
}

/// The most an answer of 1MORE that we read has.
const ONEMORE_MOST: usize = 256;

fn onemore(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| matches!(b, 0x01 | 0x11))
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Other(pending.drain(..start).collect()));
    }
    let (head, rest) = pending.split_at_checked(9)?;
    let [first, second, high, low, long, short, _, _, xor] = *head else {
        return None;
    };
    let len = usize::from(u16::from_be_bytes([long, short]));
    // 1MORE's own apps look at neither the XOR nor the length of an answer, and `PairFree` found it better not to insist on
    // the XOR with a real pair; so an answer whose XOR is wrong must at least be short and to a question we ask.
    let checked = xor == head.iter().take(8).fold(0, |x, b| x ^ b) && len <= ONEMORE_MOST;
    let known = first == 0x01
        && len <= 12
        && guard::name_of(Protocol::OneMore, u16::from_be_bytes([high, low])).is_some();
    if second > 1 || !(checked || known) {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    let frame = Frame {
        command: u16::from_be_bytes([high, low]),
        payload: rest.get(..len)?.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..len.saturating_add(9)).collect(),
        payload_at: 9,
    })
}

fn race(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| *b == RACE_START)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Other(pending.drain(..start).collect()));
    }
    let (head, _) = pending.split_at_checked(6)?;
    let [_, kind, short, long, low, high] = *head else {
        return None;
    };
    let len = usize::from(u16::from_le_bytes([short, long]));
    if !matches!(kind, RACE_ASK | RACE_ANSWER | RACE_REPORT) || !(2..=RACE_MOST).contains(&len) {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    let total = len.saturating_add(4);
    let frame = Frame {
        command: u16::from_le_bytes([low, high]),
        payload: pending.get(6..total)?.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..total).collect(),
        payload_at: 6,
    })
}

/// The same frames; some of the chip's commands say only in the payload what they are about.
fn jbl_frame(pending: &mut Vec<u8>) -> Option<Piece> {
    Some(match race(pending)? {
        Piece::Other(other) => Piece::Other(other),
        Piece::Frame {
            frame,
            raw,
            payload_at,
        } => match jbl::off_the_wire(frame.command, &frame.payload) {
            Some(frame) => Piece::Frame {
                frame,
                raw,
                payload_at,
            },
            None => Piece::Other(raw),
        },
    })
}

fn race_bytes(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let len = u16::try_from(payload.len()).ok()?.checked_add(2)?;
    let mut out = vec![RACE_START, RACE_ASK];
    out.extend(len.to_le_bytes());
    out.extend(command.to_le_bytes());
    out.extend(payload);
    Some(out)
}

/// Drops what stands before `start`; the start of a frame may still be cut off at the end.
fn before(pending: &mut Vec<u8>, start: &[u8]) -> Option<Piece> {
    let found = pending.windows(start.len()).position(|w| w == start);
    let at = found.unwrap_or_else(|| {
        let cut = (1..start.len())
            .rev()
            .find(|n| pending.ends_with(start.get(..*n).unwrap_or(&[])));
        pending.len().saturating_sub(cut.unwrap_or(0))
    });
    (at > 0).then(|| Piece::Other(pending.drain(..at).collect()))
}

/// The most a message of Haylou, QCY or TOZO that we read has.
const LE_MOST: usize = 1024;

/// A frame with a start, a type or flags, an operation, a length (2) and an end.
struct Envelope {
    start: [u8; 3],
    end: &'static [u8],
}

/// What an [`Envelope`] had in it.
struct Opened {
    /// The type or the flags.
    kind: u8,
    operation: u8,
    /// From the status or the sequence number to the end mark.
    body: Vec<u8>,
    raw: Vec<u8>,
}

/// The next whole envelope, or what is no envelope.
fn envelope(pending: &mut Vec<u8>, of: &Envelope) -> Option<Result<Opened, Piece>> {
    if let Some(other) = before(pending, &of.start) {
        return Some(Err(other));
    }
    let [_, _, _, kind, operation, high, low, ..] = *pending.as_slice() else {
        return None;
    };
    let len = usize::from(u16::from_be_bytes([high, low]));
    let end = len.saturating_add(7);
    let total = end.saturating_add(of.end.len());
    if len <= LE_MOST && pending.len() < total {
        return None;
    }
    let whole = pending
        .get(..total)
        .filter(|w| w.get(end..) == Some(of.end));
    let Some(body) = whole.and_then(|w| w.get(7..end)) else {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Err(Piece::Other(pending.drain(..1).collect())));
    };
    Some(Ok(Opened {
        kind,
        operation,
        body: body.to_vec(),
        raw: pending.drain(..total).collect(),
    }))
}

impl Opened {
    /// The values: after the sequence number, and in an answer after the status too. What a refusal carries is no value.
    fn values(&self, answer: bool) -> (&[u8], usize) {
        match (answer, self.body.as_slice()) {
            (true, [0, _, rest @ ..]) => (rest, 9),
            (true, _) => (&[], 9),
            (false, body) => (body.get(1..).unwrap_or(&[]), 8),
        }
    }

    /// A message with one value has the value's own number, `high` before it; any other has the operation's.
    fn frame(self, answer: bool, high: Option<u8>, items: bool) -> Piece {
        let (values, at) = self.values(answer);
        let list = if items {
            qcy::items(values)
        } else {
            qcy::attributes(values)
        };
        let (command, payload, payload_at) = match (high, list.as_slice()) {
            (Some(high), [(number, value)]) => (
                u16::from_be_bytes([high, *number]),
                value.to_vec(),
                at.saturating_add(2),
            ),
            _ => (u16::from(self.operation), values.to_vec(), at),
        };
        Piece::Frame {
            frame: Frame { command, payload },
            raw: self.raw,
            payload_at,
        }
    }
}

const HAYLOU: Envelope = Envelope {
    start: [0xAA, 0xBB, 0xCC],
    end: &[0xDD, 0xEE, 0xFF],
};

fn haylou_frame(pending: &mut Vec<u8>) -> Option<Piece> {
    Some(envelope(pending, &HAYLOU)?.map_or_else(
        |other| other,
        |opened| {
            // `C0` is the headphones' own report, `00` an answer. A change is answered with no value.
            let answer = opened.kind & 0x40 == 0;
            let high = (opened.operation != haylou::SET).then_some(opened.operation);
            opened.frame(answer, high, false)
        },
    ))
}

const RCSP: Envelope = Envelope {
    start: [0xFE, 0xDC, 0xBA],
    end: &[0xEF],
};
/// A command that wants an answer.
const RCSP_ASK: u8 = 0xC0;
const RCSP_TARGET: u8 = 0x03;

fn rcsp(pending: &mut Vec<u8>) -> Option<Piece> {
    Some(envelope(pending, &RCSP)?.map_or_else(
        |other| other,
        |opened| {
            let answer = opened.kind & 0x80 == 0;
            let items = opened.operation == qcy::SET_ITEM;
            let high = match opened.operation {
                qcy::SET_ITEM => Some(qcy::ITEM),
                qcy::ATTRIBUTE | RCSP_TARGET => Some(opened.operation),
                _ => None,
            };
            opened.frame(answer, high, items)
        },
    ))
}

/// The start of a message with QCY's items.
const ITEMS_START: u8 = 0xFF;

fn qcy_items(pending: &mut Vec<u8>) -> Option<Piece> {
    let [first, len, ..] = *pending.as_slice() else {
        return None;
    };
    let own = qcy::ASIDES.iter().any(|a| a.tag == first);
    let total = usize::from(len).saturating_add(2);
    if own || first == ITEMS_START {
        let body = pending.get(2..total)?;
        let (command, payload_at) = match (own, qcy::items(body).as_slice()) {
            (true, _) => (u16::from(first), 2),
            // A question, as it is sent.
            (false, [(qcy::ITEM, [asked])]) => (u16::from_be_bytes([qcy::ITEM, *asked]), total),
            (false, [(number, _)]) => (u16::from_be_bytes([qcy::ITEM, *number]), 4),
            (false, []) => (0, 0),
            (false, _) => (qcy::ITEMS, 2),
        };
        if payload_at > 0 {
            let payload = pending.get(payload_at..total)?.to_vec();
            return Some(Piece::Frame {
                frame: Frame { command, payload },
                raw: pending.drain(..total).collect(),
                payload_at,
            });
        }
    }
    // Not a message after all: only its first byte is given up, a real one may follow inside.
    Some(Piece::Other(pending.drain(..1).collect()))
}

fn qcy_items_bytes(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let [high, number] = command.to_be_bytes();
    let len = u8::try_from(payload.len()).ok()?;
    let mut out = match high {
        qcy::ITEM if len == 0 => return Some(vec![ITEMS_START, 3, qcy::ITEM, 1, number]),
        qcy::SET_ITEM if len > 0 => vec![ITEMS_START, len.checked_add(2)?, number, len],
        // Of these only the gestures are written.
        0 if qcy::ASIDES.iter().any(|a| a.tag == number)
            && (len == 0 || command == qcy::KEY_TABLE) =>
        {
            vec![number, len]
        }
        _ => return None,
    };
    out.extend(payload);
    Some(out)
}

fn tozo_frame(pending: &mut Vec<u8>) -> Option<Piece> {
    let [high, low, len, ..] = *pending.as_slice() else {
        return None;
    };
    // `01`, `11` and `21` are the charging case's.
    if !matches!(high, 0x00 | 0x01 | 0x10 | 0x11 | 0x20 | 0x21) {
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    let end = usize::from(len).saturating_add(3);
    let (payload, check) = (pending.get(3..end)?, *pending.get(end)?);
    if sum(payload) != check {
        // Not a frame after all: only its first byte is given up, a real one may follow inside.
        return Some(Piece::Other(pending.drain(..1).collect()));
    }
    let told = u16::from_be_bytes([high, low]);
    let report = tozo::REPORTS.iter().find(|(r, _)| *r == told);
    let frame = Frame {
        command: report.map_or(told, |(_, asked)| *asked),
        payload: payload.to_vec(),
    };
    Some(Piece::Frame {
        frame,
        raw: pending.drain(..=end).collect(),
        payload_at: 3,
    })
}

/// One bit for value `number` of 32.
fn mask(number: u8) -> Option<[u8; 4]> {
    Some(1_u32.checked_shl(u32::from(number))?.to_be_bytes())
}

fn wrap(of: &Envelope, kind: u8, operation: u8, body: &[u8]) -> Option<Vec<u8>> {
    let mut out = of.start.to_vec();
    out.extend([kind, operation]);
    out.extend(u16::try_from(body.len()).ok()?.to_be_bytes());
    out.extend(body);
    out.extend(of.end);
    Some(out)
}

fn haylou_bytes(command: u16, payload: &[u8], sequence: u8) -> Option<Vec<u8>> {
    let [operation, number] = command.to_be_bytes();
    let mut body = vec![sequence];
    if operation == haylou::SET {
        body.extend([u8::try_from(payload.len()).ok()?.checked_add(1)?, number]);
        body.extend(payload);
        return wrap(&HAYLOU, 0x80, operation, &body);
    }
    if !payload.is_empty() || !matches!(operation, haylou::INFO | haylou::STATE) {
        return None;
    }
    body.extend(mask(number)?);
    wrap(&HAYLOU, 0xC0, operation, &body)
}

fn rcsp_bytes(command: u16, payload: &[u8], sequence: u8) -> Option<Vec<u8>> {
    let [high, number] = command.to_be_bytes();
    let len = u8::try_from(payload.len()).ok()?;
    let mut body = vec![sequence];
    let operation = match high {
        qcy::ITEM if len == 0 => {
            body.extend([qcy::ITEM, 1, number]);
            qcy::SET_ITEM
        }
        qcy::SET_ITEM if len > 0 => {
            body.extend([number, len]);
            body.extend(payload);
            qcy::SET_ITEM
        }
        qcy::ATTRIBUTE if len == 0 => {
            body.extend(mask(number)?);
            qcy::ATTRIBUTE
        }
        qcy::SET_ATTRIBUTE if len > 0 => {
            body.extend([len.checked_add(1)?, number]);
            body.extend(payload);
            qcy::SET_ATTRIBUTE
        }
        RCSP_TARGET if len == 0 => {
            body.extend(mask(number)?);
            body.push(0);
            RCSP_TARGET
        }
        _ => return None,
    };
    wrap(&RCSP, RCSP_ASK, operation, &body)
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum: u8, b| sum.wrapping_add(*b))
}

/// The bytes of one band of an equalizer curve. On the Qualcomm models it goes under the chip maker's own vendor number. Only
/// [`super::guard`] calls this.
pub(super) fn band(protocol: Protocol, command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    match protocol {
        Protocol::Soundpeats | Protocol::EarfunGaia => {
            gaia::assemble_version(VERSION, MOONDROP_VENDOR, command, payload)
        }
        Protocol::Earfun => assemble(protocol, command, payload, 0),
        Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Motorola
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Shokz
        | Protocol::ShokzMeet2
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail
        | Protocol::Technics
        | Protocol::Haylou
        | Protocol::Qcy
        | Protocol::QcyNew
        | Protocol::QcyItems
        | Protocol::QcyItemsOld
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::Beats
        | Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158 => None,
    }
}

/// The bytes of a request. Only [`super::guard`] calls this.
pub(super) fn assemble(
    protocol: Protocol,
    command: u16,
    payload: &[u8],
    sequence: u16,
) -> Option<Vec<u8>> {
    match protocol {
        Protocol::Soundpeats | Protocol::EarfunGaia => {
            gaia::assemble_version(VERSION, VENDOR, command, payload)
        }
        // The app greets with version 1, and goes on with the version it is told, 4 on every model that was seen.
        Protocol::Moondrop if command == moondrop::HELLO => {
            gaia::assemble_version(1, VENDOR, command, payload)
        }
        Protocol::Moondrop => gaia::assemble_version(VERSION, MOONDROP_VENDOR, command, payload),
        Protocol::Motorola => {
            let len = u16::try_from(payload.len()).ok()?;
            let mut out = HEAD.to_vec();
            out.extend(len.checked_add(8)?.to_le_bytes());
            out.extend(command.to_be_bytes());
            out.extend([MOTOROLA_ASK, 0]);
            out.extend(len.to_le_bytes());
            out.extend(sequence.to_le_bytes());
            out.extend(payload);
            out.extend(crc32(&out).to_le_bytes());
            out.extend(TAIL);
            Some(out)
        }
        Protocol::Baseus => {
            let mut out = vec![BASEUS_ASK, u8::try_from(command).ok()?];
            out.extend(payload);
            Some(out)
        }
        Protocol::BaseusWrapped => baseus_wrapped_bytes(u8::try_from(command).ok()?, payload),
        Protocol::Earfun => {
            let mut body = vec![u8::try_from(payload.len()).ok()?];
            body.extend(payload);
            let mut out = vec![EARFUN_START];
            out.extend(command.to_be_bytes());
            let check = sum(&body);
            out.extend(body);
            out.extend([check, EARFUN_END]);
            Some(out)
        }
        Protocol::OneMore => {
            let mut out = vec![0x11, 0x01];
            out.extend(command.to_be_bytes());
            out.extend(u16::try_from(payload.len()).ok()?.to_be_bytes());
            out.extend(sequence.to_be_bytes());
            out.push(out.iter().fold(0, |x, b| x ^ b));
            out.extend(payload);
            Some(out)
        }
        Protocol::Technics | Protocol::TozoAiroha | Protocol::SkullcandyRail => {
            race_bytes(command, payload)
        }
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => {
            let (command, payload) = jbl::on_the_wire(command, payload)?;
            race_bytes(command, &payload)
        }
        Protocol::Haylou => haylou_bytes(command, payload, sequence.to_le_bytes()[0]),
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz_bytes(command, payload),
        Protocol::Qcy | Protocol::QcyNew => rcsp_bytes(command, payload, sequence.to_le_bytes()[0]),
        Protocol::QcyItems | Protocol::QcyItemsOld => qcy_items_bytes(command, payload),
        Protocol::Tozo => {
            let mut out = command.to_be_bytes().to_vec();
            out.push(u8::try_from(payload.len()).ok()?);
            out.extend(payload);
            out.push(sum(payload));
            Some(out)
        }
        Protocol::Pixel2020 => pixel::assemble(pixel::Slot::First, command, payload),
        Protocol::PixelA => pixel::assemble(pixel::Slot::Second, command, payload),
        Protocol::Beats => {
            let len = u16::try_from(payload.len().checked_add(BEATS_AROUND)?).ok()?;
            let mut out = BEATS_START.to_vec();
            out.extend(len.to_le_bytes());
            // 1 to 255, never 0.
            out.push(u8::try_from(sequence % 255).ok()?.checked_add(1)?);
            out.extend(command.to_le_bytes());
            out.extend(payload);
            out.extend(beats_crc(&out).to_le_bytes());
            Some(out)
        }
    }
}

/// Turns received bytes into frames.
#[derive(Debug)]
pub struct Decoder {
    protocol: Protocol,
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty one.
    #[must_use]
    pub const fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            pending: Vec::new(),
        }
    }

    /// Takes received bytes and returns the frames they complete. What is no frame is dropped.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = take(self.protocol, &mut self.pending) {
            if let Piece::Frame { frame, .. } = piece {
                match self.protocol {
                    Protocol::BaseusWrapped => out.extend(baseus::records(&frame.payload)),
                    Protocol::Qcy
                    | Protocol::QcyNew
                    | Protocol::QcyItems
                    | Protocol::QcyItemsOld => out.extend(qcy::split(frame)),
                    Protocol::Soundpeats
                    | Protocol::EarfunGaia
                    | Protocol::Earfun
                    | Protocol::OneMore
                    | Protocol::Moondrop
                    | Protocol::Motorola
                    | Protocol::Baseus
                    | Protocol::Technics
                    | Protocol::Haylou
                    | Protocol::Tozo
                    | Protocol::Pixel2020
                    | Protocol::PixelA
                    | Protocol::Beats
                    | Protocol::JblChip
                    | Protocol::JblAb155
                    | Protocol::JblAb1562
                    | Protocol::JblAb158
                    | Protocol::Shokz
                    | Protocol::ShokzMeet2
                    | Protocol::TozoAiroha
                    | Protocol::SkullcandyRail => out.push(frame),
                }
            }
        }
        if self.pending.len() > MOST_HELD {
            self.pending.clear();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const ALL: [Protocol; 3] = [Protocol::Soundpeats, Protocol::EarfunGaia, Protocol::Earfun];

    // observed by others: PairFree 67877f47, data/soundpeats/reports/S5_0.4.9.txt (a SOUNDPEATS H3, firmware 0.4.9):
    // `ff 04 00 01 00 0a 03 11 01` turned noise cancelling on, and `vendor=000A cmd=8310 payload=00 01` came back.
    #[test]
    fn a_soundpeats_request_and_its_report() {
        assert_eq!(
            assemble(Protocol::Soundpeats, 0x0311, &[1], 0).unwrap(),
            [0xFF, 0x04, 0x00, 0x01, 0x00, 0x0A, 0x03, 0x11, 0x01]
        );
        let mut d = Decoder::new(Protocol::Soundpeats);
        // The earbuds send version 03.
        let report = [0xFF, 0x03, 0x00, 0x02, 0x00, 0x0A, 0x83, 0x10, 0x00, 0x01];
        assert_eq!(d.push(&report[..5]), []);
        assert_eq!(
            d.push(&report[5..]),
            [Frame {
                command: 0x0310,
                payload: vec![0, 1]
            }]
        );
    }

    // derived-upstream: PairFree 67877f47, EarfunTest.kt L91: `EF 10 14 02 50 49 AA FE` has a wrong sum. 02+50+49 is 9B.
    #[test]
    fn earfuns_own_frame_and_its_sum() {
        let good = [0xEF, 0x10, 0x14, 0x02, 0x50, 0x49, 0x9B, 0xFE];
        let mut d = Decoder::new(Protocol::Earfun);
        assert_eq!(
            d.push(&good),
            [Frame {
                command: 0x1014,
                payload: vec![0x50, 0x49]
            }]
        );
        assert_eq!(
            assemble(Protocol::Earfun, 0x1014, &[0x50, 0x49], 0).unwrap(),
            good
        );
        let bad = [0xEF, 0x10, 0x14, 0x02, 0x50, 0x49, 0xAA, 0xFE];
        assert_eq!(d.push(&bad), []);
        // A damaged frame does not swallow the next.
        assert_eq!(d.push(&good).len(), 1);
    }

    #[test]
    fn a_frame_of_another_vendor_is_not_a_message() {
        let mut d = Decoder::new(Protocol::Soundpeats);
        let ack = [0xFF, 0x03, 0x00, 0x01, 0x00, 0x1D, 0x0F, 0x81, 0x01];
        assert_eq!(d.push(&ack), []);
    }

    proptest! {
        #[test]
        fn what_is_assembled_is_read_back(command in 0u16..0x7FFF, payload in proptest::collection::vec(any::<u8>(), 0..60), cut in 0usize..60) {
            for protocol in ALL {
                let bytes = assemble(protocol, command, &payload, 3).unwrap();
                let mut d = Decoder::new(protocol);
                let (a, b) = bytes.split_at(cut.min(bytes.len()));
                let mut got = d.push(a);
                got.extend(d.push(b));
                prop_assert_eq!(got, vec![Frame { command, payload: payload.clone() }]);
            }
        }

        #[test]
        fn no_stream_panics_or_grows(chunks in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..300), 0..40)) {
            for protocol in ALL {
                let mut d = Decoder::new(protocol);
                for chunk in &chunks {
                    let _ = d.push(chunk);
                    prop_assert!(d.pending.len() <= MOST_HELD);
                }
            }
        }
    }
}
