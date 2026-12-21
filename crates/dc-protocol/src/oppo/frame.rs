// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js (`_encode`
// :150-176, `_extractMessage` :214-260, `processData` :192-202), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! OPPO-family frame codec: `AA, length, control, 00, cmd lo, cmd hi, seq, payLen lo, payLen hi,
//! payload…`. The length counts every byte after itself; there is no checksum.
//!
//! Deviations from upstream:
//! - The length is a LEB128 number (two bytes from 128 on); upstream reads one byte. Captured on a
//!   Realme Buds Air 7 Pro, see the tests and `docs/oppo-id-audit.md`.
//! - The low two bits of the control byte mark a piece of a longer message. No message we read is
//!   that long, so a piece is skipped with a typed error; upstream reads it as a message.
//! - A frame whose two lengths disagree is a typed error and is skipped (upstream only logs it).

use thiserror::Error;

/// The start byte (`HEADER_MAGIC`, `:13`).
pub const SOF: u8 = 0xAA;
/// The largest payload we build a frame for (`:152`).
pub const MAX_PAYLOAD: usize = 248;
/// The largest frame body taken as a frame; a larger length is a stray start byte.
const MAX_BODY: usize = 2048;
/// Smallest body of a whole message: the seven header bytes after the length.
const MIN_BODY: usize = 7;
/// Smallest body of a piece: control, zero, piece number and one byte.
const MIN_PIECE: usize = 4;
/// Control bits that mark a piece of a message: 1 first, 2 middle, 3 last.
const PIECE: u8 = 0x03;
/// Control bit that can stand for two extra bytes after the payload.
const TRAILER: u8 = 0x08;
/// The handshake reply, which carries the command bitmap.
const CAPABILITIES_REPLY: u16 = 0x8100;

/// One frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The 16-bit command (little-endian on the wire).
    pub command: u16,
    /// The sequence number; a reply carries the request's.
    pub seq: u8,
    /// The payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The payload is longer than a request may be.
    #[error("payload too long ({len} bytes)")]
    PayloadTooLong {
        /// The payload length.
        len: usize,
    },
    /// The two length fields disagree: `payload + 7` is not `total`.
    #[error("frame length mismatch (total {total}, payload {payload})")]
    LengthMismatch {
        /// The frame length.
        total: usize,
        /// The 16-bit payload length.
        payload: u16,
    },
    /// The frame is shorter than its header, or its length is not one a frame has.
    #[error("frame too short")]
    TooShort,
    /// A piece of a longer message.
    #[error("piece of a longer message")]
    Piece,
}

/// Builds one frame. Only the wire guard and the tests call it: what a session sends goes
/// through [`super::guard::encode`].
pub(super) fn assemble(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let len = payload.len();
    if len > MAX_PAYLOAD {
        return Err(FrameError::PayloadTooLong { len });
    }
    let pay = u16::try_from(len).map_err(|_| FrameError::PayloadTooLong { len })?;
    let [cmd_lo, cmd_hi] = command.to_le_bytes();
    let [pay_lo, pay_hi] = pay.to_le_bytes();
    let mut out = vec![SOF];
    out.extend(length_bytes(len.saturating_add(MIN_BODY)));
    out.extend_from_slice(&[0x00, 0x00, cmd_lo, cmd_hi, seq, pay_lo, pay_hi]);
    out.extend_from_slice(payload);
    Ok(out)
}

/// `body` as the length field: one byte below 128, else two.
pub(super) fn length_bytes(body: usize) -> Vec<u8> {
    let low = u8::try_from(body & 0x7F).unwrap_or(0);
    match u8::try_from(body >> 7) {
        Ok(0) => vec![low],
        high => vec![low | 0x80, high.unwrap_or(0x7F) & 0x7F],
    }
}

/// The sequence number after `seq`: 1 after 0 or 250, else one more (`:157`).
#[must_use]
pub const fn next_seq(seq: u8) -> u8 {
    if seq >= 250 { 1 } else { seq.saturating_add(1) }
}

/// Where the parts of the frame at the start of a buffer are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    /// Bytes before the body: the start byte and the length field.
    body: usize,
    /// The whole frame.
    whole: usize,
}

fn span(buf: &[u8]) -> Result<Option<Span>, FrameError> {
    if buf.first().is_some_and(|first| *first != SOF) {
        return Err(FrameError::TooShort);
    }
    let (len, at, control) = match buf {
        [_, low, rest @ ..] if low & 0x80 == 0 => (usize::from(*low), 2_usize, rest.first()),
        [] | [_] | [_, _] => return Ok(None),
        [_, _, high, ..] if high & 0x80 != 0 => return Err(FrameError::TooShort),
        [_, low, high, rest @ ..] => (
            usize::from(low & 0x7F) | usize::from(*high) << 7,
            3,
            rest.first(),
        ),
    };
    if !(MIN_PIECE..=MAX_BODY).contains(&len) {
        return Err(FrameError::TooShort);
    }
    let Some(control) = control else {
        return Ok(None);
    };
    if control & PIECE == 0 && len < MIN_BODY {
        return Err(FrameError::TooShort);
    }
    Ok(Some(Span {
        body: at,
        whole: at.saturating_add(len),
    }))
}

/// The length of the frame that starts at `buf[0]`, which must be [`SOF`]: `Ok(None)` while its
/// first bytes have not all arrived.
///
/// # Errors
/// [`FrameError::TooShort`] when the length is not one a frame has, or `buf` does not start with
/// [`SOF`].
pub fn frame_len(buf: &[u8]) -> Result<Option<usize>, FrameError> {
    Ok(span(buf)?.map(|s| s.whole))
}

/// Where the payload of a whole message starts in its frame: after the length field and the seven
/// header bytes.
pub(super) fn payload_at(raw: &[u8]) -> usize {
    span(raw)
        .ok()
        .flatten()
        .map_or(raw.len(), |s| s.body.saturating_add(MIN_BODY))
}

/// Decodes one whole frame (`raw` is exactly as long as [`frame_len`] says).
///
/// # Errors
/// [`FrameError::TooShort`] when `raw` is shorter than the header, [`FrameError::Piece`] for a
/// piece of a longer message, [`FrameError::LengthMismatch`] when the two length fields disagree.
pub fn decode_frame(raw: &[u8]) -> Result<Frame, FrameError> {
    let body = span(raw)?
        .and_then(|s| raw.get(s.body..))
        .ok_or(FrameError::TooShort)?;
    if body.first().is_some_and(|control| control & PIECE != 0) {
        return Err(FrameError::Piece);
    }
    let [
        control,
        _zero,
        cmd_lo,
        cmd_hi,
        seq,
        pay_lo,
        pay_hi,
        rest @ ..,
    ] = body
    else {
        return Err(FrameError::TooShort);
    };
    let pay = u16::from_le_bytes([*pay_lo, *pay_hi]);
    let len = usize::from(pay);
    let trailer = rest.len().checked_sub(len);
    let command = u16::from_le_bytes([*cmd_lo, *cmd_hi]);
    // The Buds Pro (firmware 541.541.510) count one byte too few in this one reply; the frame's own
    // length is right, so the payload is all of it.
    let short_count = command == CAPABILITIES_REPLY && trailer == Some(1);
    let len = if short_count { rest.len() } else { len };
    let fits = short_count || trailer == Some(0) || (trailer == Some(2) && control & TRAILER != 0);
    let Some(payload) = rest.get(..len).filter(|_| fits) else {
        return Err(FrameError::LengthMismatch {
            total: body.len(),
            payload: pay,
        });
    };
    Ok(Frame {
        command,
        seq: *seq,
        payload: payload.to_vec(),
    })
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds received bytes and returns every frame (or error) they complete.
    ///
    /// Bytes before a start byte are skipped (`:225-231`). A length no frame has drops one byte
    /// and goes on (`:236-240`). A frame whose lengths disagree, or a piece of a longer message,
    /// is an error and is consumed whole. An unfinished frame is kept for the next call.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let skip = self
                .pending
                .iter()
                .position(|&b| b == SOF)
                .unwrap_or(self.pending.len());
            self.pending.drain(..skip);
            match frame_len(&self.pending) {
                Ok(None) => break,
                Err(_) => {
                    self.pending.drain(..1);
                }
                Ok(Some(len)) => {
                    let Some(raw) = self.pending.get(..len) else {
                        break;
                    };
                    out.push(decode_frame(raw));
                    self.pending.drain(..len);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // derived-upstream: opoBudsSocket.js `_encode` (:150-176), c7d169b, computed by hand from the
    // algorithm and re-derived with a scratch encoder written from that function.
    #[test]
    fn encodes_handshake() {
        assert_eq!(
            assemble(0x0100, 1, &[]).unwrap(),
            [0xaa, 0x07, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00]
        );
    }

    // derived-upstream: opoBudsSocket.js `_encode` (:150-176) and `postConnectInitialization`
    // (:44-48); the twelve events are `DefaultBroadcastEvents` (opoBudsConfig.js:162-175), c7d169b,
    // computed by hand from the algorithm.
    #[test]
    fn encodes_register_notification() {
        let events = [
            0x0c, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0d, 0x0e, 0x0f, 0x10, 0xf1, 0xf2,
        ];
        assert_eq!(
            assemble(0x0205, 2, &events).unwrap(),
            [
                0xaa, 0x14, 0x00, 0x00, 0x05, 0x02, 0x02, 0x0d, 0x00, 0x0c, 0x01, 0x02, 0x03, 0x04,
                0x05, 0x06, 0x0d, 0x0e, 0x0f, 0x10, 0xf1, 0xf2
            ]
        );
    }

    // derived-upstream: opoBudsSocket.js `_encode` (:150-176), c7d169b, computed by hand.
    #[test]
    fn encodes_product_id() {
        assert_eq!(
            assemble(0x0103, 3, &[]).unwrap(),
            [0xaa, 0x07, 0x00, 0x00, 0x03, 0x01, 0x03, 0x00, 0x00]
        );
    }

    // derived-upstream: opoBudsSocket.js `_encode` :152-155 (payLen > 248 is refused), c7d169b.
    #[test]
    fn refuses_payload_over_248() {
        assert!(assemble(0x0100, 1, &[0; 248]).is_ok());
        assert_eq!(
            assemble(0x0100, 1, &[0; 249]),
            Err(FrameError::PayloadTooLong { len: 249 })
        );
    }

    // derived-upstream: opoBudsSocket.js `_encode` :157 (`seq >= 250 ? 1 : seq + 1`), c7d169b.
    #[test]
    fn seq_wraps_250_to_1() {
        assert_eq!(next_seq(250), 1);
        assert_eq!(next_seq(255), 1);
        assert_eq!(next_seq(0), 1);
        assert_eq!(next_seq(7), 8);
        assert_eq!(next_seq(249), 250);
    }

    const PRODUCT_ID_REPLY: [u8; 13] = [
        0xaa, 0x0b, 0x00, 0x00, 0x03, 0x81, 0x03, 0x04, 0x00, 0x00, 0x12, 0x48, 0x06,
    ];

    // derived-upstream: opoBudsSocket.js `_extractMessage` (:236-259), c7d169b, computed by hand
    // from the algorithm: totalLen 0x0b, cmd 0x8103, seq 3, payLen 4.
    #[test]
    fn decodes_product_id_reply() {
        let frames = Decoder::new().push(&PRODUCT_ID_REPLY);
        assert_eq!(
            frames,
            vec![Ok(Frame {
                command: 0x8103,
                seq: 3,
                payload: vec![0x00, 0x12, 0x48, 0x06]
            })]
        );
    }

    // derived-upstream: opoBudsSocket.js `processData` / `_extractMessage` buffer handling
    // (:192-260), c7d169b.
    #[test]
    fn decodes_split_and_concatenated_frames() {
        let want = Decoder::new().push(&PRODUCT_ID_REPLY);
        for cut in 0..=PRODUCT_ID_REPLY.len() {
            let mut d = Decoder::new();
            let (a, b) = PRODUCT_ID_REPLY.split_at(cut);
            let mut got = d.push(a);
            got.extend(d.push(b));
            assert_eq!(got, want, "split at {cut}");
        }
        let mut two = PRODUCT_ID_REPLY.to_vec();
        two.extend_from_slice(&PRODUCT_ID_REPLY);
        assert_eq!(Decoder::new().push(&two), [want.clone(), want].concat());
    }

    // derived-upstream: opoBudsSocket.js `_extractMessage` :225-231 (bytes before 0xAA are
    // dropped), c7d169b.
    #[test]
    fn skips_garbage_before_sof() {
        let mut bytes = vec![0x00, 0xff];
        bytes.extend_from_slice(&PRODUCT_ID_REPLY);
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 1);
        assert!(matches!(&frames[0], Ok(f) if f.command == 0x8103));
    }

    // derived-upstream: opoBudsSocket.js `_extractMessage` :236-240 (`totalLen < 7` drops one byte
    // and the loop continues), c7d169b.
    #[test]
    fn drops_byte_when_total_below_7() {
        let mut bytes = vec![0xaa, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        bytes.extend_from_slice(&PRODUCT_ID_REPLY);
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 1);
        assert!(matches!(&frames[0], Ok(f) if f.seq == 3));
    }

    // Deviation (plan call 5): upstream only logs the mismatch (:254). The frame is consumed
    // whole (`totalLen + 2` bytes, :242-248) and the next one decodes.
    #[test]
    fn length_mismatch_is_an_error() {
        let mut bytes = vec![
            0xaa, 0x0b, 0x00, 0x00, 0x03, 0x81, 0x03, 0x05, 0x00, 0x00, 0x12, 0x48, 0x06,
        ];
        bytes.extend_from_slice(&PRODUCT_ID_REPLY);
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 2);
        assert_eq!(
            frames[0],
            Err(FrameError::LengthMismatch {
                total: 0x0b,
                payload: 5
            })
        );
        assert!(matches!(&frames[1], Ok(f) if f.command == 0x8103));
    }

    /// A reply of `len` payload bytes, with the length field as the earbuds send it.
    fn long_reply(length: &[u8], len: u16) -> Vec<u8> {
        let mut bytes = vec![SOF];
        bytes.extend_from_slice(length);
        bytes.extend_from_slice(&[0x00, 0x00, 0x1e, 0x81, 0x21]);
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend(std::iter::repeat_n(0x00, usize::from(len)));
        bytes
    }

    // observed: a Realme Buds Air 7 Pro (firmware 1.1.0.84, Windows, 2026-10-07) sent a 195-byte reply as
    // `AA CA 01 …` (derived-private: PN-OPPO-24, read 2026-12-05); the payload is zeroed here. `AA 81 02`
    // for 250 bytes: derived-private: PN-OPPO-35, marked as captured there.
    #[test]
    fn long_frames_have_a_two_byte_length() {
        for (length, len) in [([0xca, 0x01], 195_u16), ([0x81, 0x02], 250)] {
            let mut bytes = long_reply(&length, len);
            let whole = bytes.len();
            assert_eq!(frame_len(&bytes), Ok(Some(whole)));
            bytes.extend_from_slice(&PRODUCT_ID_REPLY);
            let frames = Decoder::new().push(&bytes);
            assert_eq!(frames.len(), 2, "{len} bytes");
            assert!(
                matches!(&frames[0], Ok(f) if f.command == 0x811e && f.payload.len() == usize::from(len))
            );
            assert!(matches!(&frames[1], Ok(f) if f.command == 0x8103));
        }
    }

    // derived-private: PN-OPPO-35: control 01 is a first piece, followed by `00` and a piece number.
    #[test]
    fn a_piece_of_a_message_is_skipped_whole() {
        let mut bytes = vec![0xaa, 0x05, 0x01, 0x00, 0x00, 0xaa, 0x07];
        bytes.extend_from_slice(&PRODUCT_ID_REPLY);
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0], Err(FrameError::Piece));
        assert!(matches!(&frames[1], Ok(f) if f.command == 0x8103));
    }

    // observed: Realme Buds Wireless 5 ANC (BudsLink issue 85's companion log, 2026-08-30): pushes carry control
    // 08 with nothing after the payload. derived-private: PN-OPPO-47 says two more bytes can follow.
    #[test]
    fn control_08_may_add_two_bytes() {
        let push = [
            0xaa, 0x0b, 0x08, 0x00, 0x04, 0x02, 0x05, 0x04, 0x00, 0x01, 0x01, 0x01, 0x5a,
        ];
        let mut longer = push.to_vec();
        longer[1] = 0x0d;
        longer.extend_from_slice(&[0x12, 0x34]);
        for bytes in [push.to_vec(), longer] {
            let frames = Decoder::new().push(&bytes);
            assert_eq!(frames.len(), 1);
            assert!(matches!(&frames[0], Ok(f) if f.payload == [0x01, 0x01, 0x01, 0x5a]));
        }
    }

    // A length that cannot be a frame's must not make the decoder wait for bytes that never come.
    #[test]
    fn an_impossible_length_is_dropped() {
        let mut bytes = vec![0xaa, 0xff, 0x7f, 0xaa, 0xff, 0xff];
        bytes.extend_from_slice(&PRODUCT_ID_REPLY);
        let frames = Decoder::new().push(&bytes);
        assert_eq!(frames.len(), 1);
        assert!(matches!(&frames[0], Ok(f) if f.command == 0x8103));
    }

    #[test]
    fn errors_name_no_payload_bytes() {
        assert_eq!(
            FrameError::LengthMismatch {
                total: 11,
                payload: 5
            }
            .to_string(),
            "frame length mismatch (total 11, payload 5)"
        );
        assert_eq!(
            FrameError::PayloadTooLong { len: 300 }.to_string(),
            "payload too long (300 bytes)"
        );
        assert_eq!(FrameError::TooShort.to_string(), "frame too short");
    }

    proptest! {
        #[test]
        fn roundtrip_any_payload(
            command in any::<u16>(),
            seq in any::<u8>(),
            payload in proptest::collection::vec(any::<u8>(), 0..=MAX_PAYLOAD),
        ) {
            let bytes = assemble(command, seq, &payload).unwrap();
            let got = Decoder::new().push(&bytes);
            prop_assert_eq!(got, vec![Ok(Frame { command, seq, payload })]);
        }

        #[test]
        fn decoder_never_panics(
            chunks in proptest::collection::vec(
                proptest::collection::vec(any::<u8>(), 0..64), 0..16),
        ) {
            let mut d = Decoder::new();
            for chunk in chunks {
                let _ = d.push(&chunk);
            }
        }
    }
}
