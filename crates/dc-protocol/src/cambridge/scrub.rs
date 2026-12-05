// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// cambridgeBuds/cambridgeBudsSocket.js (`processData` :100-141), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The masking rules are ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking a recorded Melomania A100 stream, for `dcx record` fixtures (rule D7).
//!
//! The payloads this app sends or reads are small numbers and pass. Every other payload may hold
//! anything (a serial number, a name), so its bytes become `00`; that counts once in
//! [`Scrubbed::masked`]. Bytes outside a frame, and an unfinished frame at the end, become `00` and
//! count once in [`Scrubbed::unmasked`].

use super::frame::{Piece, VENDOR, parse, take};
use crate::sony::scrub::Scrubbed;

/// Whether a payload of this length holds only numbers we know.
fn passes(vendor: u16, command: u16, len: usize) -> bool {
    vendor == VENDOR
        && match command {
            0x000E | 0x010E | 0x0208 | 0x0209 | 0x0308 | 0x0309 => len <= 1,
            0x0103 => len == 9,
            _ => false,
        }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct CambridgeScrubber {
    pending: Vec<u8>,
}

impl CambridgeScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        self.pending.extend_from_slice(bytes);
        let mut out = Scrubbed::default();
        while let Some(piece) = take(&mut self.pending) {
            match piece {
                Piece::Junk(junk) => {
                    out.bytes
                        .resize(out.bytes.len().saturating_add(junk.len()), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                }
                Piece::Frame {
                    mut raw,
                    payload_at,
                    ..
                } => {
                    let known = parse(&raw, payload_at)
                        .is_some_and(|f| passes(f.vendor, f.command, f.payload.len()));
                    if let Some(payload) = raw.get_mut(payload_at..)
                        && !known
                        && payload.iter().any(|b| *b != 0)
                    {
                        payload.fill(0);
                        out.masked = out.masked.saturating_add(1);
                    }
                    out.bytes.extend(raw);
                }
            }
        }
        out
    }

    /// Ends the stream.
    pub fn finish(&mut self) -> Scrubbed {
        let left = std::mem::take(&mut self.pending);
        Scrubbed {
            unmasked: u32::from(!left.is_empty()),
            bytes: vec![0; left.len()],
            ..Scrubbed::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // rule D7; the battery frame is the capture in `frame`'s tests
    #[test]
    fn known_numbers_pass_and_everything_else_is_zeroed() {
        let battery = [
            0xFF, 3, 0, 9, 0x0B, 0x9E, 1, 3, 1, 0, 0, 0, 0x62, 0x64, 0x4E, 0, 0,
        ];
        let out = CambridgeScrubber::new().push(&battery);
        assert_eq!(
            (out.bytes.as_slice(), out.masked, out.unmasked),
            (&battery[..], 0, 0)
        );

        // a serial number from the Qualcomm vendor, and an unknown Cambridge message
        for head in [
            [0xFF, 3, 0, 2, 0, 0x1D, 1, 3],
            [0xFF, 3, 0, 2, 0x0B, 0x9E, 1, 5],
        ] {
            let out = CambridgeScrubber::new().push(&[&head[..], b"S1"].concat());
            assert_eq!(out.bytes, [&head[..], &[0, 0]].concat());
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = CambridgeScrubber::new();
        let out = s.push(b"name\xFF\x03\x00");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
        assert_eq!(CambridgeScrubber::new().finish(), Scrubbed::default());
    }
}
