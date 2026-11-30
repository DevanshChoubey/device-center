// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// redmiBudsSocket.js (_encode/_extractMessage/_parseMessage, lines 134-189) and the opcodes and
// config types of redmiBudsConfig.js (:80-112); the serial-number config is ConfigType.SERIAL_NUMBER
// 0x27 (parsed at redmiBudsSocket.js:787-797), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking serial numbers, Bluetooth addresses and unknown payloads inside a recorded Xiaomi
//! byte stream, for `dc record` fixtures (rule D7).
//!
//! A [`XiaomiScrubber`] takes one direction of one link, chunk by chunk. Complete frames are
//! found with the frame codec; inside a frame only the payload is rewritten, in place and at the
//! same length (there is no checksum). By opcode:
//!
//! - opcodes we know (the ones [`super::messages`] decodes and every opcode a
//!   [`Request`](super::messages::Request) sends): the payload passes, with the same pattern
//!   masking as the Sony scrubber (the device's own address in binary in either byte order,
//!   ASCII addresses, known device names). The handshake challenge and response pass: they are
//!   protocol, not personal data, and a replay needs them;
//! - a config reply (`F3`) for config `27` (the serial number): its data becomes zeros;
//! - any other opcode: the payload becomes zeros, with opcode and length kept.
//!
//! Bytes outside a decoded frame (stray bytes, a header that is not a frame, a partial frame left
//! at the end) are passed through unchanged and counted in [`Scrubbed::unmasked`] once per
//! contiguous run, so the recording can say it was not masked.

use std::fmt;

use super::frame::{Frame, decode_frame, frame_len, is_request};
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Opcodes whose payload holds no personal data (`redmiBudsConfig.js:80-91`): device info,
/// run info, status report, auth challenge, auth confirm, set config, get config, notify.
const KNOWN_OPCODES: [u8; 8] = [0x02, 0x09, 0x0E, 0x50, 0x51, 0xF2, 0xF3, 0xF4];
/// The config type of the serial number (`ConfigType.SERIAL_NUMBER`).
const SERIAL_CONFIG: u8 = 0x27;
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;
/// Bytes before the sequence number of a request: header, kind, opcode, length.
const HEAD: usize = 7;

/// What happens to a payload, by opcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// Not known: all zeros.
    Unknown,
}

fn policy(opcode: u8) -> Policy {
    if KNOWN_OPCODES.contains(&opcode) {
        Policy::Known
    } else {
        Policy::Unknown
    }
}

/// Sets every byte of `bytes` to zero; 1 if that changed anything, else 0.
fn zero(bytes: &mut [u8]) -> u32 {
    let changed = bytes.iter().any(|&b| b != 0);
    bytes.fill(0);
    u32::from(changed)
}

/// Masks one direction of one Xiaomi link. See the module documentation.
#[derive(Clone)]
pub struct XiaomiScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// The longest pattern, in bytes.
    longest: usize,
    /// An unfinished frame, from its header.
    pending: Vec<u8>,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// A run of bytes outside any decoded frame is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for XiaomiScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("XiaomiScrubber")
    }
}

/// The start of the first frame header in `buf`, if any.
fn find_header(buf: &[u8]) -> Option<usize> {
    buf.windows(3).position(|w| w == [0xFE, 0xDC, 0xBA])
}

impl XiaomiScrubber {
    /// A scrubber for one direction of a Xiaomi link.
    pub fn new(rules: ScrubRules) -> Self {
        let longest = rules
            .names
            .iter()
            .map(Vec::len)
            .fold(ADDRESS_LEN, usize::max);
        Self {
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
            let Some(start) = find_header(rest) else {
                // A header may still be completing at the end: hold back up to two bytes of it.
                let keep = held_prefix(rest);
                let cut = rest.len().saturating_sub(keep);
                self.pass(rest.get(..cut).unwrap_or_default(), &mut out);
                self.pending = rest.get(cut..).unwrap_or_default().to_vec();
                break;
            };
            if start > 0 {
                self.pass(rest.get(..start).unwrap_or_default(), &mut out);
                at = at.saturating_add(start);
                continue;
            }
            let total = match frame_len(rest) {
                Ok(Some(total)) => total,
                Ok(None) => {
                    self.pending = rest.to_vec();
                    break;
                }
                Err(_) => {
                    // Not a frame header: the first byte is stray.
                    self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                    at = at.saturating_add(1);
                    continue;
                }
            };
            let Some(raw) = rest.get(..total) else {
                self.pending = rest.to_vec();
                break;
            };
            if let Ok(frame) = decode_frame(raw) {
                self.frame(raw, &frame, &mut out);
                at = at.saturating_add(total);
            } else {
                // Not a frame after all: nothing in it is known to be safe. Pass one byte (it
                // opens a counted run) and look for a real frame inside.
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

    /// A complete frame that decodes: its payload masked by its opcode.
    fn frame(&mut self, raw: &[u8], frame: &Frame, out: &mut Scrubbed) {
        let mut bytes = raw.to_vec();
        let start = HEAD
            .saturating_add(1)
            .saturating_add(usize::from(!is_request(frame.kind)));
        let end = bytes.len().saturating_sub(1);
        let masked = match bytes.get_mut(start..end) {
            Some(payload) => match policy(frame.opcode) {
                Policy::Known => self.mask_known(frame.opcode, payload),
                Policy::Unknown => zero(payload),
            },
            None => 0,
        };
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        out.masked = out.masked.saturating_add(masked);
        out.bytes.extend_from_slice(&bytes);
    }

    /// Masks a known payload in place; returns how many things were masked.
    fn mask_known(&mut self, opcode: u8, payload: &mut [u8]) -> u32 {
        let mut masked = 0u32;
        // A config reply's data starts after `b0 b1 config` (`_decodeGetConfig` :562-567).
        if opcode == 0xF3
            && payload.get(2) == Some(&SERIAL_CONFIG)
            && let Some(data) = payload.get_mut(3..)
        {
            masked = masked.saturating_add(zero(data));
        }
        masked.saturating_add(self.mask_patterns(payload))
    }

    /// Masks the address and name patterns in a payload in place; returns how many.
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
        // is reported whether or not a pattern is found in it.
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

/// How many trailing bytes of `buf` are a proper prefix of the frame header.
fn held_prefix(buf: &[u8]) -> usize {
    const HEADER: [u8; 3] = [0xFE, 0xDC, 0xBA];
    (1..HEADER.len())
        .rev()
        .find(|&n| {
            buf.len()
                .checked_sub(n)
                .and_then(|s| buf.get(s..))
                .is_some_and(|tail| HEADER.get(..n) == Some(tail))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
