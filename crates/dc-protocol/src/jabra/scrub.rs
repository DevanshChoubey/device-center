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
use super::gaia;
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

/// The same of a frame of `super::gaia`: only commands this app sends, and their answers and reports. All of them are small numbers.
fn passes_gaia(raw: &[u8], payload_at: usize) -> bool {
    let Some(frame) = crate::gaia::parse(raw, payload_at) else {
        return false;
    };
    let plain = frame.command & !0x0180;
    let report = gaia::report(&frame).is_some();
    let longest = match (frame.vendor, plain) {
        (gaia::VENDOR, FEATURES) => 64,
        (gaia::VENDOR, HIGHEST_GAINS) => 7,
        (gaia::VENDOR, _) => 4,
        // The equalizer: two bytes, then seven for each of five bands.
        _ => 37,
    };
    let sent = |s: &gaia::Sent| (s.vendor, s.command()) == (frame.vendor, plain);
    frame.payload.len() <= longest && (report || gaia::SENT.iter().any(sent))
}

/// The command that lists the features: a number and a version for each.
const FEATURES: u16 = 0x0201;
/// The one that says how far each band of the equalizer goes.
const HIGHEST_GAINS: u16 = 0x0E02;
/// The first byte of a frame of `super::gaia`. No frame of the other models starts with it: they start with a small address.
const GAIA_START: u8 = 0xFF;

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct JabraScrubber {
    pending: Vec<u8>,
    /// Whether the link has the frames of `super::gaia`, by its first byte.
    gaia: Option<bool>,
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
        if self.pending.is_empty() {
            return out;
        }
        let gaia = *self
            .gaia
            .get_or_insert(self.pending.first() == Some(&GAIA_START));
        if gaia {
            self.push_gaia(&mut out);
            return out;
        }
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

    fn push_gaia(&mut self, out: &mut Scrubbed) {
        while let Some(piece) = crate::gaia::take(&mut self.pending) {
            match piece {
                crate::gaia::Piece::Junk(junk) => {
                    out.bytes
                        .resize(out.bytes.len().saturating_add(junk.len()), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                }
                crate::gaia::Piece::Frame {
                    mut raw,
                    payload_at,
                    checksum,
                } => {
                    let known = !checksum && passes_gaia(&raw, payload_at);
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

    // rule D7; the numbers are those of `gaia::tests`, the name is ours
    #[test]
    fn the_other_frames_pass_only_with_known_commands() {
        let stream = "ff 03 00 00 00 67 02 01 ff 03 00 05 00 67 03 01 00 05 01 0a 01 ff 03 00 03 00 67 0b 01 50 46 32";
        let out = JabraScrubber::new().push(&hex(stream));
        assert_eq!((out.bytes, out.masked, out.unmasked), (hex(stream), 0, 0));
        // how far the bands go, and a change of their gains
        let stream = "ff 03 00 07 00 67 0f 02 00 04 06 06 06 06 06 ff 03 00 0c 00 1d 0a 06 00 04 00 d8 ff 8a 00 00 00 00 00 00";
        let out = JabraScrubber::new().push(&hex(stream));
        assert_eq!((out.bytes, out.masked, out.unmasked), (hex(stream), 0, 0));
        // another vendor, a command of another feature, and too long an answer
        for (sent, masked) in [
            (
                "ff 03 00 02 00 1d 0b 01 41 6c",
                "ff 03 00 02 00 1d 0b 01 00 00",
            ),
            (
                "ff 03 00 02 00 67 1b 01 41 6c",
                "ff 03 00 02 00 67 1b 01 00 00",
            ),
            (
                "ff 03 00 05 00 67 0b 01 41 6c 69 63 65",
                "ff 03 00 05 00 67 0b 01 00 00 00 00 00",
            ),
        ] {
            let out = JabraScrubber::new().push(&hex(sent));
            assert_eq!((out.bytes, out.masked), (hex(masked), 1));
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
