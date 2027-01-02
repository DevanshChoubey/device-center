// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// soundcoreConfig.js (buildPacket :77-86, decodeDualDevices :115-139, the serial config key of
// deviceConfigs/Liberty-4-NC.js) and soundcoreSocket.js (_handleState :133-171, _emitSerial
// :378-385), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking serial numbers, Bluetooth addresses, host names and unknown bodies inside a recorded
//! Soundcore byte stream, for `dcx record` fixtures (rule D7).
//!
//! A [`SoundcoreScrubber`] takes one direction of one link, chunk by chunk. Both frame headers
//! are recognised (`08` for frames to the earbuds, `09` for frames from them). Complete frames are
//! found with [`frame_len`] and checked with [`decode_frame`]; inside a frame only the body is
//! rewritten, in place and at the same length, and then only the checksum is recomputed. By
//! command:
//!
//! - the state (`01 01` from the earbuds): the personal data of the model's row (the hearing test and
//!   its time, the gender, the age) becomes blank values that change no reading, and the 16 serial
//!   bytes become `0x2A`, but for the four digits of the model code on a model that is read only with them
//!   ([`StateLayout::code_in_serial`](super::models::StateLayout::code_in_serial)); then pattern
//!   masking (the device's own address in binary in either byte order, ASCII addresses, known device
//!   names) covers the rest. A state no layout covers is treated as unknown, but for the one of
//!   [`SoundcoreScrubber::keeping_unknown_state`];
//! - the set equalizer command (`03 87`): the same hearing test, which it carries back, with the same
//!   blank values, so a replay that builds the write from the masked state builds these bytes. The Space A40's (92 bytes) is
//!   kept when it says that there is no hearing test, as is that part of its state, and is zeroed otherwise;
//! - the hosts page (`0b 01` from the earbuds): each entry's address becomes
//!   `02 00 00 00 00 0N` (N is the entry's 1-based number in the page) and its name becomes
//!   `Host N`, padded with zeros or cut to the entry. Entries it cannot walk to the end are
//!   zeroed and counted in [`Scrubbed::unmasked`];
//! - commands we know that carry no personal data (`01 7f`, `06 01`, and every command a
//!   [`Request`](super::messages::Request) sends): pattern masking only;
//! - any other command: the body becomes zeros, with command and length kept.
//!
//! Every frame changed counts once in [`Scrubbed::masked`].
//!
//! Bytes outside a decoded frame (stray bytes, a start byte that is not a frame, a frame that
//! does not decode, a partial frame left at the end) pass unchanged. Each contiguous run of them
//! counts as at least 1 in [`Scrubbed::unmasked`], across chunk boundaries; they are also checked
//! for the same patterns, and each hit counts too. A frame is held back until its end arrives.

use std::fmt;

use super::eq::{SET_BODY_LENGTH, untested_write};
use super::frame::{Direction, Frame, assemble, decode_frame, frame_len};
use super::models::{SOUNDCORE_MODELS, SoundcoreModel, rows_a_state_may_name};
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Commands the app sends to the earbuds (`Cmd`, `CmdDual.GET_DEVICES`, the flag commands of the
/// models), whose bodies hold no personal data.
const HOST_COMMANDS: [u16; 17] = [
    0x0101, 0x017F, 0x0B01, 0x0681, 0x0186, 0x1281, 0x0481, 0x0682, 0x1086, 0x1085, 0x0183, 0x0286,
    0x0181, 0x018C, 0x0486, 0x0187, 0x0283,
];
/// A further flag command (`low-battery-prompt`).
const LOW_BATTERY_PROMPT: u16 = 0x1082;
/// The set equalizer command, whose body carries the hearing test back to the earbuds.
const SET_EQUALIZER: u16 = 0x0387;
/// The gender, the age, the curves, their time and the custom curves, with what each byte becomes: offset, length, value
/// ([`super::eq::encode_set`]). The values are those that a masked state gives
/// ([`super::models::StateLayout::personal`]), so a write built from one has the same bytes.
/// This app always writes 0 as the gender.
const SET_PERSONAL: [(usize, usize, u8); 5] = [
    (24, 1, 0),
    (25, 1, 0xFF),
    (27, 20, 0xFF),
    (47, 4, 0),
    (52, 20, 0xFF),
];
/// Whether the write turns `HearID` on.
const SET_HEAR_ENABLED: usize = 26;
/// The active curve, made from the hearing test while `HearID` is on.
const SET_ACTIVE: (usize, usize) = (72, 20);
/// The state, the LDAC reply, the sound modes push and the hosts page, from the earbuds.
const STATE: u16 = 0x0101;
const LDAC: u16 = 0x017F;
const SOUND_MODES: u16 = 0x0601;
const HOSTS: u16 = 0x0B01;
/// The byte the serial becomes.
const SERIAL_MASK: u8 = b'*';
/// Bytes of a pattern an address can take: the longest pattern the inner scrubber looks for.
const ADDRESS_LEN: usize = 17;
/// Bytes of an entry before the name, and the shortest entry (`decodeDualDevices`: `length < 8`).
const ENTRY_HEAD: usize = 8;

/// What happens to a body, by direction and command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    /// No personal data: pattern masking only.
    Known,
    /// The set equalizer command: the hearing test, then patterns.
    Equalizer,
    /// The state: personal data and serial, then patterns; all zeros when no layout covers it.
    State,
    /// The hosts page: entries, then patterns.
    Hosts,
    /// Not known: all zeros.
    Unknown,
}

fn policy(dir: Direction, command: u16, body_len: usize) -> Policy {
    match dir {
        Direction::HostToDevice => {
            if HOST_COMMANDS.contains(&command) || command == LOW_BATTERY_PROMPT {
                Policy::Known
            } else if command == SET_EQUALIZER && body_len == SET_BODY_LENGTH {
                Policy::Equalizer
            } else {
                Policy::Unknown
            }
        }
        Direction::DeviceToHost => match command {
            STATE => Policy::State,
            HOSTS => Policy::Hosts,
            LDAC | SOUND_MODES => Policy::Known,
            _ => Policy::Unknown,
        },
    }
}

/// The shortest run of capitals and digits that is masked in a kept state: two firmware versions side by side have a dot.
const SERIAL_RUN: usize = 8;

/// Of a state of a length the model does not have, keeps the bytes of the published layout, with what could be a serial
/// number masked. The bytes after them are zeroed: a new firmware may hold personal data there.
fn keep_published(model: &'static SoundcoreModel, body: &mut [u8]) {
    let end = model.layout.body_len.min(body.len());
    let (known, more) = body.split_at_mut(end);
    mask_serial_like(model, known);
    more.fill(0);
}

/// Masks every run of capitals and digits that could be a serial number, but for the code of a row the state may name.
fn mask_serial_like(model: &'static SoundcoreModel, body: &mut [u8]) {
    let codes: Vec<[u8; 4]> = rows_a_state_may_name(model)
        .iter()
        .map(|row| {
            let [a, b] = row.serial_code();
            let text = format!("{a:02X}{b:02X}");
            text.as_bytes()
                .first_chunk::<4>()
                .copied()
                .unwrap_or_default()
        })
        .collect();
    // capitals alone: a flat equalizer is a run of `x`
    for run in body.split_mut(|b| !(b.is_ascii_digit() || b.is_ascii_uppercase())) {
        if run.len() < SERIAL_RUN {
            continue;
        }
        // what stands before the code is another field beside it, such as the end of a firmware version
        let keep = run
            .windows(4)
            .take(SERIAL_RUN)
            .position(|window| codes.iter().any(|code| window == code))
            .map_or(0, |at| at.saturating_add(4));
        if let Some(rest) = run.get_mut(keep..) {
            rest.fill(SERIAL_MASK);
        }
    }
}

/// Masks one direction of one Soundcore link. See the module documentation.
#[derive(Clone)]
pub struct SoundcoreScrubber {
    /// The model of the link, when it is known.
    model: Option<&'static SoundcoreModel>,
    /// Whether a state of a length the model does not have is kept, with its letters and digits masked.
    keep_unknown_state: bool,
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
impl fmt::Debug for SoundcoreScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SoundcoreScrubber")
    }
}

/// The direction a start byte opens, if it is one.
fn direction_of(byte: u8) -> Option<Direction> {
    [Direction::HostToDevice, Direction::DeviceToHost]
        .into_iter()
        .find(|dir| dir.header().first() == Some(&byte))
}

impl SoundcoreScrubber {
    /// A scrubber for a stream of Soundcore frames of a model that is not known. A state is masked
    /// for the model its serial number names, else for every model whose state looks like it, even where
    /// that changes a reading of one of them; [`Self::for_model`] needs no such compromise.
    #[must_use]
    pub fn new(rules: ScrubRules) -> Self {
        Self::with_model(rules, None)
    }

    /// A scrubber for a stream of this model. A state that its layout does not cover is zeroed.
    #[must_use]
    pub fn for_model(rules: ScrubRules, model: &'static SoundcoreModel) -> Self {
        Self::with_model(rules, Some(model))
    }

    /// The same for a model whose state holds no hearing data, age or gender (the P20i and its sisters): of a state of a
    /// length nobody has published, the bytes up to the length of the published layout are kept, so that a report shows
    /// them, and any after that are zeroed. In the kept part every run of eight or more capitals and digits, which a serial
    /// number is wherever it sits, is masked but for a model code near its start.
    #[must_use]
    pub fn keeping_unknown_state(rules: ScrubRules, model: &'static SoundcoreModel) -> Self {
        Self {
            keep_unknown_state: true,
            ..Self::with_model(rules, Some(model))
        }
    }

    fn with_model(rules: ScrubRules, model: Option<&'static SoundcoreModel>) -> Self {
        let longest = rules
            .names
            .iter()
            .map(Vec::len)
            .fold(ADDRESS_LEN, usize::max);
        Self {
            model,
            keep_unknown_state: false,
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
            let Some(start) = rest.iter().position(|&b| direction_of(b).is_some()) else {
                self.pass(rest, &mut out);
                break;
            };
            if start > 0 {
                self.pass(rest.get(..start).unwrap_or_default(), &mut out);
                at = at.saturating_add(start);
                continue;
            }
            let Some(dir) = rest.first().copied().and_then(direction_of) else {
                break;
            };
            let total = match frame_len(dir, rest) {
                Ok(Some(total)) => total,
                Ok(None) => {
                    // The header is not complete yet.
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
            if let Ok(frame) = decode_frame(dir, raw) {
                self.frame(dir, raw, frame, &mut out);
                at = at.saturating_add(total);
            } else {
                // Not a frame after all (or damaged): nothing in it is known to be safe. Pass
                // the start byte (it opens a counted run) and look for a real frame inside.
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

    /// A complete frame that decodes: its body masked by its command, the checksum encoded again.
    fn frame(&mut self, dir: Direction, raw: &[u8], mut frame: Frame, out: &mut Scrubbed) {
        let before = frame.body.clone();
        match policy(dir, frame.command, frame.body.len()) {
            Policy::Known => {
                self.mask_patterns(&mut frame.body);
            }
            Policy::Equalizer => {
                mask_equalizer(&mut frame.body);
                self.mask_patterns(&mut frame.body);
            }
            Policy::State => {
                self.mask_state(&mut frame.body);
                self.mask_patterns(&mut frame.body);
            }
            Policy::Hosts => {
                out.unmasked = out.unmasked.saturating_add(mask_hosts(&mut frame.body));
                self.mask_patterns(&mut frame.body);
            }
            // the Space A40's write, which this app sends only to earbuds without a hearing test
            Policy::Unknown
                if dir == Direction::HostToDevice
                    && frame.command == SET_EQUALIZER
                    && untested_write(&frame.body) =>
            {
                self.mask_patterns(&mut frame.body);
            }
            Policy::Unknown => {
                frame.body.fill(0);
            }
        }
        // A pattern cannot span a frame, and a frame ends a run of stray bytes.
        self.tail.clear();
        self.in_run = false;
        let rebuilt = (frame.body != before)
            .then(|| assemble(dir, &frame).ok())
            .flatten();
        match rebuilt {
            Some(bytes) => {
                out.masked = out.masked.saturating_add(1);
                out.bytes.extend_from_slice(&bytes);
            }
            None => out.bytes.extend_from_slice(raw),
        }
    }

    /// The personal data of the state becomes what its layout says, and the serial bytes become `*`.
    /// Two models can share a length: with no known model the serial number says which one it is, and when
    /// it names neither, both are masked. A state no layout covers becomes zeros.
    fn mask_state(&self, body: &mut [u8]) {
        let rows: Vec<_> = match self.model {
            Some(model) => vec![model],
            None => SOUNDCORE_MODELS.iter().collect(),
        };
        let mut rows: Vec<_> = rows
            .into_iter()
            .filter(|model| model.layout.covers(body))
            .collect();
        if rows.iter().any(|row| row.is_named_by_serial(body)) {
            rows.retain(|row| row.is_named_by_serial(body));
        }
        if rows.is_empty() {
            match self.model {
                Some(model) if self.keep_unknown_state => keep_published(model, body),
                Some(_) | None => body.fill(0),
            }
        }
        // without it the recording would name another model, and none of it would be read
        let code = rows
            .iter()
            .find(|row| row.layout.code_in_serial && row.is_named_by_serial(body))
            .and_then(|row| row.layout.serial)
            .and_then(|(offset, _)| {
                let digits = body.get(offset..)?.first_chunk::<4>()?;
                Some((offset, *digits))
            });
        for model in &rows {
            let untested = model.untested(body).unwrap_or_default();
            for (offset, byte) in body.iter_mut().enumerate() {
                if !untested.contains(&offset)
                    && let Some(blank) = model.blank(offset)
                {
                    *byte = blank;
                }
            }
        }
        for (offset, len) in rows.iter().filter_map(|model| model.layout.serial) {
            if let Some(serial) = body.get_mut(offset..offset.saturating_add(len)) {
                serial.fill(SERIAL_MASK);
            }
        }
        if let Some((offset, digits)) = code
            && let Some(kept) = body.get_mut(offset..offset.saturating_add(digits.len()))
        {
            kept.copy_from_slice(&digits);
        }
    }

    /// Masks the patterns in a body in place; returns how many.
    fn mask_patterns(&mut self, body: &mut [u8]) -> u32 {
        let mut masked = 0u32;
        for (start, len, hit) in self.inner.hits(body) {
            let Some(window) = body.get_mut(start..start.saturating_add(len)) else {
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
        // A correctly framed stream has nothing outside its frames, so every run of such bytes is
        // reported whether or not a pattern is found in it.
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

/// Masks the hearing test in the body of a set equalizer command.
fn mask_equalizer(body: &mut [u8]) {
    for (offset, len, blank) in SET_PERSONAL {
        if let Some(bytes) = body.get_mut(offset..offset.saturating_add(len)) {
            bytes.fill(blank);
        }
    }
    if body.get(SET_HEAR_ENABLED) != Some(&0) {
        let (offset, len) = SET_ACTIVE;
        if let Some(bytes) = body.get_mut(offset..offset.saturating_add(len)) {
            bytes.fill(0);
        }
    }
}

/// Rewrites each entry of a hosts page: address and name. What cannot be walked to the end is
/// zeroed; returns 1 in that case, else 0.
fn mask_hosts(body: &mut [u8]) -> u32 {
    let mut pos = 2usize;
    let mut number = 0u8;
    while let Some(&length) = body.get(pos) {
        let length = usize::from(length);
        let end = pos.saturating_add(length);
        if length < ENTRY_HEAD || end > body.len() {
            break;
        }
        number = number.saturating_add(1);
        if let Some(address) = body.get_mut(pos.saturating_add(2)..pos.saturating_add(ENTRY_HEAD)) {
            address.copy_from_slice(&[0x02, 0, 0, 0, 0, number]);
        }
        if let Some(name) = body.get_mut(pos.saturating_add(ENTRY_HEAD)..end) {
            let text = format!("Host {number}");
            let text = text.as_bytes();
            for (i, slot) in name.iter_mut().enumerate() {
                *slot = text.get(i).copied().unwrap_or(0);
            }
        }
        pos = end;
    }
    match body.get_mut(pos..) {
        Some(rest) if !rest.is_empty() => {
            rest.fill(0);
            1
        }
        Some(_) | None => 0,
    }
}

#[cfg(test)]
mod tests;
