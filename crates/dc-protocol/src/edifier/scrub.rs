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
//!
//! A serial link may carry version 1 frames too ([`EdifierScrubber::serial`]); their masked data is
//! `00` bytes as sent. A plain version 2 payload is masked with the same byte as an XOR-ed one.

use super::frame::{Piece, is_v1, payload_range, take, take_any, v1_sum};
use super::messages::{
    BATTERY, DEVICE_STATE, EQ_QUERY, EQ_SET, LDAC_QUERY, NOISE_QUERY, NOISE_SET, SOUND_QUERY,
    SOUND_SET, TOUCH_QUERY, TOUCH_SET, VERSION,
};
use crate::sony::scrub::Scrubbed;

/// The byte a masked payload byte becomes on the wire (it decodes to `00`).
const MASKED: u8 = 0xA5;

fn passes(command: u8, len: usize) -> bool {
    match command {
        DEVICE_STATE => len == 0 || len == 6,
        // A gesture, an action and an entry of a list: numbers of the maker's own tables.
        NOISE_QUERY | NOISE_SET | TOUCH_QUERY | TOUCH_SET => len <= 3,
        VERSION => len <= 8,
        BATTERY | SOUND_QUERY | SOUND_SET | EQ_QUERY | EQ_SET | LDAC_QUERY => len <= 2,
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct EdifierScrubber {
    pending: Vec<u8>,
    /// Version 1 frames are looked for too.
    serial: bool,
}

impl EdifierScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A scrubber for one direction of a serial link, which may carry frames of either version.
    #[must_use]
    pub fn serial() -> Self {
        Self {
            serial: true,
            ..Self::default()
        }
    }

    fn take(&mut self) -> Option<Piece> {
        if self.serial {
            take_any(&mut self.pending)
        } else {
            take(&mut self.pending)
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        self.pending.extend_from_slice(bytes);
        let mut out = Scrubbed::default();
        while let Some(piece) = self.take() {
            match piece {
                Piece::Junk(junk) => {
                    out.bytes
                        .resize(out.bytes.len().saturating_add(junk.len()), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                }
                Piece::Frame(mut raw) => {
                    let len = payload_range(&raw, is_v1(&raw)).map_or(0, |r| r.len());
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

/// Masks the payload of a whole frame and sets its sum again; whether anything changed.
fn mask(raw: &mut [u8]) -> bool {
    let v1 = is_v1(raw);
    let Some(range) = payload_range(raw, v1) else {
        return false;
    };
    let end = range.end;
    let masked = if v1 { 0 } else { MASKED };
    let Some(payload) = raw.get_mut(range) else {
        return false;
    };
    if payload.iter().all(|b| *b == masked) {
        return false;
    }
    payload.fill(masked);
    let body = raw.get(..end).unwrap_or_default();
    let v1_sum = v1_sum(body).to_be_bytes();
    let v2_sum = [body.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))];
    let sum: &[u8] = if v1 { &v1_sum } else { &v2_sum };
    if let Some(tail) = raw.get_mut(end..)
        && tail.len() == sum.len()
    {
        tail.copy_from_slice(sum);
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

    // rule D7; provenance: derived-doc: the battery answer is in mEDIFIER W820NB_Double_Gold.txt
    // (10056b5) L173; the name frame is its layout (`C9`, text) with a name of ours
    #[test]
    fn a_serial_link_may_carry_version_1_frames() {
        let mut bytes = hex("bb 02 d0 4d 21 f3");
        let name = [0xBB, 0x03, 0xC9, b'M', b'e'];
        bytes.extend(name);
        bytes.extend(v1_sum(&name).to_be_bytes());
        bytes.extend(hex("bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6"));
        let out = EdifierScrubber::serial().push(&bytes);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        let mut want = hex("bb 02 d0 4d 21 f3 bb 03 c9 00 00 21 a0");
        want.extend(hex("bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6"));
        assert_eq!(out.bytes, want);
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
