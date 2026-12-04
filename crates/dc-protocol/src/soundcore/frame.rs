// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreConfig.js (DIRECTION_* :17-18, HEADER_LEN :19,
// checksum :73-75, buildPacket :77-86) and soundcoreSocket.js (processData :81-118), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Soundcore frame codec: `direction header (5) ‖ command (2) ‖ length (u16, little endian) ‖
//! body ‖ checksum`.
//!
//! The length counts the whole frame: the nine header bytes, the body and the checksum. The
//! checksum is the sum of every other byte of the frame, modulo 256. Frames to the device start
//! `08 ee 00 00 00`, frames from it `09 ff 00 00 01`.

use thiserror::Error;

use super::guard::{self, Refusal};

/// Bytes before the body: direction header, command and length.
const HEADER_LEN: usize = 9;
/// Smallest frame: the header and the checksum.
const MIN_FRAME: usize = HEADER_LEN + 1;

/// The largest frame we accept or build, in bytes. Our limit, not upstream's: the length field is
/// a `u16`, and the largest frame upstream builds is 103 bytes.
pub const MAX_FRAME_BYTES: usize = 1024;

/// Which way a frame travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From us to the device (`08 ee 00 00 00`).
    HostToDevice,
    /// From the device to us (`09 ff 00 00 01`).
    DeviceToHost,
}

impl Direction {
    /// The five direction bytes (`DIRECTION_HOST_TO_DEVICE` and `DIRECTION_DEVICE_TO_HOST`,
    /// `soundcoreConfig.js:17-18`).
    pub(crate) fn header(self) -> [u8; 5] {
        match self {
            Direction::HostToDevice => [0x08, 0xEE, 0x00, 0x00, 0x00],
            Direction::DeviceToHost => [0x09, 0xFF, 0x00, 0x00, 0x01],
        }
    }

    /// The first byte of a frame in this direction.
    fn start(self) -> u8 {
        match self {
            Direction::HostToDevice => 0x08,
            Direction::DeviceToHost => 0x09,
        }
    }
}

/// One decoded or to-be-encoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The command: `frame[5] << 8 | frame[6]` (`soundcoreSocket.js:113`).
    pub command: u16,
    /// The body between the length and the checksum.
    pub body: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The checksum did not match; the command of the rejected frame is kept for diagnostics.
    #[error("bad checksum on command {command:#06x}")]
    BadChecksum {
        /// The command of the rejected frame.
        command: u16,
    },
    /// The direction bytes are wrong.
    #[error("bad frame header")]
    BadHeader,
    /// The length is below the 10 bytes of an empty frame, or the buffer is shorter than its
    /// length says.
    #[error("frame too short ({len} bytes)")]
    TooShort {
        /// The announced length, or the buffer's length.
        len: usize,
    },
    /// The length is above [`MAX_FRAME_BYTES`], or bytes trail the frame.
    #[error("frame too long ({len} bytes)")]
    TooLong {
        /// The announced length, or the buffer's length.
        len: usize,
    },
    /// The body does not fit in a frame of at most [`MAX_FRAME_BYTES`].
    #[error("body too long for a frame")]
    BodyTooLong,
    /// The wire guard refused the command.
    #[error(transparent)]
    Refused(#[from] Refusal),
}

/// The checksum of `bytes`: their sum modulo 256 (`soundcoreConfig.js:73-75`).
#[must_use]
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

/// Encodes one frame for sending. A frame to the earbuds must be one this app sends
/// ([`super::guard`]).
///
/// # Errors
/// [`FrameError::Refused`] when the guard refuses the command, and [`FrameError::BodyTooLong`]
/// when the frame would be longer than [`MAX_FRAME_BYTES`].
pub fn encode(dir: Direction, frame: &Frame) -> Result<Vec<u8>, FrameError> {
    match dir {
        Direction::HostToDevice => guard::check(frame.command)?,
        Direction::DeviceToHost => {}
    }
    assemble(dir, frame)
}

/// The bytes of a frame, whatever its command. Never for sending: the scrubber rebuilds recorded
/// frames with it, and a recording can hold commands this app does not send.
///
/// # Errors
/// [`FrameError::BodyTooLong`] when the frame would be longer than [`MAX_FRAME_BYTES`].
pub(super) fn assemble(dir: Direction, frame: &Frame) -> Result<Vec<u8>, FrameError> {
    let total = frame.body.len().saturating_add(MIN_FRAME);
    if total > MAX_FRAME_BYTES {
        return Err(FrameError::BodyTooLong);
    }
    let [len_lo, len_hi] = u16::try_from(total)
        .map_err(|_| FrameError::BodyTooLong)?
        .to_le_bytes();
    let [cmd_hi, cmd_lo] = frame.command.to_be_bytes();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&dir.header());
    out.extend_from_slice(&[cmd_hi, cmd_lo, len_lo, len_hi]);
    out.extend_from_slice(&frame.body);
    out.push(checksum(&out));
    Ok(out)
}

/// Length of the whole frame at the start of `buf`, which must begin at a start byte.
///
/// Returns `Ok(None)` while the header and the length are incomplete.
///
/// # Errors
/// [`FrameError::BadHeader`] if the bytes present do not match the direction header,
/// [`FrameError::TooShort`] if the length is below 10, [`FrameError::TooLong`] if it is above
/// [`MAX_FRAME_BYTES`].
pub fn frame_len(dir: Direction, buf: &[u8]) -> Result<Option<usize>, FrameError> {
    let header = dir.header();
    if !buf.iter().zip(header.iter()).all(|(a, b)| a == b) {
        return Err(FrameError::BadHeader);
    }
    let [_, _, _, _, _, _, _, lo, hi, ..] = buf else {
        return Ok(None);
    };
    let len = usize::from(u16::from_le_bytes([*lo, *hi]));
    if len < MIN_FRAME {
        return Err(FrameError::TooShort { len });
    }
    if len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLong { len });
    }
    Ok(Some(len))
}

/// Decodes exactly one frame, direction header to checksum.
///
/// # Errors
/// [`FrameError::TooShort`] if `raw` is shorter than its length says, [`FrameError::TooLong`] if
/// bytes trail the frame, [`FrameError::BadHeader`] and [`FrameError::BadChecksum`] as named.
pub fn decode_frame(dir: Direction, raw: &[u8]) -> Result<Frame, FrameError> {
    let Some(total) = frame_len(dir, raw)? else {
        return Err(FrameError::TooShort { len: raw.len() });
    };
    if raw.len() < total {
        return Err(FrameError::TooShort { len: raw.len() });
    }
    if raw.len() > total {
        return Err(FrameError::TooLong { len: raw.len() });
    }
    // `total >= 10` and `raw.len() == total`, so the pattern always matches.
    let [_, _, _, _, _, cmd_hi, cmd_lo, _, _, body @ .., sum] = raw else {
        return Err(FrameError::TooShort { len: raw.len() });
    };
    let command = u16::from_be_bytes([*cmd_hi, *cmd_lo]);
    let covered = raw.get(..total.saturating_sub(1)).unwrap_or_default();
    if checksum(covered) != *sum {
        return Err(FrameError::BadChecksum { command });
    }
    Ok(Frame {
        command,
        body: body.to_vec(),
    })
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
#[derive(Debug, Clone)]
pub struct Decoder {
    dir: Direction,
    pending: Vec<u8>,
    skipped: u64,
}

impl Decoder {
    /// Creates an empty decoder for frames travelling in `dir`.
    pub fn new(dir: Direction) -> Self {
        Self {
            dir,
            pending: Vec::new(),
            skipped: 0,
        }
    }

    /// Bytes discarded so far because they were not the start of a frame.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    fn skip(&mut self, n: usize) {
        self.skipped = self
            .skipped
            .saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
        self.pending.drain(..n.min(self.pending.len()));
    }

    /// Feeds received bytes and returns every frame (or frame error) completed by them.
    ///
    /// Bytes before a start byte, and a start byte whose header does not match, are skipped and
    /// counted (upstream drops them silently). A length below 10 or above the cap, and a bad
    /// checksum, are errors; decoding then resyncs at the next start byte after the bad frame's
    /// own start (upstream drops the bad frame's whole length). An unfinished frame is kept for
    /// the next call.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        let start = self.dir.start();
        loop {
            let ahead = self
                .pending
                .iter()
                .position(|&b| b == start)
                .unwrap_or(self.pending.len());
            self.skip(ahead);
            if self.pending.is_empty() {
                break;
            }
            match frame_len(self.dir, &self.pending) {
                Ok(None) => break,
                Ok(Some(total)) => {
                    let Some(raw) = self.pending.get(..total) else {
                        break;
                    };
                    match decode_frame(self.dir, raw) {
                        Ok(frame) => {
                            out.push(Ok(frame));
                            self.pending.drain(..total);
                        }
                        Err(error) => {
                            out.push(Err(error));
                            self.pending.drain(..1);
                        }
                    }
                }
                Err(FrameError::BadHeader) => self.skip(1),
                Err(error) => {
                    out.push(Err(error));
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

    fn out(command: u16, body: &[u8]) -> Frame {
        Frame {
            command,
            body: body.to_vec(),
        }
    }

    fn hex(text: &str) -> Vec<u8> {
        text.split_whitespace()
            .map(|h| u8::from_str_radix(h, 16).unwrap())
            .collect()
    }

    const LDAC_REPLY: &str = "09 ff 00 00 01 01 7f 0b 00 00 94";
    /// The fictional Liberty 4 NC state frame (plan Task 4 fixture).
    const STATE: &str = "09 ff 00 00 01 01 01 a9 00 00 00 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d4";

    // our rule L1: the session logs these errors with `%`, so their text is pinned. It names a
    // command or a length, never body bytes.
    #[test]
    fn frame_errors_display_no_body() {
        assert_eq!(
            FrameError::BadChecksum { command: 0x017f }.to_string(),
            "bad checksum on command 0x017f"
        );
        assert_eq!(FrameError::BadHeader.to_string(), "bad frame header");
        assert_eq!(
            FrameError::TooShort { len: 5 }.to_string(),
            "frame too short (5 bytes)"
        );
        assert_eq!(
            FrameError::TooLong { len: 1025 }.to_string(),
            "frame too long (1025 bytes)"
        );
        assert_eq!(
            FrameError::BodyTooLong.to_string(),
            "body too long for a frame"
        );
    }

    // derived-upstream: soundcoreConfig.js buildPacket/checksum :73-86, c7d169b, produced by
    // upstream's buildPacket under node (check script, outside the repo).
    #[test]
    fn encodes_reference_frames() {
        let cases: [(u16, &[u8], &str); 4] = [
            (0x0101, &[], "08 ee 00 00 00 01 01 0a 00 02"),
            (0x017f, &[], "08 ee 00 00 00 01 7f 0a 00 80"),
            (0x0b01, &[], "08 ee 00 00 00 0b 01 0a 00 0c"),
            (0x0186, &[0x01, 0x03], "08 ee 00 00 00 01 86 0c 00 01 03 8d"),
        ];
        for (command, body, want) in cases {
            assert_eq!(
                encode(Direction::HostToDevice, &out(command, body)),
                Ok(hex(want)),
                "{command:#06x}"
            );
        }
    }

    // derived-upstream: soundcoreSocket.js processData :81-118 (command `frame[5] << 8 | frame[6]`
    // at :113, body `frame.slice(HEADER_LEN, -1)`), c7d169b; the frame is upstream's buildPacket
    // layout with the device header (check script).
    #[test]
    fn decodes_ldac_reply() {
        assert_eq!(
            decode_frame(Direction::DeviceToHost, &hex(LDAC_REPLY)),
            Ok(out(0x017f, &[0x00]))
        );
    }

    #[test]
    fn decodes_state_frame() {
        let frame = decode_frame(Direction::DeviceToHost, &hex(STATE)).unwrap();
        assert_eq!(frame.command, 0x0101);
        assert_eq!(frame.body.len(), 159);
    }

    // derived-upstream: soundcoreSocket.js :107-110 logs a bad checksum and goes on; resyncing at
    // the next start byte instead of dropping `length` bytes is our deviation (plan call 5).
    #[test]
    fn bad_checksum_is_an_error_then_resyncs() {
        let mut bad = hex(LDAC_REPLY);
        if let Some(last) = bad.last_mut() {
            *last = 0x95;
        }
        bad.extend(hex(LDAC_REPLY));
        let mut decoder = Decoder::new(Direction::DeviceToHost);
        assert_eq!(
            decoder.push(&bad),
            vec![
                Err(FrameError::BadChecksum { command: 0x017f }),
                Ok(out(0x017f, &[0x00])),
            ]
        );
    }

    // derived-upstream: soundcoreSocket.js :99 (`length < HEADER_LEN + 1` skips a byte), c7d169b.
    #[test]
    fn length_below_header_is_too_short() {
        let mut decoder = Decoder::new(Direction::DeviceToHost);
        let got = decoder.push(&hex("09 ff 00 00 01 01 7f 05 00 00 00 00"));
        assert_eq!(got.first(), Some(&Err(FrameError::TooShort { len: 5 })));
    }

    // Our cap (plan call 5): length 0x0401 is 1025.
    #[test]
    fn length_over_cap_is_too_long() {
        let mut decoder = Decoder::new(Direction::DeviceToHost);
        let got = decoder.push(&hex("09 ff 00 00 01 01 7f 01 04 00"));
        assert_eq!(got, vec![Err(FrameError::TooLong { len: 1025 })]);
    }

    #[test]
    fn split_across_pushes() {
        let mut decoder = Decoder::new(Direction::DeviceToHost);
        let mut frames = Vec::new();
        for byte in hex(STATE) {
            frames.extend(decoder.push(&[byte]));
        }
        assert_eq!(frames.len(), 1);
        assert!(matches!(frames.first(), Some(Ok(f)) if f.body.len() == 159));
    }

    // derived-upstream: soundcoreSocket.js :85-97 (bytes before the first 09 are dropped; a header
    // mismatch shifts one byte), c7d169b.
    #[test]
    fn garbage_before_header_is_skipped() {
        let mut bytes = vec![0x00, 0x09];
        bytes.extend(hex(LDAC_REPLY));
        let mut decoder = Decoder::new(Direction::DeviceToHost);
        assert_eq!(decoder.push(&bytes), vec![Ok(out(0x017f, &[0x00]))]);
        assert_eq!(decoder.skipped(), 2);
    }

    #[test]
    fn host_frames_decode_with_their_own_header() {
        let bytes = encode(Direction::HostToDevice, &out(0x0101, &[])).unwrap();
        assert_eq!(
            decode_frame(Direction::DeviceToHost, &bytes),
            Err(FrameError::BadHeader)
        );
        assert_eq!(
            decode_frame(Direction::HostToDevice, &bytes),
            Ok(out(0x0101, &[]))
        );
    }

    #[test]
    fn trailing_bytes_are_refused() {
        let mut bytes = hex(LDAC_REPLY);
        bytes.push(0);
        assert_eq!(
            decode_frame(Direction::DeviceToHost, &bytes),
            Err(FrameError::TooLong { len: 12 })
        );
    }

    #[test]
    fn a_body_that_cannot_fit_is_refused() {
        let body = vec![0u8; MAX_FRAME_BYTES];
        assert_eq!(
            encode(Direction::HostToDevice, &out(0x0101, &body)),
            Err(FrameError::BodyTooLong)
        );
    }

    proptest! {
        #[test]
        fn round_trip(
            command in any::<u16>(),
            body in proptest::collection::vec(any::<u8>(), 0..=(MAX_FRAME_BYTES - MIN_FRAME)),
            to_device in any::<bool>(),
        ) {
            let dir = if to_device { Direction::HostToDevice } else { Direction::DeviceToHost };
            let frame = Frame { command, body };
            let bytes = assemble(dir, &frame).unwrap();
            prop_assert_eq!(decode_frame(dir, &bytes), Ok(frame.clone()));
            let mut decoder = Decoder::new(dir);
            prop_assert_eq!(decoder.push(&bytes), vec![Ok(frame)]);
        }

        #[test]
        fn never_panics(
            bytes in proptest::collection::vec(any::<u8>(), 0..2048),
            split in 1usize..64,
        ) {
            for dir in [Direction::HostToDevice, Direction::DeviceToHost] {
                let mut decoder = Decoder::new(dir);
                for chunk in bytes.chunks(split) {
                    let _ = decoder.push(chunk);
                }
                let _ = decode_frame(dir, &bytes);
                let _ = frame_len(dir, &bytes);
            }
        }
    }
}
