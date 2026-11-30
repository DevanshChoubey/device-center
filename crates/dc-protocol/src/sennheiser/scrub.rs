// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js and senhBudsConfig.js (c7d169b),
// GPL-3.0-or-later: the frame layout (`senhBudsSocket.js:113-128`), the QCOM serial reply
// (`senhBudsConfig.js:26-29`, parsed at `senhBudsSocket.js:196-200`, `:618-624`) and the
// paired-device info reply `0x1501` (`senhBudsConfig.js:190-191`).
// Same shape as the Galaxy scrubber (`galaxy/scrub.rs`), without a checksum to recompute.

//! Masking serial numbers, paired-device data, Bluetooth addresses and unknown payloads inside a
//! recorded Sennheiser byte stream, for `dc record` fixtures (rule D7).
//!
//! A [`SennheiserScrubber`] takes one direction of one link, chunk by chunk. Inside a complete
//! frame only the payload is rewritten, in place and at the same length; the header, vendor and
//! command are never changed. By vendor and command:
//!
//! - the Qualcomm serial reply `0x0103` and the paired-device info reply `0x1501`: the payload
//!   becomes `*` bytes;
//! - a command [`decode`] reads (including a known command whose payload does not fit it): the
//!   payload passes, with the same pattern masking as the Sony scrubber (the device's own address
//!   in binary in either byte order, ASCII addresses, known device names);
//! - any other command (the paired-device list, the EQ config, an unknown vendor): the payload
//!   becomes zeros.
//!
//! Every payload changed counts once in [`Scrubbed::masked`] (a known payload counts each pattern
//! masked). Bytes outside a frame, and a frame left unfinished at the end, pass through and count
//! in [`Scrubbed::unmasked`], so the recording can say it was not masked.

use std::fmt;

use super::frame::{Frame, MAX_PAYLOAD};
use super::message::{Message, VENDOR_QCOM, VENDOR_SENH, decode};
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// The two header bytes.
const HEADER: [u8; 2] = [0xff, 0x03];
/// Bytes before the payload: header, length, vendor, command.
const HEAD: usize = 8;
/// The Qualcomm serial number reply.
const QCOM_SERIAL_RET: u16 = 0x0103;
/// The paired-device info reply (names and addresses of other hosts).
const PAIRED_INFO_RET: u16 = 0x1501;
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;

/// What happens to a payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// A serial number or paired-device data: all `*`.
    Personal,
    /// Not known: all zeros.
    Unknown,
}

fn policy(frame: &Frame) -> Policy {
    match (frame.vendor, frame.command) {
        (VENDOR_QCOM, QCOM_SERIAL_RET) | (VENDOR_SENH, PAIRED_INFO_RET) => Policy::Personal,
        // A command we read is known even when its payload does not fit it.
        _ => match decode(frame) {
            Ok((_, Message::Unknown { .. })) => Policy::Unknown,
            Ok(_) | Err(_) => Policy::Known,
        },
    }
}

/// Sets every byte of `payload` to `with`; 1 if that changed anything, else 0.
fn fill(payload: &mut [u8], with: u8) -> u32 {
    let changed = payload.iter().any(|&b| b != with);
    payload.fill(with);
    u32::from(changed)
}

/// Masks one direction of one Sennheiser link. See the module documentation.
#[derive(Clone)]
pub struct SennheiserScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// The longest pattern, in bytes.
    longest: usize,
    /// An unfinished frame, from its header.
    pending: Vec<u8>,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// A run of bytes outside any frame is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for SennheiserScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SennheiserScrubber")
    }
}

impl SennheiserScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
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
            let Some(start) = rest.windows(2).position(|w| w == HEADER) else {
                // A trailing 0xff may be the first byte of the next header: hold it back.
                let keep = usize::from(rest.last() == HEADER.first());
                let split = rest.len().saturating_sub(keep);
                self.pass(rest.get(..split).unwrap_or_default(), &mut out);
                self.pending = rest.get(split..).unwrap_or_default().to_vec();
                break;
            };
            if start > 0 {
                self.pass(rest.get(..start).unwrap_or_default(), &mut out);
                at = at.saturating_add(start);
                continue;
            }
            let Some(&[_, _, len_hi, len_lo, ..]) = rest.get(..HEAD) else {
                // The header is not complete yet.
                self.pending = rest.to_vec();
                break;
            };
            let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
            if len > MAX_PAYLOAD {
                // Not a frame header: the marker byte is stray.
                self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                at = at.saturating_add(1);
                continue;
            }
            let total = len.saturating_add(HEAD);
            let Some(raw) = rest.get(..total) else {
                self.pending = rest.to_vec();
                break;
            };
            self.frame(raw, &mut out);
            at = at.saturating_add(total);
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

    /// A complete frame: its payload masked by vendor and command.
    fn frame(&mut self, raw: &[u8], out: &mut Scrubbed) {
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        let Some(&[_, _, _, _, v_hi, v_lo, c_hi, c_lo, ..]) = raw.get(..HEAD) else {
            out.bytes.extend_from_slice(raw);
            return;
        };
        let mut payload = raw.get(HEAD..).unwrap_or_default().to_vec();
        let frame = Frame {
            vendor: u16::from_be_bytes([v_hi, v_lo]),
            command: u16::from_be_bytes([c_hi, c_lo]),
            payload: payload.clone(),
        };
        let masked = match policy(&frame) {
            Policy::Known => self.mask_patterns(&mut payload),
            Policy::Personal => fill(&mut payload, NAME_MASK),
            Policy::Unknown => fill(&mut payload, 0),
        };
        out.masked = out.masked.saturating_add(masked);
        out.bytes
            .extend_from_slice(raw.get(..HEAD).unwrap_or_default());
        out.bytes.extend_from_slice(&payload);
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

#[cfg(test)]
mod tests;
