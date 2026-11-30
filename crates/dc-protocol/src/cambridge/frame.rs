// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js (`_buildFrame` :65-72, `processData` :100-141) and cambridgeBuds/cambridgeBudsConfig.js (:8-21), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! GAIA frame codec: `FF ‖ version ‖ flags ‖ length ‖ vendor (2) ‖ command (2) ‖ payload`.
//!
//! With the 16-bit length flag (`0x02`) the length is two bytes and vendor and command follow
//! them. With the checksum flag (`0x01`) one trailing byte follows the payload. Upstream skips
//! that byte without verifying it and states no algorithm, so such a frame is a typed error here
//! and is never applied (rule A8, plan call 3).

use thiserror::Error;

/// The start-of-frame byte (`GAIA_SOF`).
const SOF: u8 = 0xFF;
/// Flag bit: one checksum byte follows the payload (`GAIA_FLAG_CHECKSUM`).
const FLAG_CHECKSUM: u8 = 0x01;
/// Flag bit: the length is 16 bits (`GAIA_FLAG_LENGTH_16`).
const FLAG_LENGTH_16: u8 = 0x02;
/// Header length with an 8-bit length (`GAIA_HEADER_LEN`).
const HEADER_LEN: usize = 8;

/// The GAIA version byte (`GAIA_VERSION_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// Legacy framing (0x01), used for the CSR hello.
    Legacy,
    /// Version 3 (0x03).
    V3,
    /// Version 4 (0x04).
    V4,
    /// Another version byte.
    Unknown(u8),
}

impl Version {
    /// The version for a wire byte.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0x01 => Self::Legacy,
            0x03 => Self::V3,
            0x04 => Self::V4,
            other => Self::Unknown(other),
        }
    }

    /// The wire byte.
    pub fn raw(self) -> u8 {
        match self {
            Self::Legacy => 0x01,
            Self::V3 => 0x03,
            Self::V4 => 0x04,
            Self::Unknown(raw) => raw,
        }
    }
}

/// A GAIA vendor id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vendor(pub u16);

impl Vendor {
    /// CSR (`Vendor.CSR`).
    pub const CSR: Vendor = Vendor(0x000A);
    /// Qualcomm (`Vendor.QUALCOMM`).
    pub const QUALCOMM: Vendor = Vendor(0x001D);
    /// Cambridge Audio (`Vendor.CAMBRIDGE`).
    pub const CAMBRIDGE: Vendor = Vendor(0x0B9E);
}

/// One GAIA frame, sent or received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The version byte.
    pub version: Version,
    /// The vendor.
    pub vendor: Vendor,
    /// The command id (requests, replies and notifications share the space).
    pub command: u16,
    /// The payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The frame carries the checksum flag; the algorithm is not documented, so it is not
    /// applied (plan call 3). Vendor and command are kept for diagnostics only.
    #[error("frame {vendor:#06x}/{command:#06x} carries a checksum that is not verified")]
    ChecksumNotVerified {
        /// The vendor of the rejected frame.
        vendor: u16,
        /// The command of the rejected frame.
        command: u16,
    },
    /// The payload does not fit the one-byte length of a request.
    #[error("payload too long for a request")]
    PayloadTooLong,
}

/// Encodes one request frame: `[FF, version, 00, len, vendor, command, payload…]`.
///
/// # Errors
/// [`FrameError::PayloadTooLong`] when the payload is over 255 bytes.
pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError> {
    let len = u8::try_from(frame.payload.len()).map_err(|_| FrameError::PayloadTooLong)?;
    let [vendor_hi, vendor_lo] = frame.vendor.0.to_be_bytes();
    let [command_hi, command_lo] = frame.command.to_be_bytes();
    let mut out = Vec::with_capacity(frame.payload.len().saturating_add(HEADER_LEN));
    out.extend_from_slice(&[
        SOF,
        frame.version.raw(),
        0x00,
        len,
        vendor_hi,
        vendor_lo,
        command_hi,
        command_lo,
    ]);
    out.extend_from_slice(&frame.payload);
    Ok(out)
}

/// Where the parts of a frame sit, once enough of its header is in.
struct Layout {
    header_len: usize,
    payload_len: usize,
    checksum: bool,
}

impl Layout {
    fn total(&self) -> usize {
        self.header_len
            .saturating_add(self.payload_len)
            .saturating_add(usize::from(self.checksum))
    }
}

/// The layout of the frame at the start of `buf` (which must begin at `FF`), or `None` while its
/// header is incomplete.
fn layout(buf: &[u8]) -> Option<Layout> {
    let [_, _, flags, len, rest @ ..] = buf else {
        return None;
    };
    let wide = flags & FLAG_LENGTH_16 != 0;
    let (header_len, payload_len) = if wide {
        let low = rest.first()?;
        (
            HEADER_LEN.saturating_add(1),
            usize::from(*len) << 8 | usize::from(*low),
        )
    } else {
        (HEADER_LEN, usize::from(*len))
    };
    if buf.len() < header_len {
        return None;
    }
    Some(Layout {
        header_len,
        payload_len,
        checksum: flags & FLAG_CHECKSUM != 0,
    })
}

/// The length of the whole frame at the start of `buf`, which must begin at `FF`, or `None` while
/// its header is incomplete (or `buf` does not start at `FF`).
pub fn frame_len(buf: &[u8]) -> Option<usize> {
    if buf.first() != Some(&SOF) {
        return None;
    }
    layout(buf).map(|l| l.total())
}

/// Decodes the complete frame `raw`, whose [`Layout`] is `layout`.
fn decode_one(raw: &[u8], layout: &Layout) -> Option<Result<Frame, FrameError>> {
    let [_, version, ..] = raw else {
        return None;
    };
    // Vendor and command are the four bytes before the payload.
    let ids = raw.get(layout.header_len.checked_sub(4)?..layout.header_len)?;
    let [vendor_hi, vendor_lo, command_hi, command_lo] = *ids else {
        return None;
    };
    let vendor = u16::from_be_bytes([vendor_hi, vendor_lo]);
    let command = u16::from_be_bytes([command_hi, command_lo]);
    if layout.checksum {
        return Some(Err(FrameError::ChecksumNotVerified { vendor, command }));
    }
    let payload_end = layout.header_len.saturating_add(layout.payload_len);
    let payload = raw.get(layout.header_len..payload_end)?;
    Some(Ok(Frame {
        version: Version::from_raw(*version),
        vendor: Vendor(vendor),
        command,
        payload: payload.to_vec(),
    }))
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds received bytes and returns every frame (or frame error) they complete.
    ///
    /// Bytes before `FF` are skipped. A frame with the checksum flag is consumed whole and
    /// reported as [`FrameError::ChecksumNotVerified`], so the next frame still decodes. An
    /// unfinished frame waits for more bytes; the buffer never holds more than one frame (at most
    /// 9 + 0xFFFF + 1 bytes) plus the chunk being added.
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
            let Some(layout) = layout(&self.pending) else {
                break;
            };
            let total = layout.total();
            let Some(raw) = self.pending.get(..total) else {
                break;
            };
            if let Some(result) = decode_one(raw, &layout) {
                out.push(result);
            }
            self.pending.drain(..total);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn frame(version: Version, vendor: Vendor, command: u16, payload: &[u8]) -> Frame {
        Frame {
            version,
            vendor,
            command,
            payload: payload.to_vec(),
        }
    }

    fn hex(text: &str) -> Vec<u8> {
        text.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // derived-upstream: cambridgeBuds/cambridgeBudsSocket.js _buildFrame (:65-72), c7d169b,
    // computed by hand from the algorithm (independent script).
    #[test]
    fn encodes_reference_frames() {
        let cases: [(Frame, &str); 5] = [
            (
                frame(Version::Legacy, Vendor::CSR, 0x0300, &[]),
                "ff 01 00 00 00 0a 03 00",
            ),
            (
                frame(
                    Version::V3,
                    Vendor::QUALCOMM,
                    0x000D,
                    &[0x07, 0x00, 0x00, 0x00, 0x04],
                ),
                "ff 03 00 05 00 1d 00 0d 07 00 00 00 04",
            ),
            (
                frame(
                    Version::V4,
                    Vendor::QUALCOMM,
                    0x1A01,
                    &[0x03, 0x01, 0x02, 0x00],
                ),
                "ff 04 00 04 00 1d 1a 01 03 01 02 00",
            ),
            (
                frame(Version::V4, Vendor::CAMBRIDGE, 0x000D, &[]),
                "ff 04 00 00 0b 9e 00 0d",
            ),
            (
                frame(Version::V4, Vendor::CAMBRIDGE, 0x0008, &[0x00, 0x1e, 0x00]),
                "ff 04 00 03 0b 9e 00 08 00 1e 00",
            ),
        ];
        for (f, text) in cases {
            assert_eq!(encode(&f).unwrap(), hex(text), "{text}");
        }
    }

    // derived-upstream: cambridgeBudsSocket.js processData (:100-141), c7d169b; the bytes are the
    // battery reply layout (QcRsp.GET_BATTERY_LEVELS 0x1B01), synthetic levels.
    #[test]
    fn decodes_battery_reply() {
        let mut d = Decoder::new();
        let got = d.push(&hex("ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff"));
        assert_eq!(
            got,
            vec![Ok(frame(
                Version::V4,
                Vendor::QUALCOMM,
                0x1B01,
                &[0x03, 0x28, 0x01, 0x48, 0x02, 0x41, 0x00, 0xff]
            ))]
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:115-133 (a 16-bit length puts vendor and command at
    // `headerLen - 4`), c7d169b, computed by hand.
    #[test]
    fn wide_length_header_offsets() {
        let mut d = Decoder::new();
        let got = d.push(&hex("ff 04 02 00 01 0b 9e 01 0d 01"));
        assert_eq!(
            got,
            vec![Ok(frame(Version::V4, Vendor::CAMBRIDGE, 0x010D, &[0x01]))]
        );
    }

    // Plan call 3 (rule A8): the checksum flag is a typed error, consumed whole, and the next
    // frame still decodes. Upstream's frame length with the flag is :124-125; bytes by hand.
    #[test]
    fn checksum_flag_is_not_applied_and_resyncs() {
        let mut d = Decoder::new();
        let mut bytes = hex("ff 04 01 01 0b 9e 01 0d 01 5a");
        bytes.extend(hex("ff 04 00 01 0b 9e 01 0d 02"));
        assert_eq!(
            d.push(&bytes),
            vec![
                Err(FrameError::ChecksumNotVerified {
                    vendor: 0x0B9E,
                    command: 0x010D
                }),
                Ok(frame(Version::V4, Vendor::CAMBRIDGE, 0x010D, &[0x02])),
            ]
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:112-127 (an incomplete frame waits), c7d169b. The
    // bytes are the 59-byte EQ reply (Task 3 fixture), synthetic header and records.
    #[test]
    fn split_across_pushes() {
        let bytes = hex(
            "ff 04 00 33 00 1d 0b 05 00 06 00 00 00 00 00 00 54 01 00 00 00 00 01 20 02 00 00 00 \
             00 00 42 03 00 00 00 00 00 18 04 00 00 00 00 00 54 05 00 00 00 00 00 30 06 00 00 00 \
             00 ff 9a",
        );
        assert_eq!(bytes.len(), 59);
        let mut d = Decoder::new();
        let mut frames = Vec::new();
        for b in &bytes {
            frames.extend(d.push(std::slice::from_ref(b)));
        }
        assert_eq!(frames.len(), 1);
        let Some(Ok(f)) = frames.pop() else {
            panic!("no frame");
        };
        assert_eq!(
            (f.vendor, f.command, f.payload.len()),
            (Vendor::QUALCOMM, 0x0B05, 51)
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:104-110 (bytes before the start byte are dropped),
    // c7d169b.
    #[test]
    fn garbage_before_sof_is_skipped() {
        let mut d = Decoder::new();
        let mut bytes = hex("00 12 34");
        bytes.extend(hex("ff 04 00 01 0b 9e 01 0d 01"));
        assert_eq!(
            d.push(&bytes),
            vec![Ok(frame(Version::V4, Vendor::CAMBRIDGE, 0x010D, &[0x01]))]
        );
    }

    // derived-upstream: cambridgeBudsSocket.js:65-72 writes the length in one byte, c7d169b.
    #[test]
    fn payload_over_255_is_refused_on_encode() {
        let ok = frame(Version::V4, Vendor::QUALCOMM, 1, &[0; 255]);
        assert_eq!(encode(&ok).unwrap().len(), 263);
        let bad = frame(Version::V4, Vendor::QUALCOMM, 1, &[0; 256]);
        assert_eq!(encode(&bad), Err(FrameError::PayloadTooLong));
    }

    // derived-upstream: cambridgeBudsSocket.js `processData` waits for 4 bytes, then for the whole
    // header (wide length: one more byte) before it reads the length (:112-123), c7d169b; the byte
    // strings are synthetic.
    #[test]
    fn frame_len_waits_for_the_header() {
        assert_eq!(frame_len(&hex("ff 04 00")), None);
        assert_eq!(frame_len(&hex("ff 04 00 02 00")), None);
        assert_eq!(frame_len(&hex("ff 04 00 02 00 1d 00 0d")), Some(10));
        assert_eq!(frame_len(&hex("ff 04 02 00")), None);
        assert_eq!(frame_len(&hex("00 04 00 02 00 1d 00 0d")), None);
    }

    #[test]
    fn frame_error_text_names_no_payload() {
        assert_eq!(
            FrameError::ChecksumNotVerified {
                vendor: 0x0B9E,
                command: 0x010D
            }
            .to_string(),
            "frame 0x0b9e/0x010d carries a checksum that is not verified"
        );
    }

    proptest! {
        #[test]
        fn round_trip(
            version in any::<u8>(),
            vendor in any::<u16>(),
            command in any::<u16>(),
            payload in proptest::collection::vec(any::<u8>(), 0..=255),
        ) {
            let f = Frame { version: Version::from_raw(version), vendor: Vendor(vendor), command, payload };
            let raw = encode(&f).unwrap();
            prop_assert_eq!(Decoder::new().push(&raw), vec![Ok(f)]);
        }

        #[test]
        fn never_panics(
            bytes in proptest::collection::vec(any::<u8>(), 0..4096),
            split in 1usize..64,
        ) {
            let mut d = Decoder::new();
            for chunk in bytes.chunks(split) {
                let _ = d.push(chunk);
            }
            let _ = frame_len(&bytes);
        }
    }
}
