// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsSocket.js
// (processData, lines 31-78) and the message group and code constants of gfpsConfig.js
// (lines 7-23), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The masking rules are our own
// design (BudsLink has no recorder).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking addresses, identifiers and unknown payloads inside a recorded Fast Pair message stream,
//! for `dcx record` fixtures (rule D7).
//!
//! A [`GfpsScrubber`] takes one direction of one link, chunk by chunk. Complete frames are found
//! with the frame [`Decoder`], and each is encoded again after its payload is rewritten in place
//! at the same length. By group and code:
//!
//! - kept, with the same pattern masking as the Sony scrubber (the device's own address in binary
//!   in either byte order, ASCII addresses, known device names): battery `03 03`, firmware
//!   `03 09`, model ID `03 01`, the first four bytes of the noise control messages `08 11`, `08 12`
//!   and `08 13`, and the answers to a SET that we can read (`ff 01`, `ff 02`);
//! - zeroed: the rest of a noise control message (a phone's SET ends with a nonce and an
//!   authentication code), the BLE address `03 02`, the FHN ephemeral identifier `03 0B`, and every other
//!   group and code (we cannot read it, so it may hold anything).
//!
//! Every payload changed counts once in [`Scrubbed::masked`]. A frame is held back until it is
//! complete, so chunks that split a frame come out joined. Bytes the decoder drops after a
//! frame that announces more than the payload limit, and an unfinished frame at the end of the
//! stream, are not recorded and count once each in [`Scrubbed::unmasked`], so the recording says
//! it is incomplete.

use std::fmt;

use super::frame::{Decoder, Frame, FrameError, assemble};
use super::messages::answer_to_set;
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Group of device information messages.
const GROUP_DEVICE_INFO: u8 = 0x03;
/// Group of hearable control messages.
const GROUP_HEARABLE_CONTROL: u8 = 0x08;

/// The version, the two mode bytes and the state of a noise control message.
const NOISE_CONTROL_BYTES: usize = 4;

/// How many leading payload bytes hold no personal data and pass.
fn kept(frame: &Frame) -> usize {
    let len = frame.payload.len();
    match (frame.group, frame.code) {
        (GROUP_DEVICE_INFO, 0x01 | 0x03 | 0x09) => len,
        (GROUP_HEARABLE_CONTROL, 0x11..=0x13) => len.min(NOISE_CONTROL_BYTES),
        _ if answer_to_set(frame).is_some() => len,
        _ => 0,
    }
}

/// Masks one direction of one Fast Pair message stream link. See the module documentation.
#[derive(Clone)]
pub struct GfpsScrubber {
    decoder: Decoder,
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for GfpsScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GfpsScrubber")
    }
}

impl GfpsScrubber {
    /// A scrubber with these rules.
    pub fn new(rules: ScrubRules) -> Self {
        Self {
            decoder: Decoder::new(),
            inner: Scrubber::unframed(rules),
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        for result in self.decoder.push(bytes) {
            match result {
                Ok(frame) => self.frame(frame, &mut out),
                Err(FrameError::TooLong { .. } | FrameError::Refused(_)) => {
                    out.unmasked = out.unmasked.saturating_add(1);
                }
            }
        }
        out
    }

    /// Ends the stream: an unfinished frame is not recorded, and counts as unmasked.
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        if self.decoder.buffered() > 0 {
            out.unmasked = 1;
        }
        out
    }

    fn frame(&mut self, mut frame: Frame, out: &mut Scrubbed) {
        let kept = kept(&frame);
        let mut masked = 0u32;
        if let Some(rest) = frame.payload.get_mut(kept..)
            && rest.iter().any(|&b| b != 0)
        {
            rest.fill(0);
            masked = 1;
        }
        masked = masked.saturating_add(self.mask_patterns(&mut frame.payload));
        out.masked = out.masked.saturating_add(masked);
        // A decoded frame always fits the limit, so it encodes.
        if let Ok(bytes) = assemble(&frame) {
            out.bytes.extend_from_slice(&bytes);
        }
    }

    /// Masks the patterns in a kept payload in place; returns how many.
    fn mask_patterns(&mut self, payload: &mut [u8]) -> u32 {
        let mut masked = 0u32;
        for (start, len, hit) in self.inner.hits(payload) {
            let Some(window) = payload.get_mut(start..start.saturating_add(len)) else {
                continue;
            };
            match hit {
                Hit::Address => {
                    let sep = window.get(2).copied().unwrap_or(b':');
                    let replacement = self.inner.placeholder(window, sep);
                    window.copy_from_slice(&replacement);
                }
                Hit::RawAddress { reversed } => {
                    let mut replacement = RAW_PLACEHOLDER;
                    if reversed {
                        replacement.reverse();
                    }
                    window.copy_from_slice(&replacement);
                }
                Hit::Name => window.fill(NAME_MASK),
            }
            masked = masked.saturating_add(1);
        }
        masked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

    fn scrubber() -> GfpsScrubber {
        GfpsScrubber::new(ScrubRules {
            address: ADDRESS,
            names: vec![b"Trail Buds".to_vec()],
        })
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation
    // (`03 02` carries the 6-byte BLE address, `03 0B` the 24-byte ephemeral identifier), read
    // 2026-11-30; the masking rule is ours (plan Task 4)
    #[test]
    fn ble_address_and_eid_are_masked() {
        let mut address = vec![0x03, 0x02, 0x00, 0x06];
        address.extend_from_slice(&ADDRESS);
        let out = scrubber().push(&address);
        assert_eq!(out.bytes, [0x03, 0x02, 0x00, 0x06, 0, 0, 0, 0, 0, 0]);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        let mut reversed = ADDRESS;
        reversed.reverse();
        assert!(!contains(&out.bytes, &ADDRESS) && !contains(&out.bytes, &reversed));

        let mut eid = vec![0x03, 0x0b, 0x00, 0x18];
        eid.extend_from_slice(&[0x5a; 24]);
        let out = scrubber().push(&eid);
        assert!(!contains(&out.bytes, &[0x5a; 4]));
        assert_eq!(out.bytes.len(), 28);
        assert_eq!((out.masked, out.unmasked), (1, 0));
    }

    // derived-upstream: gfpsSocket.js _parseData :84-150 (the messages decoded), c7d169b; the
    // frames are the Task 2 rows
    #[test]
    fn battery_and_anc_pass_unchanged() {
        let frames: [&[u8]; 4] = [
            &[0x03, 0x03, 0x00, 0x03, 0x57, 0x41, 0x7f],
            &[0x08, 0x13, 0x00, 0x04, 0x01, 0xe8, 0xe8, 0x08],
            &[0x08, 0x12, 0x00, 0x04, 0x01, 0xe8, 0xe8, 0x80],
            &[0x08, 0x11, 0x00, 0x00],
        ];
        for frame in frames {
            let out = scrubber().push(frame);
            assert_eq!(out.bytes, frame);
            assert_eq!((out.masked, out.unmasked), (0, 0));
        }
    }

    // plan call 6 and Task 4: what we cannot read may hold anything
    #[test]
    fn unknown_payload_is_masked() {
        let out = scrubber().push(&[0xff, 0x01, 0x00, 0x02, 0x08, 0x12]);
        assert_eq!(out.bytes, [0xff, 0x01, 0x00, 0x02, 0x00, 0x00]);
        assert_eq!(out.masked, 1);
    }

    // observed: docs/gfps-id-audit.md (a Pixel Buds Pro 2 accepts and refuses a SET), read 2026-12-05
    #[test]
    fn the_answer_to_a_set_passes() {
        let frames: [&[u8]; 2] = [
            &[0xff, 0x01, 0x00, 0x06, 0x08, 0x12, 0x01, 0xe8, 0xe8, 0x80],
            &[0xff, 0x02, 0x00, 0x03, 0x02, 0x08, 0x12],
        ];
        for frame in frames {
            let out = scrubber().push(frame);
            assert_eq!(out.bytes, frame);
            assert_eq!(out.masked, 0);
        }
        // the same answer to another message is not one we read
        let out = scrubber().push(&[0xff, 0x02, 0x00, 0x03, 0x02, 0x04, 0x01]);
        assert_eq!(out.bytes, [0xff, 0x02, 0x00, 0x03, 0, 0, 0]);
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/mac
    // (a message ends with an 8-byte nonce and an 8-byte code), read 2026-12-05
    #[test]
    fn the_end_of_a_phones_set_is_masked() {
        let mut set = vec![0x08, 0x12, 0x00, 0x14, 0x01, 0xe8, 0xe8, 0x80];
        set.extend_from_slice(&[0x5a; 16]);
        let out = scrubber().push(&set);
        assert_eq!(out.bytes.get(..8), set.get(..8));
        assert_eq!(out.bytes.get(8..), Some(&[0u8; 16][..]));
        assert_eq!(out.masked, 1);
    }

    #[test]
    fn address_in_firmware_text_is_masked() {
        let text = b"fw 02:00:00:00:00:07 ok";
        let mut frame = vec![0x03, 0x09, 0x00, u8::try_from(text.len()).unwrap()];
        frame.extend_from_slice(text);
        let out = scrubber().push(&frame);
        assert_eq!(out.bytes.len(), frame.len());
        assert!(!contains(&out.bytes, b"00:00:00:00:07"));
        assert!(contains(&out.bytes, b"fw 02:00:00:00:00:01 ok"));
        assert_eq!((out.masked, out.unmasked), (1, 0));
    }

    #[test]
    fn name_in_firmware_text_is_masked() {
        let text = b"Trail Buds 1.0";
        let mut frame = vec![0x03, 0x09, 0x00, u8::try_from(text.len()).unwrap()];
        frame.extend_from_slice(text);
        let out = scrubber().push(&frame);
        assert!(!contains(&out.bytes, b"Trail"));
        assert_eq!(out.masked, 1);
    }

    #[test]
    fn split_frames_come_out_joined() {
        let mut s = scrubber();
        let whole = [0x03, 0x03, 0x00, 0x03, 0x57, 0x41, 0x7f];
        assert_eq!(s.push(&whole[..3]).bytes, Vec::<u8>::new());
        assert_eq!(s.push(&whole[3..]).bytes, whole);
    }

    // plan Task 4: bytes after a TooLong are not recorded and count as unmasked
    #[test]
    fn too_long_and_unfinished_count_as_unmasked() {
        let mut s = scrubber();
        let out = s.push(&[0x03, 0x09, 0x04, 0x01, 0x41]);
        assert_eq!(out.bytes, Vec::<u8>::new());
        assert_eq!(out.unmasked, 1);
        let mut s = scrubber();
        assert_eq!(s.push(&[0x03, 0x03, 0x00]).bytes, Vec::<u8>::new());
        assert_eq!(s.finish().unmasked, 1);
        assert_eq!(scrubber().finish().unmasked, 0);
    }
}
