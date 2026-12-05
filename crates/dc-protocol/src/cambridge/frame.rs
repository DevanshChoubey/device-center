// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`_buildFrame` :65-72, `processData` :100-141) and cambridgeBuds/cambridgeBudsConfig.js (:8-21),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! GAIA frames: `FF`, version, flags, length, vendor (2), command (2), payload.
//!
//! With flag `0x02` the length has two bytes. With flag `0x01` a checksum byte follows the payload;
//! upstream does not say how it is computed, so such a frame is dropped.

/// The vendor id of Cambridge Audio.
pub const VENDOR: u16 = 0x0B9E;

const START: u8 = 0xFF;
/// The version the earbuds answer with, and the one we send.
const VERSION: u8 = 0x03;
const FLAG_CHECKSUM: u8 = 0x01;
const FLAG_WIDE_LENGTH: u8 = 0x02;
/// Bytes before the payload, with a one-byte length.
const HEADER: usize = 8;

/// A received frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The vendor the command belongs to.
    pub vendor: u16,
    /// The command.
    pub command: u16,
    /// The payload.
    pub payload: Vec<u8>,
}

/// The bytes of a Cambridge Audio request; `None` when the payload does not fit. Only the guard
/// calls it.
pub(super) fn assemble(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let len = u8::try_from(payload.len()).ok()?;
    let mut out = vec![START, VERSION, 0, len];
    out.extend(VENDOR.to_be_bytes());
    out.extend(command.to_be_bytes());
    out.extend(payload);
    Some(out)
}

/// A piece of a byte stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// Bytes outside any frame.
    Junk(Vec<u8>),
    /// A whole frame.
    Frame {
        raw: Vec<u8>,
        /// Where the payload starts.
        payload_at: usize,
        checksum: bool,
    },
}

/// Takes the next complete piece off the front of `pending`.
pub(super) fn take(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| *b == START)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Junk(pending.drain(..start).collect()));
    }
    let (flags, first, second) = (*pending.get(2)?, *pending.get(3)?, *pending.get(4)?);
    let (payload_at, len) = if flags & FLAG_WIDE_LENGTH == 0 {
        (HEADER, usize::from(first))
    } else {
        let len = u16::from_be_bytes([first, second]);
        (HEADER.saturating_add(1), usize::from(len))
    };
    let checksum = flags & FLAG_CHECKSUM != 0;
    let total = payload_at
        .saturating_add(len)
        .saturating_add(usize::from(checksum));
    if pending.len() < total {
        return None;
    }
    Some(Piece::Frame {
        raw: pending.drain(..total).collect(),
        payload_at,
        checksum,
    })
}

/// The frame in `raw`, whose payload starts at `payload_at`.
pub(super) fn parse(raw: &[u8], payload_at: usize) -> Option<Frame> {
    let (header, payload) = raw.split_at_checked(payload_at)?;
    let [.., v1, v0, c1, c0] = header else {
        return None;
    };
    Some(Frame {
        vendor: u16::from_be_bytes([*v1, *v0]),
        command: u16::from_be_bytes([*c1, *c0]),
        payload: payload.to_vec(),
    })
}

/// Turns received bytes into frames.
#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes received bytes and returns the frames they complete. Bytes outside a frame and frames
    /// with a checksum are dropped. At most one unfinished frame (under 64 KiB) is held.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = take(&mut self.pending) {
            if let Piece::Frame {
                raw,
                payload_at,
                checksum: false,
            } = piece
            {
                out.extend(parse(&raw, payload_at));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn frame(command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: Sa1-t/a100-anc-widget docs/battery-protocol.md, the frame a real A100 sent
    // (https://github.com/Sa1-t/a100-anc-widget/blob/9583b5184c901557521b30cc452ec4bd497cbd60/docs/battery-protocol.md#L48),
    // read 2026-12-05
    const BATTERY: [u8; 17] = [
        0xFF, 3, 0, 9, 0x0B, 0x9E, 1, 3, 1, 0, 0, 0, 0x62, 0x64, 0x4E, 0, 0,
    ];

    #[test]
    fn a_captured_frame_decodes_however_it_is_split() {
        let expected = vec![frame(0x0103, &[1, 0, 0, 0, 98, 100, 78, 0, 0])];
        assert_eq!(Decoder::new().push(&BATTERY), expected);
        let mut d = Decoder::new();
        let got: Vec<Frame> = BATTERY.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(got, expected);
    }

    // derived-upstream: cambridgeBudsSocket.js processData :100-141, c7d169b (both flags; bytes
    // before the start byte are dropped)
    #[test]
    fn flags_move_the_payload_and_junk_is_dropped() {
        let mut d = Decoder::new();
        let mut bytes = vec![0x00, 0x12];
        bytes.extend([0xFF, 4, 2, 0, 1, 0x0B, 0x9E, 3, 9, 1]);
        // a checksum: dropped whole, and the next frame still decodes
        bytes.extend([0xFF, 4, 1, 1, 0x0B, 0x9E, 3, 9, 0, 0x5A]);
        bytes.extend([0xFF, 3, 0, 1, 0x0B, 0x9E, 1, 0x0E, 2]);
        assert_eq!(d.push(&bytes), [frame(0x0309, &[1]), frame(0x010E, &[2])]);
    }

    proptest! {
        #[test]
        fn what_is_assembled_decodes(command in any::<u16>(), payload in proptest::collection::vec(any::<u8>(), 0..=255)) {
            let raw = assemble(command, &payload).unwrap();
            prop_assert_eq!(Decoder::new().push(&raw), vec![frame(command, &payload)]);
        }

        #[test]
        fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..4096), split in 1usize..64) {
            let mut d = Decoder::new();
            for chunk in bytes.chunks(split) {
                let _ = d.push(chunk);
            }
        }
    }
}
