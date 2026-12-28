//! The wire formats. Each cuts a stream into frames with a command and a payload.
//!
//! - GAIA ([`crate::gaia`]): `FF`, version, flags, length, vendor (2), command (2), payload. SOUNDPEATS and `EarFun` answer
//!   `03xx` with `83xx`; the top bit is taken off here, so an answer has the number of its question. Requests have
//!   version 4 (`docs/earbuds-id-audit.md`).
//! - `EarFun`'s own: `EF`, command (2), length, payload, the sum of length and payload, `FE`.

use super::Protocol;
use crate::gaia;

/// The vendor of the settings in GAIA frames.
const VENDOR: u16 = 0x000A;
/// The frame version both makers' apps send.
const VERSION: u8 = 0x04;
const EARFUN_START: u8 = 0xEF;
const EARFUN_END: u8 = 0xFE;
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
        Protocol::Earfun => earfun(pending),
    }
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

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum: u8, b| sum.wrapping_add(*b))
}

/// The bytes of a request. Only [`super::guard`] calls this.
pub(super) fn assemble(protocol: Protocol, command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    match protocol {
        Protocol::Soundpeats | Protocol::EarfunGaia => {
            gaia::assemble_version(VERSION, VENDOR, command, payload)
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
            assemble(Protocol::Soundpeats, 0x0311, &[1]).unwrap(),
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
            assemble(Protocol::Earfun, 0x1014, &[0x50, 0x49]).unwrap(),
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
                let bytes = assemble(protocol, command, &payload).unwrap();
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
