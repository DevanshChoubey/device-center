// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsProtocol.js
// (CRC-32 :10-19, the frame reader :28-113, the address encoding :473-482, the CRC :514-519) and
// googleBuds/googleBudsConfig.js (the channels :84-115), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The HDLC-style frame layer under the Maestro RPC: flag `7e`, escape `7d`, an address varint,
//! control `03`, the data and a CRC-32. Pure bytes in, frames out.

use std::collections::VecDeque;

/// The frame delimiter.
const FLAG: u8 = 0x7e;
/// The escape byte: the next byte is `XOR`ed with [`ESCAPE_XOR`].
const ESCAPE: u8 = 0x7d;
/// The value `XOR`ed into an escaped byte.
const ESCAPE_XOR: u8 = 0x20;
/// The only control byte upstream sends and accepts.
const CONTROL: u8 = 0x03;
/// The most unescaped bytes (address, control, data and CRC) one frame may hold.
pub const MAX_FRAME_BYTES: usize = 4096;
/// The channels upstream tries, in order.
pub const CANDIDATE_CHANNELS: [u8; 6] = [18, 19, 21, 23, 24, 26];

/// One of the candidate Maestro channels. Its address is built from the channel's peers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Channel(u8);

impl Channel {
    /// The channel with this id, or `None` when it is not one of the candidates.
    #[must_use]
    pub fn new(id: u32) -> Option<Self> {
        CANDIDATE_CHANNELS
            .iter()
            .copied()
            .find(|candidate| u32::from(*candidate) == id)
            .map(Self)
    }

    /// The channel id.
    #[must_use]
    pub fn id(self) -> u32 {
        u32::from(self.0)
    }

    /// The (source, target) peers: source is Maestro A (10) or B (13); target is the case (2),
    /// the left bud (3) or the right bud (4).
    fn peers(self) -> (u32, u32) {
        match self.0 {
            18 => (10, 2),
            19 => (10, 3),
            21 => (10, 4),
            23 => (13, 2),
            24 => (13, 3),
            // 26, the last candidate; `new` admits nothing else.
            _ => (13, 4),
        }
    }

    /// The HDLC address: `(source & 15) << 6 | (target & 15) << 10`.
    #[must_use]
    pub fn address(self) -> u32 {
        let (source, target) = self.peers();
        ((source & 0x0f) << 6) | ((target & 0x0f) << 10)
    }
}

/// CRC-32 (reflected `0xedb88320`, init and xorout `0xffffffff`).
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc >>= 1;
            if lsb == 1 {
                crc ^= 0xedb8_8320;
            }
        }
    }
    !crc
}

/// Appends one byte, escaping the flag and escape bytes.
fn push_escaped(out: &mut Vec<u8>, byte: u8) {
    if byte == FLAG || byte == ESCAPE {
        out.push(ESCAPE);
        out.push(byte ^ ESCAPE_XOR);
    } else {
        out.push(byte);
    }
}

/// Encodes `data` for `channel`: flag, escaped (address, control, data, CRC-32 LE), flag.
#[must_use]
pub(super) fn assemble(channel: Channel, data: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(data.len().saturating_add(8));
    let mut rest = channel.address();
    loop {
        let group = u8::try_from(rest & 0x7f).unwrap_or(0);
        rest >>= 7;
        if rest == 0 {
            body.push((group << 1) | 1);
            break;
        }
        body.push(group << 1);
    }
    body.push(CONTROL);
    body.extend_from_slice(data);
    body.extend_from_slice(&crc32(&body).to_le_bytes());
    let mut out = Vec::with_capacity(body.len().saturating_add(2));
    out.push(FLAG);
    for byte in body {
        push_escaped(&mut out, byte);
    }
    out.push(FLAG);
    out
}

/// A decoded frame: the HDLC address and the data between the control byte and the CRC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdlcFrame {
    /// The address, decoded from its varint.
    pub address: u32,
    /// The data (an RPC packet).
    pub data: Vec<u8>,
}

/// Why a frame was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// Fewer than the six bytes a frame needs (address, control, CRC).
    #[error("frame of {len} bytes is too short")]
    TooShort {
        /// The unescaped length.
        len: usize,
    },
    /// The CRC-32 did not match.
    #[error("frame CRC mismatch")]
    BadCrc,
    /// The address varint has no end bit, or does not fit 32 bits.
    #[error("frame address is malformed")]
    BadAddress,
    /// The control byte is not `03`.
    #[error("unexpected control byte {0:#04x}")]
    BadControl(u8),
    /// An escape byte was followed by a flag.
    #[error("escape byte before a frame flag")]
    BadEscape,
    /// The frame exceeded [`MAX_FRAME_BYTES`].
    #[error("frame longer than {MAX_FRAME_BYTES} bytes")]
    TooLong,
}

/// Reads the address varint at the start of `bytes`; returns it and the bytes after it.
fn read_address(bytes: &[u8]) -> Result<(u32, &[u8]), FrameError> {
    let mut address: u64 = 0;
    for (index, byte) in bytes.iter().enumerate() {
        let shift = u32::try_from(index).unwrap_or(u32::MAX).saturating_mul(7);
        if shift > 35 {
            return Err(FrameError::BadAddress);
        }
        address |= u64::from(byte >> 1) << shift;
        if byte & 1 == 1 {
            let value = u32::try_from(address).map_err(|_| FrameError::BadAddress)?;
            let rest = bytes.get(index.saturating_add(1)..).unwrap_or_default();
            return Ok((value, rest));
        }
    }
    Err(FrameError::BadAddress)
}

/// Checks one unescaped frame body (between the flags): length, CRC, address, control.
///
/// # Errors
/// The first [`FrameError`] found, in that order.
pub fn decode_frame(unescaped: &[u8]) -> Result<HdlcFrame, FrameError> {
    let len = unescaped.len();
    let body_len = len
        .checked_sub(4)
        .filter(|n| *n >= 2)
        .ok_or(FrameError::TooShort { len })?;
    let (body, crc_bytes) = unescaped.split_at(body_len);
    let crc: [u8; 4] = crc_bytes
        .try_into()
        .map_err(|_| FrameError::TooShort { len })?;
    if crc32(body) != u32::from_le_bytes(crc) {
        return Err(FrameError::BadCrc);
    }
    let (address, rest) = read_address(body)?;
    match rest.split_first() {
        Some((&CONTROL, data)) => Ok(HdlcFrame {
            address,
            data: data.to_vec(),
        }),
        Some((other, _)) => Err(FrameError::BadControl(*other)),
        None => Err(FrameError::TooShort { len }),
    }
}

/// Splits a byte stream into frames. Handles frames split across pushes and several in one.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    seen_flag: bool,
    escaped: bool,
    overflowed: bool,
    skipped: usize,
}

impl Decoder {
    /// A decoder waiting for its first flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many bytes arrived before the first flag and were dropped.
    #[must_use]
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Feeds bytes; returns every frame (or frame error) they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<HdlcFrame, FrameError>> {
        let mut out = VecDeque::new();
        for byte in bytes {
            if let Some(item) = self.step(*byte) {
                out.push_back(item);
            }
        }
        out.into()
    }

    fn step(&mut self, byte: u8) -> Option<Result<HdlcFrame, FrameError>> {
        if !self.seen_flag {
            if byte == FLAG {
                self.seen_flag = true;
            } else {
                self.skipped = self.skipped.saturating_add(1);
            }
            return None;
        }
        if byte == FLAG {
            return self.close_frame();
        }
        if self.overflowed {
            return None;
        }
        if self.escaped {
            self.escaped = false;
            self.buffer.push(byte ^ ESCAPE_XOR);
        } else if byte == ESCAPE {
            self.escaped = true;
        } else {
            self.buffer.push(byte);
        }
        if self.buffer.len() > MAX_FRAME_BYTES {
            self.buffer.clear();
            self.escaped = false;
            self.overflowed = true;
            return Some(Err(FrameError::TooLong));
        }
        None
    }

    /// A flag arrived: it ends the frame in progress and opens the next one.
    fn close_frame(&mut self) -> Option<Result<HdlcFrame, FrameError>> {
        if self.overflowed {
            self.overflowed = false;
            return None;
        }
        if std::mem::take(&mut self.escaped) {
            self.buffer.clear();
            return Some(Err(FrameError::BadEscape));
        }
        if self.buffer.is_empty() {
            return None;
        }
        let result = decode_frame(&self.buffer);
        self.buffer.clear();
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// derived-upstream: googleBudsProtocol.js:443-482 vector `out sub runtime`, rebuilt by an
    /// independent script from the upstream algorithm (not from this crate).
    const SUB_RUNTIME_RPC: [u8; 20] = [
        0x08, 0x00, 0x10, 0x12, 0x1d, 0xea, 0x71, 0xde, 0x7e, 0x25, 0x90, 0x82, 0x1e, 0xe6, 0x2a,
        0x00, 0x30, 0x00, 0x38, 0x01,
    ];
    /// The full frame for [`SUB_RUNTIME_RPC`] on channel 18 (same provenance).
    const SUB_RUNTIME_FRAME: [u8; 30] = [
        0x7e, 0x00, 0x2b, 0x03, 0x08, 0x00, 0x10, 0x12, 0x1d, 0xea, 0x71, 0xde, 0x7d, 0x5e, 0x25,
        0x90, 0x82, 0x1e, 0xe6, 0x2a, 0x00, 0x30, 0x00, 0x38, 0x01, 0xaf, 0xf7, 0xcf, 0x5d, 0x7e,
    ];
    /// The `in anc=2` frame (same provenance).
    const ANC2_FRAME: [u8; 34] = [
        0x7e, 0x00, 0x2b, 0x03, 0x08, 0x01, 0x10, 0x12, 0x1d, 0xea, 0x71, 0xde, 0x7d, 0x5e, 0x25,
        0x51, 0xae, 0xd0, 0xae, 0x2a, 0x04, 0x22, 0x02, 0x68, 0x02, 0x30, 0x00, 0x38, 0x02, 0xeb,
        0x66, 0x6a, 0x53, 0x7e,
    ];

    fn ch(id: u32) -> Channel {
        Channel::new(id).expect("candidate channel")
    }

    #[test]
    fn crc32_check_value() {
        // derived-doc: CRC-32/ISO-HDLC check value, https://reveng.sourceforge.io/crc-catalogue/all.htm
        // (read 2026-11-30); equals googleBudsProtocol.js:10-19.
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn channel_addresses() {
        // derived-upstream: googleBudsConfig.js:94-115 and googleBudsProtocol.js:473-482,
        // computed from the algorithm by an independent script.
        let cases: [(u32, u32, [u8; 2]); 6] = [
            (18, 0xa80, [0x00, 0x2b]),
            (19, 0xe80, [0x00, 0x3b]),
            (21, 0x1280, [0x00, 0x4b]),
            (23, 0xb40, [0x80, 0x2d]),
            (24, 0xf40, [0x80, 0x3d]),
            (26, 0x1340, [0x80, 0x4d]),
        ];
        for (id, address, bytes) in cases {
            let channel = ch(id);
            assert_eq!(channel.address(), address, "channel {id}");
            let frame = assemble(channel, &[]);
            assert_eq!(
                frame.get(1..3),
                Some(bytes.as_slice()),
                "channel {id} bytes"
            );
        }
    }

    #[test]
    fn non_candidate_channel_is_none() {
        // derived-upstream: googleBudsConfig.js:108-109 (addressForChannel default null).
        assert_eq!(Channel::new(20), None);
        assert_eq!(Channel::new(0), None);
    }

    #[test]
    fn encodes_subscribe_runtime_info() {
        assert_eq!(assemble(ch(18), &SUB_RUNTIME_RPC), SUB_RUNTIME_FRAME);
    }

    #[test]
    fn escapes_flag_and_escape_bytes() {
        // derived-upstream: googleBudsProtocol.js:68-91; frame from the independent script.
        let frame = assemble(ch(18), &[0x7e, 0x7d, 0x01]);
        let expected = [
            0x7e, 0x00, 0x2b, 0x03, 0x7d, 0x5e, 0x7d, 0x5d, 0x01, 0x2f, 0x62, 0x9f, 0xa6, 0x7e,
        ];
        assert_eq!(frame, expected);
        let frames = Decoder::new().push(&frame);
        assert_eq!(
            frames,
            vec![Ok(HdlcFrame {
                address: 0xa80,
                data: vec![0x7e, 0x7d, 0x01]
            })]
        );
    }

    #[test]
    fn decodes_split_and_joined_frames() {
        let one = Decoder::new().push(&ANC2_FRAME);
        assert_eq!(one.len(), 1);
        for split in 0..=ANC2_FRAME.len() {
            let (head, tail) = ANC2_FRAME.split_at(split);
            let mut decoder = Decoder::new();
            let mut got = decoder.push(head);
            got.extend(decoder.push(tail));
            assert_eq!(got, one, "split at {split}");
        }
        let mut joined = ANC2_FRAME.to_vec();
        joined.extend_from_slice(&SUB_RUNTIME_FRAME);
        let two = Decoder::new().push(&joined);
        assert_eq!(two.len(), 2);
        assert_eq!(two.first(), one.first());
        assert_eq!(
            two.get(1)
                .and_then(|r| r.as_ref().ok())
                .map(|f| f.data.as_slice()),
            Some(SUB_RUNTIME_RPC.as_slice())
        );
    }

    #[test]
    fn short_frame_is_too_short() {
        let got = Decoder::new().push(&[0x7e, 0x00, 0x2b, 0x03, 0x7e]);
        assert_eq!(got, vec![Err(FrameError::TooShort { len: 3 })]);
    }

    #[test]
    fn bad_crc_is_bad_crc() {
        let mut frame = ANC2_FRAME;
        let last_crc = frame.len() - 2;
        frame[last_crc] ^= 0x01;
        assert_eq!(Decoder::new().push(&frame), vec![Err(FrameError::BadCrc)]);
    }

    #[test]
    fn bad_control_is_bad_control() {
        // derived-upstream: googleBudsProtocol.js:93-113 (control must be 03); a frame with control
        // 01 and a valid CRC, built by the independent script.
        let frame = [
            0x7e, 0x00, 0x2b, 0x05, 0x01, 0x02, 0xa4, 0x4d, 0xcf, 0x40, 0x7e,
        ];
        assert_eq!(
            Decoder::new().push(&frame),
            vec![Err(FrameError::BadControl(0x05))]
        );
    }

    #[test]
    fn address_without_end_bit_is_bad_address() {
        // derived-upstream: googleBudsProtocol.js:473-482 (the last address byte has bit 0 set);
        // six address bytes with bit 0 clear, then control 03 and data 01, valid CRC (independent
        // script).
        let frame = [
            0x7e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x01, 0x2b, 0xbc, 0x46, 0xc1, 0x7e,
        ];
        assert_eq!(
            Decoder::new().push(&frame),
            vec![Err(FrameError::BadAddress)]
        );
    }

    #[test]
    fn escape_before_flag_is_bad_escape() {
        let got = Decoder::new().push(&[0x7e, 0x00, 0x2b, 0x7d, 0x7e]);
        assert_eq!(got, vec![Err(FrameError::BadEscape)]);
    }

    #[test]
    fn empty_frame_is_not_an_error() {
        let got = Decoder::new().push(&[0x7e, 0x7e]);
        assert_eq!(got.len(), 0);
    }

    #[test]
    fn bytes_before_first_flag_are_skipped() {
        // derived-upstream: googleBudsProtocol.js:32-38.
        let mut decoder = Decoder::new();
        let mut bytes = vec![0x01, 0x02, 0x03];
        bytes.extend_from_slice(&ANC2_FRAME);
        let got = decoder.push(&bytes);
        assert_eq!(decoder.skipped(), 3);
        assert_eq!(got.len(), 1);
        assert!(got.iter().all(Result::is_ok));
    }

    #[test]
    fn oversized_frame_is_too_long_then_resyncs() {
        let mut decoder = Decoder::new();
        let mut bytes = vec![0x7e];
        bytes.extend(std::iter::repeat_n(0x11, MAX_FRAME_BYTES + 100));
        bytes.push(0x7e);
        bytes.extend_from_slice(&ANC2_FRAME);
        let got = decoder.push(&bytes);
        assert_eq!(got.first(), Some(&Err(FrameError::TooLong)));
        assert_eq!(
            got.iter()
                .filter(|r| **r == Err(FrameError::TooLong))
                .count(),
            1
        );
        assert!(got.last().is_some_and(Result::is_ok));
        assert_eq!(got.len(), 2);
    }

    proptest! {
        #[test]
        fn encode_then_decode_round_trips(
            id in prop::sample::select(CANDIDATE_CHANNELS.to_vec()),
            data in prop::collection::vec(any::<u8>(), 0..512),
        ) {
            let channel = ch(u32::from(id));
            let got = Decoder::new().push(&assemble(channel, &data));
            prop_assert_eq!(got, vec![Ok(HdlcFrame { address: channel.address(), data })]);
        }

        #[test]
        fn decoder_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
            let mut decoder = Decoder::new();
            let _ = decoder.push(&bytes);
            let _ = decode_frame(&bytes);
        }
    }
}
