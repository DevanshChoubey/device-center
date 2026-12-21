// Uses the frame layout and the field numbers ported from BudsLink
// (https://github.com/maniacx/BudsLink), googleBuds/googleBudsProtocol.js (the frame reader
// :28-113, the packet fields :116-166, the software info :322-346) and googleBuds/
// googleBudsSocket.js (the settings :484-496), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking serial numbers, Bluetooth addresses and unknown payloads inside a recorded Pixel Buds
//! (Maestro) byte stream, for `dcx record` fixtures (rule D7).
//!
//! A [`PixelScrubber`] takes one direction of one link, chunk by chunk. A frame runs from one
//! HDLC flag to the next; one that unescapes, passes its CRC-32 and has the control byte is
//! rewritten, and only then. The policy for a frame's RPC packet, by what it carries:
//!
//! - software info: inside each string every byte outside the version match becomes `*`, so the
//!   firmware still decodes and a serial number never survives;
//! - runtime info: field 6 (the battery) passes, every other field is zeroed;
//! - settings (reads, writes, the stream): the known setting fields pass (the gesture loop, the
//!   noise state, volume EQ, the two equalizers), every other field inside the setting message is
//!   zeroed;
//! - an unknown service or method: the payload is zeroed;
//! - any RPC field this app does not know: zeroed.
//!
//! "Zeroed" keeps every length, so the packet still parses (a varint becomes a zero of the same
//! length). A nested message that does not parse is zeroed whole. On top of that the address
//! (binary, both byte orders, and ASCII) and device-name patterns found in the packet are
//! masked, as the Sony scrubber does. A frame changed this way is encoded again with the same
//! address and a new CRC-32, and counts once in [`Scrubbed::masked`]; one that needs no change is
//! passed byte for byte.
//!
//! Bytes outside a good frame (stray bytes, a frame whose CRC or layout is wrong, an overlong
//! frame, a partial frame left at the end) pass unchanged. Each contiguous run of them counts as
//! at least 1 in [`Scrubbed::unmasked`], and each pattern hit inside counts too, so the recording
//! can say it was not masked. A frame is held back until its closing flag arrives.

use std::fmt;
use std::ops::Range;

use super::hdlc::{HdlcFrame, MAX_FRAME_BYTES, crc32, decode_frame};
use super::rpc::{MAESTRO_SERVICE, Method};
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// The frame delimiter.
const FLAG: u8 = 0x7e;
/// The escape byte.
const ESCAPE: u8 = 0x7d;
/// The value `XOR`ed into an escaped byte.
const ESCAPE_XOR: u8 = 0x20;
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;
/// The RPC packet field that holds the payload (`googleBudsProtocol.js:116-126`).
const RPC_PAYLOAD: u32 = 5;
/// The RPC packet fields this app knows: type, channel, service, method, status, call id.
const RPC_KNOWN: [u32; 6] = [1, 2, 3, 4, 6, 7];
/// The runtime info field that holds the battery.
const RUNTIME_BATTERY: u32 = 6;
/// The payload field that holds a setting (a message in a reply, a write or the stream, the
/// setting id in a read request).
const PAYLOAD_SETTING: u32 = 4;
/// The setting fields we decode: gesture loop, ANC state, volume EQ, current EQ, last saved EQ,
/// then the balance and the switches of [`super::extra`]. None of them can hold an identifier.
/// Press-and-hold (7) is left out: it can carry bytes this app does not read.
const SETTING_KNOWN: [u32; 15] = [12, 13, 15, 16, 18, 17, 2, 4, 11, 19, 21, 22, 27, 28, 29];
/// The RPC fields holding the service and the method, both little-endian 32 bit.
const RPC_SERVICE: u32 = 3;
const RPC_METHOD: u32 = 4;

/// Wire types of the protobuf fields a [`Span`] can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    Varint,
    Fixed64,
    Bytes,
    Fixed32,
}

/// One protobuf field located in a byte string: its number and where its value is.
#[derive(Debug, Clone)]
struct Span {
    number: u32,
    wire: Wire,
    value: Range<usize>,
}

/// The end of a varint starting at `at` (exclusive), and its value.
fn varint(bytes: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut value = 0u64;
    let mut shift = 0u32;
    let mut index = at;
    loop {
        let byte = *bytes.get(index)?;
        index = index.checked_add(1)?;
        value |= u64::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some((value, index));
        }
        shift = shift.checked_add(7).filter(|s| *s < 64)?;
    }
}

/// Locates every field of a protobuf message, or `None` when it does not parse.
fn spans(bytes: &[u8]) -> Option<Vec<Span>> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let (key, after_key) = varint(bytes, at)?;
        let number = u32::try_from(key >> 3).ok().filter(|n| *n != 0)?;
        let (wire, value) = match key & 7 {
            0 => {
                let (_, end) = varint(bytes, after_key)?;
                (Wire::Varint, after_key..end)
            }
            1 => (Wire::Fixed64, after_key..after_key.checked_add(8)?),
            2 => {
                let (len, start) = varint(bytes, after_key)?;
                let end = start.checked_add(usize::try_from(len).ok()?)?;
                (Wire::Bytes, start..end)
            }
            5 => (Wire::Fixed32, after_key..after_key.checked_add(4)?),
            _ => return None,
        };
        if value.end > bytes.len() {
            return None;
        }
        at = value.end;
        out.push(Span {
            number,
            wire,
            value,
        });
    }
    Some(out)
}

/// Sets a field's value to zero, keeping its length (a varint keeps its continuation bytes).
/// True if that changed anything.
fn blank(bytes: &mut [u8], span: &Span) -> bool {
    let Some(value) = bytes.get_mut(span.value.clone()) else {
        return false;
    };
    let before = value.to_vec();
    match span.wire {
        Wire::Varint => {
            value.fill(0x80);
            if let Some(last) = value.last_mut() {
                *last = 0;
            }
        }
        Wire::Fixed64 | Wire::Bytes | Wire::Fixed32 => value.fill(0),
    }
    before != *value
}

/// Zeroes everything in `bytes`; true if that changed anything.
fn zero_all(bytes: &mut [u8]) -> bool {
    let changed = bytes.iter().any(|b| *b != 0);
    bytes.fill(0);
    changed
}

/// Every field of the message at `range` blanked except those numbered in `keep`; a message that
/// does not parse is zeroed whole.
fn keep_only(bytes: &mut [u8], range: Range<usize>, keep: &[u32]) -> bool {
    let Some(message) = bytes.get_mut(range) else {
        return false;
    };
    let Some(all) = spans(message) else {
        return zero_all(message);
    };
    let mut changed = false;
    for span in all.iter().filter(|s| !keep.contains(&s.number)) {
        changed |= blank(message, span);
    }
    changed
}

/// Every byte of `text` outside its version match becomes `*`; the whole string when there is no
/// version.
fn star_outside_version(text: &mut [u8]) -> bool {
    let keep = crate::pixel::messages::version_in(text).and_then(|version| {
        let bytes = version.as_bytes();
        text.windows(bytes.len())
            .position(|window| window == bytes)
            .map(|start| start..start.saturating_add(bytes.len()))
    });
    let mut changed = false;
    for (index, byte) in text.iter_mut().enumerate() {
        if keep.as_ref().is_some_and(|k| k.contains(&index)) || *byte == b'*' {
            continue;
        }
        *byte = b'*';
        changed = true;
    }
    changed
}

/// A software info payload: `{ 1..3: { 1: "<text>" } }`. Strings keep only their version.
fn software_info(payload: &mut [u8]) -> bool {
    let Some(top) = spans(payload) else {
        return zero_all(payload);
    };
    let mut changed = false;
    for field in &top {
        if field.wire != Wire::Bytes {
            changed |= blank(payload, field);
            continue;
        }
        let Some(inner) = payload.get_mut(field.value.clone()) else {
            continue;
        };
        match spans(inner) {
            Some(subs) => {
                for sub in &subs {
                    if sub.wire == Wire::Bytes {
                        if let Some(text) = inner.get_mut(sub.value.clone()) {
                            changed |= star_outside_version(text);
                        }
                    } else {
                        changed |= blank(inner, sub);
                    }
                }
            }
            // Not a message (upstream skips these): it is text, so keep only its version.
            None => changed |= star_outside_version(inner),
        }
    }
    changed
}

/// A settings payload (a reply, a write, the stream or a read request).
fn settings(payload: &mut [u8]) -> bool {
    let Some(top) = spans(payload) else {
        return zero_all(payload);
    };
    let mut changed = false;
    for field in &top {
        if field.number != PAYLOAD_SETTING {
            changed |= blank(payload, field);
        } else if field.wire == Wire::Bytes {
            changed |= keep_only(payload, field.value.clone(), &SETTING_KNOWN);
        }
        // A varint field 4 is the setting id of a read request: it passes.
    }
    changed
}

/// The payload of a packet, by its service and method.
fn payload_policy(service: Option<u32>, method: Method, payload: &mut [u8]) -> bool {
    if service != Some(MAESTRO_SERVICE) {
        return zero_all(payload);
    }
    match method {
        Method::GetSoftwareInfo => software_info(payload),
        Method::SubscribeRuntimeInfo => {
            let len = payload.len();
            keep_only(payload, 0..len, &[RUNTIME_BATTERY])
        }
        Method::SubscribeSettingsChanges | Method::ReadSetting | Method::WriteSetting => {
            settings(payload)
        }
        Method::Unknown(_) => zero_all(payload),
    }
}

/// A fixed32 field read as little-endian.
fn fixed32(bytes: &[u8], span: &Span) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(span.value.clone())?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

/// Applies the policy to one RPC packet in place; true if it changed anything.
fn rpc_policy(data: &mut [u8]) -> bool {
    let Some(top) = spans(data) else {
        return zero_all(data);
    };
    let field = |number: u32, bytes: &[u8]| {
        top.iter()
            .find(|s| s.number == number && s.wire == Wire::Fixed32)
            .and_then(|s| fixed32(bytes, s))
    };
    let service = field(RPC_SERVICE, data);
    let method = field(RPC_METHOD, data).map_or(Method::Unknown(0), Method::from_id);
    let mut changed = false;
    for span in &top {
        if span.number == RPC_PAYLOAD && span.wire == Wire::Bytes {
            if let Some(payload) = data.get_mut(span.value.clone()) {
                changed |= payload_policy(service, method, payload);
            }
        } else if !RPC_KNOWN.contains(&span.number) {
            changed |= blank(data, span);
        }
    }
    changed
}

/// Appends `bytes` with the flag and escape bytes escaped.
fn push_escaped(out: &mut Vec<u8>, bytes: &[u8]) {
    for byte in bytes {
        if *byte == FLAG || *byte == ESCAPE {
            out.push(ESCAPE);
            out.push(byte ^ ESCAPE_XOR);
        } else {
            out.push(*byte);
        }
    }
}

/// Masks one direction of one Pixel Buds link. See the module documentation.
#[derive(Clone)]
pub struct PixelScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// The longest pattern, in bytes.
    longest: usize,
    /// An opening flag has been passed; the bytes below belong to its frame.
    opened: bool,
    /// The frame's bytes as they arrived, escapes included.
    raw: Vec<u8>,
    /// The frame's bytes unescaped.
    body: Vec<u8>,
    /// The last byte was an escape.
    escaped: bool,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// A run of bytes outside any good frame is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for PixelScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PixelScrubber")
    }
}

impl PixelScrubber {
    /// A scrubber for one direction of a Maestro link.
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
            opened: false,
            raw: Vec::new(),
            body: Vec::new(),
            escaped: false,
            tail: Vec::new(),
            in_run: false,
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        let mut strays: Vec<u8> = Vec::new();
        for &byte in bytes {
            if !self.opened {
                if byte == FLAG {
                    self.pass(&std::mem::take(&mut strays), &mut out);
                    self.opened = true;
                    out.bytes.push(FLAG);
                } else {
                    strays.push(byte);
                }
            } else if byte == FLAG {
                self.close(&mut out);
            } else {
                self.take(byte, &mut out);
            }
        }
        self.pass(&strays, &mut out);
        out
    }

    /// Ends the stream: a frame still held back is passed through (and counted).
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        let fragment = std::mem::take(&mut self.raw);
        self.body.clear();
        self.escaped = false;
        self.opened = false;
        self.pass(&fragment, &mut out);
        out
    }

    /// One byte inside a frame.
    fn take(&mut self, byte: u8, out: &mut Scrubbed) {
        self.raw.push(byte);
        if self.escaped {
            self.escaped = false;
            self.body.push(byte ^ ESCAPE_XOR);
        } else if byte == ESCAPE {
            self.escaped = true;
        } else {
            self.body.push(byte);
        }
        if self.body.len() > MAX_FRAME_BYTES {
            // Not a frame: let it go, and look for the next flag.
            let raw = std::mem::take(&mut self.raw);
            self.body.clear();
            self.escaped = false;
            self.opened = false;
            self.pass(&raw, out);
        }
    }

    /// A flag ends the frame in progress and opens the next one.
    fn close(&mut self, out: &mut Scrubbed) {
        let raw = std::mem::take(&mut self.raw);
        let body = std::mem::take(&mut self.body);
        let broken_escape = std::mem::take(&mut self.escaped);
        if !raw.is_empty() {
            match decode_frame(&body) {
                Ok(frame) if !broken_escape => self.frame(&raw, &body, frame, out),
                Ok(_) | Err(_) => self.pass(&raw, out),
            }
        }
        out.bytes.push(FLAG);
    }

    /// A frame that checks out: its packet masked by the policy, encoded again if that changed
    /// anything.
    fn frame(&mut self, raw: &[u8], body: &[u8], frame: HdlcFrame, out: &mut Scrubbed) {
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        let mut data = frame.data;
        let mut changed = rpc_policy(&mut data);
        changed |= self.mask_patterns(&mut data);
        if !changed {
            out.bytes.extend_from_slice(raw);
            return;
        }
        // The address varint ends at its first byte with the low bit set; the control byte
        // follows it. `decode_frame` has checked both.
        let head = body
            .iter()
            .position(|b| b & 1 == 1)
            .and_then(|end| body.get(..end.saturating_add(2)));
        let Some(head) = head else {
            out.bytes.extend_from_slice(raw);
            return;
        };
        out.masked = out.masked.saturating_add(1);
        let mut rebuilt = head.to_vec();
        rebuilt.extend_from_slice(&data);
        rebuilt.extend_from_slice(&crc32(&rebuilt).to_le_bytes());
        push_escaped(&mut out.bytes, &rebuilt);
    }

    /// Masks the patterns in a packet in place; true if any was found.
    fn mask_patterns(&mut self, data: &mut [u8]) -> bool {
        let mut found = false;
        for (start, len, hit) in self.inner.hits(data) {
            let Some(window) = data.get_mut(start..start.saturating_add(len)) else {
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
            found = true;
        }
        found
    }

    /// Bytes passed through unmasked: counts what they hold, including a pattern that started in
    /// the previous unmasked bytes.
    fn pass(&mut self, bytes: &[u8], out: &mut Scrubbed) {
        if bytes.is_empty() {
            return;
        }
        out.bytes.extend_from_slice(bytes);
        // A correctly framed stream has nothing outside its good frames, so every run of such
        // bytes is reported whether or not a pattern is found in it.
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
