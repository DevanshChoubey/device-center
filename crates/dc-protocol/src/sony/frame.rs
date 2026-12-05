// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyConfig.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.

//! Sony frame codec: start byte, escaped body, escaped checksum, end byte.
//!
//! A frame on the wire is `3E ‖ esc(body) ‖ esc(checksum) ‖ 3C`, where the body is
//! `kind, seq, len (u32 big-endian), payload` and the checksum is the sum of the body bytes
//! modulo 256.

use thiserror::Error;

use super::guard::{Dialect, Refusal, check};

/// Start-of-frame byte.
pub(super) const HEADER: u8 = 0x3E;
/// End-of-frame byte.
pub(super) const TRAILER: u8 = 0x3C;
/// Escape byte: the next byte is a reserved byte with bit 4 cleared.
const ESCAPE: u8 = 0x3D;
/// Mask applied to a reserved byte when escaping.
const ESCAPE_MASK: u8 = 0xEF;
/// Bit restored when unescaping (`!ESCAPE_MASK`).
const UNESCAPE_BIT: u8 = 0x10;

const ACK: u8 = 0x01;
const COMMAND_1: u8 = 0x0C;
const COMMAND_2: u8 = 0x0E;

/// Largest pending frame, in raw bytes including start and end bytes. Our limit (rule D5), not
/// upstream's.
pub(super) const MAX_FRAME_BYTES: usize = 4096;
/// Smallest unescaped body-plus-checksum: kind, seq, 4 length bytes, checksum.
const MIN_UNESCAPED: usize = 7;

/// The kind of a Sony message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    /// Acknowledgement of a command (`0x01`).
    Ack,
    /// First command channel (`0x0C`).
    Command1,
    /// Second command channel (`0x0E`).
    Command2,
    /// A kind byte this codec does not know; the raw value is kept.
    Unknown(u8),
}

impl MessageType {
    /// Maps a wire byte to a message type; unrecognised bytes become [`MessageType::Unknown`].
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            ACK => MessageType::Ack,
            COMMAND_1 => MessageType::Command1,
            COMMAND_2 => MessageType::Command2,
            other => MessageType::Unknown(other),
        }
    }

    /// The wire byte for this message type.
    pub fn to_byte(self) -> u8 {
        match self {
            MessageType::Ack => ACK,
            MessageType::Command1 => COMMAND_1,
            MessageType::Command2 => COMMAND_2,
            MessageType::Unknown(raw) => raw,
        }
    }
}

/// One decoded or to-be-encoded Sony frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Message kind.
    pub kind: MessageType,
    /// Sequence number (`0` or `1` on the wire in practice; any byte is carried through).
    pub seq: u8,
    /// Message payload, unescaped.
    pub payload: Vec<u8>,
}

/// Why a frame could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The checksum byte does not match the body.
    #[error("frame checksum mismatch (expected {expected:#04x}, got {got:#04x})")]
    BadChecksum {
        /// Checksum computed from the body.
        expected: u8,
        /// Checksum byte found in the frame.
        got: u8,
    },
    /// The declared payload length does not match the payload actually present.
    #[error("frame declares {declared} payload bytes but carries {actual}")]
    BadLength {
        /// Length declared in the frame header.
        declared: u32,
        /// Payload bytes actually present.
        actual: usize,
    },
    /// An escape byte was the last byte before the end byte.
    #[error("frame ends in an escape byte")]
    DanglingEscape,
    /// The frame is shorter than the smallest valid frame.
    #[error("frame is too short")]
    TooShort,
    /// The frame grew past the size limit before an end byte arrived.
    #[error("frame is too long")]
    TooLong,
    /// The frame carries a command this app must never send (see [`super::guard::NEVER_SENT`]).
    #[error("command {opcode:#04x} ({name}) must never be sent")]
    NeverSent {
        /// The opcode.
        opcode: u8,
        /// Its upstream name.
        name: &'static str,
    },
    /// The frame carries a command that is turned off (see [`super::guard::DISABLED_COMMANDS`]).
    #[error("{reason}")]
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The frame carries a command that is on no list of commands we send, or is of a kind that
    /// carries none. The guard fails closed.
    #[error("not a command we send")]
    NotListed,
}

impl From<Refusal> for FrameError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NeverSent { opcode, name } => FrameError::NeverSent { opcode, name },
            Refusal::Disabled { reason } => FrameError::Disabled { reason },
            Refusal::NotListed { .. } => FrameError::NotListed,
        }
    }
}

/// Encodes a frame for sending to a device of the given protocol dialect.
///
/// The wire guard runs here, in production (`docs/engineering-rules.md`, "Wire safety"): a
/// command on [`super::guard::NEVER_SENT`], a command that is turned off, and a command that is on
/// no list of commands we send are refused, and nothing is encoded. An ACK (empty payload) passes.
///
/// A payload longer than `u32::MAX` bytes cannot be described by the length field; its length is
/// written saturated, and a decoder then reports [`FrameError::BadLength`].
///
/// # Errors
/// [`FrameError::NeverSent`], [`FrameError::Disabled`] or [`FrameError::NotListed`].
pub fn encode(dialect: Dialect, frame: &Frame) -> Result<Vec<u8>, FrameError> {
    check(dialect, frame.kind, &frame.payload)?;
    Ok(encode_unchecked(frame))
}

/// Encodes a frame without the wire guard. Framing only: used to re-encode a recorded frame after
/// masking (`scrub`) and by codec tests. Never use it to send: a test
/// (`guard::tests::only_the_codec_and_the_scrubber_skip_the_guard`) fails if any other file calls
/// it.
pub(super) fn encode_unchecked(frame: &Frame) -> Vec<u8> {
    let declared = u32::try_from(frame.payload.len()).unwrap_or(u32::MAX);
    let mut body = Vec::with_capacity(frame.payload.len().saturating_add(6));
    body.push(frame.kind.to_byte());
    body.push(frame.seq);
    body.extend_from_slice(&declared.to_be_bytes());
    body.extend_from_slice(&frame.payload);
    let checksum = checksum(&body);

    let mut out = Vec::with_capacity(body.len().saturating_add(4));
    out.push(HEADER);
    escape_into(&body, &mut out);
    escape_into(&[checksum], &mut out);
    out.push(TRAILER);
    out
}

/// Sum of the bytes modulo 256.
fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, &b| sum.wrapping_add(b))
}

fn escape_into(bytes: &[u8], out: &mut Vec<u8>) {
    for &b in bytes {
        if b == HEADER || b == TRAILER || b == ESCAPE {
            out.push(ESCAPE);
            out.push(b & ESCAPE_MASK);
        } else {
            out.push(b);
        }
    }
}

fn unescape(bytes: &[u8]) -> Result<Vec<u8>, FrameError> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = bytes.iter();
    while let Some(&b) = iter.next() {
        if b == ESCAPE {
            let &next = iter.next().ok_or(FrameError::DanglingEscape)?;
            out.push(next | UNESCAPE_BIT);
        } else {
            out.push(b);
        }
    }
    Ok(out)
}

/// Decodes one raw frame, `HEADER ... TRAILER` inclusive.
pub(super) fn decode_frame(raw: &[u8]) -> Result<Frame, FrameError> {
    let inner = raw
        .strip_prefix(&[HEADER])
        .and_then(|r| r.strip_suffix(&[TRAILER]))
        .ok_or(FrameError::TooShort)?;
    let unescaped = unescape(inner)?;
    if unescaped.len() < MIN_UNESCAPED {
        return Err(FrameError::TooShort);
    }
    let Some((&got, body)) = unescaped.split_last() else {
        return Err(FrameError::TooShort);
    };
    let expected = checksum(body);
    if expected != got {
        return Err(FrameError::BadChecksum { expected, got });
    }
    let [kind, seq, l0, l1, l2, l3, payload @ ..] = body else {
        return Err(FrameError::TooShort);
    };
    let declared = u32::from_be_bytes([*l0, *l1, *l2, *l3]);
    if usize::try_from(declared).ok() != Some(payload.len()) {
        return Err(FrameError::BadLength {
            declared,
            actual: payload.len(),
        });
    }
    Ok(Frame {
        kind: MessageType::from_byte(*kind),
        seq: *seq,
        payload: payload.to_vec(),
    })
}

/// Incremental frame decoder: feed it chunks as they arrive from the link.
#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// Creates an empty decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds received bytes and returns every frame (or frame error) completed by them.
    ///
    /// Bytes before a start byte are discarded. An unfinished frame is kept for the next call. A
    /// frame that grows past 4096 bytes is reported as [`FrameError::TooLong`] and dropped; the
    /// decoder then discards bytes until the next start byte.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        let mut out = Vec::new();
        for &b in bytes {
            if self.pending.is_empty() {
                if b == HEADER {
                    self.pending.push(b);
                }
                continue;
            }
            if b == HEADER {
                // Our deviation from upstream processData: escaping guarantees a raw start byte
                // never occurs inside a valid frame, so it begins a new frame. The old fragment
                // is reported as too short instead of swallowing the new frame.
                out.push(Err(FrameError::TooShort));
                self.pending.clear();
                self.pending.push(b);
                continue;
            }
            self.pending.push(b);
            if b == TRAILER {
                out.push(decode_frame(&self.pending));
                self.pending.clear();
            } else if self.pending.len() >= MAX_FRAME_BYTES {
                out.push(Err(FrameError::TooLong));
                self.pending.clear();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // derived-upstream: sonySocketV1.js _getProtocolInfo + sonySocketBase.js _encodeSonyMessage, c7d169b, computed by hand from the algorithm
    #[test]
    fn encodes_get_protocol_info() {
        let f = Frame {
            kind: MessageType::Command1,
            seq: 0,
            payload: vec![0x00, 0x00],
        };
        assert_eq!(
            encode_unchecked(&f),
            vec![
                0x3E, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x0E, 0x3C
            ]
        );
    }

    // derived-upstream: sonySocketBase.js:_escapeBytes, c7d169b, computed by hand from the algorithm
    #[test]
    fn escapes_reserved_bytes_in_payload() {
        let f = Frame {
            kind: MessageType::Command1,
            seq: 1,
            payload: vec![0x3C],
        };
        // body 0C 01 00 00 00 01 3C, checksum 0C+01+01+3C = 0x4A
        assert_eq!(
            encode_unchecked(&f),
            vec![
                0x3E, 0x0C, 0x01, 0x00, 0x00, 0x00, 0x01, 0x3D, 0x2C, 0x4A, 0x3C
            ]
        );
    }

    // derived-upstream: sonySocketBase.js _escapeBytes (3E -> 3D 2E, 3D -> 3D 2D), c7d169b, computed by hand from the algorithm
    #[test]
    fn escapes_start_and_escape_bytes() {
        let f = Frame {
            kind: MessageType::Ack,
            seq: 0,
            payload: vec![0x3E, 0x3D],
        };
        // body 01 00 00 00 00 02 3E 3D, checksum 01+02+3E+3D = 0x7E
        assert_eq!(
            encode_unchecked(&f),
            vec![
                0x3E, 0x01, 0x00, 0x00, 0x00, 0x00, 0x02, 0x3D, 0x2E, 0x3D, 0x2D, 0x7E, 0x3C
            ]
        );
    }

    // derived-upstream: sonySocketBase.js _escapeBytes applies to the checksum byte too, c7d169b, computed by hand from the algorithm
    #[test]
    fn escapes_a_reserved_checksum_byte() {
        // body 0C 00 00 00 00 01 31: sum = 0x0C+0x01+0x31 = 0x3E, which must be escaped.
        let f = Frame {
            kind: MessageType::Command1,
            seq: 0,
            payload: vec![0x31],
        };
        assert_eq!(
            encode_unchecked(&f),
            vec![
                0x3E, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x31, 0x3D, 0x2E, 0x3C
            ]
        );
        let mut d = Decoder::new();
        assert_eq!(d.push(&encode_unchecked(&f)), vec![Ok(f)]);
    }

    // derived-upstream: sonyConfig.js MessageType (ACK 0x01, COMMAND_1 0x0C, COMMAND_2 0x0E), c7d169b
    #[test]
    fn message_type_bytes() {
        assert_eq!(MessageType::from_byte(0x01), MessageType::Ack);
        assert_eq!(MessageType::from_byte(0x0C), MessageType::Command1);
        assert_eq!(MessageType::from_byte(0x0E), MessageType::Command2);
        assert_eq!(MessageType::from_byte(0x42), MessageType::Unknown(0x42));
        assert_eq!(MessageType::Command2.to_byte(), 0x0E);
        assert_eq!(MessageType::Unknown(0x42).to_byte(), 0x42);
    }

    // derived-upstream: sonySocketBase.js processData (discard until 3E, split on 3C, keep remainder), c7d169b, computed by hand from the algorithm
    #[test]
    fn decoder_handles_split_joined_and_noise() {
        let a = encode_unchecked(&Frame {
            kind: MessageType::Ack,
            seq: 1,
            payload: vec![],
        });
        let b = encode_unchecked(&Frame {
            kind: MessageType::Command1,
            seq: 0,
            payload: vec![0x11, 0x00, 0x48, 0x00],
        });
        let mut bytes = vec![0x00, 0x99];
        bytes.extend(&a);
        bytes.extend(&b);
        let mut d = Decoder::new();
        let (first, rest) = bytes.split_at(5);
        let mut out = d.push(first);
        out.extend(d.push(rest));
        assert_eq!(out.len(), 2);
        assert!(matches!(&out[0], Ok(f) if f.kind == MessageType::Ack && f.seq == 1));
        assert!(matches!(&out[1], Ok(f) if f.payload == vec![0x11, 0x00, 0x48, 0x00]));
    }

    // derived-upstream: sonySocketBase.js _decodeSonyMessage (checksum mismatch rejects frame), c7d169b, computed by hand from the algorithm
    #[test]
    fn bad_checksum_is_an_error_and_decoder_continues() {
        let mut bad = encode_unchecked(&Frame {
            kind: MessageType::Command1,
            seq: 0,
            payload: vec![0x01, 0x02],
        });
        // [3E, 0C, 00, 00,00,00,02, 01, 02, chk, 3C]; checksum 0C+2+1+2 = 0x11, flip to 0x12.
        let chk_index = bad.len() - 2;
        assert_eq!(bad[chk_index], 0x11);
        bad[chk_index] = 0x12;
        let good = Frame {
            kind: MessageType::Command1,
            seq: 1,
            payload: vec![0x07],
        };
        bad.extend(encode_unchecked(&good));
        let mut d = Decoder::new();
        assert_eq!(
            d.push(&bad),
            vec![
                Err(FrameError::BadChecksum {
                    expected: 0x11,
                    got: 0x12
                }),
                Ok(good)
            ]
        );
    }

    // our deviation (rule A8/D5), not upstream: we verify the declared length, BudsLink trusts the slice.
    // Hand-built: kind 0C, seq 00, declared len 3, two payload bytes AA BB; checksum
    // 0C+00+00+00+00+03+AA+BB = 0x174 -> 0x74.
    #[test]
    fn declared_length_mismatch_is_an_error() {
        let raw = [
            0x3E, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x03, 0xAA, 0xBB, 0x74, 0x3C,
        ];
        let mut d = Decoder::new();
        assert_eq!(
            d.push(&raw),
            vec![Err(FrameError::BadLength {
                declared: 3,
                actual: 2
            })]
        );
    }

    // our specified behaviour (rule A8: frames are parsed exactly), not an upstream value:
    // sonySocketBase.js `_unescapeBytes` (c7d169b) would consume the end byte as the escaped
    // byte; an escape byte directly before the end byte is a malformed frame here.
    #[test]
    fn dangling_escape_is_an_error() {
        let mut d = Decoder::new();
        assert_eq!(
            d.push(&[0x3E, 0x0C, 0x00, 0x3D, 0x3C]),
            vec![Err(FrameError::DanglingEscape)]
        );
    }

    // our deviation (rule A8/D5), not upstream: upstream processData keeps a raw 3E inside a
    // pending frame, so a truncated frame swallows the next good one; we resync at the 3E.
    #[test]
    fn truncated_frame_does_not_swallow_the_next_good_frame() {
        let good = Frame {
            kind: MessageType::Command1,
            seq: 1,
            payload: vec![0x11, 0x22],
        };
        let mut bytes = vec![0x3E, 0xAA, 0xBB];
        bytes.extend(encode_unchecked(&good));
        let mut d = Decoder::new();
        assert_eq!(d.push(&bytes), vec![Err(FrameError::TooShort), Ok(good)]);
    }

    // derived-upstream for the layout: sonySocketBase.js `_decodeSonyMessage` (c7d169b) reads
    // kind, seq and a u32 length from bytes 1 to 6 and the checksum before the end byte, so a
    // frame needs 6 body bytes plus a checksum; upstream does not check the length (it reads
    // past the end), rejecting a shorter frame is our rule A8.
    #[test]
    fn too_short_frames_are_errors() {
        let mut d = Decoder::new();
        assert_eq!(d.push(&[0x3E, 0x3C]), vec![Err(FrameError::TooShort)]);
        assert_eq!(
            d.push(&[0x3E, 0x0C, 0x00, 0x00, 0x3C]),
            vec![Err(FrameError::TooShort)]
        );
    }

    // our deviation (rule A8/D5), not upstream: pending frame capped at 4096 bytes, then resync at next 3E.
    #[test]
    fn overlong_frame_is_an_error_then_decoder_resyncs() {
        let mut d = Decoder::new();
        let mut junk = vec![0x3E];
        junk.extend(std::iter::repeat_n(0x11, 5000));
        let good = Frame {
            kind: MessageType::Ack,
            seq: 0,
            payload: vec![],
        };
        let mut out = d.push(&junk);
        out.extend(d.push(&encode_unchecked(&good)));
        assert_eq!(out, vec![Err(FrameError::TooLong), Ok(good)]);
    }

    // our deviation (rule A8/D5), not upstream: cap is 4096 raw bytes including start and end bytes.
    #[test]
    fn frame_of_exactly_the_cap_is_accepted() {
        // 3E + 6 header + payload + chk + 3C = 4096 when payload has 4087 bytes of 0x00.
        let f = Frame {
            kind: MessageType::Command1,
            seq: 0,
            payload: vec![0x00; 4087],
        };
        let wire = encode_unchecked(&f);
        assert_eq!(wire.len(), 4096);
        let mut d = Decoder::new();
        assert_eq!(d.push(&wire), vec![Ok(f)]);
    }

    proptest! {
        // Round trip: the property is our own invariant (decode inverts encode), no expected bytes.
        #[test]
        fn roundtrip(
            kind in prop_oneof![Just(0x01u8), Just(0x0C), Just(0x0E)],
            seq in 0u8..2,
            payload in proptest::collection::vec(any::<u8>(), 0..300),
        ) {
            let f = Frame { kind: MessageType::from_byte(kind), seq, payload };
            let mut d = Decoder::new();
            prop_assert_eq!(d.push(&encode_unchecked(&f)), vec![Ok(f)]);
        }

        #[test]
        fn roundtrip_in_arbitrary_chunks(
            payload in proptest::collection::vec(any::<u8>(), 0..300),
            cuts in proptest::collection::vec(1usize..40, 1..20),
        ) {
            let f = Frame { kind: MessageType::Command2, seq: 1, payload };
            let wire = encode_unchecked(&f);
            let mut d = Decoder::new();
            let mut out = Vec::new();
            let mut rest: &[u8] = &wire;
            for cut in cuts {
                let (head, tail) = rest.split_at(cut.min(rest.len()));
                out.extend(d.push(head));
                rest = tail;
            }
            out.extend(d.push(rest));
            prop_assert_eq!(out, vec![Ok(f)]);
        }

        #[test]
        fn decoder_never_panics_on_arbitrary_chunks(
            chunks in proptest::collection::vec(
                proptest::collection::vec(any::<u8>(), 0..200), 0..30),
        ) {
            let mut d = Decoder::new();
            for chunk in &chunks {
                let _ = d.push(chunk);
            }
        }
    }
}
