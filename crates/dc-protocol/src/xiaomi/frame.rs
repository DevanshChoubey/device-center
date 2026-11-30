// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (_encode,
// _extractMessage, _parseMessage, lines 134-189), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Xiaomi frame codec: `FE DC BA ‖ kind ‖ opcode ‖ L (big endian) ‖ [status] ‖ seq ‖ payload ‖ EF`.
//!
//! `L` counts the status byte (responses only), the sequence number and the payload, so the whole
//! frame is `L + 8` bytes. A frame whose kind has bit 7 set is a request and has no status byte.

use thiserror::Error;

/// Largest `L` we accept. Our limit, not upstream's (upstream has none).
const MAX_L: usize = 1024;
/// Largest frame in bytes (`L + 8`).
pub const MAX_FRAME_BYTES: usize = MAX_L + OVERHEAD;
/// The start marker.
const HEADER: [u8; 3] = [0xFE, 0xDC, 0xBA];
/// The end marker.
const TRAILER: u8 = 0xEF;
/// Bytes of a frame that `L` does not count: header (3), kind, opcode, `L` (2) and trailer.
const OVERHEAD: usize = 8;

/// One decoded or to-be-encoded Xiaomi frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Message type (`C4` phone request, `04` response, `C0` earbuds request, `07` earbuds
    /// response, `C7` earbuds notify).
    pub kind: u8,
    /// Opcode.
    pub opcode: u8,
    /// Status byte: `Some` exactly when the frame is a response (`kind & 0x80 == 0`).
    pub status: Option<u8>,
    /// Sequence number.
    pub seq: u8,
    /// Payload after the sequence number.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The length field is too small for the frame's kind.
    #[error("bad frame length {len}")]
    BadLength {
        /// The announced `L`.
        len: u16,
    },
    /// The last byte of the frame is not the end marker.
    #[error("missing end marker")]
    NoTrailer,
    /// The length field announces more than the cap.
    #[error("frame too long (length {len})")]
    TooLong {
        /// The announced `L`.
        len: u16,
    },
    /// The payload does not fit the length field's cap.
    #[error("payload too long")]
    PayloadTooLong,
    /// A response frame without a status, or a request frame with one.
    #[error("status byte does not match the frame kind")]
    StatusMismatch,
}

/// True when `kind` is a request (`redmiBudsSocket.js:135`, `:182`).
pub fn is_request(kind: u8) -> bool {
    kind & 0x80 != 0
}

/// Encodes one frame for sending.
///
/// # Errors
/// [`FrameError::StatusMismatch`] when `status` is present on a request or absent on a response,
/// [`FrameError::PayloadTooLong`] when `L` would exceed 1024.
pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError> {
    if frame.status.is_some() == is_request(frame.kind) {
        return Err(FrameError::StatusMismatch);
    }
    let counted = usize::from(frame.status.is_some())
        .saturating_add(1)
        .saturating_add(frame.payload.len());
    if counted > MAX_L {
        return Err(FrameError::PayloadTooLong);
    }
    let [hi, lo] = u16::try_from(counted)
        .map_err(|_| FrameError::PayloadTooLong)?
        .to_be_bytes();
    let mut out = Vec::with_capacity(counted.saturating_add(OVERHEAD));
    out.extend_from_slice(&HEADER);
    out.extend_from_slice(&[frame.kind, frame.opcode, hi, lo]);
    out.extend(frame.status);
    out.push(frame.seq);
    out.extend_from_slice(&frame.payload);
    out.push(TRAILER);
    Ok(out)
}

/// Length of the whole frame at the start of `buf`, which must begin at a header.
///
/// Returns `Ok(None)` while fewer than 7 bytes are present.
pub(super) fn frame_len(buf: &[u8]) -> Result<Option<usize>, FrameError> {
    let [_, _, _, kind, _, hi, lo, ..] = buf else {
        return Ok(None);
    };
    let len = u16::from_be_bytes([*hi, *lo]);
    let l = usize::from(len);
    let min = if is_request(*kind) { 1 } else { 2 };
    if l < min {
        return Err(FrameError::BadLength { len });
    }
    if l > MAX_L {
        return Err(FrameError::TooLong { len });
    }
    Ok(Some(l.saturating_add(OVERHEAD)))
}

/// Decodes exactly one frame, header to trailer.
///
/// # Errors
/// [`FrameError::BadLength`], [`FrameError::TooLong`] or [`FrameError::NoTrailer`]; a buffer that is
/// shorter or longer than its length field says is [`FrameError::NoTrailer`] too.
pub fn decode_frame(raw: &[u8]) -> Result<Frame, FrameError> {
    if !raw.starts_with(&HEADER) {
        return Err(FrameError::NoTrailer);
    }
    let Some(total) = frame_len(raw)? else {
        return Err(FrameError::NoTrailer);
    };
    if raw.len() != total || raw.last() != Some(&TRAILER) {
        return Err(FrameError::NoTrailer);
    }
    let [_, _, _, kind, opcode, _, _, body @ .., _] = raw else {
        return Err(FrameError::NoTrailer);
    };
    if is_request(*kind) {
        let [seq, payload @ ..] = body else {
            return Err(FrameError::NoTrailer);
        };
        Ok(Frame {
            kind: *kind,
            opcode: *opcode,
            status: None,
            seq: *seq,
            payload: payload.to_vec(),
        })
    } else {
        let [status, seq, payload @ ..] = body else {
            return Err(FrameError::NoTrailer);
        };
        Ok(Frame {
            kind: *kind,
            opcode: *opcode,
            status: Some(*status),
            seq: *seq,
            payload: payload.to_vec(),
        })
    }
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    pending: Vec<u8>,
    skipped: usize,
}

impl Decoder {
    /// Creates an empty decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes discarded so far because they came before a header.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Number of trailing bytes of `pending` that are a proper prefix of the header.
    fn header_prefix_len(&self) -> usize {
        (1..HEADER.len())
            .rev()
            .find(|&n| {
                let Some(start) = self.pending.len().checked_sub(n) else {
                    return false;
                };
                self.pending.get(start..) == HEADER.get(..n)
            })
            .unwrap_or(0)
    }

    /// Drops everything before the first header; true when a header starts the buffer.
    fn align(&mut self) -> bool {
        let found = self.pending.windows(HEADER.len()).position(|w| w == HEADER);
        let drop_n =
            found.unwrap_or_else(|| self.pending.len().saturating_sub(self.header_prefix_len()));
        self.skipped = self.skipped.saturating_add(drop_n);
        self.pending.drain(..drop_n);
        found.is_some()
    }

    /// Feeds received bytes and returns every frame (or frame error) completed by them.
    ///
    /// Bytes before a header are skipped and counted. After a bad frame the decoder resyncs to the
    /// next header after that frame's own header. An unfinished frame is kept for the next call.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while self.align() {
            match frame_len(&self.pending) {
                Ok(None) => break,
                Ok(Some(total)) => {
                    if self.pending.len() < total {
                        break;
                    }
                    let Some(raw) = self.pending.get(..total) else {
                        break;
                    };
                    match decode_frame(raw) {
                        Ok(frame) => {
                            out.push(Ok(frame));
                            self.pending.drain(..total);
                        }
                        Err(e) => {
                            out.push(Err(e));
                            self.pending.drain(..1);
                        }
                    }
                }
                Err(e) => {
                    out.push(Err(e));
                    self.pending.drain(..1);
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

    fn req(opcode: u8, seq: u8, payload: &[u8]) -> Frame {
        Frame {
            kind: 0xC4,
            opcode,
            status: None,
            seq,
            payload: payload.to_vec(),
        }
    }

    fn resp(opcode: u8, seq: u8, payload: &[u8]) -> Frame {
        Frame {
            kind: 0x04,
            opcode,
            status: Some(0),
            seq,
            payload: payload.to_vec(),
        }
    }

    // derived-upstream: redmiBudsSocket.js _encode (:134-147), c7d169b, computed by hand from the algorithm
    #[test]
    fn encodes_reference_frames() {
        let cases: [(Frame, &[u8]); 6] = [
            (
                req(0x02, 0x02, &[0xff; 4]),
                &[
                    0xfe, 0xdc, 0xba, 0xc4, 0x02, 0x00, 0x05, 0x02, 0xff, 0xff, 0xff, 0xff, 0xef,
                ],
            ),
            (
                req(0x51, 0x01, &[0x01, 0x00]),
                &[
                    0xfe, 0xdc, 0xba, 0xc4, 0x51, 0x00, 0x03, 0x01, 0x01, 0x00, 0xef,
                ],
            ),
            (
                req(0xf3, 0x08, &[0x00, 0x0b]),
                &[
                    0xfe, 0xdc, 0xba, 0xc4, 0xf3, 0x00, 0x03, 0x08, 0x00, 0x0b, 0xef,
                ],
            ),
            (
                req(0xf2, 0x14, &[0x04, 0x00, 0x0b, 0x01, 0x05]),
                &[
                    0xfe, 0xdc, 0xba, 0xc4, 0xf2, 0x00, 0x06, 0x14, 0x04, 0x00, 0x0b, 0x01, 0x05,
                    0xef,
                ],
            ),
            (
                resp(0x0e, 0x30, &[]),
                &[0xfe, 0xdc, 0xba, 0x04, 0x0e, 0x00, 0x02, 0x00, 0x30, 0xef],
            ),
            (
                resp(0x51, 0x21, &[0x01]),
                &[
                    0xfe, 0xdc, 0xba, 0x04, 0x51, 0x00, 0x03, 0x00, 0x21, 0x01, 0xef,
                ],
            ),
        ];
        for (f, want) in cases {
            assert_eq!(encode(&f).as_deref(), Ok(want), "{f:?}");
        }
    }

    // derived-upstream: redmiBudsSocket.js _parseMessage (:179-189), c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_response_with_status() {
        let raw = [
            0xfe, 0xdc, 0xba, 0x04, 0xf3, 0x00, 0x07, 0x00, 0x08, 0x04, 0x00, 0x0b, 0x01, 0x0a,
            0xef,
        ];
        assert_eq!(
            decode_frame(&raw),
            Ok(resp(0xf3, 0x08, &[0x04, 0x00, 0x0b, 0x01, 0x0a]))
        );
    }

    // derived-upstream: redmiBudsSocket.js _parseMessage (:179-189), c7d169b, computed by hand from the algorithm
    #[test]
    fn decodes_request_without_status() {
        let raw = [
            0xfe, 0xdc, 0xba, 0xc7, 0x0e, 0x00, 0x06, 0x30, 0x04, 0x00, 0x4b, 0x4b, 0xe4, 0xef,
        ];
        let want = Frame {
            kind: 0xc7,
            opcode: 0x0e,
            status: None,
            seq: 0x30,
            payload: vec![0x04, 0x00, 0x4b, 0x4b, 0xe4],
        };
        assert_eq!(decode_frame(&raw), Ok(want));
    }

    // derived-upstream: redmiBudsSocket.js _extractMessage (:149-177: the length decides, not a scan for EF), c7d169b, computed by hand from the algorithm
    #[test]
    fn trailer_byte_inside_payload() {
        let raw = [
            0xfe, 0xdc, 0xba, 0xc0, 0x50, 0x00, 0x12, 0x20, 0x01, 0x0f, 0x1f, 0x2f, 0x3f, 0x4f,
            0x5f, 0x6f, 0x7f, 0x8f, 0x9f, 0xaf, 0xbf, 0xcf, 0xdf, 0xef, 0xff, 0xef,
        ];
        let got = Decoder::new().push(&raw);
        assert_eq!(got.len(), 1);
        let f = got.first().cloned().unwrap().unwrap();
        assert_eq!(f.payload.len(), 17);
        assert_eq!(f.seq, 0x20);
    }

    const INFO: [u8; 13] = [
        0xfe, 0xdc, 0xba, 0xc4, 0x02, 0x00, 0x05, 0x02, 0xff, 0xff, 0xff, 0xff, 0xef,
    ];

    // derived-upstream: redmiBudsSocket.js _extractMessage (:149-177), c7d169b, computed by hand from the algorithm; resync is plan call 12
    #[test]
    fn missing_trailer_resyncs() {
        let mut bad = INFO;
        bad[12] = 0x00;
        let mut raw = bad.to_vec();
        raw.extend_from_slice(&INFO);
        let got = Decoder::new().push(&raw);
        assert_eq!(
            got,
            vec![Err(FrameError::NoTrailer), Ok(req(0x02, 0x02, &[0xff; 4]))]
        );
    }

    // derived-upstream: the 27-byte auth response frame, redmiBudsSocket.js _encode layout, c7d169b, computed by hand from the algorithm
    #[test]
    fn split_across_pushes() {
        let mut raw = vec![0xfe, 0xdc, 0xba, 0x04, 0x50, 0x00, 0x13, 0x00, 0x20, 0x01];
        raw.extend_from_slice(&[
            0x87, 0x13, 0x91, 0x3c, 0x41, 0x43, 0x4e, 0x09, 0x1c, 0xad, 0x79, 0x4a, 0x1b, 0x5d,
            0x95, 0xc4,
        ]);
        raw.push(0xef);
        assert_eq!(raw.len(), 27);
        let mut d = Decoder::new();
        let mut frames = Vec::new();
        for b in &raw {
            frames.extend(d.push(&[*b]));
        }
        assert_eq!(frames.len(), 1);
        assert!(matches!(frames.first(), Some(Ok(f)) if f.opcode == 0x50 && f.payload.len() == 17));
    }

    // derived-upstream: redmiBudsSocket.js _extractMessage (:149-177: bytes before the header are dropped), c7d169b, computed by hand from the algorithm
    #[test]
    fn garbage_before_header_is_skipped() {
        let mut raw = vec![0x00, 0xfe, 0xdc, 0x11];
        raw.extend_from_slice(&INFO);
        let mut d = Decoder::new();
        let got = d.push(&raw);
        assert_eq!(got, vec![Ok(req(0x02, 0x02, &[0xff; 4]))]);
        assert_eq!(d.skipped(), 4);
    }

    // derived-upstream: redmiBudsSocket.js _encode (:134-147: L counts seq, and status on responses), c7d169b, computed by hand from the algorithm; the minimums are plan call 12
    #[test]
    fn length_too_small_is_bad_length() {
        let request = [0xfe, 0xdc, 0xba, 0xc4, 0x02, 0x00, 0x00, 0xef];
        let response = [0xfe, 0xdc, 0xba, 0x04, 0x02, 0x00, 0x01, 0x00, 0xef];
        assert_eq!(
            decode_frame(&request),
            Err(FrameError::BadLength { len: 0 })
        );
        assert_eq!(
            decode_frame(&response),
            Err(FrameError::BadLength { len: 1 })
        );
        assert_eq!(
            Decoder::new().push(&request),
            vec![Err(FrameError::BadLength { len: 0 })]
        );
    }

    // derived-upstream: plan call 12 (our cap of L <= 1024; upstream has none), computed by hand
    #[test]
    fn oversized_length_is_too_long() {
        let raw = [0xfe, 0xdc, 0xba, 0xc4, 0xf3, 0x04, 0x01, 0x00];
        let mut d = Decoder::new();
        assert_eq!(d.push(&raw), vec![Err(FrameError::TooLong { len: 1025 })]);
        let mut raw = raw.to_vec();
        raw.extend_from_slice(&INFO);
        assert_eq!(
            Decoder::new().push(&raw),
            vec![
                Err(FrameError::TooLong { len: 1025 }),
                Ok(req(0x02, 0x02, &[0xff; 4]))
            ]
        );
    }

    #[test]
    fn status_must_match_kind() {
        let mut f = req(0x02, 1, &[]);
        f.status = Some(0);
        assert_eq!(encode(&f), Err(FrameError::StatusMismatch));
        let mut g = resp(0x02, 1, &[]);
        g.status = None;
        assert_eq!(encode(&g), Err(FrameError::StatusMismatch));
        let big = req(0x02, 1, &[0; 1024]);
        assert_eq!(encode(&big), Err(FrameError::PayloadTooLong));
        assert!(encode(&req(0x02, 1, &[0; 1023])).is_ok());
    }

    #[test]
    fn frame_errors_display_no_payload() {
        assert_eq!(
            FrameError::BadLength { len: 1 }.to_string(),
            "bad frame length 1"
        );
        assert_eq!(FrameError::NoTrailer.to_string(), "missing end marker");
        assert_eq!(
            FrameError::TooLong { len: 2000 }.to_string(),
            "frame too long (length 2000)"
        );
    }

    proptest! {
        #[test]
        fn round_trip(
            kind in any::<u8>(),
            opcode in any::<u8>(),
            seq in any::<u8>(),
            payload in proptest::collection::vec(any::<u8>(), 0..1023),
            status in any::<u8>(),
            split in 1usize..2048,
        ) {
            let f = Frame {
                kind,
                opcode,
                status: (!is_request(kind)).then_some(status),
                seq,
                payload,
            };
            let raw = encode(&f).unwrap();
            prop_assert_eq!(decode_frame(&raw), Ok(f.clone()));
            let mut d = Decoder::new();
            let mut got = Vec::new();
            for chunk in raw.chunks(split) {
                got.extend(d.push(chunk));
            }
            prop_assert_eq!(got, vec![Ok(f)]);
        }

        #[test]
        fn never_panics(
            bytes in proptest::collection::vec(any::<u8>(), 0..2048),
            split in 1usize..64,
        ) {
            let mut d = Decoder::new();
            for chunk in bytes.chunks(split) {
                let _ = d.push(chunk);
            }
            let _ = decode_frame(&bytes);
        }
    }
}
