// The frame layout (version 2: header, app code, command, two-byte length, payload XORed with
// `A5`, sum byte) is a fact from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsSocket.js (`_encode` :97-125, `_takeFrame` :160-207) and
// edifierBuds/edifierBudsConfig.js (:18-58), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The
// same layout is in frames of real devices: a BudsLink contributor's X5 Pro log (pull request 76)
// and silverpoetry/HyperEars `docs/edifier-bes-protocol.md` (GPL-3.0), read 2026-12-05; see
// `docs/edifier-id-audit.md`. The code is ours.
// Version 1 frames (length byte, sum of 16 bits from `2019`) are a fact from the W820NB Double Gold
// capture in wh201906/mEDIFIER `doc/KnownCommands/W820NB_Double_Gold.txt` (MIT, 10056b5) and
// rxliuli/earlink `docs/protocol.md` L27-L37 (GPL-3.0, e0c8f93), read 2026-12-21.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Edifier frames, version 2: `AA` (from us) or `BB`/`CC` (from the device), app code `EC`,
//! command, payload length (2 bytes, big endian), payload, and the low byte of the sum of every
//! byte before it, as sent. Every payload byte is XOR-ed with `A5` on the wire, in both directions.
//! Some models send the payload plain. The older version 1 frame is `AA`, `BB` or `CC`, the length of
//! command and data (1 byte), command, data, and a 16-bit sum (big endian) that starts at `2019`.
//! Which [`Dialect`] a model speaks is in its [`Protocol`](super::catalog::Protocol).

/// The first byte of a frame we send.
const SEND: u8 = 0xAA;
/// The first bytes of a frame the device sends.
const RECEIVE: [u8; 2] = [0xBB, 0xCC];
/// The app code of every frame we send.
const APP: u8 = 0xEC;
/// The byte every payload byte is XOR-ed with.
pub(super) const XOR: u8 = 0xA5;
/// Bytes before the payload.
const HEAD: usize = 5;
/// The longest payload we hold for (the device sends song titles of about 80 bytes).
const MAX_PAYLOAD: usize = 1024;

/// What the sum of a version 1 frame starts at.
const V1_SEED: u16 = 0x2019;
/// Bytes before the data of a version 1 frame.
const V1_HEAD: usize = 3;
/// The bytes of the sum of a version 1 frame.
const V1_SUM: usize = 2;

/// How a model frames its messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dialect {
    /// Version 1, plain data.
    V1,
    /// Version 2, plain payload.
    V2Plain,
    /// Version 2, payload XOR-ed with `A5`.
    #[default]
    V2Xor,
}

/// A received frame, its payload un-XORed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The command byte.
    pub command: u8,
    /// The payload, as the device meant it.
    pub payload: Vec<u8>,
}

/// The bytes of a request; `None` when the payload does not fit. Only the guard calls it.
pub(super) fn assemble(command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    let len = u16::try_from(payload.len()).ok()?;
    let mut out = vec![SEND, APP, command];
    out.extend(len.to_be_bytes());
    out.extend(payload.iter().map(|b| b ^ XOR));
    out.push(sum(&out));
    Some(out)
}

/// [`assemble`] in the dialect of a model. Only the guard calls it.
pub(super) fn assemble_in(dialect: Dialect, command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    match dialect {
        Dialect::V2Xor => assemble(command, payload),
        Dialect::V2Plain => {
            let len = u16::try_from(payload.len()).ok()?;
            let mut out = vec![SEND, APP, command];
            out.extend(len.to_be_bytes());
            out.extend(payload);
            out.push(sum(&out));
            Some(out)
        }
        Dialect::V1 => {
            let len = u8::try_from(payload.len().checked_add(1)?).ok()?;
            let mut out = vec![SEND, len, command];
            out.extend(payload);
            out.extend(v1_sum(&out).to_be_bytes());
            Some(out)
        }
    }
}

/// The sum at the end of a version 1 frame.
pub(super) fn v1_sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(V1_SEED, |acc, b| acc.wrapping_add(u16::from(*b)))
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))
}

/// A piece of a byte stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// Bytes outside any frame, or a frame whose sum byte is wrong.
    Junk(Vec<u8>),
    /// A whole frame, as sent.
    Frame(Vec<u8>),
}

/// Takes the next complete piece off the front of `pending`. A header whose frame does not add up
/// is junk, one byte at a time, so the next header is found.
pub(super) fn take(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(junk) = before_header(pending) {
        return Some(junk);
    }
    let len = usize::from(u16::from_be_bytes([*pending.get(3)?, *pending.get(4)?]));
    if len > MAX_PAYLOAD {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    let total = HEAD.saturating_add(len).saturating_add(1);
    let raw = pending.get(..total)?;
    let (body, end) = raw.split_at(total.saturating_sub(1));
    if end != [sum(body)] {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    Some(Piece::Frame(pending.drain(..total).collect()))
}

/// The bytes before the first header byte, if there are any.
fn before_header(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| RECEIVE.contains(b) || *b == SEND)
        .unwrap_or(pending.len());
    (start > 0).then(|| Piece::Junk(pending.drain(..start).collect()))
}

/// [`take`] for version 1 frames.
pub(super) fn take_v1(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(junk) = before_header(pending) {
        return Some(junk);
    }
    // The length counts the command, so it is never 0.
    let len = usize::from(*pending.get(1)?);
    if len == 0 {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    let total = len.saturating_add(4);
    let raw = pending.get(..total)?;
    let (body, end) = raw.split_at(total.saturating_sub(V1_SUM));
    if end != v1_sum(body).to_be_bytes() {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    Some(Piece::Frame(pending.drain(..total).collect()))
}

/// [`take`] for a stream of either version: the app code after the header marks version 2.
pub(super) fn take_any(pending: &mut Vec<u8>) -> Option<Piece> {
    if let Some(junk) = before_header(pending) {
        return Some(junk);
    }
    if *pending.get(1)? == APP {
        take(pending)
    } else {
        take_v1(pending)
    }
}

/// Where the payload of a whole frame is in it.
pub(super) fn payload_range(raw: &[u8], v1: bool) -> Option<std::ops::Range<usize>> {
    let (head, tail) = if v1 { (V1_HEAD, V1_SUM) } else { (HEAD, 1) };
    let end = raw.len().checked_sub(tail)?;
    (head <= end).then_some(head..end)
}

/// Whether a whole frame from [`take_any`] is of version 1.
pub(super) fn is_v1(raw: &[u8]) -> bool {
    raw.get(1).is_some_and(|b| *b != APP)
}

/// [`parse`] in the dialect of a model.
fn parse_in(dialect: Dialect, raw: &[u8]) -> Option<Frame> {
    match dialect {
        Dialect::V2Xor => parse(raw),
        Dialect::V1 | Dialect::V2Plain => Some(Frame {
            command: *raw.get(2)?,
            payload: raw
                .get(payload_range(raw, dialect == Dialect::V1)?)?
                .to_vec(),
        }),
    }
}

/// The frame in `raw`, a whole frame from [`take`]: the command and the un-XORed payload.
pub(super) fn parse(raw: &[u8]) -> Option<Frame> {
    let command = *raw.get(2)?;
    let payload = raw.get(HEAD..raw.len().checked_sub(1)?)?;
    Some(Frame {
        command,
        payload: payload.iter().map(|b| b ^ XOR).collect(),
    })
}

/// Turns received bytes into frames.
#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
    dialect: Dialect,
}

impl Decoder {
    /// An empty decoder of version 2 frames with XOR-ed payloads.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty decoder of a model's dialect.
    #[must_use]
    pub fn of(dialect: Dialect) -> Self {
        Self {
            pending: Vec::new(),
            dialect,
        }
    }

    fn take(&mut self) -> Option<Piece> {
        match self.dialect {
            Dialect::V1 => take_v1(&mut self.pending),
            Dialect::V2Plain | Dialect::V2Xor => take(&mut self.pending),
        }
    }

    /// Takes received bytes and returns the frames they complete, in order. Junk is dropped; at most
    /// one unfinished frame is held.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = self.take() {
            if let Piece::Frame(raw) = piece
                && raw.first().is_some_and(|b| RECEIVE.contains(b))
            {
                out.extend(parse_in(self.dialect, &raw));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    fn frame(command: u8, payload: &[u8]) -> Frame {
        Frame {
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: silverpoetry/HyperEars docs/edifier-bes-protocol.md (361d279) L36, L89, L148,
    // frames of a real W860NB PRO and 花再 Evo Pro; observed: the X5 Pro log of BudsLink pull
    // request 76 (crates/dc-api/tests/fixtures/edifier_x5_pro_observed.txt)
    #[test]
    fn captured_requests_are_built_byte_for_byte() {
        assert_eq!(assemble(0xD8, &[]).unwrap(), hex("aa ec d8 00 00 6e"));
        assert_eq!(
            assemble(0xC1, &[0x10, 0x03]).unwrap(),
            hex("aa ec c1 00 02 b5 a6 b4")
        );
        assert_eq!(
            assemble(0xC1, &[0x1B, 0x04]).unwrap(),
            hex("aa ec c1 00 02 be a1 b8")
        );
        assert_eq!(assemble(0xF2, &[]).unwrap(), hex("aa ec f2 00 00 88"));
        assert_eq!(
            assemble(0xC1, &[0x17, 0x03]).unwrap(),
            hex("aa ec c1 00 02 b2 a6 b1")
        );
    }

    // derived-doc: HyperEars L103, L136-L137; observed: the X5 Pro log
    #[test]
    fn captured_answers_decode_split_anywhere() {
        let mut bytes = hex("bb ec cc 00 02 b5 a0 ca");
        bytes.extend(hex("bb ec f2 00 06 a6 c1 c7 a5 a6 b4 cc"));
        bytes.extend(hex("bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6"));
        bytes.extend(hex("bb ec cc 00 03 b2 a7 a6 75"));
        let want = [
            frame(0xCC, &[0x10, 0x05]),
            frame(0xF2, &[0x03, 0x64, 0x62, 0x00, 0x03, 0x11]),
            frame(0xF2, &[0x03, 0x64, 0x64, 0x00, 0x03, 0x11]),
            frame(0xCC, &[0x17, 0x02, 0x03]),
        ];
        assert_eq!(Decoder::new().push(&bytes), want);
        let mut d = Decoder::new();
        let one_by_one: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(one_by_one, want);
    }

    #[test]
    fn junk_a_wrong_sum_and_our_own_frames_are_dropped() {
        let mut bytes = hex("00 11 22");
        bytes.extend(hex("bb ec cc 00 02 b2 a4 cc")); // sum off by one
        bytes.extend(hex("aa ec f2 00 00 88")); // a request, echoed
        bytes.extend(hex("bb ec cc 00 02 b2 a4 cb"));
        assert_eq!(Decoder::new().push(&bytes), [frame(0xCC, &[0x17, 0x01])]);
        // a length past what we hold for is junk, not a wait
        assert_eq!(Decoder::new().push(&hex("bb ec cc ff ff 00")), []);
    }

    // provenance: derived-doc: mEDIFIER doc/KnownCommands/W820NB_Double_Gold.txt (10056b5) L7-L8,
    // L102, L172-L173 and earlink docs/protocol.md (e0c8f93) L81-L84, frames of real headphones
    #[test]
    fn version_1_frames_are_those_of_the_captures() {
        let v1 = |command, payload: &[u8]| assemble_in(Dialect::V1, command, payload).unwrap();
        assert_eq!(v1(0xC1, &[0x01]), hex("aa 02 c1 01 21 87"));
        assert_eq!(v1(0x09, &[0x01]), hex("aa 02 09 01 20 cf"));
        assert_eq!(v1(0xD0, &[]), hex("aa 01 d0 21 94"));
        let mut bytes = hex("00 bb 02 d0 61 22 08"); // junk, then a sum off by one
        bytes.extend(hex("bb 02 d0 61 22 07 bb 03 c1 02 06 21 a0"));
        bytes.extend(hex("cc 02 c4 01 21 ac")); // from the same capture, L115
        let want = [
            frame(0xD0, &[0x61]),
            frame(0xC1, &[0x02, 0x06]),
            frame(0xC4, &[0x01]),
        ];
        assert_eq!(Decoder::of(Dialect::V1).push(&bytes), want);
        let mut d = Decoder::of(Dialect::V1);
        let one_by_one: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(one_by_one, want);
        // A version 2 decoder makes nothing of them.
        assert_eq!(Decoder::new().push(&bytes), []);
    }

    // provenance: derived-doc: OldWooood/edifier-fit900nb docs/fit900nb-protocol.md (259d49b)
    // L133, L178, L243, frames of a real Fit900NB
    #[test]
    fn plain_version_2_frames_are_those_of_the_capture() {
        assert_eq!(
            assemble_in(Dialect::V2Plain, 0xC1, &[0x10, 0x03]).unwrap(),
            hex("aa ec c1 00 02 10 03 6c")
        );
        let bytes = hex("bb ec d0 00 01 60 d8 bb ec 08 00 02 01 06 b8");
        assert_eq!(
            Decoder::of(Dialect::V2Plain).push(&bytes),
            [frame(0xD0, &[0x60]), frame(0x08, &[0x01, 0x06])]
        );
    }

    // Rule H1: only the guard may build a frame.
    #[test]
    fn the_unguarded_builder_is_private() {
        let source = include_str!("frame.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(super) fn assemble(") && !source.contains(&public));
    }
}
