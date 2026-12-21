// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// redmiBuds/redmiBudsSocket.js (`_extractMessage` :149-177), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The masking rules are ours.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking a recorded Xiaomi stream, for `dcx record` fixtures (rule D7).
//!
//! The handshake, our own requests, and the values this app reads pass: firmware, ids and battery
//! of a target info reply, the battery of a report, and the four settings it reads. Every other
//! value keeps its length and becomes `00` (a name, a serial number, an address); each frame with
//! such a value counts once in [`Scrubbed::masked`]. Bytes outside a frame, and an unfinished
//! frame at the end, become `00` and count once in [`Scrubbed::unmasked`].
//!
//! Frames are rebuilt with the module's own builder, not the guard: a recording holds frames this
//! app never sends.

use super::frame::{Decoder, Frame, assemble, decode_frame, frame_len, is_request};
use super::messages::{
    Config, OP_CHALLENGE, OP_GET, OP_PUSH, OP_REPORT, OP_SET, OP_SET_INFO, OP_TARGET_INFO,
    OP_VERDICT,
};
use crate::sony::scrub::Scrubbed;

const HEADER: [u8; 3] = [0xFE, 0xDC, 0xBA];

/// Zeroes the values of `len | kind | value` attributes whose kind is not in `keep`; `false` when
/// the attributes do not walk to the end (then nothing is changed).
fn mask_attributes(data: &mut [u8], keep: &[u8], wide: bool) -> Option<bool> {
    let head = if wide { 3 } else { 2 };
    let mut at = 0usize;
    let mut changed = false;
    let mut spans = Vec::new();
    while at < data.len() {
        let len = usize::from(*data.get(at)?);
        let end = at.checked_add(len)?.checked_add(1)?;
        let kind = if wide {
            let id = u16::from_be_bytes([
                *data.get(at.checked_add(1)?)?,
                *data.get(at.checked_add(2)?)?,
            ]);
            u8::try_from(id).unwrap_or(u8::MAX)
        } else {
            *data.get(at.checked_add(1)?)?
        };
        if end > data.len() || len.saturating_add(1) < head {
            return None;
        }
        if !keep.contains(&kind) {
            spans.push((at.saturating_add(head), end));
        }
        at = end;
    }
    for (from, to) in spans {
        if let Some(value) = data.get_mut(from..to) {
            changed |= value.iter().any(|b| *b != 0);
            value.fill(0);
        }
    }
    Some(changed)
}

/// Masks one frame's payload; returns whether anything was masked.
fn mask(frame: &mut Frame) -> bool {
    let read: Vec<u8> = Config::ALL
        .iter()
        .filter_map(|c| u8::try_from(c.id()).ok())
        .collect();
    let request = is_request(frame.kind);
    let outcome = match (frame.opcode, request) {
        (OP_CHALLENGE | OP_VERDICT | OP_SET, _) | (OP_TARGET_INFO | OP_GET, true) => Some(false),
        (OP_TARGET_INFO, false) => mask_attributes(&mut frame.payload, &[0x01, 0x03, 0x07], false),
        // The noise control mode.
        (OP_SET_INFO, true) => mask_attributes(&mut frame.payload, &[0x04], false),
        (OP_REPORT, true) => mask_attributes(&mut frame.payload, &[0x00], false),
        (OP_GET, false) | (OP_PUSH, true) => mask_attributes(&mut frame.payload, &read, true),
        _ => None,
    };
    outcome.unwrap_or_else(|| {
        let any = frame.payload.iter().any(|b| *b != 0);
        frame.payload.fill(0);
        any
    })
}

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct XiaomiScrubber {
    pending: Vec<u8>,
}

impl XiaomiScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        self.pending.extend_from_slice(bytes);
        let mut out = Scrubbed::default();
        loop {
            let start = self.pending.windows(3).position(|w| w == HEADER);
            let junk = start.unwrap_or_else(|| {
                // Keep a possible start of a header for the next chunk.
                let keep = (1..3)
                    .rev()
                    .find(|n| self.pending.ends_with(HEADER.get(..*n).unwrap_or_default()))
                    .unwrap_or(0);
                self.pending.len().saturating_sub(keep)
            });
            if junk > 0 {
                self.pending.drain(..junk);
                out.bytes.resize(out.bytes.len().saturating_add(junk), 0);
                out.unmasked = out.unmasked.saturating_add(1);
            }
            if start.is_none() {
                break;
            }
            let total = match frame_len(&self.pending) {
                Ok(Some(total)) if total <= self.pending.len() => total,
                Ok(_) => break,
                Err(_) => {
                    // Not a frame: its first byte is junk.
                    self.pending.drain(..1);
                    out.bytes.push(0);
                    out.unmasked = out.unmasked.saturating_add(1);
                    continue;
                }
            };
            let raw: Vec<u8> = self.pending.drain(..total).collect();
            if let Ok(mut frame) = decode_frame(&raw) {
                if mask(&mut frame) {
                    out.masked = out.masked.saturating_add(1);
                }
                let rebuilt = assemble(&frame).unwrap_or_else(|_| vec![0; raw.len()]);
                out.bytes.extend(rebuilt);
            } else {
                out.bytes
                    .resize(out.bytes.len().saturating_add(raw.len()), 0);
                out.unmasked = out.unmasked.saturating_add(1);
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

/// Whether `bytes` decode as Xiaomi frames (used by tests of recordings).
#[must_use]
pub fn decodes(bytes: &[u8]) -> bool {
    Decoder::new().push(bytes).iter().all(Result::is_ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .filter_map(|i| s.get(i..i.saturating_add(2)))
            .filter_map(|b| u8::from_str_radix(b, 16).ok())
            .collect()
    }

    // derived-doc: thetriu/OpenXia docs/auth-validation-results.md:63-114 and
    // docs/feature-capture-findings.md:59-62, f2650cf, read 2026-12-05; rule D7
    #[test]
    fn the_handshake_and_read_values_pass() {
        for raw in [
            "fedcbac4500012000167c6697351ff4aec29cdbaabf2fbe346ef",
            "fedcba0750001300000112953ffa34f0b875cd3b6850b974856cef",
            "fedcba04f3000b000704000b000003000c00ef",
            "fedcbac7f400050203000706ef",
            "fedcbac70e000603040064c664ef",
            // provenance: derived-doc: Sam11112222/xiaomi-buds-watch-control
            // app/src/test/java/ProtocolSelfTest.java:56 (noise control), c4f9e0f, read 2026-12-21
            "fedcbac408000401020402ef",
        ] {
            let out = XiaomiScrubber::new().push(&hex(raw));
            assert_eq!(
                (out.bytes, out.masked, out.unmasked),
                (hex(raw), 0, 0),
                "{raw}"
            );
        }
    }

    // derived-doc: the attributes of thetriu/OpenXia docs/auth-validation-results.md:380-392 (a
    // target info reply: name, version, ids, battery), f2650cf, read 2026-12-05; framing ours
    #[test]
    fn the_name_in_a_target_info_reply_is_zeroed() {
        let name = b"Redmi Buds 6 Play";
        let mut payload = vec![u8::try_from(name.len() + 1).unwrap_or(0), 0x00];
        payload.extend_from_slice(name);
        payload.extend(hex("050120222022"));
        payload.extend(hex("05032717509b"));
        payload.extend(hex("0407e4ff64"));
        let frame = Frame {
            kind: 0x04,
            opcode: 0x02,
            status: Some(0),
            seq: 2,
            payload,
        };
        let raw = assemble(&frame).unwrap_or_default();
        let out = XiaomiScrubber::new().push(&raw);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        let masked = decode_frame(&out.bytes).map_or_else(|_| Vec::new(), |f| f.payload);
        assert_eq!(masked.get(2..19), Some(&[0u8; 17][..]));
        assert_eq!(masked.get(19..), raw.get(28..raw.len().saturating_sub(1)));
    }

    #[test]
    fn a_serial_number_and_unknown_frames_are_zeroed() {
        let reply = |opcode, payload: &str| {
            assemble(&Frame {
                kind: 0x04,
                opcode,
                status: Some(0),
                seq: 3,
                payload: hex(payload),
            })
            .unwrap_or_default()
        };
        let payload = |bytes: &[u8]| decode_frame(bytes).map_or_else(|_| Vec::new(), |f| f.payload);
        // A settings reply with the serial number (0x27) beside the equalizer.
        let out = XiaomiScrubber::new().push(&reply(0xF3, "03000706050027313233"));
        assert_eq!(out.masked, 1);
        assert_eq!(payload(&out.bytes), hex("03000706050027000000"));
        // Run info carries addresses: all of it goes.
        let out = XiaomiScrubber::new().push(&reply(0x09, "0700112233445566"));
        assert_eq!(out.masked, 1);
        assert_eq!(payload(&out.bytes), vec![0; 8]);
    }

    #[test]
    fn bytes_outside_a_frame_are_zeroed_and_counted() {
        let mut s = XiaomiScrubber::new();
        let out = s.push(b"name\xFE\xDC");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 4], 1));
        let end = s.finish();
        assert_eq!((end.bytes, end.unmasked), (vec![0; 2], 1));
        assert_eq!(XiaomiScrubber::new().finish(), Scrubbed::default());
    }
}
