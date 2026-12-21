// The frame layout is a fact shown by frames of real earbuds in Nshpiter/HuaweiPods (bb3ffac),
// librebuds/librebuds (c7b0833), MrFrederic/MFBuds (e5aaee3) and melianmiko/OpenFreebuds (d2b4905);
// see `docs/huawei-id-audit.md`. The code is ours.

//! Huawei and Honor frames, the same in both directions: `5A`, a length (2 bytes, big endian), `00`,
//! the command (2 bytes), fields, and a CRC (CRC-16/XMODEM over every byte before it, big endian).
//! The length counts the `00`, the command and the fields. A field is a tag, a length and a value.

/// The first byte of a frame.
const START: u8 = 0x5A;
/// Bytes before the fields.
pub(super) const HEAD: usize = 6;
/// Bytes after the fields.
pub(super) const TAIL: usize = 2;
/// The smallest length: the `00` and the command.
const MIN_LEN: usize = 3;
/// The longest length we hold for. The longest frames seen carry logs of a few hundred bytes.
const MAX_LEN: usize = 2048;

/// A received frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The command, group in the high byte.
    pub command: u16,
    /// The fields, as sent.
    pub fields: Vec<u8>,
}

impl Frame {
    /// The value of the first field with this tag; `None` when there is none, or the fields before it
    /// do not add up. No field this app reads is 128 bytes or longer, and the two makers write such
    /// lengths differently, so reading stops there.
    #[must_use]
    pub fn field(&self, tag: u8) -> Option<&[u8]> {
        let mut rest = self.fields.as_slice();
        while let [found, len, tail @ ..] = rest {
            if *len >= 0x80 {
                return None;
            }
            let (value, after) = tail.split_at_checked(usize::from(*len))?;
            if *found == tag {
                return Some(value);
            }
            rest = after;
        }
        None
    }
}

/// The bytes of a request; `None` when the fields do not fit. Only the guard calls it.
pub(super) fn assemble(command: u16, fields: &[u8]) -> Option<Vec<u8>> {
    let len = u16::try_from(fields.len().checked_add(MIN_LEN)?).ok()?;
    let mut out = vec![START];
    out.extend(len.to_be_bytes());
    out.push(0);
    out.extend(command.to_be_bytes());
    out.extend_from_slice(fields);
    out.extend(crc(&out).to_be_bytes());
    Some(out)
}

/// CRC-16/XMODEM.
pub fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |acc, b| {
        (0..8).fold(acc ^ (u16::from(*b) << 8), |c, _| {
            if c & 0x8000 == 0 {
                c << 1
            } else {
                (c << 1) ^ 0x1021
            }
        })
    })
}

/// A piece of a byte stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// Bytes outside any frame, or a frame whose CRC is wrong.
    Junk(Vec<u8>),
    /// A whole frame, as sent.
    Frame(Vec<u8>),
}

/// Takes the next complete piece off the front of `pending`. A start byte whose frame does not add
/// up is junk, one byte at a time, so the next start is found.
pub(super) fn take(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| *b == START)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Junk(pending.drain(..start).collect()));
    }
    let len = usize::from(u16::from_be_bytes([*pending.get(1)?, *pending.get(2)?]));
    if !(MIN_LEN..=MAX_LEN).contains(&len) || *pending.get(3)? != 0 {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    // The start, the two length bytes and the CRC are not counted.
    let total = len.saturating_add(5);
    let (body, end) = pending.get(..total)?.split_at(total.saturating_sub(TAIL));
    if end != crc(body).to_be_bytes() {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    Some(Piece::Frame(pending.drain(..total).collect()))
}

/// The frame in `raw`, a whole frame from [`take`].
pub(super) fn parse(raw: &[u8]) -> Option<Frame> {
    Some(Frame {
        command: u16::from_be_bytes([*raw.get(4)?, *raw.get(5)?]),
        fields: raw.get(HEAD..raw.len().checked_sub(TAIL)?)?.to_vec(),
    })
}

/// Turns received bytes into frames.
#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes received bytes and returns the frames they complete, in order. Junk is dropped; at most
    /// one unfinished frame is held.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = take(&mut self.pending) {
            if let Piece::Frame(raw) = piece {
                out.extend(parse(&raw));
            }
        }
        out
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in super::super) fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // provenance: derived-doc: the check value of CRC-16/XMODEM in the CRC catalogue
    // (https://reveng.sourceforge.io/crc-catalogue/16.htm, read 2026-12-21)
    #[test]
    fn the_crc_is_xmodem() {
        assert_eq!(crc(b"123456789"), 0x31C3);
    }

    // provenance: observed by others: a FreeBuds 5 battery reply and a noise report
    // (librebuds c7b0833 test-vectors/round2/battery.jsonl, anc-read.jsonl, captured frames)
    const BATTERY: &str =
        "5A 00 14 00 01 08 01 01 64 02 03 64 64 59 03 03 00 00 00 04 02 14 0A A5 88";
    const NOISE: &str = "5A 00 07 00 2B 2A 01 02 03 00 40 62";

    #[test]
    fn captured_frames_decode_split_anywhere() {
        let mut bytes = hex(BATTERY);
        bytes.extend(hex(NOISE));
        let got = Decoder::new().push(&bytes);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].command, 0x0108);
        assert_eq!(got[0].field(1), Some(&[0x64][..]));
        assert_eq!(got[0].field(2), Some(&[0x64, 0x64, 0x59][..]));
        assert_eq!(got[0].field(9), None);
        assert_eq!(
            (got[1].command, got[1].field(1)),
            (0x2B2A, Some(&[3, 0][..]))
        );
        let mut d = Decoder::new();
        let one_by_one: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(one_by_one, got);
    }

    #[test]
    fn junk_and_a_wrong_crc_are_dropped() {
        let mut bytes = hex("00 5A 11 5A 00 01 00");
        let mut wrong = hex(NOISE);
        *wrong.last_mut().unwrap() ^= 1;
        bytes.extend(wrong);
        bytes.extend(hex(NOISE));
        let got = Decoder::new().push(&bytes);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].command, 0x2B2A);
    }

    #[test]
    fn a_field_that_runs_past_the_end_is_not_read() {
        let frame = Frame {
            command: 0x0108,
            fields: vec![1, 1, 0x64, 2, 3, 0x64],
        };
        assert_eq!(frame.field(1), Some(&[0x64][..]));
        assert_eq!(frame.field(2), None);
    }

    // Rule H1: only the guard may build a frame.
    #[test]
    fn the_unguarded_builder_is_private() {
        let source = include_str!("frame.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(super) fn assemble(") && !source.contains(&public));
    }
}
