// Uses the frame layout of `super::frame`. The masking rules are ours; which answers hold names,
// addresses and serial numbers is a fact from Kindleshard/unofficial-jabra-elite-8-active
// `jabra-protocol-notes.md` L119-L125 (commit cb19218), read 2026-12-21.

//! Masking a recorded Jabra stream, for `dcx record` fixtures (rule D7).
//!
//! The payloads this app sends or reads are small numbers, or the firmware version, and pass.
//! Every other payload may hold anything (the earbuds' name, address and serial number), so its
//! bytes become `00`; that counts once in [`Scrubbed::masked`]. Bytes outside a frame, and an
//! unfinished frame at the end, become `00` and count once in [`Scrubbed::unmasked`].

use super::frame::{Frame, Kind, Piece, parse, take};
use super::messages::{
    BATTERY, CONFIG, CURVE, CURVE_ON, DEVICE, EVENTS, FIRMWARE, IDENT, NOISE, PRODUCT, STATUS,
    is_switch,
};
use crate::sony::scrub::Scrubbed;

/// Bytes before the payload.
const HEAD: usize = 5;

/// Whether a payload holds only numbers we know.
fn passes(frame: &Frame) -> bool {
    match (frame.command, frame.payload.as_slice()) {
        (IDENT, [PRODUCT, rest @ ..]) => rest.len() <= 2,
        // A length byte and a version such as `4.6.0`.
        (IDENT, [FIRMWARE, rest @ ..]) => {
            rest.len() <= 16
                && rest
                    .iter()
                    .skip(1)
                    .all(|b| b.is_ascii_digit() || *b == b'.')
        }
        (DEVICE, [EVENTS, rest @ ..]) => rest.len() <= 4,
        (STATUS, [BATTERY, rest @ ..]) => rest.len() <= 14,
        (CONFIG, [NOISE, rest @ ..]) => rest.len() <= 8,
        (CONFIG, [CURVE_ON, rest @ ..]) => rest.len() <= 1,
        (CONFIG, [setting, rest @ ..]) if is_switch(*setting) => rest.len() <= 2,
        (CONFIG, [CURVE, rest @ ..]) => rest.len() <= 38,
        // An acknowledgement or refusal: the start of a request, up to its command.
        (0xFF, head) | (0xFE, [_, head @ ..]) => frame.kind == Kind::Reply && head.len() <= 5,
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct JabraScrubber {
    pending: Vec<u8>,
}

impl JabraScrubber {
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
                    let known = parse(&raw).is_some_and(|f| passes(&f));
                    if let Some(payload) = raw.get_mut(HEAD..)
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
    use super::super::frame::tests::hex;
    use super::*;

    // rule D7; the known frames are captures named in `messages`' tests, the name is ours in the
    // layout of the notes' L121
    #[test]
    fn known_numbers_pass_and_everything_else_is_zeroed() {
        for known in [
            "04 09 6c 88 13 be 01 02",
            "09 04 6c ca ff 04 09 6c 88 13",
            "09 04 03 cc 02 03 05 34 2e 36 2e 30",
            "09 04 00 11 12 02 80 4b 00 00 02 15 00 5a 05 00 64",
            "09 04 00 09 0d 4c 07 01 00",
            "09 04 01 c8 13 ef 00 01",
            "09 04 01 c7 13 92 01",
        ] {
            let out = JabraScrubber::new().push(&hex(known));
            assert_eq!(
                (out.bytes, out.masked, out.unmasked),
                (hex(known), 0, 0),
                "{known}"
            );
        }
        // a name, and a version that is not digits and dots
        for (sent, masked) in [
            (
                "09 04 01 ca 02 00 03 41 6c 69",
                "09 04 01 ca 02 00 00 00 00 00",
            ),
            ("09 04 01 c9 02 03 02 41 6c", "09 04 01 c9 02 00 00 00 00"),
        ] {
            let out = JabraScrubber::new().push(&hex(sent));
            assert_eq!(out.bytes, hex(masked));
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = JabraScrubber::new();
        let out = s.push(b"name\x09\x04\x00");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
        assert_eq!(JabraScrubber::new().finish(), Scrubbed::default());
    }
}
