// Uses the frame layout of `super::frame`. The masking rules are ours.

//! Masking a recorded Huawei or Honor stream, for `dcx record` fixtures (rule D7).
//!
//! A frame passes whole when it is one this app sends or reads, with a length those have. The info
//! reply also carries serial numbers and the earbuds' address, so only its firmware version, model
//! number and model name pass. An equalizer reply can hold names the user typed, so only its preset
//! numbers pass. Every other frame may hold anything (names and addresses of the user's phones, logs):
//! its fields become `00`. A masked frame gets a new CRC and counts once in [`Scrubbed::masked`].
//! Bytes outside a frame, and an unfinished frame at the end, become `00` and count once in
//! [`Scrubbed::unmasked`].

use super::frame::{HEAD, Piece, TAIL, crc, take};
use super::messages::{
    AI_AWARENESS, AI_AWARENESS_REPORT, AI_AWARENESS_SET, AWARENESS_TIME, AWARENESS_TIME_REPORT,
    AWARENESS_TIME_SET, BATTERY, BATTERY_REPORT, DOUBLE_TAP, DOUBLE_TAP_SET, EAR_EVENT, EARS, EQ,
    EQ_SET, HOLD, HOLD_MODES, HOLD_MODES_SET, HOLD_SET, INFO, LATENCY, NOISE, NOISE_SET, WEAR,
    WEAR_SET,
};
use crate::sony::scrub::Scrubbed;

/// The longest value of a setting, a battery or a wear field.
const SHORT: usize = 4;
/// The most fields such a frame has.
const MAX_FIELDS: usize = 32;

/// Whether a field with this tag may be recorded.
fn passes(command: u16, tag: u8, value: &[u8]) -> bool {
    if value.is_empty() {
        return true;
    }
    match command {
        // Firmware version, model number, model name (`11` is Honor's).
        INFO => matches!(tag, 0x07 | 0x0A | 0x0F | 0x11),
        // The preset in use, those offered and the default one; `08` holds the user's own.
        EQ => matches!(tag, 1..=4 | 0x7F) && value.len() <= MAX_FIELDS,
        BATTERY
        | BATTERY_REPORT
        | NOISE
        | NOISE_SET
        | EARS
        | EAR_EVENT
        | WEAR
        | WEAR_SET
        | LATENCY
        | AI_AWARENESS
        | AI_AWARENESS_REPORT
        | AI_AWARENESS_SET
        | AWARENESS_TIME
        | AWARENESS_TIME_REPORT
        | AWARENESS_TIME_SET
        | DOUBLE_TAP_SET
        | HOLD_SET
        | HOLD_MODES_SET => value.len() <= SHORT,
        // The two earbuds, then the bytes they offer.
        DOUBLE_TAP | HOLD | HOLD_MODES => {
            matches!(tag, 1 | 2 | 4) && value.len() == 1 || tag == 3 && value.len() <= MAX_FIELDS
        }
        EQ_SET => matches!(tag, 1 | 0x7F) && value.len() <= SHORT,
        _ => false,
    }
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct HuaweiScrubber {
    pending: Vec<u8>,
}

impl HuaweiScrubber {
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
                    if mask(&mut raw) {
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

/// Masks what may not be recorded in a whole frame and sets its CRC again; whether anything changed.
fn mask(raw: &mut [u8]) -> bool {
    let Some(body) = raw.len().checked_sub(TAIL) else {
        return false;
    };
    let command = match raw.get(4..HEAD) {
        Some([group, command]) => u16::from_be_bytes([*group, *command]),
        Some(_) | None => return false,
    };
    let changed = raw
        .get_mut(HEAD..body)
        .is_some_and(|fields| mask_fields(command, fields));
    if changed {
        let sum = crc(raw.get(..body).unwrap_or_default()).to_be_bytes();
        if let Some(end) = raw.get_mut(body..) {
            end.copy_from_slice(&sum);
        }
    }
    changed
}

fn mask_fields(command: u16, mut rest: &mut [u8]) -> bool {
    let mut changed = false;
    loop {
        let (tag, len) = match rest {
            [] => return changed,
            [tag, len, ..] if *len < 0x80 => (*tag, usize::from(*len)),
            // What does not add up, or has the long lengths no frame we read has.
            other => return zero(other) || changed,
        };
        let end = len.saturating_add(2);
        if end > rest.len() {
            return zero(rest) || changed;
        }
        let (field, after) = rest.split_at_mut(end);
        let value = field.get_mut(2..).unwrap_or_default();
        if !passes(command, tag, value) {
            changed |= zero(value);
        }
        rest = after;
    }
}

/// Sets every byte to zero; whether any was not.
fn zero(bytes: &mut [u8]) -> bool {
    let any = bytes.iter().any(|b| *b != 0);
    bytes.fill(0);
    any
}

#[cfg(test)]
mod tests {
    use super::super::frame::tests::hex;
    use super::super::frame::{Decoder, assemble};
    use super::super::messages::{Message, decode};
    use super::*;

    // rule D7. provenance: observed by others: librebuds c7b0833 test-vectors/round2, OpenFreebuds
    // d2b4905 test_low_latency.py
    #[test]
    fn the_frames_this_app_reads_and_sends_pass() {
        let known = hex(
            "5A 00 14 00 01 08 01 01 64 02 03 64 64 59 03 03 00 00 00 04 02 14 0A A5 88 \
             5A 00 07 00 2B 2A 01 02 03 00 40 62 5A 00 09 00 2B 25 01 01 00 02 01 00 DA 6A \
             5A 00 06 00 2B 6C 02 01 01 FD 41 5A 00 09 00 2B 49 7F 04 00 01 86 A0 B3 C6 \
             5A 00 14 00 2B 4A 01 01 01 02 01 01 03 04 01 02 03 09 04 01 01 08 00 74 2D \
             5A 00 10 00 01 20 01 01 01 02 01 01 03 05 01 02 07 00 FF 4B C5 \
             5A 00 16 00 2B 17 01 01 0A 02 01 0A 03 0B 00 01 02 03 04 05 06 07 08 09 0A A4 90 \
             5A 00 06 00 2B 6A 01 01 01 83 88 5A 00 09 00 2B 16 01 01 0A 02 01 FF 2D 3E",
        );
        let out = HuaweiScrubber::new().push(&known);
        assert_eq!((out.bytes, out.masked, out.unmasked), (known, 0, 0));
    }

    // The frame is built here; the layout is the FreeBuds 5 reply's.
    #[test]
    fn serial_numbers_and_the_address_are_masked_in_the_info_reply() {
        let mut fields = vec![7, 3];
        fields.extend(b"5.0");
        fields.extend([9, 6]);
        fields.extend(b"SERIAL");
        fields.extend([5, 6, 1, 2, 3, 4, 5, 6]);
        fields.extend([10, 15]);
        fields.extend(b"BTFT0013-000141");
        let raw = assemble(INFO, &fields).unwrap();
        let out = HuaweiScrubber::new().push(&raw);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        assert_eq!(out.bytes.len(), raw.len());
        assert!(!out.bytes.windows(6).any(|w| w == b"SERIAL"));
        assert!(!out.bytes.windows(3).any(|w| w == [1, 2, 3]));
        let frames = Decoder::new().push(&out.bytes);
        assert_eq!(
            decode(&frames[0]),
            Message::Info {
                firmware: Some("5.0".to_owned()),
                model: Some("BTFT0013-000141".to_owned()),
                code: None,
            }
        );
    }

    #[test]
    fn unknown_frames_names_and_junk_are_masked() {
        // a phone's name and address, and an equalizer reply with a name the user typed
        for (command, fields) in [
            (0x2B31, &b"\x04\x03abc\x09\x05phone"[..]),
            (EQ, &b"\x02\x01\x64\x08\x05phone"[..]),
            (0x0A0D, &b"\xFFphone"[..]),
        ] {
            let raw = assemble(command, fields).unwrap();
            let out = HuaweiScrubber::new().push(&raw);
            assert_eq!((out.masked, out.unmasked), (1, 0), "{command:04X}");
            assert!(!out.bytes.windows(5).any(|w| w == b"phone"));
            assert_eq!(Decoder::new().push(&out.bytes).len(), 1);
        }
        let mut s = HuaweiScrubber::new();
        let out = s.push(b"phone");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 5], 1));
        let half = s.push(&[0x5A, 0, 9]);
        assert_eq!(half.bytes, Vec::<u8>::new());
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 3], 1));
    }
}
