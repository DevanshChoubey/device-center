// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsSocket.js
// (_encodeBose, _extractMessage, _parseMessage), boseBuds/boseBudsConfig.js (Operator),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
//
// Upstream credits based-connect, bosectl and libreqc as reference material (boseBudsSocket.js
// :10-17); we port from BudsLink only.

//! The Bose BMAP frame: a 4-byte header and a payload, with no start byte and no checksum.
//!
//! ```text
//! [function hi] [function lo] [flags<<4 | operator] [payload length] [payload...]
//! ```
//!
//! Because there is no start byte and no checksum, a lost byte desyncs the stream until the link
//! reopens (as upstream). The hardware check watches for it.

use thiserror::Error;

use super::guard::{self, Refusal};

/// What a frame asks or reports (`Operator`, `boseBudsConfig.js:21-30`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// `00`.
    Set,
    /// `01`.
    Get,
    /// `02`.
    SetGet,
    /// `03`.
    Status,
    /// `04`.
    Error,
    /// `05`.
    Start,
    /// `06`.
    Result,
    /// `07`.
    Processing,
    /// Any other low nibble.
    Unknown(u8),
}

impl Operator {
    /// The operator for a low nibble (the high bits are ignored).
    #[must_use]
    pub const fn from_nibble(raw: u8) -> Self {
        match raw & 0x0F {
            0 => Self::Set,
            1 => Self::Get,
            2 => Self::SetGet,
            3 => Self::Status,
            4 => Self::Error,
            5 => Self::Start,
            6 => Self::Result,
            7 => Self::Processing,
            n => Self::Unknown(n),
        }
    }

    /// The operator's code.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Set => 0,
            Self::Get => 1,
            Self::SetGet => 2,
            Self::Status => 3,
            Self::Error => 4,
            Self::Start => 5,
            Self::Result => 6,
            Self::Processing => 7,
            Self::Unknown(n) => n,
        }
    }
}

/// One decoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Bytes 0 and 1, big-endian (`_parseMessage` :152).
    pub function: u16,
    /// Byte 2, low nibble (`& 0x0F`, :153).
    pub operator: Operator,
    /// Byte 2, high nibble. Kept, never read (upstream masks it).
    pub flags: u8,
    /// The payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The payload does not fit the one-byte length (upstream truncates it with `& 0xFF`).
    #[error("payload of {len} bytes does not fit a Bose frame (at most 255)")]
    PayloadTooLong {
        /// The payload length.
        len: usize,
    },
    /// An operator that has no code of its own.
    #[error("operator {0:#04x} is not one we can send")]
    UnknownOperator(u8),
    /// The wire guard refused the function or operator.
    #[error(transparent)]
    Refused(#[from] Refusal),
}

const HEADER: usize = 4;

/// Builds a frame to send (`_encodeBose`, :104-114). The flags nibble is sent as 0, as upstream
/// does.
///
/// # Errors
/// [`FrameError::Refused`] for a frame that is not one we send ([`guard::check`]),
/// [`FrameError::PayloadTooLong`] over 255 bytes, [`FrameError::UnknownOperator`] for an operator
/// that is not one of the eight.
pub fn encode(function: u16, operator: Operator, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let frame = layout(function, operator, payload)?;
    guard::check(function, operator)?;
    Ok(frame)
}

/// The bytes of a frame, in either direction.
pub(super) fn layout(
    function: u16,
    operator: Operator,
    payload: &[u8],
) -> Result<Vec<u8>, FrameError> {
    if let Operator::Unknown(raw) = operator {
        return Err(FrameError::UnknownOperator(raw));
    }
    let len = u8::try_from(payload.len())
        .map_err(|_| FrameError::PayloadTooLong { len: payload.len() })?;
    let [hi, lo] = function.to_be_bytes();
    let mut out = Vec::with_capacity(HEADER.saturating_add(payload.len()));
    out.extend_from_slice(&[hi, lo, operator.code(), len]);
    out.extend_from_slice(payload);
    Ok(out)
}

/// A streaming decoder: bytes in, whole frames out.
///
/// A frame is complete once 4 bytes and then `byte[3]` payload bytes are in
/// (`_extractMessage`, :129-148). The buffer holds at most 258 bytes, so upstream's 2048-byte
/// overflow clear (:132-136) cannot happen. It never panics.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds bytes and returns every frame they complete, in order.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.buf.extend_from_slice(bytes);
        let mut frames = Vec::new();
        while let Some(&len) = self.buf.get(3) {
            let total = HEADER.saturating_add(usize::from(len));
            if self.buf.len() < total {
                break;
            }
            let raw: Vec<u8> = self.buf.drain(..total).collect();
            if let Some(frame) = parse(&raw) {
                frames.push(frame);
            }
        }
        frames
    }
}

fn parse(raw: &[u8]) -> Option<Frame> {
    let [hi, lo, op, _len, payload @ ..] = raw else {
        return None;
    };
    Some(Frame {
        function: u16::from_be_bytes([*hi, *lo]),
        operator: Operator::from_nibble(*op),
        flags: op >> 4,
        payload: payload.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    // derived-upstream: boseBudsSocket.js _encodeBose (:104-114), _extractMessage (:129-148),
    // _parseMessage (:150-156), c7d169b, computed by hand from the algorithm.
    #[test]
    fn encodes_reference_frames() {
        let cases: [(u16, Operator, &[u8], &[u8]); 5] = [
            (0x0005, Operator::Get, &[], &[0x00, 0x05, 0x01, 0x00]),
            (0x0202, Operator::Get, &[], &[0x02, 0x02, 0x01, 0x00]),
            (
                0x0106,
                Operator::SetGet,
                &[1],
                &[0x01, 0x06, 0x02, 0x01, 0x01],
            ),
            (
                0x1F03,
                Operator::Start,
                &[1, 0],
                &[0x1f, 0x03, 0x05, 0x02, 0x01, 0x00],
            ),
            (
                0x0902,
                Operator::SetGet,
                &[0x01, 0x80, 0x00, 0x02, 0x23],
                &[0x09, 0x02, 0x02, 0x05, 0x01, 0x80, 0x00, 0x02, 0x23],
            ),
        ];
        for (f, op, payload, want) in cases {
            assert_eq!(layout(f, op, payload).as_deref(), Ok(want), "{f:#06x}");
        }
    }

    // derived-upstream: same functions as above, c7d169b, computed by hand.
    #[test]
    fn decodes_status() {
        let frames = Decoder::new().push(&[0x02, 0x02, 0x03, 0x04, 0x3c, 0, 0, 0]);
        assert_eq!(
            frames,
            vec![Frame {
                function: 0x0202,
                operator: Operator::Status,
                flags: 0,
                payload: vec![0x3c, 0, 0, 0],
            }]
        );
    }

    // derived-upstream: _parseMessage :153 (`raw[2] & 0x0F`), c7d169b.
    #[test]
    fn high_nibble_is_flags() {
        let frames = Decoder::new().push(&[0x00, 0x05, 0x13, 0x01, 0x31]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].operator, Operator::Status);
        assert_eq!(frames[0].flags, 1);
        assert_eq!(frames[0].payload, vec![0x31]);
    }

    // derived-upstream: boseBudsConfig.js Operator (:21-30 has no 0x0a), c7d169b.
    #[test]
    fn unknown_operator_is_kept() {
        let frames = Decoder::new().push(&[0x00, 0x05, 0x0a, 0x00]);
        assert_eq!(frames[0].operator, Operator::Unknown(0x0a));
        assert_eq!(
            layout(5, Operator::Unknown(0x0a), &[]),
            Err(FrameError::UnknownOperator(0x0a))
        );
    }

    // derived-upstream: _extractMessage :129-148 (length 0 is a whole frame), c7d169b.
    #[test]
    fn empty_payload_frame() {
        let frames = Decoder::new().push(&[0x00, 0x01, 0x03, 0x00]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].payload, Vec::<u8>::new());
    }

    // derived-upstream: _extractMessage :129-148, c7d169b. The 16-byte battery status is
    // Task 8's QC Ultra Earbuds frame, laid out by hand from _parseBattery.
    #[test]
    fn split_across_pushes() {
        let raw = [
            0x02, 0x02, 0x03, 0x0c, 0x46, 0, 0, 0x02, 0x41, 0, 0, 0x01, 0x32, 0, 0, 0x03,
        ];
        let mut d = Decoder::new();
        let mut got = Vec::new();
        for b in raw {
            got.extend(d.push(&[b]));
        }
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].payload.len(), 12);
        let two = [raw.as_slice(), raw.as_slice()].concat();
        assert_eq!(Decoder::new().push(&two).len(), 2);
    }

    // derived-upstream: _encodeBose :109 (`payload.length & 0xFF` truncates; we refuse), c7d169b.
    #[test]
    fn payload_too_long_is_an_error() {
        assert_eq!(
            layout(1, Operator::Set, &[0; 256]),
            Err(FrameError::PayloadTooLong { len: 256 })
        );
        assert!(layout(1, Operator::Set, &[0; 255]).is_ok());
    }

    proptest! {
        #[test]
        fn round_trip(
            function in any::<u16>(),
            op in 0u8..=7,
            payload in proptest::collection::vec(any::<u8>(), 0..=255),
            cut in 0usize..300,
        ) {
            let operator = Operator::from_nibble(op);
            let raw = layout(function, operator, &payload).unwrap();
            let want = Frame { function, operator, flags: 0, payload };
            let at = cut.min(raw.len());
            let mut d = Decoder::new();
            let mut got = d.push(&raw[..at]);
            got.extend(d.push(&raw[at..]));
            prop_assert_eq!(got, vec![want]);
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
        }
    }
}
