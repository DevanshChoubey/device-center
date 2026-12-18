// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (_checksum, _decode, _encode,
// SOM/EOM constants, lines 30-135) and galaxyBudsConfig.js (crc16Tab), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Galaxy Buds frame codec: `SOM ‖ header ‖ id ‖ payload ‖ crc16 (low byte first) ‖ EOM`.
//!
//! The standard header is a 16-bit little-endian word whose low 10 bits are the size (`id`,
//! payload and the two CRC bytes) and whose bit 12 marks a request. The legacy header (original
//! Galaxy Buds) is `[type, size]`. The whole frame is `size + 4` bytes long.

use thiserror::Error;

use super::models::GalaxyCaps;

/// Largest frame in bytes: `size` is at most `0x3FF`, plus SOM, two header bytes and EOM. Our
/// limit, not upstream's.
pub const MAX_FRAME_BYTES: usize = 0x3FF + 4;

/// Start and end markers for the standard framing (`galaxyBudsSocket.js:38-39`).
const SOM_STANDARD: u8 = 0xFD;
const EOM_STANDARD: u8 = 0xDD;
/// Start and end markers for the legacy framing (`galaxyBudsSocket.js:36-37`).
const SOM_LEGACY: u8 = 0xFE;
const EOM_LEGACY: u8 = 0xEE;
/// Mask of the size bits in the standard header (`galaxyBudsSocket.js:94`).
const SIZE_MASK: usize = 0x3FF;
/// Smallest `size`: the id byte and two CRC bytes.
const MIN_SIZE: usize = 3;
/// Bytes of a frame that `size` does not count: SOM, the two header bytes, EOM.
const OVERHEAD: usize = 4;

/// Which header layout a model speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// `FD … DD`, 16-bit little-endian header.
    Standard,
    /// `FE … EE`, `[type, size]` header (original Galaxy Buds).
    Legacy,
}

impl Framing {
    /// The framing for a model's capabilities: legacy iff `legacy_header`.
    pub fn of(caps: &GalaxyCaps) -> Self {
        if caps.legacy_header {
            Framing::Legacy
        } else {
            Framing::Standard
        }
    }

    fn som(self) -> u8 {
        match self {
            Framing::Standard => SOM_STANDARD,
            Framing::Legacy => SOM_LEGACY,
        }
    }

    fn eom(self) -> u8 {
        match self {
            Framing::Standard => EOM_STANDARD,
            Framing::Legacy => EOM_LEGACY,
        }
    }

    /// Largest `size` the header can carry.
    fn max_size(self) -> usize {
        match self {
            Framing::Standard => SIZE_MASK,
            Framing::Legacy => 0xFF,
        }
    }
}

/// One decoded or to-be-encoded Galaxy frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Message id.
    pub id: u8,
    /// Message payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The CRC did not match; the id of the rejected frame is kept for diagnostics.
    #[error("bad CRC on message {id:#04x}")]
    BadCrc {
        /// Message id of the rejected frame.
        id: u8,
    },
    /// The start marker or the end marker is missing, or bytes trail the end marker.
    #[error("missing start or end marker")]
    BadEnd,
    /// The header announces a frame longer than the cap.
    #[error("frame too long (size {size})")]
    TooLong {
        /// The announced `size`.
        size: usize,
    },
    /// The frame is shorter than its header says, or its size is below the minimum of 3.
    #[error("frame too short")]
    TooShort,
    /// The payload does not fit the header's size field.
    #[error("payload too long for the header")]
    PayloadTooLong,
    /// The frame's id is a command this app must never send (see [`super::guard`]).
    #[error("message {id:#04x} ({name}) must never be sent")]
    NeverSent {
        /// The id.
        id: u8,
        /// Its name in `GalaxyBudsClient`.
        name: &'static str,
    },
}

fn crc_step(crc: u16, byte: u8) -> u16 {
    let mut crc = crc ^ (u16::from(byte) << 8);
    for _ in 0..8 {
        crc = if crc & 0x8000 != 0 {
            (crc << 1) ^ 0x1021
        } else {
            crc << 1
        };
    }
    crc
}

/// CRC-16/XMODEM (poly `0x1021`, init 0, MSB first, no reflection, no xorout).
///
/// The frame CRC is this over `id ‖ payload` (`galaxyBudsSocket.js:54-60`).
pub fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, &b| crc_step(crc, b))
}

/// Encodes one frame for sending.
///
/// # Errors
/// [`FrameError::PayloadTooLong`] when `1 + payload + 2` exceeds the header's size field;
/// [`FrameError::NeverSent`] when the id is a command this app must never send.
pub fn encode(framing: Framing, frame: &Frame) -> Result<Vec<u8>, FrameError> {
    if let Some(name) = super::guard::never_sent(frame.id) {
        return Err(FrameError::NeverSent { id: frame.id, name });
    }
    let mut body = Vec::with_capacity(frame.payload.len().saturating_add(1));
    body.push(frame.id);
    body.extend_from_slice(&frame.payload);
    // The id byte and the two CRC bytes count towards `size`.
    let size = body.len().saturating_add(2);
    if size > framing.max_size() {
        return Err(FrameError::PayloadTooLong);
    }
    let [size_lo, size_hi] = u16::try_from(size)
        .map_err(|_| FrameError::PayloadTooLong)?
        .to_le_bytes();
    let mut out = Vec::with_capacity(size.saturating_add(OVERHEAD));
    out.push(framing.som());
    match framing {
        Framing::Standard => out.extend_from_slice(&[size_lo, size_hi]),
        // Upstream sends the "request" message type, 0, here.
        Framing::Legacy => out.extend_from_slice(&[0x00, size_lo]),
    }
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc16(&body).to_le_bytes());
    out.push(framing.eom());
    Ok(out)
}

/// The `size` field of a header, once the first three bytes are in `buf`.
fn header_size(framing: Framing, buf: &[u8]) -> Option<usize> {
    match (framing, buf) {
        (Framing::Standard, [_, lo, hi, ..]) => {
            Some((usize::from(*hi) << 8 | usize::from(*lo)) & SIZE_MASK)
        }
        (Framing::Legacy, [_, _, size, ..]) => Some(usize::from(*size)),
        // Fewer than three bytes: the header is incomplete. Both framings are named so a third
        // one cannot compile unhandled.
        (Framing::Standard | Framing::Legacy, _) => None,
    }
}

/// Length of the whole frame at the start of `buf`, which must begin at a start marker.
///
/// Returns `Ok(None)` while the header is incomplete.
///
/// # Errors
/// [`FrameError::BadEnd`] if `buf` does not start with the start marker,
/// [`FrameError::TooShort`] if the size is below 3. [`FrameError::TooLong`] cannot occur with
/// the current header widths (the largest size gives exactly [`MAX_FRAME_BYTES`]); it is kept as a
/// cap, so callers need no handling beyond reporting it.
pub fn frame_len(framing: Framing, buf: &[u8]) -> Result<Option<usize>, FrameError> {
    match buf.first() {
        None => return Ok(None),
        Some(&b) if b != framing.som() => return Err(FrameError::BadEnd),
        Some(_) => {}
    }
    let Some(size) = header_size(framing, buf) else {
        return Ok(None);
    };
    if size < MIN_SIZE {
        return Err(FrameError::TooShort);
    }
    let total = size.saturating_add(OVERHEAD);
    if total > MAX_FRAME_BYTES {
        return Err(FrameError::TooLong { size });
    }
    Ok(Some(total))
}

/// Decodes exactly one frame, start marker to end marker.
///
/// # Errors
/// [`FrameError::TooShort`] if `raw` is shorter than its header says, [`FrameError::BadEnd`] if a
/// marker is wrong or bytes trail the frame, [`FrameError::BadCrc`] on a CRC mismatch.
pub fn decode_frame(framing: Framing, raw: &[u8]) -> Result<Frame, FrameError> {
    let Some(total) = frame_len(framing, raw)? else {
        return Err(FrameError::TooShort);
    };
    if raw.len() < total {
        return Err(FrameError::TooShort);
    }
    if raw.len() > total || raw.last() != Some(&framing.eom()) {
        return Err(FrameError::BadEnd);
    }
    // `total >= 7` and `raw.len() == total`, so the pattern always matches.
    let [_som, _h0, _h1, inner @ .., crc_lo, crc_hi, _eom] = raw else {
        return Err(FrameError::TooShort);
    };
    let [id, payload @ ..] = inner else {
        return Err(FrameError::TooShort);
    };
    if crc16(inner) != u16::from_le_bytes([*crc_lo, *crc_hi]) {
        return Err(FrameError::BadCrc { id: *id });
    }
    Ok(Frame {
        id: *id,
        payload: payload.to_vec(),
    })
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
#[derive(Debug, Clone)]
pub struct Decoder {
    framing: Framing,
    pending: Vec<u8>,
    skipped: u64,
}

impl Decoder {
    /// Creates an empty decoder for one framing.
    pub fn new(framing: Framing) -> Self {
        Self {
            framing,
            pending: Vec::new(),
            skipped: 0,
        }
    }

    /// Bytes discarded so far because they came before a start marker.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// Feeds received bytes and returns every frame (or frame error) completed by them.
    ///
    /// Bytes before a start marker are skipped and counted. After a bad frame the decoder resyncs
    /// to the next start marker after that frame's own start marker. An unfinished frame is kept
    /// for the next call.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        let som = self.framing.som();
        loop {
            let start = self.pending.iter().position(|&b| b == som);
            let drop_n = start.unwrap_or(self.pending.len());
            self.skipped = self
                .skipped
                .saturating_add(u64::try_from(drop_n).unwrap_or(u64::MAX));
            self.pending.drain(..drop_n);
            if self.pending.is_empty() {
                break;
            }
            match frame_len(self.framing, &self.pending) {
                Ok(None) => break,
                Ok(Some(total)) => {
                    let Some(raw) = self.pending.get(..total) else {
                        break;
                    };
                    match decode_frame(self.framing, raw) {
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

    fn frame(id: u8, payload: &[u8]) -> Frame {
        Frame {
            id,
            payload: payload.to_vec(),
        }
    }

    // The wire guard in production: a frame carrying a command we must never send cannot be
    // encoded, however it was built (provenance of the list: see `guard.rs`).
    #[test]
    fn encode_refuses_every_never_sent_id() {
        for (id, name) in crate::galaxy::guard::NEVER_SENT_IDS {
            for framing in [Framing::Standard, Framing::Legacy] {
                // Two upstream names share some one-byte ids; any of them names the refusal.
                assert!(
                    matches!(
                        encode(framing, &frame(*id, &[0])),
                        Err(FrameError::NeverSent { id: got, .. }) if got == *id
                    ),
                    "{name} ({id:#04x})"
                );
            }
        }
    }

    #[test]
    fn encode_still_encodes_the_ids_we_send() {
        for sent in crate::galaxy::guard::SENT_IDS {
            assert!(
                encode(Framing::Standard, &frame(sent.id, &[0])).is_ok(),
                "{} ({:#04x})",
                sent.budslink,
                sent.id
            );
        }
        for other in crate::galaxy::guard::OTHER_SENT_IDS {
            assert!(
                encode(Framing::Standard, &frame(other.id, &[])).is_ok(),
                "{} ({:#04x})",
                other.name,
                other.id
            );
        }
    }

    // our rule L1 (no payload bytes in logs): the session logs these errors with `%`, so their
    // text is pinned. It names an id, a size or a fixed phrase, never payload bytes.
    #[test]
    fn frame_errors_display_no_payload() {
        assert_eq!(
            FrameError::BadCrc { id: 0x60 }.to_string(),
            "bad CRC on message 0x60"
        );
        assert_eq!(
            FrameError::BadEnd.to_string(),
            "missing start or end marker"
        );
        assert_eq!(
            FrameError::TooLong { size: 5000 }.to_string(),
            "frame too long (size 5000)"
        );
        assert_eq!(FrameError::TooShort.to_string(), "frame too short");
        assert_eq!(
            FrameError::PayloadTooLong.to_string(),
            "payload too long for the header"
        );
    }

    // derived-doc: https://reveng.sourceforge.io/crc-catalogue/16.htm#crc.cat.crc-16-xmodem, 2026-11-30
    #[test]
    fn crc_check_value() {
        assert_eq!(crc16(b"123456789"), 0x31C3);
    }

    // derived-upstream: galaxyBudsConfig.js:49-76 crc16Tab entries 0..8, c7d169b
    #[test]
    fn crc_matches_upstream_table() {
        let table = [
            0x0000u16, 0x1021, 0x2042, 0x3063, 0x4084, 0x50A5, 0x60C6, 0x70E7,
        ];
        for (i, want) in table.iter().enumerate() {
            assert_eq!(crc16(&[u8::try_from(i).unwrap()]), *want, "entry {i}");
        }
    }

    // derived-upstream: galaxyBudsSocket.js _encode/_checksum (:54-60, :118-135), c7d169b, computed by hand from the algorithm (independent script).
    // The legacy row is NOT what upstream sends: it follows plan call 3 and upstream's _isLegacy branch (:122-123), which is dead code at c7d169b (`_isLegacy` is never assigned). Not sent by us on hardware yet; the earbuds' reply in this header form is observed (PairFree data/samsung/test_vectors.json SM-R170, 46e760b; see messages/layouts/tests/recorded.rs).
    #[test]
    fn encodes_reference_frames() {
        let cases: [(Framing, Frame, &[u8]); 6] = [
            (
                Framing::Standard,
                frame(0x61, &[]),
                &[0xfd, 0x03, 0x00, 0x61, 0x87, 0x7c, 0xdd],
            ),
            (
                Framing::Standard,
                frame(0x88, &[0x01, 0x01, 0x22]),
                &[0xfd, 0x06, 0x00, 0x88, 0x01, 0x01, 0x22, 0xda, 0x58, 0xdd],
            ),
            (
                Framing::Standard,
                frame(0x78, &[0x02]),
                &[0xfd, 0x04, 0x00, 0x78, 0x02, 0xb2, 0xa1, 0xdd],
            ),
            (
                Framing::Standard,
                frame(0x92, &[0x03, 0x01]),
                &[0xfd, 0x05, 0x00, 0x92, 0x03, 0x01, 0x2b, 0x53, 0xdd],
            ),
            (
                Framing::Standard,
                frame(0x82, &[0x01, 0x02, 0x01, 0x03]),
                &[
                    0xfd, 0x07, 0x00, 0x82, 0x01, 0x02, 0x01, 0x03, 0xd5, 0x7d, 0xdd,
                ],
            ),
            (
                Framing::Legacy,
                frame(0x61, &[]),
                &[0xfe, 0x00, 0x03, 0x61, 0x87, 0x7c, 0xee],
            ),
        ];
        for (framing, f, want) in cases {
            assert_eq!(encode(framing, &f).as_deref(), Ok(want), "{f:?}");
        }
    }

    // derived-upstream: galaxyBudsSocket.js _decode :70-116, c7d169b, computed by hand from the algorithm (independent script)
    const STATUS: [u8; 15] = [
        0xfd, 0x0b, 0x00, 0x60, 0x00, 0x47, 0x41, 0x00, 0x00, 0x11, 0x28, 0x00, 0x21, 0xe8, 0xdd,
    ];
    const STATUS_PAYLOAD: [u8; 8] = [0x00, 0x47, 0x41, 0x00, 0x00, 0x11, 0x28, 0x00];
    const PING: [u8; 7] = [0xfd, 0x03, 0x00, 0x61, 0x87, 0x7c, 0xdd];

    #[test]
    fn decodes_status_push() {
        assert_eq!(
            decode_frame(Framing::Standard, &STATUS),
            Ok(frame(0x60, &STATUS_PAYLOAD))
        );
    }

    // derived-upstream: galaxyBudsSocket.js _decode :92-94 (type from bit 0x1000, size = header & 0x3FF), c7d169b
    #[test]
    fn header_flag_bits_do_not_change_length() {
        let mut raw = STATUS;
        raw[2] = 0x10;
        assert_eq!(
            decode_frame(Framing::Standard, &raw),
            Ok(frame(0x60, &STATUS_PAYLOAD))
        );
    }

    // Legacy header `[type, size]` follows plan call 3 and upstream's _decode _isLegacy branch (:88-90), dead code at c7d169b (`_isLegacy` is never assigned); a recorded reply decodes with it (PairFree test vector SM-R170, 46e760b; messages/layouts/tests/recorded.rs).
    #[test]
    fn legacy_decodes_with_size_in_second_header_byte() {
        let raw = [0xfe, 0x00, 0x03, 0x61, 0x87, 0x7c, 0xee];
        assert_eq!(decode_frame(Framing::Legacy, &raw), Ok(frame(0x61, &[])));
        // A standard decoder does not accept legacy markers.
        assert_eq!(
            decode_frame(Framing::Standard, &raw),
            Err(FrameError::BadEnd)
        );
    }

    #[test]
    fn framing_follows_the_legacy_header_cap() {
        use super::super::models::GALAXY_MODELS;
        for m in &GALAXY_MODELS {
            let want = if m.caps.legacy_header {
                Framing::Legacy
            } else {
                Framing::Standard
            };
            assert_eq!(Framing::of(&m.caps), want, "{}", m.name);
        }
        assert!(
            GALAXY_MODELS
                .iter()
                .any(|m| Framing::of(&m.caps) == Framing::Legacy)
        );
    }

    #[test]
    fn bad_crc_is_an_error_then_resyncs() {
        let mut bad = STATUS;
        bad[12] ^= 0xFF;
        let mut input = bad.to_vec();
        input.extend_from_slice(&PING);
        let out = Decoder::new(Framing::Standard).push(&input);
        assert_eq!(
            out,
            vec![Err(FrameError::BadCrc { id: 0x60 }), Ok(frame(0x61, &[]))]
        );
    }

    #[test]
    fn missing_eom_is_an_error_then_resyncs() {
        let mut bad = STATUS;
        bad[14] = 0x00;
        let mut input = bad.to_vec();
        input.extend_from_slice(&PING);
        let out = Decoder::new(Framing::Standard).push(&input);
        assert_eq!(out, vec![Err(FrameError::BadEnd), Ok(frame(0x61, &[]))]);
    }

    // Brief decoder rules (size = header & 0x3FF, total = size + 4; upstream :94-98); size < 3 is our deviation (upstream clamps the payload to empty).
    #[test]
    fn size_below_minimum_is_too_short() {
        assert_eq!(
            frame_len(Framing::Standard, &[0xfd, 0x02, 0x00]),
            Err(FrameError::TooShort)
        );
        assert_eq!(frame_len(Framing::Standard, &[0xfd, 0x05]), Ok(None));
        assert_eq!(
            frame_len(Framing::Standard, &[0xfd, 0xff, 0x03]),
            Ok(Some(0x3FF + 4))
        );
    }

    #[test]
    fn oversize_payload_is_rejected_by_encode() {
        let big = frame(0x01, &vec![0; 0x3FD]);
        assert_eq!(
            encode(Framing::Standard, &big),
            Err(FrameError::PayloadTooLong)
        );
        let big = frame(0x01, &[0; 253]);
        assert_eq!(
            encode(Framing::Legacy, &big),
            Err(FrameError::PayloadTooLong)
        );
    }

    // derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :526-690 (Pro branch), _encode, c7d169b, computed by hand from the algorithm (independent script); values fictional
    #[test]
    fn split_across_pushes() {
        let raw: [u8; 44] = [
            0xfd, 0x28, 0x00, 0x61, 0x09, 0x00, 0x48, 0x41, 0x01, 0x00, 0x12, 0x28, 0x00, 0x03,
            0x00, 0x21, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x56, 0x00, 0x02,
            0x01, 0x00, 0x01, 0x01, 0x00, 0x10, 0x00, 0x01, 0x00, 0x01, 0x32, 0x02, 0x00, 0x47,
            0x30, 0xdd,
        ];
        let mut d = Decoder::new(Framing::Standard);
        let mut got = Vec::new();
        for b in raw {
            got.extend(d.push(&[b]));
        }
        assert_eq!(got.len(), 1);
        let f = got.remove(0).unwrap();
        assert_eq!(f.id, 0x61);
        assert_eq!(f.payload, raw[4..raw.len() - 3]);
    }

    #[test]
    fn garbage_before_som_is_skipped() {
        let mut input = vec![0x00, 0x11, 0xdd, 0xfe];
        input.extend_from_slice(&PING);
        let mut d = Decoder::new(Framing::Standard);
        // 0xfe is the legacy marker, so it is garbage to a standard decoder.
        assert_eq!(d.push(&input), vec![Ok(frame(0x61, &[]))]);
        assert_eq!(d.skipped(), 4);
    }

    proptest! {
        #[test]
        fn round_trip(
            // Ids that are never sent are refused by `encode` (own test above); the framing
            // round trip covers every other id.
            id in any::<u8>().prop_filter("sendable id", |i| crate::galaxy::guard::never_sent(*i).is_none()),
            payload in proptest::collection::vec(any::<u8>(), 0..=0x3FC),
            legacy in any::<bool>(),
        ) {
            let framing = if legacy { Framing::Legacy } else { Framing::Standard };
            let f = Frame { id, payload };
            match encode(framing, &f) {
                Ok(raw) => {
                    prop_assert_eq!(decode_frame(framing, &raw), Ok(f.clone()));
                    prop_assert_eq!(Decoder::new(framing).push(&raw), vec![Ok(f)]);
                }
                Err(e) => {
                    prop_assert_eq!(e, FrameError::PayloadTooLong);
                    prop_assert!(legacy && f.payload.len() > 252);
                }
            }
        }

        #[test]
        fn never_panics(
            bytes in proptest::collection::vec(any::<u8>(), 0..2048),
            legacy in any::<bool>(),
            split in 1usize..64,
        ) {
            let framing = if legacy { Framing::Legacy } else { Framing::Standard };
            let mut d = Decoder::new(framing);
            for chunk in bytes.chunks(split) {
                let _ = d.push(chunk);
            }
            let _ = decode_frame(framing, &bytes);
            let _ = frame_len(framing, &bytes);
        }
    }
}
