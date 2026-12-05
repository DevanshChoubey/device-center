// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsSocket.js (processData and
// _isValidPacketStream, lines 31-78; _requestAncState, lines 152-159), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Fast Pair message stream frame codec: `group ‖ code ‖ length (big-endian, 2 bytes) ‖ payload`.
//!
//! Upstream accepts a socket read only when it is whole frames and keeps up to 100 bytes as a
//! half frame. [`Decoder`] is a stream decoder instead: it joins frames split across reads and
//! splits frames joined in one read (plan call 10).

use thiserror::Error;

use super::guard::{self, Refusal};

/// Bytes before the payload: group, code and the two length bytes.
const HEADER_BYTES: usize = 4;

/// Largest payload the decoder accepts, in bytes. Our limit, not upstream's (plan call 10).
pub const MAX_PAYLOAD_BYTES: usize = 1024;

/// One message stream frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Message group.
    pub group: u8,
    /// Message code within the group.
    pub code: u8,
    /// Message payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The payload is longer than [`MAX_PAYLOAD_BYTES`].
    #[error("frame payload too long ({len} bytes)")]
    TooLong {
        /// The announced or given payload length.
        len: usize,
    },
    /// The wire guard refuses to send this message.
    #[error(transparent)]
    Refused(#[from] Refusal),
}

/// Encodes one frame for sending.
///
/// # Errors
/// [`FrameError::Refused`] for a message this app does not send (see [`super::guard`]).
pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError> {
    guard::check(frame)?;
    assemble(frame)
}

/// The bytes of a frame, whatever its message. Never for sending: the scrubber rebuilds recorded
/// frames with it, and a recording can hold messages this app does not send.
///
/// # Errors
/// [`FrameError::TooLong`] when the payload is longer than [`MAX_PAYLOAD_BYTES`].
pub(super) fn assemble(frame: &Frame) -> Result<Vec<u8>, FrameError> {
    let len = frame.payload.len();
    if len > MAX_PAYLOAD_BYTES {
        return Err(FrameError::TooLong { len });
    }
    let [hi, lo] = u16::try_from(len)
        .map_err(|_| FrameError::TooLong { len })?
        .to_be_bytes();
    let mut out = Vec::with_capacity(len.saturating_add(HEADER_BYTES));
    out.extend_from_slice(&[frame.group, frame.code, hi, lo]);
    out.extend_from_slice(&frame.payload);
    Ok(out)
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
///
/// The buffer never holds more than `4 + MAX_PAYLOAD_BYTES` bytes (rule D5).
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    pending: Vec<u8>,
    dropped: u64,
}

impl Decoder {
    /// Creates an empty decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes discarded so far because a header announced a payload above the limit. The stream
    /// has no start marker to resynchronise on, so the buffer and the rest of that read go.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// How many bytes of an unfinished frame are buffered.
    pub fn buffered(&self) -> usize {
        self.pending.len()
    }

    /// The payload length the buffered header announces, once four bytes are in.
    fn announced(&self) -> Option<usize> {
        match self.pending.as_slice() {
            [_, _, hi, lo, ..] => Some(usize::from(u16::from_be_bytes([*hi, *lo]))),
            _ => None,
        }
    }

    /// Feeds received bytes and returns every frame (or frame error) completed by them.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let wanted = match self.announced() {
                None => HEADER_BYTES.saturating_sub(self.pending.len()),
                Some(len) => HEADER_BYTES
                    .saturating_add(len)
                    .saturating_sub(self.pending.len()),
            };
            let take = wanted.min(rest.len());
            let (now, later) = rest.split_at(take);
            self.pending.extend_from_slice(now);
            rest = later;
            let Some(len) = self.announced() else {
                continue;
            };
            if len > MAX_PAYLOAD_BYTES {
                let lost = self.pending.len().saturating_add(rest.len());
                self.dropped = self
                    .dropped
                    .saturating_add(u64::try_from(lost).unwrap_or(u64::MAX));
                self.pending.clear();
                out.push(Err(FrameError::TooLong { len }));
                break;
            }
            if self.pending.len() == HEADER_BYTES.saturating_add(len) {
                if let [group, code, _, _, payload @ ..] = self.pending.as_slice() {
                    out.push(Ok(Frame {
                        group: *group,
                        code: *code,
                        payload: payload.to_vec(),
                    }));
                }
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

    fn frame(group: u8, code: u8, payload: &[u8]) -> Frame {
        Frame {
            group,
            code,
            payload: payload.to_vec(),
        }
    }

    const BATTERY: [u8; 7] = [0x03, 0x03, 0x00, 0x03, 0x57, 0x41, 0x7f];

    // derived-upstream: gfpsSocket.js _requestAncState :152-159 (group 08, code 11, length 0),
    // c7d169b, computed by hand
    #[test]
    fn encodes_anc_get() {
        assert_eq!(
            encode(&frame(0x08, 0x11, &[])),
            Ok(vec![0x08, 0x11, 0x00, 0x00])
        );
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation
    // (battery update example), read 2026-11-30
    #[test]
    fn decodes_one_frame() {
        assert_eq!(
            Decoder::new().push(&BATTERY),
            vec![Ok(frame(0x03, 0x03, &[0x57, 0x41, 0x7f]))]
        );
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/messagestream
    // (octets 2-3 are the length, big-endian), read 2026-11-30
    #[test]
    fn length_is_big_endian() {
        let mut input = vec![0x03, 0x09, 0x01, 0x00];
        input.extend(std::iter::repeat_n(0x41, 256));
        let out = Decoder::new().push(&input);
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].as_ref().map(|f| f.payload.len()),
            Ok(256),
            "0x0100 is 256, not 1"
        );
        assert_eq!(
            assemble(&frame(0x03, 0x09, &[0x41; 256])).map(|b| b.get(2..4).map(<[u8]>::to_vec)),
            Ok(Some(vec![0x01, 0x00]))
        );
    }

    // derived-upstream: gfpsSocket.js processData loop :61-70 (several frames in one read),
    // c7d169b
    #[test]
    fn joined_frames_split() {
        let mut input = BATTERY.to_vec();
        input.extend_from_slice(&[0x08, 0x13, 0x00, 0x04, 0x01, 0xe8, 0xe8, 0x08]);
        assert_eq!(
            Decoder::new().push(&input),
            vec![
                Ok(frame(0x03, 0x03, &[0x57, 0x41, 0x7f])),
                Ok(frame(0x08, 0x13, &[0x01, 0xe8, 0xe8, 0x08])),
            ]
        );
    }

    // derived-upstream: gfpsSocket.js half packet :50-59, :73-77 (we join across any split, not only
    // 100 bytes), c7d169b
    #[test]
    fn split_frame_joins() {
        let mut d = Decoder::new();
        let none = Vec::<Result<Frame, FrameError>>::new();
        assert_eq!(d.push(&BATTERY[..2]), none);
        assert_eq!(d.push(&BATTERY[2..5]), none);
        assert_eq!(
            d.push(&BATTERY[5..]),
            vec![Ok(frame(0x03, 0x03, &[0x57, 0x41, 0x7f]))]
        );
    }

    // derived-doc: the message stream page gives a 2-byte length, so 1025 is representable; our
    // limit is plan call 10 (ours, not upstream's)
    #[test]
    fn too_long_drops_buffer() {
        let mut d = Decoder::new();
        let mut input = vec![0x03, 0x09, 0x04, 0x01];
        input.extend_from_slice(&[0x41; 10]);
        assert_eq!(d.push(&input), vec![Err(FrameError::TooLong { len: 1025 })]);
        assert_eq!(d.dropped(), 14);
        assert_eq!(
            d.push(&BATTERY),
            vec![Ok(frame(0x03, 0x03, &[0x57, 0x41, 0x7f]))]
        );
        assert_eq!(d.dropped(), 14);
        assert_eq!(
            assemble(&frame(0x03, 0x09, &[0; 1025])),
            Err(FrameError::TooLong { len: 1025 })
        );
    }

    // derived-doc: messagestream page: a frame may have no payload (length 0), as the ANC GET does
    #[test]
    fn empty_payload() {
        assert_eq!(
            Decoder::new().push(&[0xff, 0x01, 0x00, 0x00]),
            vec![Ok(frame(0xff, 0x01, &[]))]
        );
    }

    #[test]
    fn frame_error_names_no_payload() {
        assert_eq!(
            FrameError::TooLong { len: 2000 }.to_string(),
            "frame payload too long (2000 bytes)"
        );
    }

    proptest! {
        // our invariant: encode then decode, split anywhere, gives the frame back
        #[test]
        fn round_trip(
            group in any::<u8>(),
            code in any::<u8>(),
            payload in proptest::collection::vec(any::<u8>(), 0..=MAX_PAYLOAD_BYTES),
            cuts in proptest::collection::vec(any::<usize>(), 0..6),
        ) {
            let f = frame(group, code, &payload);
            let bytes = assemble(&f).unwrap();
            let mut points: Vec<usize> = cuts.iter().map(|c| c.checked_rem(bytes.len().saturating_add(1)).unwrap_or(0)).collect();
            points.sort_unstable();
            let mut d = Decoder::new();
            let mut got = Vec::new();
            let mut at = 0;
            for p in points {
                got.extend(d.push(&bytes[at..p]));
                at = p;
            }
            got.extend(d.push(&bytes[at..]));
            prop_assert_eq!(got, vec![Ok(f)]);
        }

        // our invariant: arbitrary input never panics and the buffer stays bounded
        #[test]
        fn never_panics(chunks in proptest::collection::vec(
            proptest::collection::vec(any::<u8>(), 0..2100), 0..8)) {
            let mut d = Decoder::new();
            for c in chunks {
                let _ = d.push(&c);
                prop_assert!(d.pending.len() <= HEADER_BYTES + MAX_PAYLOAD_BYTES);
            }
        }
    }
}
