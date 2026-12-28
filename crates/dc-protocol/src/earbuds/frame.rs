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
//! - `EarFun`'s own: `EF`, command (2), length, payload, the sum of length and payload, `FE`.

use super::{Protocol, baseus, guard, moondrop, motorola};
use crate::gaia;
use crate::pixel::hdlc::crc32;

/// The vendor of the settings in GAIA frames.
const VENDOR: u16 = 0x000A;
/// The frame version both makers' apps send.
const VERSION: u8 = 0x04;
/// Moondrop's settings have the chip maker's own vendor number; only the greeting has [`VENDOR`].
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
        Protocol::Earfun => earfun(pending),
        Protocol::OneMore => onemore(pending),
        Protocol::Technics => race(pending),
    }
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

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum: u8, b| sum.wrapping_add(*b))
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
        Protocol::Technics => {
            let len = u16::try_from(payload.len()).ok()?.checked_add(2)?;
            let mut out = vec![RACE_START, RACE_ASK];
            out.extend(len.to_le_bytes());
            out.extend(command.to_le_bytes());
            out.extend(payload);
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
                out.push(frame);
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
