// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (_encode,
// _extractMessage, _parseMessage, lines 134-189), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// The test frames are derived-doc: thetriu/OpenXia, read 2026-12-05.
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

/// Builds the bytes of one frame. Only the guard (`super::guard::encode`) and the scrubber call it:
/// a session never builds bytes itself (rule H1).
///
/// # Errors
/// [`FrameError::StatusMismatch`] when `status` is present on a request or absent on a response,
/// [`FrameError::PayloadTooLong`] when `L` would exceed 1024.
pub(super) fn assemble(frame: &Frame) -> Result<Vec<u8>, FrameError> {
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

    /// The bytes of a hex string; the test strings are well formed.
    pub(crate) fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .filter_map(|i| s.get(i..i.saturating_add(2)))
            .filter_map(|b| u8::from_str_radix(b, 16).ok())
            .collect()
    }

    fn frame(kind: u8, opcode: u8, status: Option<u8>, seq: u8, payload: &str) -> Frame {
        Frame {
            kind,
            opcode,
            status,
            seq,
            payload: hex(payload),
        }
    }

    // derived-doc: thetriu/OpenXia docs/auth-validation-results.md:63-114 (the official app and a
    // Redmi Buds 6 Play, firmware 2.0.2.2), f2650cf, read 2026-12-05
    #[test]
    fn captured_handshake_frames_round_trip() {
        let cases = [
            (
                "fedcbac4500012000167c6697351ff4aec29cdbaabf2fbe346ef",
                frame(0xC4, 0x50, None, 0, "0167c6697351ff4aec29cdbaabf2fbe346"),
            ),
            (
                "fedcba0750001300000112953ffa34f0b875cd3b6850b974856cef",
                frame(0x07, 0x50, Some(0), 0, "0112953ffa34f0b875cd3b6850b974856c"),
            ),
            ("fedcbac4510003010100ef", frame(0xC4, 0x51, None, 1, "0100")),
            (
                "fedcba04510003000101ef",
                frame(0x04, 0x51, Some(0), 1, "01"),
            ),
            (
                "fedcbac750001202010c69eaea3a760b4c2e2234e9a5e4595cef",
                frame(0xC7, 0x50, None, 2, "010c69eaea3a760b4c2e2234e9a5e4595c"),
            ),
            (
                "fedcba04500013000201a9b389a0be9dcd42d768435f8553c7bfef",
                frame(0x04, 0x50, Some(0), 2, "01a9b389a0be9dcd42d768435f8553c7bf"),
            ),
            ("fedcbac7510003030100ef", frame(0xC7, 0x51, None, 3, "0100")),
            (
                "fedcba04510003000301ef",
                frame(0x04, 0x51, Some(0), 3, "01"),
            ),
        ];
        for (raw, want) in cases {
            assert_eq!(decode_frame(&hex(raw)), Ok(want.clone()), "{raw}");
            assert_eq!(assemble(&want), Ok(hex(raw)), "{raw}");
        }
    }

    // derived-doc: thetriu/OpenXia docs/feature-capture-findings.md:58-63, :83-86, :98 and
    // docs/auth-validation-results.md:242, :282, f2650cf, read 2026-12-05
    #[test]
    fn captured_config_and_report_frames_round_trip() {
        let cases = [
            (
                "fedcbac402000502ffffffffef",
                frame(0xC4, 0x02, None, 2, "ffffffff"),
            ),
            (
                "fedcbac4f3000507000b000cef",
                frame(0xC4, 0xF3, None, 7, "000b000c"),
            ),
            (
                "fedcba04f3000b000704000b000003000c00ef",
                frame(0x04, 0xF3, Some(0), 7, "04000b000003000c00"),
            ),
            (
                "fedcbac7f400050203000706ef",
                frame(0xC7, 0xF4, None, 2, "03000706"),
            ),
            ("fedcba04f200020018ef", frame(0x04, 0xF2, Some(0), 0x18, "")),
            (
                "fedcbac4f300030c0007ef",
                frame(0xC4, 0xF3, None, 0x0C, "0007"),
            ),
            (
                "fedcbac4f200050e03000705ef",
                frame(0xC4, 0xF2, None, 0x0E, "03000705"),
            ),
            (
                "fedcbac4f200051803002f01ef",
                frame(0xC4, 0xF2, None, 0x18, "03002f01"),
            ),
            (
                "fedcbac70e000603040064c664ef",
                frame(0xC7, 0x0E, None, 3, "040064c664"),
            ),
        ];
        for (raw, want) in cases {
            assert_eq!(decode_frame(&hex(raw)), Ok(want.clone()), "{raw}");
            assert_eq!(assemble(&want), Ok(hex(raw)), "{raw}");
        }
    }

    // derived-doc: thetriu/OpenXia docs/auth-validation-results.md:287-288 (a 0x51 response and a
    // 0x02 request arrived in one RFCOMM packet), f2650cf, read 2026-12-05
    #[test]
    fn two_frames_in_one_chunk_and_a_frame_split_byte_by_byte() {
        let mut raw = hex("fedcba04510003000101ef");
        raw.extend(hex("fedcbac402000502ffffffffef"));
        let got = Decoder::new().push(&raw);
        assert_eq!(got.len(), 2);
        let mut d = Decoder::new();
        let mut frames = Vec::new();
        for b in hex("fedcba0750001300000112953ffa34f0b875cd3b6850b974856cef") {
            frames.extend(d.push(&[b]));
        }
        assert!(matches!(frames.as_slice(), [Ok(f)] if f.opcode == 0x50 && f.payload.len() == 17));
    }

    // derived-upstream: redmiBudsSocket.js _extractMessage (:149-177: the length decides, not a scan
    // for EF), c7d169b; the challenge bytes are ours
    #[test]
    fn trailer_byte_inside_payload() {
        let raw = hex("fedcbac750001202010f1f2f3f4f5f6f7f8f9fafbfcfdfefffef");
        let got = Decoder::new().push(&raw);
        assert!(matches!(got.as_slice(), [Ok(f)] if f.seq == 2 && f.payload.len() == 17));
    }

    const INFO: &str = "fedcbac402000502ffffffffef";

    #[test]
    fn missing_trailer_resyncs_and_junk_is_skipped() {
        let mut bad = hex(INFO);
        if let Some(last) = bad.last_mut() {
            *last = 0;
        }
        bad.extend(hex(INFO));
        let got = Decoder::new().push(&bad);
        assert_eq!(got.len(), 2);
        assert_eq!(got.first(), Some(&Err(FrameError::NoTrailer)));
        assert!(matches!(got.get(1), Some(Ok(f)) if f.opcode == 0x02));
        let mut raw = vec![0x00, 0xfe, 0xdc, 0x11];
        raw.extend(hex(INFO));
        let mut d = Decoder::new();
        assert!(matches!(d.push(&raw).as_slice(), [Ok(f)] if f.opcode == 0x02));
        assert_eq!(d.skipped(), 4);
    }

    #[test]
    fn bad_lengths() {
        assert_eq!(
            decode_frame(&hex("fedcbac4020000ef")),
            Err(FrameError::BadLength { len: 0 })
        );
        assert_eq!(
            decode_frame(&hex("fedcba0402000100ef")),
            Err(FrameError::BadLength { len: 1 })
        );
        let mut raw = hex("fedcbac4f3040100");
        assert_eq!(
            Decoder::new().push(&raw),
            vec![Err(FrameError::TooLong { len: 1025 })]
        );
        raw.extend(hex(INFO));
        assert_eq!(Decoder::new().push(&raw).len(), 2);
    }

    #[test]
    fn status_must_match_kind() {
        let mut f = frame(0xC4, 0x02, Some(0), 1, "");
        assert_eq!(assemble(&f), Err(FrameError::StatusMismatch));
        f = frame(0x04, 0x02, None, 1, "");
        assert_eq!(assemble(&f), Err(FrameError::StatusMismatch));
        let mut big = frame(0xC4, 0x02, None, 1, "");
        big.payload = vec![0; 1024];
        assert_eq!(assemble(&big), Err(FrameError::PayloadTooLong));
        big.payload = vec![0; 1023];
        assert!(assemble(&big).is_ok());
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
            let raw = assemble(&f).unwrap_or_default();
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
