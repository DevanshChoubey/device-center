// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js (`_encode`
// :150-176, `_extractMessage` :214-260, `processData` :192-202), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! OPPO-family frame codec: `AA, 7 + payLen, 00, 00, cmd lo, cmd hi, seq, payLen lo, payLen hi,
//! payload…`. The whole frame is `totalLen + 2` bytes; there is no checksum.
//!
//! Deviations from upstream (plan call 5): a frame whose `payLen + 7` is not its `totalLen` is a
//! typed error and is skipped (upstream only logs it, `:254`). Bytes 2 and 3 are ignored, as
//! upstream does.

use thiserror::Error;

/// The start byte (`HEADER_MAGIC`, `:13`).
pub const SOF: u8 = 0xAA;
/// The largest payload the one-byte `totalLen` can carry (`:152`).
pub const MAX_PAYLOAD: usize = 248;
/// Bytes of a frame that `totalLen` does not count: the start byte and `totalLen` itself.
const OUTSIDE_TOTAL: usize = 2;
/// Smallest `totalLen`: the seven header bytes after `totalLen` (`:237`).
const MIN_TOTAL: usize = 7;
/// Header bytes before the payload.
const HEADER: usize = 9;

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
    /// The payload does not fit the one-byte length.
    #[error("payload too long ({len} bytes)")]
    PayloadTooLong {
        /// The payload length.
        len: usize,
    },
    /// The two length fields disagree: `payload + 7` is not `total`.
    #[error("frame length mismatch (total {total}, payload {payload})")]
    LengthMismatch {
        /// The `totalLen` byte.
        total: u8,
        /// The 16-bit payload length.
        payload: u16,
    },
    /// The frame is shorter than its header.
    #[error("frame too short")]
    TooShort,
}

/// Encodes one frame for sending.
///
/// # Errors
/// [`FrameError::PayloadTooLong`] above 248 bytes.
pub fn encode(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let len = payload.len();
    if len > MAX_PAYLOAD {
        return Err(FrameError::PayloadTooLong { len });
    }
    let pay = u16::try_from(len).map_err(|_| FrameError::PayloadTooLong { len })?;
    let total = u8::try_from(len.saturating_add(MIN_TOTAL))
        .map_err(|_| FrameError::PayloadTooLong { len })?;
    let [cmd_lo, cmd_hi] = command.to_le_bytes();
    let [pay_lo, pay_hi] = pay.to_le_bytes();
    let mut out = Vec::with_capacity(len.saturating_add(HEADER));
    out.extend_from_slice(&[SOF, total, 0x00, 0x00, cmd_lo, cmd_hi, seq, pay_lo, pay_hi]);
    out.extend_from_slice(payload);
    Ok(out)
}

/// The sequence number after `seq`: 1 after 0 or 250, else one more (`:157`).
#[must_use]
pub const fn next_seq(seq: u8) -> u8 {
    if seq >= 250 { 1 } else { seq.saturating_add(1) }
}

/// The length of the frame that starts at `buf[0]`, which must be [`SOF`]: `Ok(None)` while the
/// length byte has not arrived.
///
/// # Errors
/// [`FrameError::TooShort`] when `totalLen` is below 7, or `buf` does not start with [`SOF`].
pub fn frame_len(buf: &[u8]) -> Result<Option<usize>, FrameError> {
    match buf {
        [first, ..] if *first != SOF => Err(FrameError::TooShort),
        [] | [_] => Ok(None),
        [_, total, ..] if usize::from(*total) < MIN_TOTAL => Err(FrameError::TooShort),
        [_, total, ..] => Ok(Some(usize::from(*total).saturating_add(OUTSIDE_TOTAL))),
    }
}

/// Decodes one whole frame (`raw` is exactly `totalLen + 2` bytes, starting at [`SOF`]).
///
/// # Errors
/// [`FrameError::TooShort`] when `raw` is shorter than the header, [`FrameError::LengthMismatch`]
/// when the two length fields disagree.
pub fn decode_frame(raw: &[u8]) -> Result<Frame, FrameError> {
    decode_one(raw)
}

fn decode_one(raw: &[u8]) -> Result<Frame, FrameError> {
    let [
        _sof,
        total,
        _b2,
        _b3,
        cmd_lo,
        cmd_hi,
        seq,
        pay_lo,
        pay_hi,
        payload @ ..,
    ] = raw
    else {
        return Err(FrameError::TooShort);
    };
    let pay = u16::from_le_bytes([*pay_lo, *pay_hi]);
    if usize::from(pay).saturating_add(MIN_TOTAL) != usize::from(*total) {
        return Err(FrameError::LengthMismatch {
            total: *total,
            payload: pay,
        });
    }
    Ok(Frame {
        command: u16::from_le_bytes([*cmd_lo, *cmd_hi]),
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
    /// Bytes before a start byte are skipped (`:225-231`). A `totalLen` below 7 drops one byte
    /// and goes on (`:236-240`). A frame whose lengths disagree is an error and is consumed
    /// whole. An unfinished frame is kept for the next call.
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
            let Some(&total) = self.pending.get(1) else {
                break;
            };
            if usize::from(total) < MIN_TOTAL {
                self.pending.drain(..1);
                continue;
            }
            let len = usize::from(total).saturating_add(OUTSIDE_TOTAL);
            if self.pending.len() < len {
                break;
            }
            let Some(raw) = self.pending.get(..len) else {
                break;
            };
            out.push(decode_one(raw));
            self.pending.drain(..len);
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
            encode(0x0100, 1, &[]).unwrap(),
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
            encode(0x0205, 2, &events).unwrap(),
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
            encode(0x0103, 3, &[]).unwrap(),
            [0xaa, 0x07, 0x00, 0x00, 0x03, 0x01, 0x03, 0x00, 0x00]
        );
    }

    // derived-upstream: opoBudsSocket.js `_encode` :152-155 (payLen > 248 is refused), c7d169b.
    #[test]
    fn refuses_payload_over_248() {
        assert!(encode(0x0100, 1, &[0; 248]).is_ok());
        assert_eq!(
            encode(0x0100, 1, &[0; 249]),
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
            let bytes = encode(command, seq, &payload).unwrap();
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
