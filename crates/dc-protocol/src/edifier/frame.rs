// The frame layout (version 2: header, app code, command, two-byte length, payload XORed with
// `A5`, sum byte) is a fact from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsSocket.js (`_encode` :97-125, `_takeFrame` :160-207) and
// edifierBuds/edifierBudsConfig.js (:18-58), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The
// same layout is in frames of real devices: a BudsLink contributor's X5 Pro log (pull request 76)
// and silverpoetry/HyperEars `docs/edifier-bes-protocol.md` (GPL-3.0), read 2026-12-05; see
// `docs/edifier-id-audit.md`. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Edifier frames, version 2: `AA` (from us) or `BB`/`CC` (from the device), app code `EC`,
//! command, payload length (2 bytes, big endian), payload, and the low byte of the sum of every
//! byte before it, as sent. Every payload byte is XOR-ed with `A5` on the wire, in both directions.
//! Version 1 frames and plain payloads exist on other models; this app speaks neither.

/// The first byte of a frame we send.
const SEND: u8 = 0xAA;
/// The first bytes of a frame the device sends.
const RECEIVE: [u8; 2] = [0xBB, 0xCC];
/// The app code of every frame we send.
const APP: u8 = 0xEC;
/// The byte every payload byte is XOR-ed with.
const XOR: u8 = 0xA5;
/// Bytes before the payload.
const HEAD: usize = 5;
/// The longest payload we hold for (the device sends song titles of about 80 bytes).
const MAX_PAYLOAD: usize = 1024;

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
    let start = pending
        .iter()
        .position(|b| RECEIVE.contains(b) || *b == SEND)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Junk(pending.drain(..start).collect()));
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
            if let Piece::Frame(raw) = piece
                && raw.first().is_some_and(|b| RECEIVE.contains(b))
            {
                out.extend(parse(&raw));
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

    // Rule H1: only the guard may build a frame.
    #[test]
    fn the_unguarded_builder_is_private() {
        let source = include_str!("frame.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(super) fn assemble(") && !source.contains(&public));
    }
}
