// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// galaxyBudsSocket.js (_encode/_decode, SOM/EOM, lines 30-135) and the message ids of
// galaxyBudsConfig.js (GalaxyBudsMsgIds, lines 82-112), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The serial-number ids are DEBUG_SERIAL 0x29 and
// CRADLE_SERIAL 0xCD (galaxyBudsConfig.js:83,112), parsed at galaxyBudsSocket.js:234-249 and
// requested at :700.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking serial numbers, Bluetooth addresses and unknown payloads inside a recorded Galaxy Buds
//! byte stream, for `dcx record` fixtures (rule D7).
//!
//! A [`GalaxyScrubber`] takes one direction of one link, chunk by chunk. Complete frames are
//! found with [`frame_len`] and checked with [`decode_frame`]; inside a frame only the payload is
//! rewritten, in place and at the same length, and then only the two CRC bytes are recomputed.
//! The start marker, the header (its flag bits included) and the end marker are never
//! re-encoded. By message id:
//!
//! - ids we know carry no personal data (the ids [`super::messages`] decodes and every id a
//!   [`Request`](super::messages::Request) sends): their payload passes, with the same pattern
//!   masking as the Sony scrubber (the device's own address in binary in either byte order, ASCII
//!   addresses, known device names);
//! - 0x29 (debug serial) and 0xCD (cradle serial): the payload becomes `*` bytes;
//! - 0x26 (all data, which holds both earbuds' addresses) and any other id: the payload becomes
//!   zeros, with id and length kept.
//!
//! Every payload changed counts once in [`Scrubbed::masked`] (a known payload counts each pattern
//! masked).
//!
//! Bytes outside a decoded frame (stray bytes, a start marker that is not a frame, a frame that
//! does not decode, a partial frame left at the end) are passed through unchanged. Each
//! contiguous run of them counts as at least 1 in [`Scrubbed::unmasked`], across chunk
//! boundaries, whatever it holds (a mis-framed stream must not be recorded with no warning);
//! they are also checked for the same patterns, and each hit counts too. So the recording can
//! say it was not masked. A frame is held back until
//! its end arrives, so chunks that split a frame come out joined.

use std::fmt;

use super::frame::{Framing, crc16, decode_frame, frame_len};
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Message ids whose payload holds no personal data and passes: the ids `messages.rs` decodes
/// (0x60, 0x61, 0x68, 0x77, 0x81, 0x84, 0x90, 0x92, 0x9B, 0x42) and every id a `Request` sends
/// (among them 0x80 and 0x98, the one-byte on/off forms of the Buds, Buds+ and Buds Live, 0x85, the
/// one-byte low latency switch, 0x86, the equalizer preset number, and 0xA0 and 0xA1, find my
/// earbuds, which carry nothing)
/// (`GalaxyBudsMsgIds`, `galaxyBudsConfig.js:82-112`).
const KNOWN_IDS: [u8; 27] = [
    0x42, 0x60, 0x61, 0x68, 0x6F, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x80, 0x81, 0x82, 0x83, 0x84, 0x85,
    0x86, 0x88, 0x8B, 0x8F, 0x90, 0x92, 0x95, 0x98, 0x9B, 0xA0, 0xA1,
];
// 0x56 is not listed: it is Samsung's RF test command, not the equalizer, and is never sent.
/// Ids we decode or send whose payload holds the earbuds' Bluetooth addresses: never passed, their
/// payload is zeroed like an unknown id's. 0x26 (`DEBUG_GET_ALL_DATA`) carries the local and the
/// peer address after the firmware version (`GalaxyBudsClient` `DebugGetAllDataDecoder.cs`, commit
/// 591e7243a676065677c948d85ba343ebeaeeb2a6).
const ADDRESS_IDS: [u8; 1] = [0x26];
/// The debug serial number message.
const DEBUG_SERIAL: u8 = 0x29;
/// The cradle (case) serial number message.
const CRADLE_SERIAL: u8 = 0xCD;
/// Bytes before the id: start marker and the two header bytes.
const HEAD: usize = 3;
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;

/// What happens to a payload, by message id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// A serial number: all `*`.
    Serial,
    /// Not known: all zeros.
    Unknown,
}

fn policy(id: u8) -> Policy {
    if id == DEBUG_SERIAL || id == CRADLE_SERIAL {
        Policy::Serial
    } else if ADDRESS_IDS.contains(&id) {
        Policy::Unknown
    } else if KNOWN_IDS.contains(&id) {
        Policy::Known
    } else {
        Policy::Unknown
    }
}

/// The start marker of a framing (`galaxyBudsSocket.js:36-39`).
fn som(framing: Framing) -> u8 {
    match framing {
        Framing::Standard => 0xFD,
        Framing::Legacy => 0xFE,
    }
}

/// Sets every byte of `payload` to `with`; 1 if that changed anything, else 0.
fn fill(payload: &mut [u8], with: u8) -> u32 {
    let changed = payload.iter().any(|&b| b != with);
    payload.fill(with);
    u32::from(changed)
}

/// Masks one direction of one Galaxy Buds link. See the module documentation.
#[derive(Clone)]
pub struct GalaxyScrubber {
    framing: Framing,
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// The longest pattern, in bytes.
    longest: usize,
    /// An unfinished frame, from its start marker.
    pending: Vec<u8>,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// A run of bytes outside any decoded frame is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for GalaxyScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GalaxyScrubber")
    }
}

impl GalaxyScrubber {
    /// The framing of its stream.
    #[must_use]
    pub fn framing(&self) -> Framing {
        self.framing
    }

    /// A scrubber for a stream with this framing.
    pub fn new(rules: ScrubRules, framing: Framing) -> Self {
        let longest = rules
            .names
            .iter()
            .map(Vec::len)
            .fold(ADDRESS_LEN, usize::max);
        Self {
            framing,
            inner: Scrubber::unframed(rules),
            longest,
            pending: Vec::new(),
            tail: Vec::new(),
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
            let Some(start) = rest.iter().position(|&b| b == som(self.framing)) else {
                self.pass(rest, &mut out);
                break;
            };
            if start > 0 {
                self.pass(rest.get(..start).unwrap_or_default(), &mut out);
                at = at.saturating_add(start);
                continue;
            }
            let total = match frame_len(self.framing, rest) {
                Ok(Some(total)) => total,
                Ok(None) => {
                    // The header is not complete yet.
                    self.pending = rest.to_vec();
                    break;
                }
                Err(_) => {
                    // Not a frame header: the marker byte is stray.
                    self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                    at = at.saturating_add(1);
                    continue;
                }
            };
            let Some(raw) = rest.get(..total) else {
                self.pending = rest.to_vec();
                break;
            };
            if let Ok(frame) = decode_frame(self.framing, raw) {
                self.frame(raw, frame.id, frame.payload, &mut out);
                at = at.saturating_add(total);
            } else {
                // Not a frame after all (or damaged): nothing in it is known to be safe.
                // Pass the marker (it opens a counted run) and look for a real frame inside.
                self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                at = at.saturating_add(1);
            }
        }
        out
    }

    /// Ends the stream: a frame still held back is passed through (and counted).
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        let fragment = std::mem::take(&mut self.pending);
        self.pass(&fragment, &mut out);
        out
    }

    /// A complete frame that decodes: its payload masked by its id, the CRC encoded again.
    fn frame(&mut self, raw: &[u8], id: u8, mut payload: Vec<u8>, out: &mut Scrubbed) {
        let masked = match policy(id) {
            Policy::Known => self.mask_patterns(&mut payload),
            Policy::Serial => fill(&mut payload, b'*'),
            Policy::Unknown => fill(&mut payload, 0),
        };
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        let (Some(head), Some(foot)) = (raw.get(..HEAD), raw.last()) else {
            out.bytes.extend_from_slice(raw);
            return;
        };
        if masked == 0 {
            out.bytes.extend_from_slice(raw);
            return;
        }
        out.masked = out.masked.saturating_add(masked);
        let mut body = Vec::with_capacity(payload.len().saturating_add(1));
        body.push(id);
        body.extend_from_slice(&payload);
        out.bytes.extend_from_slice(head);
        out.bytes.extend_from_slice(&body);
        out.bytes.extend_from_slice(&crc16(&body).to_le_bytes());
        out.bytes.push(*foot);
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

    /// Bytes passed through unmasked: counts what they hold, including a pattern that started in
    /// the previous unmasked bytes.
    fn pass(&mut self, bytes: &[u8], out: &mut Scrubbed) {
        if bytes.is_empty() {
            return;
        }
        out.bytes.extend_from_slice(bytes);
        // A correctly framed stream has nothing outside its frames, so every run of such bytes
        // is reported whether or not a pattern is found in it: it may hold a serial or any other
        // payload that was never decoded.
        if !self.in_run {
            self.in_run = true;
            out.unmasked = out.unmasked.saturating_add(1);
        }
        let mut window = std::mem::take(&mut self.tail);
        let before = self.inner.hits(&window).len();
        window.extend_from_slice(bytes);
        let found = self.inner.hits(&window).len().saturating_sub(before);
        out.unmasked = out
            .unmasked
            .saturating_add(u32::try_from(found).unwrap_or(u32::MAX));
        let keep = self.longest.saturating_sub(1);
        let start = window.len().saturating_sub(keep);
        self.tail = window.get(start..).unwrap_or_default().to_vec();
    }
}

#[cfg(test)]
mod tests;
