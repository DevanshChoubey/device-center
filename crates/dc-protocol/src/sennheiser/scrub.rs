// Uses the GAIA frame layout of `crate::gaia`, ported from BudsLink
// (https://github.com/maniacx/BudsLink), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The
// masking rules are ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking a recorded Sennheiser stream, for `dcx record` fixtures (rule D7).
//!
//! The payloads this app sends or reads are small numbers, or the model id, and pass. Every other
//! payload may hold anything (a serial number, the names of paired phones), so its bytes become `00`; that counts once in
//! [`Scrubbed::masked`]. Bytes outside a frame, and an unfinished frame at the end, become `00` and
//! count once in [`Scrubbed::unmasked`].

use super::frame::{Piece, VENDOR, parse, take};
use super::nautilus::{self, EDGE};
use super::older;
use crate::sony::scrub::Scrubbed;

/// Whether a payload of this length holds only numbers we know.
fn passes(vendor: u16, command: u16, len: usize) -> bool {
    // The older headphones: a status and at most three bytes of numbers.
    if older::SENT
        .iter()
        .any(|s| s.vendor == vendor && s.command == command & 0x7FFF)
    {
        return len <= 4;
    }
    vendor == VENDOR
        && match command {
            // requests, acknowledgements
            0x1206 | 0x0007 | 0x0603 | 0x0602 | 0x1A05 | 0x1A04 | 0x1A01 | 0x1A00 | 0x0107
            | 0x1B04 | 0x1B00 => len <= 2,
            // errors, and whether noise cancelling is on
            0x1386 | 0x0187 | 0x0783 | 0x0782 | 0x1B85 | 0x1B84 | 0x1B81 | 0x1B80 | 0x1B05
            | 0x1A85 => len <= 1,
            // the model id, such as `M4AEBT Black`
            0x1306 => len <= 64,
            0x0703 | 0x0683 | 0x0702 | 0x0682 => len <= 3,
            0x1B01 | 0x1A81 => len <= 8,
            // The settings: numbers only. `1501`, the name of a paired device, is not here.
            _ => setting(command & 0x0180, command & !0x0180, len),
        }
}

/// Whether a packet of `super::nautilus` is one this app sends, or its answer: at most six numbers and three words.
fn passes_nautilus(raw: &[u8]) -> bool {
    nautilus::Decoder::new()
        .push(raw)
        .iter()
        .any(|body| body.len() <= 12 && nautilus::code_of(body).is_some())
}

/// Whether a request, answer, error or report about a setting is this short.
fn setting(kind: u16, question: u16, len: usize) -> bool {
    match question {
        0x1804 | 0x1805 | 0x1800 | 0x1801 | 0x1802 | 0x1803 | 0x0400 | 0x0401 | 0x080A | 0x080B
        | 0x080C | 0x080D | 0x0814 | 0x0815 | 0x1008 | 0x1009 | 0x1A02 | 0x1A03 => len <= 1,
        0x1001 | 0x1400 => len <= 2,
        0x0600 | 0x0601 => len <= 3,
        // five bands on the Momentum 4, eight on the Momentum 5
        0x1002 | 0x1003 => len <= 8,
        // the question holds only the index; the answer has a name
        0x1401 => kind != 0x0100 && kind != 0x0080 && len <= 1,
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct SennheiserScrubber {
    pending: Vec<u8>,
    /// Whether the link has the packets of `super::nautilus`, by its first byte.
    nautilus: Option<bool>,
}

impl SennheiserScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        self.pending.extend_from_slice(bytes);
        let mut out = Scrubbed::default();
        if self.pending.is_empty() {
            return out;
        }
        let starts = self.pending.first() == Some(&EDGE);
        if *self.nautilus.get_or_insert(starts) {
            self.push_nautilus(&mut out);
            return out;
        }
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

    fn push_nautilus(&mut self, out: &mut Scrubbed) {
        loop {
            let edges = self.pending.iter().enumerate().filter(|(_, b)| **b == EDGE);
            let mut edges = edges.map(|(at, _)| at);
            let end = match (edges.next(), edges.next()) {
                (Some(0), Some(end)) => end,
                (Some(0), None) | (None, _) => return,
                (Some(junk), _) => {
                    self.pending.drain(..junk);
                    out.bytes.resize(out.bytes.len().saturating_add(junk), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                    continue;
                }
            };
            let mut raw: Vec<u8> = self.pending.drain(..=end).collect();
            if !passes_nautilus(&raw) {
                let last = raw.len().saturating_sub(1);
                if let Some(inside) = raw.get_mut(1..last) {
                    inside.fill(0);
                }
                out.masked = out.masked.saturating_add(1);
            }
            out.bytes.extend(raw);
        }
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

    // rule D7; the frames are captures named in `messages`' tests
    #[test]
    fn known_numbers_pass_and_everything_else_is_zeroed() {
        let mut known = vec![0xFF, 3, 0, 1, 0x04, 0x95, 7, 3, 0x5A];
        known.extend([0xFF, 4, 0, 3, 0x04, 0x95, 6, 0x83, 0x50, 0x50, 0x3C]);
        known.extend([0xFF, 3, 0, 6, 0x04, 0x95, 0x1B, 1, 1, 2, 2, 0, 3, 1]);
        known.extend([0xFF, 3, 0, 6, 0x04, 0x95, 0x13, 6]);
        known.extend(b"M4AEBT");
        let out = SennheiserScrubber::new().push(&known);
        assert_eq!(
            (out.bytes.as_slice(), out.masked, out.unmasked),
            (&known[..], 0, 0)
        );

        // a serial number from the Qualcomm vendor, the name of a paired phone, and a battery
        // message longer than any we read
        for (head, body) in [
            ([0xFF, 3, 0, 2, 0, 0x1D, 1, 3], &b"S1"[..]),
            ([0xFF, 3, 0, 2, 0x04, 0x95, 0x15, 1], &b"Al"[..]),
            ([0xFF, 3, 0, 4, 0x04, 0x95, 7, 3], &[1, 2, 3, 4][..]),
        ] {
            let out = SennheiserScrubber::new().push(&[&head[..], body].concat());
            assert_eq!(out.bytes, [&head[..], &vec![0; body.len()]].concat());
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
    }

    // The frames are captures named in `messages`' tests.
    #[test]
    fn settings_pass_and_paired_names_do_not() {
        let mut known = vec![
            0xFF, 3, 0, 5, 0x04, 0x95, 0x11, 3, 0x3C, 0x3C, 0x16, 0x16, 0x0A,
        ];
        known.extend([0xFF, 3, 0, 3, 0x04, 0x95, 7, 1, 0, 3, 0x84]);
        known.extend([0xFF, 3, 0, 1, 0x04, 0x95, 0x14, 1, 2]);
        let out = SennheiserScrubber::new().push(&known);
        assert_eq!((out.bytes, out.masked), (known, 0));
        for command in [[0x15, 1], [0x14, 0x81]] {
            let mut frame = vec![0xFF, 3, 0, 1, 0x04, 0x95];
            frame.extend(command);
            frame.push(b'A');
            assert_eq!(SennheiserScrubber::new().push(&frame).masked, 1);
        }
    }

    // `older::SENT`: the battery passes, and a command this app does not send does not.
    #[test]
    fn the_older_headphones_pass_the_same_way() {
        let battery = [0xFF, 1, 0, 2, 4, 0x94, 0x81, 0x82, 0, 85];
        let out = SennheiserScrubber::new().push(&battery);
        assert_eq!((out.bytes.as_slice(), out.masked), (&battery[..], 0));
        let other = [0xFF, 1, 0, 2, 4, 0x94, 0x81, 0x99, b'A', b'l'];
        assert_eq!(SennheiserScrubber::new().push(&other).masked, 1);
    }

    // `nautilus::tests`: the packet of the noise cancelling question passes; one of another command, and a damaged one, do not.
    #[test]
    fn packets_of_their_own_pass_the_same_way() {
        let known = [
            0x2A, 0xEB, 0xFE, 1, 0, 1, 0, 0, 0, 4, 0, 0x69, 0, 0x17, 0, 9, 0, 0x2A,
        ];
        let twice = [&known[..], &known[..]].concat();
        let mut s = SennheiserScrubber::new();
        let mut got = s.push(&twice[..20]).bytes;
        let out = s.push(&twice[20..]);
        got.extend(out.bytes);
        assert_eq!((got, out.masked), (twice, 0));
        let mut other = known;
        other[15] = 0x10;
        let out = SennheiserScrubber::new().push(&other);
        let mut zeroed = vec![0; known.len()];
        (zeroed[0], zeroed[17]) = (0x2A, 0x2A);
        assert_eq!((out.bytes, out.masked), (zeroed, 1));
        let mut s = SennheiserScrubber::new();
        assert_eq!(s.push(b"\x2AAlice").bytes, b"");
        assert_eq!(s.finish().bytes, vec![0; 6]);
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = SennheiserScrubber::new();
        let out = s.push(b"name\xFF\x03\x00");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
        assert_eq!(SennheiserScrubber::new().finish(), Scrubbed::default());
    }
}
