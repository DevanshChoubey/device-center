// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// nothingBuds/nothingBudsSocket.js (_encode :104-121, _extractMessage :137-173) and the message
// types of nothingBuds/nothingBudsConfig.js (PayloadType :51-135; serial 0x4006, connected hosts
// 0x4028, 0xE00E and 0xF01B), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking serial numbers, host addresses and names, and unknown payloads inside a recorded
//! Nothing byte stream, for `dcx record` fixtures (rule D7).
//!
//! A [`NothingScrubber`] takes one direction of one link, chunk by chunk. Complete frames are
//! found with the frame codec; inside a frame only the payload is rewritten, in place and at the
//! same length, and the CRC is computed again when the frame had one. By message type:
//!
//! - the serial (`0x4006`) and the connected-hosts messages (`0x4028`, `0xE00E`, `0xF01B`, which
//!   carry host addresses and names): the whole payload becomes `*` bytes;
//! - types the app knows ([`kind::is_listed`]): the payload passes, with the same pattern masking
//!   as the Sony scrubber (the device's own address in binary in either byte order, ASCII
//!   addresses, known device names);
//! - any other type: the payload becomes zeros, with type and length kept.
//!
//! Every payload changed counts once in [`Scrubbed::masked`] (a known payload counts each pattern
//! masked).
//!
//! Bytes outside a frame (stray bytes, a start byte that is not a frame, a frame with a bad CRC,
//! a partial frame left at the end) become zeros, each run counted once in [`Scrubbed::masked`];
//! nothing the scrubber did not understand is recorded. A frame is held back until its end
//! arrives, so chunks that split a frame come out joined.

use std::fmt;

use super::frame::{Scan, scan};
use super::message::kind;
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// The byte a masked serial or host payload becomes.
const MASK: u8 = b'*';
/// The frame start byte.
const START: u8 = 0x55;

/// What happens to a payload, by message type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// A serial number or a host list: all `*`.
    Personal,
    /// Not known: all zeros.
    Unknown,
}

fn policy(message: u16) -> Policy {
    match message {
        kind::SERIAL_RET
        | kind::DUAL_DEVICES_RET
        | kind::DUAL_DEVICES_PUSH
        | kind::DUAL_DEVICES_SET => Policy::Personal,
        other if kind::is_listed(other) => Policy::Known,
        _ => Policy::Unknown,
    }
}

/// Sets every byte of `payload` to `with`; 1 if that changed anything, else 0.
fn fill(payload: &mut [u8], with: u8) -> u32 {
    let changed = payload.iter().any(|&b| b != with);
    payload.fill(with);
    u32::from(changed)
}

/// Masks one direction of one Nothing link. See the module documentation.
#[derive(Clone)]
pub struct NothingScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// An unfinished frame, from its start byte.
    pending: Vec<u8>,
    /// A run of zeroed bytes is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for NothingScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NothingScrubber")
    }
}

impl NothingScrubber {
    /// A scrubber for one direction of one link.
    #[must_use]
    pub fn new(rules: ScrubRules) -> Self {
        Self {
            inner: Scrubber::unframed(rules),
            pending: Vec::new(),
            in_run: false,
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        let mut buf = std::mem::take(&mut self.pending);
        buf.extend_from_slice(bytes);
        let mut at = 0usize;
        while let Some(rest) = buf.get(at..).filter(|r| !r.is_empty()) {
            let Some(start) = rest.iter().position(|&b| b == START) else {
                self.zero(rest.len(), &mut out);
                break;
            };
            if start > 0 {
                self.zero(start, &mut out);
                at = at.saturating_add(start);
                continue;
            }
            match scan(rest) {
                Scan::Incomplete => {
                    self.pending = rest.to_vec();
                    break;
                }
                Scan::Bad(_) => {
                    // Not a frame after all: nothing in it is known to be safe. Zero the start
                    // byte and look for a real frame inside.
                    self.zero(1, &mut out);
                    at = at.saturating_add(1);
                }
                Scan::Frame { frame, used } => {
                    self.in_run = false;
                    self.frame(rest.get(..used).unwrap_or_default(), frame, &mut out);
                    at = at.saturating_add(used);
                }
            }
        }
        out
    }

    /// Ends the stream: a frame still held back is zeroed (and counted).
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        let fragment = std::mem::take(&mut self.pending);
        self.zero(fragment.len(), &mut out);
        out
    }

    /// `len` bytes that are not a frame: zeros, one count per run.
    fn zero(&mut self, len: usize, out: &mut Scrubbed) {
        if len == 0 {
            return;
        }
        out.bytes.extend(std::iter::repeat_n(0u8, len));
        if !self.in_run {
            self.in_run = true;
            out.masked = out.masked.saturating_add(1);
        }
    }

    /// A complete frame: its payload masked by its type, the CRC computed again.
    fn frame(&mut self, raw: &[u8], mut frame: super::frame::Frame, out: &mut Scrubbed) {
        let masked = match policy(frame.kind) {
            Policy::Known => self.mask_patterns(&mut frame.payload),
            Policy::Personal => fill(&mut frame.payload, MASK),
            Policy::Unknown => fill(&mut frame.payload, 0),
        };
        if masked == 0 {
            out.bytes.extend_from_slice(raw);
            return;
        }
        out.masked = out.masked.saturating_add(masked);
        if let Ok(mut bytes) = frame.to_wire() {
            // A frame that came without its CRC stays without it.
            bytes.truncate(raw.len());
            out.bytes.extend_from_slice(&bytes);
        } else {
            // Cannot happen (the frame was decoded within the cap); never pass the raw bytes of
            // a payload that was meant to be masked.
            out.bytes.extend(std::iter::repeat_n(0u8, raw.len()));
        }
    }

    /// Masks the patterns in a known payload in place; returns how many.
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
mod tests;
