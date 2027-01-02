// Uses the frame layout and the command numbers ported from BudsLink
// (https://github.com/maniacx/BudsLink), opoBuds/opoBudsSocket.js (`_encode` :150-176,
// `_parseData` :317-418, `_parseNotificationEvent` :420-505, `_parseFirmwareVersion` :507-520)
// and opoBuds/opoBudsConfig.js (`Cmd` :19-101), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking personal data inside a recorded OPPO-family byte stream, for `dcx record` fixtures
//! (rule D7).
//!
//! An [`OppoScrubber`] takes one direction of one link, chunk by chunk. Complete frames are found
//! with [`frame_len`] and checked with [`decode_frame`]. By command (a whitelist, plan call 9):
//!
//! - known commands carry no personal data (the replies and pushes [`super::messages`] decodes,
//!   the acknowledgements of the SETs we send, and every request we send): the payload passes,
//!   with the same pattern masking as the Sony scrubber (the device's own address in binary in
//!   either byte order, ASCII addresses, known device names);
//! - the firmware version reply `0x8105` is rewritten to the selected version part alone (the
//!   rest of the string is not known to be free of serial numbers), with both length fields
//!   fixed;
//! - the custom equalizer list `0x8122` keeps its structure and only its preset names become `*`;
//!   a list the decoder does not take becomes all `ff`, never a list of no preset;
//! - the change of a saved curve `0x0418` keeps its structure and only the preset's name becomes `*`;
//! - the dual connection device list (`0x8112`, and push `0x0204` code `06`) keeps its structure:
//!   each address becomes the placeholder `02:00:00:00:00:01` and each name `*`. A list the
//!   decoder does not take becomes all `ff` after the reply's status or the push's code, never a
//!   list of no device;
//! - an answer this app gives to a request of the earbuds (`guard::encode_answer` takes it) passes:
//!   it holds fixed bytes or the time. The requests it answers are zeroed, as answering needs
//!   nothing of their payload, with two exceptions: the connected devices push (`0x0204` code `F2`)
//!   keeps its code, and the diagnostic JSON push (code `F4`) is rewritten to `{"cmd":"***"}` (or
//!   `{}` with no `cmd`), one `*` for each byte of the `cmd` its answer echoes. That answer is
//!   masked the same way, so the answer to the masked push is the masked answer and a replay is
//!   true;
//! - a batch reply `0x812F` is the replies it carries: each is masked by its own command, and what
//!   is in none of them is zeroed;
//! - every other payload (the multi-connect acknowledgements, the custom EQ push, unknown commands, event
//!   codes we do not decode) is masked in place: the same length, bytes `00`, the header kept. So is
//!   a piece of a longer message.
//!
//! Frames have no checksum, so a masked frame needs no other change. Bytes outside a decoded frame
//! (stray bytes, a start byte that is not a frame, a frame whose lengths disagree, a partial frame
//! left at the end) pass unchanged, and each contiguous run of them counts as at least 1 in
//! [`Scrubbed::unmasked`], so the recording can say it was not masked.

use std::fmt;

use super::frame::{Frame, FrameError, SOF, decode_frame, frame_len, length_bytes, payload_at};
use super::guard;
use super::hosts::personal_spans;
use super::init::BATCH_REPLY;
use super::json::{self, Scan};
use super::messages::version_text;
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Commands whose payload holds no personal data: replies and pushes we decode, and every request
/// we send (`Cmd`, opoBudsConfig.js:19-101; `guard::SENT` and `guard::INIT_SENT`, which a test
/// checks against this list). The gesture table `0x8108` holds bud, button, gesture and function
/// bytes only (derived-private: PN-OPPO-248), the replies `0x8200` and `0x8201` a status and event
/// codes (PN-OPPO-411).
const KNOWN: [u16; 34] = [
    0x0100, 0x0103, 0x0105, 0x0106, 0x0108, 0x010C, 0x010D, 0x010F, 0x0112, 0x0122, 0x0124, 0x012C,
    0x0205, 0x0400, 0x0401, 0x0403, 0x0404, 0x0406, 0x041B, 0x8100, 0x8103, 0x8106, 0x8108, 0x810C,
    0x810D, 0x810F, 0x8124, 0x812C, 0x8205, 0x0200, 0x0201, 0x012F, 0x8200, 0x8201,
];
/// The responses to the SETs we send: they carry a status, not data.
const ACKS: [u16; 7] = [0x8400, 0x8401, 0x8403, 0x8404, 0x8406, 0x8418, 0x841B];
/// Push commands without an event code.
const PUSHES: [u16; 3] = [0x0503, 0x0504, 0x0508];
/// The firmware version reply.
const VERSION_REPLY: u16 = 0x8105;
/// The custom equalizer list reply: preset names are the user's own.
const CUSTOM_EQ_LIST: u16 = 0x8122;
/// The change of a saved curve: it carries the preset's name.
const CUSTOM_EQ_SET: u16 = 0x0418;
/// The dual connection device list reply: the other devices' addresses and names.
const HOSTS_REPLY: u16 = 0x8112;
/// The event push; its first payload byte is the event code.
const EVENT: u16 = 0x0204;
/// The event code of the dual connection device list push.
const HOSTS_EVENT: u8 = 0x06;
/// The event code of the connected devices push, which is answered and not decoded.
const CONNECTED_EVENT: u8 = 0xF2;
/// The event code of the diagnostic JSON push, which is answered with its `cmd`.
const DIAGNOSTIC_EVENT: u8 = 0xF4;
/// The answer to a push.
const EVENT_ANSWER: u16 = 0x8204;
/// Event codes we decode: battery, noise control, game mode.
const EVENT_CODES: [u8; 3] = [0x01, 0x03, 0x05];
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;
/// What happens to a payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// The firmware version: only the selected part stays.
    Version,
    /// Not known: all zeros.
    Unknown,
    /// The custom equalizer list: only the names are masked (see [`custom_list`]).
    CustomEqList,
    /// The change of a saved curve: only its name is masked (see [`curve_change`]).
    CustomEqSet,
    /// The dual connection device list: only the addresses and names are masked (see
    /// [`host_list`]); `push` for the event push, whose first byte is its code.
    HostList {
        /// The list comes in the event push, not the reply.
        push: bool,
    },
    /// The connected devices push: only its code stays.
    ConnectedDevices,
    /// The diagnostic JSON push or the answer that echoes its `cmd`: the first `lead` bytes stay and
    /// the text is rewritten (see [`diagnostic`]).
    Diagnostic {
        /// The bytes before the text.
        lead: usize,
    },
    /// A batch reply: each answer it carries by its own policy (see [`OppoScrubber::batch`]).
    Batch,
}

fn policy(frame: &Frame) -> Policy {
    let command = frame.command;
    let event = frame.payload.first().filter(|_| command == EVENT);
    let event_known = event.is_some_and(|c| EVENT_CODES.contains(c));
    if command == VERSION_REPLY {
        Policy::Version
    } else if command == CUSTOM_EQ_LIST {
        Policy::CustomEqList
    } else if command == CUSTOM_EQ_SET {
        Policy::CustomEqSet
    } else if command == HOSTS_REPLY {
        Policy::HostList { push: false }
    } else if event == Some(&HOSTS_EVENT) {
        Policy::HostList { push: true }
    } else if event == Some(&CONNECTED_EVENT) {
        Policy::ConnectedDevices
    } else if event == Some(&DIAGNOSTIC_EVENT) {
        Policy::Diagnostic { lead: 1 }
    } else if command == BATCH_REPLY {
        Policy::Batch
    } else if guard::is_answer(command, &frame.payload) {
        if command == EVENT_ANSWER {
            Policy::Diagnostic { lead: 2 }
        } else {
            Policy::Known
        }
    } else if KNOWN.contains(&command)
        || ACKS.contains(&command)
        || PUSHES.contains(&command)
        || event_known
    {
        Policy::Known
    } else {
        Policy::Unknown
    }
}

/// The custom equalizer list (`0x8122`): the preset names become `*` and everything else stays, so
/// a replay reads the same presets (rule A1). A payload the decoder does not take as a list (a byte
/// after the last preset included) becomes all `ff`: a status that is not zero, so it never replays
/// as a list of no preset. 1 if that
/// changed anything, else 0.
fn custom_list(payload: &mut [u8]) -> u32 {
    let Some(spans) = super::custom_eq::name_spans(CUSTOM_EQ_LIST, payload) else {
        return fill(payload, 0xFF);
    };
    let mut changed = 0;
    for span in spans {
        if let Some(name) = payload.get_mut(span) {
            changed |= fill(name, NAME_MASK);
        }
    }
    changed
}

/// The change of a saved curve (`0x0418`): the name becomes `*` and everything else stays. A
/// payload whose name cannot be placed becomes all zeros. 1 if that changed anything, else 0.
fn curve_change(payload: &mut [u8]) -> u32 {
    let end = payload
        .get(4)
        .map(|len| usize::from(*len).saturating_add(5));
    match end.and_then(|end| payload.get_mut(5..end)) {
        Some(name) => fill(name, NAME_MASK),
        None => fill(payload, 0),
    }
}

/// The dual connection device list (`0x8112`, or the push with code `06`): each address becomes the
/// placeholder (written reversed, as the list writes addresses) and each name `*`; the status or
/// code, the count, the lengths, the states and the flags stay, so a replay reads the same devices
/// (rule A1). A payload the decoder does not take becomes all `ff` after its first byte (a reply
/// whose status is not 0 becomes `ff` whole): a status that is not 0, or a count of 255 with too
/// few bytes, so it never replays as a list of no device. 1 if that changed anything, else 0.
fn host_list(payload: &mut [u8], push: bool) -> u32 {
    let command = if push { EVENT } else { HOSTS_REPLY };
    let spans = match payload.first() {
        Some(0x00) if !push => personal_spans(command, payload, 1),
        Some(&HOSTS_EVENT) if push => personal_spans(command, payload, 1),
        Some(_) | None => None,
    };
    let Some(spans) = spans else {
        let keep = usize::from(push);
        return payload.get_mut(keep..).map_or(0, |rest| fill(rest, 0xFF));
    };
    let mut placeholder = RAW_PLACEHOLDER;
    placeholder.reverse();
    let mut changed = 0;
    for (address, name) in spans {
        if let Some(bytes) = payload.get_mut(address)
            && bytes.len() == placeholder.len()
            && bytes != placeholder
        {
            bytes.copy_from_slice(&placeholder);
            changed = 1;
        }
        if let Some(bytes) = payload.get_mut(name) {
            changed |= fill(bytes, NAME_MASK);
        }
    }
    changed
}

/// A diagnostic payload with `lead` bytes before its JSON: the text becomes `{"cmd":"***"}`, one `*`
/// for each byte the answer echoes of its `cmd`, or `{}` when it has none. A text that is not JSON
/// becomes zeros, which is not JSON either; no text stays no text. The answer to the push is a
/// function of exactly that, so it changes in step.
fn diagnostic(payload: &[u8], lead: usize) -> Vec<u8> {
    let (head, text) = payload.split_at(lead.min(payload.len()));
    let mut out = head.to_vec();
    if text.is_empty() {
        return out;
    }
    match json::cmd_of(text) {
        Scan::NotJson => out.resize(payload.len(), 0),
        Scan::NoCmd => out.extend_from_slice(b"{}"),
        Scan::Cmd(cmd) => {
            let echoed = json::echo(&cmd).len().saturating_sub(json::echo("").len());
            let stars = "*".repeat(echoed);
            out.extend_from_slice(json::echo(&stars).as_bytes());
        }
    }
    out
}

/// Sets every byte of `payload` to `with`; 1 if that changed anything, else 0.
fn fill(payload: &mut [u8], with: u8) -> u32 {
    let changed = payload.iter().any(|&b| b != with);
    payload.fill(with);
    u32::from(changed)
}

/// Writes a frame whose payload changed its length: both length fields are fixed, and the control
/// byte, the zero, the command and the sequence number of `head` stay.
fn rewrite(head: &[u8], payload: &[u8], out: &mut Scrubbed) {
    let Some((_, [kept @ .., _, _])) = head.split_at_checked(head.len().saturating_sub(7)) else {
        return;
    };
    let [len_lo, len_hi] = u16::try_from(payload.len())
        .unwrap_or(u16::MAX)
        .to_le_bytes();
    out.bytes.push(SOF);
    out.bytes
        .extend(length_bytes(payload.len().saturating_add(7)));
    out.bytes.extend_from_slice(kept);
    out.bytes.extend_from_slice(&[len_lo, len_hi]);
    out.bytes.extend_from_slice(payload);
}

/// The length of a frame written as `head` and `payload`.
const fn out_len(head: &[u8], payload: &[u8]) -> usize {
    head.len().saturating_add(payload.len())
}

/// Masks one direction of one OPPO-family link. See the module documentation.
#[derive(Clone)]
pub struct OppoScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// The longest pattern, in bytes.
    longest: usize,
    /// An unfinished frame, from its start byte.
    pending: Vec<u8>,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// A run of bytes outside any decoded frame is open (and already counted).
    in_run: bool,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for OppoScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OppoScrubber")
    }
}

impl OppoScrubber {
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
            let Some(start) = rest.iter().position(|&b| b == SOF) else {
                self.pass(rest, &mut out);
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
                    // The length byte is not here yet.
                    self.pending = rest.to_vec();
                    break;
                }
                Err(_) => {
                    // Not a frame header: the start byte is stray.
                    self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                    at = at.saturating_add(1);
                    continue;
                }
            };
            let Some(raw) = rest.get(..total) else {
                self.pending = rest.to_vec();
                break;
            };
            match decode_frame(raw) {
                Ok(frame) => {
                    self.frame(raw, &frame, &mut out);
                    at = at.saturating_add(total);
                }
                Err(FrameError::Piece) => {
                    self.piece(raw, &mut out);
                    at = at.saturating_add(total);
                }
                Err(
                    FrameError::LengthMismatch { .. }
                    | FrameError::TooShort
                    | FrameError::PayloadTooLong { .. },
                ) => {
                    // Not a frame after all (the lengths disagree): nothing in it is known to be
                    // safe. Pass the start byte (it opens a counted run) and look inside.
                    self.pass(rest.get(..1).unwrap_or_default(), &mut out);
                    at = at.saturating_add(1);
                }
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

    /// A complete frame that decodes: its payload masked by its command.
    fn frame(&mut self, raw: &[u8], frame: &Frame, out: &mut Scrubbed) {
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        let Some((head, _)) = raw.split_at_checked(payload_at(raw)) else {
            return;
        };
        let (payload, masked) = self.payload(frame);
        out.masked = out.masked.saturating_add(masked);
        if payload.len() != frame.payload.len() {
            return rewrite(head, &payload, out);
        }
        out.bytes.extend_from_slice(head);
        out.bytes.extend_from_slice(&payload);
        // What can follow the payload is not known.
        let rest = raw.len().saturating_sub(out_len(head, &payload));
        out.bytes.extend(std::iter::repeat_n(0, rest));
    }

    /// The payload of `frame` masked by its command, and how much was masked.
    fn payload(&mut self, frame: &Frame) -> (Vec<u8>, u32) {
        let mut payload = frame.payload.clone();
        let masked = match policy(frame) {
            Policy::Known => self.mask_patterns(&mut payload),
            Policy::Unknown => fill(&mut payload, 0),
            Policy::CustomEqList => custom_list(&mut payload),
            Policy::CustomEqSet => curve_change(&mut payload),
            Policy::HostList { push } => host_list(&mut payload, push),
            Policy::ConnectedDevices => payload.get_mut(1..).map_or(0, |rest| fill(rest, 0)),
            Policy::Diagnostic { lead } => {
                payload = diagnostic(&frame.payload, lead);
                u32::from(payload != frame.payload)
            }
            Policy::Batch => return self.batch(frame),
            Policy::Version => return self.version(frame),
        };
        (payload, masked)
    }

    /// A batch reply, read as [`super::init::unbatch`] reads it: each answer keeps its command and is
    /// masked as the reply it is, with its length fixed. An answer that runs past the end keeps its
    /// command and length (it still runs past the end); an answer naming the batch itself, the bytes
    /// after the last answer and everything after a status other than 0 become zeros.
    fn batch(&mut self, frame: &Frame) -> (Vec<u8>, u32) {
        let [0x00, count, answers @ ..] = frame.payload.as_slice() else {
            let mut payload = frame.payload.clone();
            let masked = payload.get_mut(1..).map_or(0, |rest| fill(rest, 0));
            return (payload, masked);
        };
        let mut out = vec![0x00, *count];
        let mut masked = 0u32;
        let mut rest: &[u8] = answers;
        for _ in 0..*count {
            let [c0, c1, l0, l1, tail @ ..] = rest else {
                break;
            };
            out.extend_from_slice(&[*c0, *c1]);
            let len = usize::from(u16::from_le_bytes([*l0, *l1]));
            let (Some(payload), Some(next)) = (tail.get(..len), tail.get(len..)) else {
                out.extend_from_slice(&[*l0, *l1]);
                rest = tail;
                break;
            };
            let answer = Frame {
                command: u16::from_le_bytes([*c0, *c1]) | 0x8000,
                seq: frame.seq,
                payload: payload.to_vec(),
            };
            let (kept, hits) = if answer.command == BATCH_REPLY {
                let mut zeros = answer.payload;
                let hits = fill(&mut zeros, 0);
                (zeros, hits)
            } else {
                self.payload(&answer)
            };
            masked = masked.saturating_add(hits);
            out.extend_from_slice(&u16::try_from(kept.len()).unwrap_or(u16::MAX).to_le_bytes());
            out.extend_from_slice(&kept);
            rest = next;
        }
        let mut left = rest.to_vec();
        masked = masked.saturating_add(fill(&mut left, 0));
        out.extend_from_slice(&left);
        (out, masked)
    }

    /// A piece of a longer message: which one is not known here, so all of it is masked.
    fn piece(&mut self, raw: &[u8], out: &mut Scrubbed) {
        self.tail.clear();
        self.in_run = false;
        // Everything before the piece's data stays: control, zero and the piece number.
        let data = payload_at(raw).saturating_sub(4).min(raw.len());
        let (head, rest) = raw.split_at(data);
        let mut rest = rest.to_vec();
        out.masked = out.masked.saturating_add(fill(&mut rest, 0));
        out.bytes.extend_from_slice(head);
        out.bytes.extend_from_slice(&rest);
    }

    /// The firmware version reply, cut to the selected part. A reply that is not a version (a
    /// non-zero status, no text) is masked in place.
    fn version(&mut self, frame: &Frame) -> (Vec<u8>, u32) {
        let kept = match frame.payload.as_slice() {
            [0x00, rest @ ..] => version_text(rest).map(|text| {
                let mut payload = vec![0x00, rest.first().copied().unwrap_or(0)];
                payload.extend_from_slice(text.as_bytes());
                payload
            }),
            _ => None,
        };
        let Some(mut payload) = kept else {
            let mut zeros = frame.payload.clone();
            let masked = fill(&mut zeros, 0);
            return (zeros, masked);
        };
        let mut masked = self.mask_patterns(&mut payload);
        if payload != frame.payload {
            masked = masked.saturating_add(1);
        }
        (payload, masked)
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
