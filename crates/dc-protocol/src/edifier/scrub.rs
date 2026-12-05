// Uses the frame layout of `super::frame`, from BudsLink (https://github.com/maniacx/BudsLink),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The masking rules are ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking a recorded Edifier stream, for `dcx record` fixtures (rule D7).
//!
//! A frame passes whole when it is one this app sends or reads, at a length it reads: the device
//! state, noise control, the noise control answer and the firmware version. Every other payload may
//! hold anything (the device name, its address, the title of the song playing), so it is masked:
//! its payload decodes to `00` bytes and its sum byte is set again, which counts once in
//! [`Scrubbed::masked`]. Bytes outside a frame, and an unfinished frame at the end, become `00` and
//! count once in [`Scrubbed::unmasked`].

use super::frame::{Piece, take};
use super::messages::{DEVICE_STATE, NOISE_QUERY, NOISE_SET, VERSION};
use crate::sony::scrub::Scrubbed;

/// The byte a masked payload byte becomes on the wire (it decodes to `00`).
const MASKED: u8 = 0xA5;
/// Bytes before the payload.
const HEAD: usize = 5;

fn passes(command: u8, len: usize) -> bool {
    match command {
        DEVICE_STATE => len == 0 || len == 6,
        NOISE_QUERY | NOISE_SET => len <= 3,
        VERSION => len <= 8,
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct EdifierScrubber {
    pending: Vec<u8>,
}

impl EdifierScrubber {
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
                Piece::Frame(mut raw) => {
                    let len = raw.len().saturating_sub(HEAD.saturating_add(1));
                    let command = raw.get(2).copied().unwrap_or_default();
                    if !passes(command, len) && mask(&mut raw) {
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

/// Masks the payload of a whole frame and sets its sum byte again; whether anything changed.
fn mask(raw: &mut [u8]) -> bool {
    let Some(end) = raw.len().checked_sub(1) else {
        return false;
    };
    let Some(payload) = raw.get_mut(HEAD..end) else {
        return false;
    };
    if payload.iter().all(|b| *b == MASKED) {
        return false;
    }
    payload.fill(MASKED);
    let sum = raw
        .get(..end)
        .unwrap_or_default()
        .iter()
        .fold(0u8, |acc, b| acc.wrapping_add(*b));
    if let Some(last) = raw.last_mut() {
        *last = sum;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::frame::Decoder;
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // rule D7; observed: frames of the X5 Pro log
    #[test]
    fn known_frames_pass_and_everything_else_is_masked() {
        let known = hex(
            "aa ec f2 00 00 88 bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6 bb ec cc 00 03 b2 a7 a6 75 \
             bb ec c1 00 02 b2 a6 c2 bb ec c6 00 03 a4 a5 a4 5d aa ec c1 00 02 b2 a6 b1",
        );
        let out = EdifierScrubber::new().push(&known);
        assert_eq!((out.bytes, out.masked, out.unmasked), (known, 0, 0));

        // now playing (a song title), as the X5 Pro sends it
        let playing = hex("bb ec 50 00 03 a4 a5 a5 e8");
        let out = EdifierScrubber::new().push(&playing);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        let frames = Decoder::new().push(&out.bytes);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            (frames[0].command, frames[0].payload.clone()),
            (0x50, vec![0; 3])
        );
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = EdifierScrubber::new();
        let out = s.push(b"name\xBB\xEC\x50");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
        assert_eq!(EdifierScrubber::new().finish(), Scrubbed::default());
    }
}
