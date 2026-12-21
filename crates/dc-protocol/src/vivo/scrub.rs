// The frame layout is `crate::gaia`; which payloads can hold personal data is a fact from the
// projects named in `docs/vivo-id-audit.md`. The masking rules are ours.

//! Masking a recorded vivo stream, for `dcx record` fixtures (rule D7).
//!
//! The payloads this app sends or reads are small numbers, or the model code, and pass. Every other
//! payload may hold anything, so its bytes become `00`; that counts once in [`Scrubbed::masked`]:
//! the list of paired devices holds addresses and names, and the usage report a number that may be a
//! serial number. Bytes outside a frame, and an unfinished frame at the end, become `00` and count
//! once in [`Scrubbed::unmasked`].

use super::frame::{Frame, GREETING_VENDOR, Piece, VENDOR, parse, take};
use super::messages::{Message, decode};
use crate::sony::scrub::Scrubbed;

/// Whether the payload holds only numbers we know, or the model code.
fn passes(frame: &Frame) -> bool {
    let len = frame.payload.len();
    match (frame.vendor, frame.command) {
        (GREETING_VENDOR, 0x0300 | 0x8300) => len <= 4,
        (VENDOR, 0x0202..=0x0207 | 0x020D | 0x0218 | 0x021B | 0x0230 | 0x0251) => len <= 1,
        (VENDOR, 0x0103 | 0x0118 | 0x0130 | 0x0151) => len <= 3,
        (VENDOR, 0x8103 | 0x8118 | 0x8130 | 0x8151) => len <= 4,
        (VENDOR, 0x8202..=0x8206 | 0x820D | 0x8218 | 0x8230 | 0x8251) => len <= 4,
        (VENDOR, 0x8207) => len <= 5,
        // the code and the chip, such as `DPD2327A` and `QCC3081`
        (VENDOR, 0x821B) => len <= 32 && matches!(decode(frame), Message::Model(Some(_))),
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct VivoScrubber {
    pending: Vec<u8>,
}

impl VivoScrubber {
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
                    let known = parse(&raw, payload_at).is_some_and(|f| passes(&f));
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

    // rule D7; the frames are those of `messages`' tests
    #[test]
    fn known_numbers_pass_and_everything_else_is_zeroed() {
        let mut known = vec![0xFF, 3, 0, 4, 0, 0x0A, 0x83, 0, 0, 3, 3, 1];
        known.extend([0xFF, 3, 0, 5, 0, 0x1B, 0x82, 7, 0, 0x53, 0x52, 0x5F, 0]);
        known.extend([0xFF, 3, 0, 4, 0, 0x1B, 0x82, 0x30, 0, 1, 4, 0]);
        known.extend([0xFF, 3, 0, 18, 0, 0x1B, 0x82, 0x1B]);
        known.extend(b"\x00\x08DPD2327A\x07QCC3081");
        let out = VivoScrubber::new().push(&known);
        assert_eq!(
            (out.bytes.as_slice(), out.masked, out.unmasked),
            (&known[..], 0, 0)
        );
        // the paired devices, the usage report with its two-byte length, the serial number, and a
        // battery message longer than any we read
        for (head, body) in [
            (&[0xFF, 3, 0, 5, 0, 0x1B, 0x82, 0x49][..], &b"Alice"[..]),
            (&[0xFF, 4, 2, 0, 9, 0, 0x1B, 0x82, 0x24], b"\"D\":\"886\""),
            (&[0xFF, 3, 0, 2, 0, 0x1B, 0x82, 0x15], b"S1"),
            (&[0xFF, 3, 0, 6, 0, 0x1B, 0x82, 7], &[0, 1, 2, 3, 4, 5]),
        ] {
            let out = VivoScrubber::new().push(&[head, body].concat());
            assert_eq!(out.bytes, [head, &vec![0; body.len()]].concat());
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = VivoScrubber::new();
        let out = s.push(b"name\xFF\x03\x00");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
    }
}
