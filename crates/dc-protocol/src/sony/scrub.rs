// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// sonySocketBase.js, and the paired-host list layouts of sonySocketV1.js `_parseDeviceList` and
// sonySocketV2.js `_parseDeviceList` (:1019-1064), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking Bluetooth addresses and device names inside a recorded Sony byte stream, for
//! `dcx record` fixtures (rule D7).
//!
//! A [`Scrubber`] takes one direction of one link, chunk by chunk. Complete frames are decoded;
//! inside their payload it masks, in place and at the same length:
//!
//! - the hosts of a paired-host list (`PERI_RET_PARAM`/`PERI_NTFY_PARAM`; sub-type `01` for
//!   [`Scrubber::new`], `00` or `02` for [`Scrubber::v2`]): each 17-byte ASCII address and each
//!   name, whatever they hold;
//!   a list that does not end exactly one byte after its last entry is blanked from the first
//!   entry that could not be walked, and counted once as [`Scrubbed::unmasked`];
//! - any ASCII address `XX:XX:XX:XX:XX:XX` (or with `_`), whatever bytes are next to it;
//! - the device's own address in binary, in either byte order;
//! - any known device name (3 bytes or more).
//!
//! A masked frame is encoded again, so its length, checksum and escaping stay valid and it still
//! decodes. Addresses become `02:00:00:00:00:NN` (locally administered, rule E8): the device's own
//! address is `…:01`, the others `…:02` on in order of appearance. Names become `*`s.
//!
//! Bytes outside a frame, frames that do not decode, and a partial frame left at the end are
//! passed through unchanged, but checked for the same patterns, across chunk boundaries; what
//! they hold is counted as [`Scrubbed::unmasked`]. That count therefore covers both what was
//! passed through and the blanked host lists above: everything that could not be confirmed fully
//! masked, so the recording can say so.
//! A frame is held back until its end byte arrives, so chunks that split a frame come out joined.

use super::frame::{Frame, HEADER, MAX_FRAME_BYTES, TRAILER, decode_frame, encode_unchecked};

/// `PERI_RET_PARAM` (sonyConfig.js `PTV1T2`).
const PERI_RET_PARAM: u8 = 0x37;
/// `PERI_NTFY_PARAM` (sonyConfig.js `PTV1T2`).
const PERI_NTFY_PARAM: u8 = 0x39;
/// The v1 paired-host list sub-type (`payload[1] === 0x01` in `handleMessageType2`).
const DEVICE_LIST: u8 = 0x01;
/// The v2 paired-host list sub-types (sonySocketV2.js `handleMessageType2` :1248-1257, c7d169b):
/// classic, and with the class of device.
const DEVICE_LIST_V2_CLASSIC: u8 = 0x00;
const DEVICE_LIST_V2: u8 = 0x02;
/// Class-of-device bytes between `conn` and the name length in a sub-type `02` host entry. Sub-type
/// `00` has none (mos9527 `ProtocolV2T2.hpp` L1639-1660, 6d6296a).
const V2_SKIPPED: usize = 3;
/// Length of an ASCII address.
const ADDRESS_LEN: usize = 17;
/// Length of a binary address.
const RAW_ADDRESS_LEN: usize = 6;
/// The shortest name that is masked; shorter ones would match ordinary bytes.
const MIN_NAME_LEN: usize = 3;
/// The byte a masked name is made of.
pub(crate) const NAME_MASK: u8 = b'*';
/// The binary address a masked device address becomes.
pub(crate) const RAW_PLACEHOLDER: [u8; RAW_ADDRESS_LEN] = [0x02, 0, 0, 0, 0, 0x01];

/// What to mask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubRules {
    /// The device's own address (most significant byte first, as written `AA:BB:..`).
    pub address: [u8; 6],
    /// Names to mask wherever they appear: every paired device's name.
    pub names: Vec<Vec<u8>>,
}

/// The bytes to record for one chunk, and what was found in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scrubbed {
    /// The bytes, masked. Empty while a frame is held back for its end byte.
    pub bytes: Vec<u8>,
    /// Addresses and names masked.
    pub masked: u32,
    /// Items the scrubber could not confirm it masked fully: an address or name found where it
    /// cannot be masked (passed through), or a paired-host list it could not walk to its end
    /// (blanked from the first entry it could not walk, counted once).
    pub unmasked: u32,
}

/// Masks one direction of one link. See the module documentation.
#[derive(Debug, Clone)]
pub struct Scrubber {
    rules: ScrubRules,
    framed: bool,
    /// The paired-host list layout of the protocol this link speaks.
    layout: HostLayout,
    /// An unfinished frame, from its start byte.
    pending: Vec<u8>,
    /// The last bytes passed through unmasked, to find a pattern that spans chunks.
    tail: Vec<u8>,
    /// Addresses seen, by their 12 hex digits in upper case; the index gives the placeholder.
    seen: Vec<[u8; 12]>,
}

/// How a paired-host list is laid out on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostLayout {
    /// Sony protocol v1: sub-type `01`, entries `addr17 conn nameLen name`.
    V1,
    /// Sony protocol v2: sub-type `00`, entries as in v1, or `02`, entries
    /// `addr17 conn b b b nameLen name`.
    V2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    Address,
    RawAddress { reversed: bool },
    Name,
}

impl Scrubber {
    /// A scrubber for a Sony-framed stream of protocol v1 (host lists in the v1 layout).
    pub fn new(rules: ScrubRules) -> Self {
        Self::with(rules, true, HostLayout::V1)
    }

    /// A scrubber for a Sony-framed stream of protocol v2: like [`Scrubber::new`], but it masks
    /// host lists in the v2 layouts (sub-type `00`, or `02` with three bytes after `conn`).
    pub fn v2(rules: ScrubRules) -> Self {
        Self::with(rules, true, HostLayout::V2)
    }

    /// A scrubber for a stream of unknown framing: it masks nothing and only counts what it
    /// finds as [`Scrubbed::unmasked`].
    pub fn unframed(rules: ScrubRules) -> Self {
        Self::with(rules, false, HostLayout::V1)
    }

    /// Whether the stream is one of Sony frames.
    #[must_use]
    pub fn is_framed(&self) -> bool {
        self.framed
    }

    fn with(rules: ScrubRules, framed: bool, layout: HostLayout) -> Self {
        let own = hex_key(&format_address(rules.address, b':'));
        Self {
            rules,
            framed,
            layout,
            pending: Vec::new(),
            tail: Vec::new(),
            seen: own.into_iter().collect(),
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        if !self.framed {
            self.pass(bytes, &mut out);
            return out;
        }
        let mut stray = Vec::new();
        for &b in bytes {
            if self.pending.is_empty() {
                if b == HEADER {
                    self.pass(&std::mem::take(&mut stray), &mut out);
                    self.pending.push(b);
                } else {
                    stray.push(b);
                }
                continue;
            }
            if b == HEADER {
                // A start byte inside a frame: the fragment so far is not a frame.
                let fragment = std::mem::take(&mut self.pending);
                self.pass(&fragment, &mut out);
                self.pending.push(b);
                continue;
            }
            self.pending.push(b);
            if b == TRAILER {
                let raw = std::mem::take(&mut self.pending);
                self.frame(&raw, &mut out);
            } else if self.pending.len() >= MAX_FRAME_BYTES {
                let fragment = std::mem::take(&mut self.pending);
                self.pass(&fragment, &mut out);
            }
        }
        self.pass(&stray, &mut out);
        out
    }

    /// Ends the stream: a frame still held back is passed through (and checked).
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        let fragment = std::mem::take(&mut self.pending);
        self.pass(&fragment, &mut out);
        out
    }

    /// A complete frame: masked and encoded again, or passed through if it does not decode.
    fn frame(&mut self, raw: &[u8], out: &mut Scrubbed) {
        let Ok(frame) = decode_frame(raw) else {
            self.pass(raw, out);
            return;
        };
        let mut payload = frame.payload;
        let (masked, unmasked) = self.mask(&mut payload);
        out.unmasked = out.unmasked.saturating_add(unmasked);
        if masked == 0 {
            out.bytes.extend_from_slice(raw);
        } else {
            out.masked = out.masked.saturating_add(masked);
            out.bytes.extend(encode_unchecked(&Frame {
                kind: frame.kind,
                seq: frame.seq,
                payload,
            }));
        }
        // A pattern cannot span a frame.
        self.tail.clear();
    }

    /// Bytes passed through unmasked: counts what they hold, including a pattern that started in
    /// the previous unmasked bytes.
    fn pass(&mut self, bytes: &[u8], out: &mut Scrubbed) {
        if bytes.is_empty() {
            return;
        }
        out.bytes.extend_from_slice(bytes);
        let mut window = std::mem::take(&mut self.tail);
        let before = self.hits(&window).len();
        window.extend_from_slice(bytes);
        let found = self.hits(&window).len().saturating_sub(before);
        out.unmasked = out
            .unmasked
            .saturating_add(u32::try_from(found).unwrap_or(u32::MAX));
        let keep = self.longest().saturating_sub(1);
        let start = window.len().saturating_sub(keep);
        self.tail = window.get(start..).unwrap_or_default().to_vec();
    }

    /// The longest pattern, in bytes.
    fn longest(&self) -> usize {
        self.rules
            .names
            .iter()
            .map(Vec::len)
            .fold(ADDRESS_LEN, usize::max)
    }

    /// Masks `payload` in place; returns how many addresses and names it masked, and how many
    /// host lists it could not walk (their unwalked rest is blanked, see `mask_device_list`).
    fn mask(&mut self, payload: &mut [u8]) -> (u32, u32) {
        let (mut masked, unmasked) = self.mask_device_list(payload);
        for (start, len, hit) in self.hits(payload) {
            let Some(window) = payload.get_mut(start..start.saturating_add(len)) else {
                continue;
            };
            match hit {
                Hit::Address => {
                    let sep = window.get(2).copied().unwrap_or(b':');
                    let replacement = self.placeholder(window, sep);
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
        (masked, unmasked)
    }

    /// The paired-host list (sonySocketV1.js `_parseDeviceList`): `kind, 01, count`, then per
    /// host 17 address bytes, a connected byte, a name length and the name, and one last byte. In
    /// the v2 layout (sonySocketV2.js `_parseDeviceList` :1019-1064) the sub-type is `00`, or
    /// `02` with three bytes between the connected byte and the name length.
    ///
    /// Upstream accepts the list only when the walk ends exactly one byte before the end of the
    /// payload. When it does not (the list is short, the count is wrong, the layout is not the
    /// one we know), nothing after the last entry walked can be told from a host name, so all of
    /// it is blanked and counted as one list not walked (the second number returned), never left
    /// readable.
    fn mask_device_list(&mut self, payload: &mut [u8]) -> (u32, u32) {
        let (Some(&kind), Some(&sub), Some(&count)) =
            (payload.first(), payload.get(1), payload.get(2))
        else {
            return (0, 0);
        };
        if kind != PERI_RET_PARAM && kind != PERI_NTFY_PARAM {
            return (0, 0);
        }
        let skipped = match self.layout {
            HostLayout::V1 if sub == DEVICE_LIST => 0,
            HostLayout::V2 if sub == DEVICE_LIST_V2_CLASSIC => 0,
            HostLayout::V2 if sub == DEVICE_LIST_V2 => V2_SKIPPED,
            HostLayout::V1 | HostLayout::V2 => return (0, 0),
        };
        let mut masked = 0u32;
        let mut offset = 3usize;
        let mut complete = true;
        for _ in 0..count {
            let end = offset.saturating_add(ADDRESS_LEN);
            let Some(address) = payload.get_mut(offset..end) else {
                complete = false;
                break;
            };
            if !self.is_placeholder(address) {
                let replacement = self.placeholder(address, b':');
                address.copy_from_slice(&replacement);
                masked = masked.saturating_add(1);
            }
            // The connected byte, the bytes the layout skips, then the name length.
            let len_at = end.saturating_add(1).saturating_add(skipped);
            let Some(&name_len) = payload.get(len_at) else {
                complete = false;
                break;
            };
            let start = len_at.saturating_add(1);
            let stop = start.saturating_add(usize::from(name_len));
            let Some(name) = payload.get_mut(start..stop) else {
                complete = false;
                break;
            };
            if name.iter().any(|&b| b != NAME_MASK) {
                name.fill(NAME_MASK);
                masked = masked.saturating_add(1);
            }
            offset = stop;
        }
        if complete && offset.saturating_add(1) == payload.len() {
            return (masked, 0);
        }
        match payload.get_mut(offset..) {
            Some(rest) if !rest.is_empty() => {
                if rest.iter().any(|&b| b != NAME_MASK) {
                    rest.fill(NAME_MASK);
                    masked = masked.saturating_add(1);
                }
                (masked, 1)
            }
            _ => (masked, 0),
        }
    }

    /// Every pattern in `bytes`, as (start, length, kind), not overlapping, in order. Our own
    /// placeholders are not patterns.
    pub(crate) fn hits(&self, bytes: &[u8]) -> Vec<(usize, usize, Hit)> {
        let mut found = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            match self.hit_at(bytes, i) {
                Some((len, hit)) => {
                    found.push((i, len, hit));
                    i = i.saturating_add(len);
                }
                None => i = i.saturating_add(1),
            }
        }
        found
    }

    fn hit_at(&self, bytes: &[u8], i: usize) -> Option<(usize, Hit)> {
        let rest = bytes.get(i..)?;
        // No guard on the neighbouring bytes: 17 bytes in the strict pattern are an address
        // whatever is next to them (binary fields and free text alike). Missing one would leak
        // it silently; a false match only masks or flags bytes that look like an address.
        if let Some(window) = rest.get(..ADDRESS_LEN)
            && is_address(window)
            && !self.is_placeholder(window)
        {
            return Some((ADDRESS_LEN, Hit::Address));
        }
        if let Some(window) = rest.get(..RAW_ADDRESS_LEN) {
            let mut reversed = self.rules.address;
            reversed.reverse();
            if window == self.rules.address {
                return Some((RAW_ADDRESS_LEN, Hit::RawAddress { reversed: false }));
            }
            if window == reversed {
                return Some((RAW_ADDRESS_LEN, Hit::RawAddress { reversed: true }));
            }
        }
        self.rules
            .names
            .iter()
            .filter(|n| n.len() >= MIN_NAME_LEN)
            .find(|n| rest.starts_with(n))
            .map(|n| (n.len(), Hit::Name))
    }

    /// Whether `window` is an address this scrubber wrote (`02:00:00:00:NN:NN`).
    fn is_placeholder(&self, window: &[u8]) -> bool {
        (1..=self.seen.len()).any(|n| {
            let index = u16::try_from(n).unwrap_or(u16::MAX);
            b":_"
                .iter()
                .any(|&sep| placeholder_text(index, sep) == window)
        })
    }

    /// The placeholder for the address in `window` (ASCII), written with `sep`.
    pub(crate) fn placeholder(&mut self, window: &[u8], sep: u8) -> Vec<u8> {
        let key = hex_key(window);
        let position = key.and_then(|k| self.seen.iter().position(|s| *s == k));
        let n = match (position, key) {
            (Some(p), _) => p.saturating_add(1),
            (None, Some(k)) => {
                self.seen.push(k);
                self.seen.len()
            }
            // Not hex (a paired-host entry can hold anything): a placeholder of its own.
            (None, None) => {
                self.seen.push([0; 12]);
                self.seen.len()
            }
        };
        placeholder_text(u16::try_from(n).unwrap_or(u16::MAX), sep)
    }
}

/// `02:00:00:00:HH:LL` for `n`.
fn placeholder_text(n: u16, sep: u8) -> Vec<u8> {
    let [hi, lo] = n.to_be_bytes();
    format_address([0x02, 0, 0, 0, hi, lo], sep)
}

fn format_address(address: [u8; 6], sep: u8) -> Vec<u8> {
    let sep = char::from(sep);
    address
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(&sep.to_string())
        .into_bytes()
}

/// The 12 hex digits of an ASCII address, upper case; `None` if it is not one.
fn hex_key(window: &[u8]) -> Option<[u8; 12]> {
    if !is_address(window) {
        return None;
    }
    let mut key = [0u8; 12];
    let digits = window
        .iter()
        .filter(|b| b.is_ascii_hexdigit())
        .map(u8::to_ascii_uppercase);
    for (slot, d) in key.iter_mut().zip(digits) {
        *slot = d;
    }
    Some(key)
}

/// Whether `window` is `XX?XX?XX?XX?XX?XX`, `?` one of `:` or `_` throughout.
fn is_address(window: &[u8]) -> bool {
    let Some(&sep) = window.get(2) else {
        return false;
    };
    window.len() == ADDRESS_LEN
        && (sep == b':' || sep == b'_')
        && window.iter().enumerate().all(|(i, &b)| {
            if i % 3 == 2 {
                b == sep
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::frame::{Decoder, MessageType};
    use super::*;

    const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x0A, 0x11, 0x22];

    fn rules() -> ScrubRules {
        ScrubRules {
            address: OWN,
            names: vec![b"Living Room Cans".to_vec(), b"ab".to_vec()],
        }
    }

    fn frame(payload: &[u8]) -> Vec<u8> {
        encode_unchecked(&Frame {
            kind: MessageType::from_byte(0x0e),
            seq: 0,
            payload: payload.to_vec(),
        })
    }

    fn decoded(bytes: &[u8]) -> Vec<u8> {
        let mut frames = Decoder::new().push(bytes);
        assert_eq!(frames.len(), 1, "{bytes:02x?}");
        frames.remove(0).unwrap().payload
    }

    // derived-upstream: sonySocketV1.js _parseDeviceList (:724-790), PERI_NTFY_PARAM 0x39, c7d169b;
    // two fictional hosts.
    fn device_list() -> Vec<u8> {
        let mut p = vec![0x39, 0x01, 0x02];
        p.extend_from_slice(b"02:00:00:ab:cd:ef");
        p.extend_from_slice(&[0x01, 0x05]);
        p.extend_from_slice(b"Phone");
        p.extend_from_slice(b"not an address!!!");
        p.extend_from_slice(&[0x00, 0x06]);
        p.extend_from_slice(b"Laptop");
        p.push(0x01);
        p
    }

    proptest! {
        // Rule E1: an invariant, not an expected value. Whatever frames arrive on a v2 link
        // (host-list opcodes included), the scrubber returns the same number of frames, each of
        // which still decodes: masking never changes a length, so it never breaks a frame.
        #[test]
        fn v2_scrubber_keeps_every_frame_decodable(
            payloads in proptest::collection::vec(
                (
                    proptest::sample::select(vec![0x0cu8, 0x0e]),
                    any::<u8>(),
                    prop_oneof![
                        proptest::collection::vec(any::<u8>(), 0..80),
                        (
                            proptest::sample::select(vec![0x37u8, 0x39]),
                            proptest::sample::select(vec![0x00u8, 0x02]),
                            proptest::collection::vec(any::<u8>(), 0..80),
                        )
                            .prop_map(|(op, sub, mut rest)| {
                                rest.insert(0, sub);
                                rest.insert(0, op);
                                rest
                            }),
                    ],
                ),
                0..6,
            ),
        ) {
            let mut stream = Vec::new();
            for (kind, seq, payload) in &payloads {
                stream.extend(encode_unchecked(&Frame {
                    kind: MessageType::from_byte(*kind),
                    seq: *seq,
                    payload: payload.clone(),
                }));
            }
            let mut scrubber = Scrubber::v2(rules());
            let mut out = scrubber.push(&stream).bytes;
            out.extend(scrubber.finish().bytes);
            let frames = Decoder::new().push(&out);
            prop_assert_eq!(frames.len(), payloads.len());
            prop_assert!(frames.iter().all(Result::is_ok));
        }
    }

    #[test]
    fn a_paired_host_list_is_masked_and_still_decodes() {
        let mut s = Scrubber::new(rules());
        let out = s.push(&frame(&device_list()));
        assert_eq!(out.masked, 4);
        assert_eq!(out.unmasked, 0);
        let mut want = vec![0x39, 0x01, 0x02];
        want.extend_from_slice(b"02:00:00:00:00:02");
        want.extend_from_slice(&[0x01, 0x05]);
        want.extend_from_slice(b"*****");
        want.extend_from_slice(b"02:00:00:00:00:03");
        want.extend_from_slice(&[0x00, 0x06]);
        want.extend_from_slice(b"******");
        want.push(0x01);
        assert_eq!(decoded(&out.bytes), want);
    }

    // derived-upstream: sonySocketV2.js `_parseDeviceList` :1019-1064 (entry = 17 address bytes,
    // conn, 3 skipped bytes, name length, name; sub-type 00 or 02) in `handleMessageType2`
    // :1248-1257, c7d169b; two fictional hosts.
    fn v2_device_list() -> Vec<u8> {
        let mut p = vec![0x37, 0x02, 0x02];
        p.extend_from_slice(b"02:00:00:AA:00:01");
        p.extend_from_slice(&[0x01, 0x00, 0x00, 0x00, 0x0b]);
        p.extend_from_slice(b"Desk Laptop");
        p.extend_from_slice(b"02:00:00:AA:00:02");
        p.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x0c]);
        p.extend_from_slice(b"Pocket Phone");
        p.push(0x01);
        p
    }

    #[test]
    fn masks_v2_host_list() {
        let mut s = Scrubber::v2(rules());
        let out = s.push(&frame(&v2_device_list()));
        assert_eq!(out.masked, 4);
        assert_eq!(out.unmasked, 0);
        let mut want = vec![0x37, 0x02, 0x02];
        want.extend_from_slice(b"02:00:00:00:00:02");
        want.extend_from_slice(&[0x01, 0x00, 0x00, 0x00, 0x0b]);
        want.extend_from_slice(b"***********");
        want.extend_from_slice(b"02:00:00:00:00:03");
        want.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x0c]);
        want.extend_from_slice(b"************");
        want.push(0x01);
        assert_eq!(decoded(&out.bytes), want);
        // Masking again changes nothing: our own placeholders are not hosts to mask.
        let again = s.push(&frame(&want));
        assert_eq!(again.masked, 0);

        // The v1 layout does not know this list: the names stay, the ASCII addresses are still
        // caught as addresses.
        let mut v1 = Scrubber::new(rules());
        let out = v1.push(&frame(&v2_device_list()));
        assert_eq!(out.masked, 2);
        let got = decoded(&out.bytes);
        assert!(got.windows(11).any(|w| w == b"Desk Laptop"));
        assert!(!got.windows(17).any(|w| w == b"02:00:00:AA:00:01"));
    }

    // provenance: derived-upstream, mos9527 `ProtocolV2T2.hpp` L1651-1660 and L4808-4821 (6d6296a):
    // a sub-type 00 entry has no class-of-device bytes; a fictional host.
    #[test]
    fn masks_v2_classic_host_list() {
        let list = |address: &[u8], name: &[u8]| {
            let mut p = vec![0x37, 0x00, 0x01];
            p.extend_from_slice(address);
            p.extend_from_slice(&[0x01, 0x0b]);
            p.extend_from_slice(name);
            p.push(0x01);
            p
        };
        let out = Scrubber::v2(rules()).push(&frame(&list(b"02:00:00:AA:00:01", b"Desk Laptop")));
        assert_eq!((out.masked, out.unmasked), (2, 0));
        assert_eq!(
            decoded(&out.bytes),
            list(b"02:00:00:00:00:02", b"***********")
        );
    }

    #[test]
    fn v2_scrubber_does_not_apply_the_v2_layout_to_a_v1_list() {
        // A v1 list (sub-type 01) through the v2 scrubber: the layout does not apply, the ASCII
        // addresses are still masked by pattern.
        let out = Scrubber::v2(rules()).push(&frame(&device_list()));
        assert_eq!(out.masked, 1);
        assert_eq!(out.unmasked, 0);
    }

    /// A v1 host entry: address, connected byte, name length, name.
    fn entry(address: &[u8; 17], conn: u8, name: &[u8]) -> Vec<u8> {
        let mut e = address.to_vec();
        e.push(conn);
        e.push(u8::try_from(name.len()).unwrap());
        e.extend_from_slice(name);
        e
    }

    /// Scrubs `payload` as a v1 frame; the host names must not survive, the frame must still
    /// decode, and the walk that could not finish must be reported.
    fn assert_names_gone(payload: &[u8]) {
        let mut s = Scrubber::new(rules());
        let out = s.push(&frame(payload));
        let got = decoded(&out.bytes);
        assert_eq!(got.len(), payload.len());
        for name in [&b"Desk Laptop"[..], b"Pocket Phone"] {
            assert!(
                !got.windows(name.len()).any(|w| w == name),
                "{:?} left in {got:02x?}",
                String::from_utf8_lossy(name)
            );
            // Nor any readable piece of a name (3 bytes or more): a name length shorter than
            // the name, or bytes after the list, leave the rest of the name behind.
            for piece in name.windows(3) {
                assert!(
                    !got.windows(3).any(|w| w == piece),
                    "fragment {:?} left in {got:02x?}",
                    String::from_utf8_lossy(piece)
                );
            }
        }
        assert!(out.unmasked > 0, "layout not walked, but nothing reported");
    }

    // Our rule D7 (specified behaviour), not upstream: a host list whose walk does not end one
    // byte before the end of the payload (upstream `_parseDeviceList` requires exactly that)
    // must not leave anything after the last walked entry readable.
    #[test]
    fn a_host_list_that_does_not_walk_cleanly_is_blanked_and_reported() {
        let a = entry(b"02:00:00:AA:00:01", 0x01, b"Desk Laptop");
        let b = entry(b"02:00:00:AA:00:02", 0x00, b"Pocket Phone");
        // count too low: 1 announced, 2 present
        let mut p = vec![0x39, 0x01, 0x01];
        p.extend(&a);
        p.extend(&b);
        p.push(0x01);
        assert_names_gone(&p);
        // count too high: 3 announced, 2 present
        p[2] = 0x03;
        assert_names_gone(&p);
        // name length longer than what is left
        let mut p = vec![0x39, 0x01, 0x02];
        p.extend(&a);
        p.extend(&b);
        p.push(0x01);
        let at = 3 + a.len() + 17 + 1;
        p[at] = 0x7f;
        assert_names_gone(&p);
        // name length shorter than the name: the rest of the name is left over
        p[at] = 0x02;
        assert_names_gone(&p);
        // bytes after the playing byte
        let mut p = vec![0x39, 0x01, 0x02];
        p.extend(&a);
        p.extend(&b);
        p.extend_from_slice(&[0x01, b'P', b'o', b'c', b'k', b'e', b't', b' ', b'P']);
        assert_names_gone(&p);
    }

    #[test]
    fn a_clean_host_list_reports_nothing_unmasked() {
        let out = Scrubber::new(rules()).push(&frame(&device_list()));
        assert_eq!(out.unmasked, 0);
    }

    /// A v2 host entry: address, connected byte, three skipped bytes, name length, name.
    fn entry_v2(address: &[u8; 17], conn: u8, name: &[u8]) -> Vec<u8> {
        let mut e = address.to_vec();
        e.extend_from_slice(&[conn, 0x00, 0x00, 0x00]);
        e.push(u8::try_from(name.len()).unwrap());
        e.extend_from_slice(name);
        e
    }

    /// Scrubs `payload` as a v2 frame; no host name may survive and the walk that could not
    /// finish must be reported.
    fn assert_v2_names_gone(payload: &[u8]) {
        let out = Scrubber::v2(rules()).push(&frame(payload));
        let got = decoded(&out.bytes);
        assert_eq!(got.len(), payload.len());
        for name in [&b"Desk Laptop"[..], b"Pocket Phone"] {
            assert!(
                !got.windows(name.len()).any(|w| w == name),
                "{:?} left in {got:02x?}",
                String::from_utf8_lossy(name)
            );
            // Nor any readable piece of a name (3 bytes or more): a name length shorter than
            // the name, or bytes after the list, leave the rest of the name behind.
            for piece in name.windows(3) {
                assert!(
                    !got.windows(3).any(|w| w == piece),
                    "fragment {:?} left in {got:02x?}",
                    String::from_utf8_lossy(piece)
                );
            }
        }
        assert!(out.unmasked > 0, "layout not walked, but nothing reported");
    }

    // Our rule D7 (specified behaviour): upstream `_parseDeviceList` :1060 accepts a v2 list only
    // when the walk ends one byte before the end of the payload; a list that does not is
    // blanked after its last walked entry and reported, never left readable.
    #[test]
    fn a_v2_host_list_that_does_not_walk_cleanly_is_blanked_and_reported() {
        let a = entry_v2(b"02:00:00:AA:00:01", 0x01, b"Desk Laptop");
        let b = entry_v2(b"02:00:00:AA:00:02", 0x00, b"Pocket Phone");
        // count too low: 1 announced, 2 present
        let mut p = vec![0x37, 0x02, 0x01];
        p.extend(&a);
        p.extend(&b);
        p.push(0x01);
        assert_v2_names_gone(&p);
        // count too high: 3 announced, 2 present
        p[2] = 0x03;
        assert_v2_names_gone(&p);
        // misaligned: the name length points past the payload, or short of the name
        let mut p = vec![0x37, 0x02, 0x02];
        p.extend(&a);
        p.extend(&b);
        p.push(0x01);
        let at = 3 + a.len() + 17 + 4;
        p[at] = 0x7f;
        assert_v2_names_gone(&p);
        p[at] = 0x02;
        assert_v2_names_gone(&p);
        // the v1 layout in a v2 list: one skipped byte too few
        let mut p = vec![0x37, 0x02, 0x02];
        for (address, conn, name) in [
            (b"02:00:00:AA:00:01", 0x01, &b"Desk Laptop"[..]),
            (b"02:00:00:AA:00:02", 0x00, b"Pocket Phone"),
        ] {
            p.extend_from_slice(address);
            p.push(conn);
            p.push(u8::try_from(name.len()).unwrap());
            p.extend_from_slice(name);
        }
        p.push(0x01);
        assert_v2_names_gone(&p);
    }

    #[test]
    fn a_clean_v2_host_list_reports_nothing_unmasked() {
        let out = Scrubber::v2(rules()).push(&frame(&v2_device_list()));
        assert_eq!(out.unmasked, 0);
    }

    #[test]
    fn the_same_address_gets_the_same_placeholder_and_the_own_one_is_01() {
        let mut s = Scrubber::new(rules());
        let out = s.push(&frame(
            b"\x3d\x00\x30\x32:00:00:0A:11:22 02:00:00:AB:CD:EF 02_00_00_ab_cd_ef",
        ));
        assert_eq!(out.masked, 3);
        assert_eq!(
            decoded(&out.bytes),
            b"\x3d\x00\x30\x32:00:00:00:00:01 02:00:00:00:00:02 02_00_00_00_00_02".to_vec()
        );
    }

    // our rule D7 (specified behaviour): inside a frame, 17 bytes in the strict address pattern
    // are an address whatever byte comes before or after them
    #[test]
    fn an_address_next_to_letters_or_digits_is_masked_and_counted() {
        let mut s = Scrubber::new(rules());
        let out = s.push(&frame(b"\x3d\x00x02:00:00:AB:CD:EFy 702_00_00_ab_cd_ef9"));
        assert_eq!((out.masked, out.unmasked), (2, 0));
        assert_eq!(
            decoded(&out.bytes),
            b"\x3d\x00x02:00:00:00:00:02y 702_00_00_00_00_029".to_vec()
        );
    }

    #[test]
    fn stray_address_next_to_letters_is_counted() {
        let mut s = Scrubber::new(rules());
        let out = s.push(b"x02:00:00:AB:CD:EFy");
        assert_eq!((out.masked, out.unmasked), (0, 1));
    }

    #[test]
    fn binary_address_and_known_names_are_masked() {
        let mut s = Scrubber::new(rules());
        let mut reversed = OWN;
        reversed.reverse();
        let mut p = vec![0x01];
        p.extend_from_slice(&OWN);
        p.extend_from_slice(&reversed);
        p.extend_from_slice(b"Living Room Cans ab");
        let out = s.push(&frame(&p));
        assert_eq!(out.masked, 3);
        let mut want = vec![0x01, 0x02, 0, 0, 0, 0, 0x01, 0x01, 0, 0, 0, 0, 0x02];
        want.extend_from_slice(b"**************** ab");
        assert_eq!(decoded(&out.bytes), want);
    }

    #[test]
    fn frames_without_personal_data_pass_through_byte_for_byte() {
        let mut s = Scrubber::new(rules());
        // derived-upstream: the init exchange fixture's battery reply (xm4_init_derived.txt).
        let raw = [
            0x3e, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x03, 0x01, 0x00, 0x40, 0x50, 0x3c,
        ];
        assert_eq!(
            s.push(&raw),
            Scrubbed {
                bytes: raw.to_vec(),
                masked: 0,
                unmasked: 0
            }
        );
    }

    #[test]
    fn a_frame_split_over_chunks_is_masked_once_complete() {
        let mut s = Scrubber::new(rules());
        let whole = frame(&device_list());
        let (a, b) = whole.split_at(20);
        let first = s.push(a);
        assert_eq!(first.bytes, Vec::<u8>::new());
        let second = s.push(b);
        assert_eq!(second.masked, 4);
        assert!(!second.bytes.windows(5).any(|w| w == b"Phone"));
    }

    #[test]
    fn stray_bytes_are_counted_across_chunks_never_claimed_masked() {
        let mut s = Scrubber::new(rules());
        let first = s.push(b"02:00:00");
        let second = s.push(b":AB:CD:EF");
        assert_eq!((first.masked, first.unmasked), (0, 0));
        assert_eq!((second.masked, second.unmasked), (0, 1));
        assert_eq!(second.bytes, b":AB:CD:EF".to_vec());
    }

    #[test]
    fn a_frame_that_does_not_decode_is_passed_through_and_counted() {
        let mut s = Scrubber::new(rules());
        let mut bad = frame(b"\x01Living Room Cans");
        let last = bad.len().saturating_sub(2);
        if let Some(b) = bad.get_mut(last) {
            *b = b.wrapping_add(1);
        }
        let out = s.push(&bad);
        assert_eq!((out.masked, out.unmasked), (0, 1));
        assert_eq!(out.bytes, bad);
    }

    #[test]
    fn a_partial_frame_at_the_end_is_counted() {
        let mut s = Scrubber::new(rules());
        let whole = frame(b"\x01Living Room Cans");
        // Everything but the checksum and the end byte.
        let half = whole.get(..whole.len().saturating_sub(2)).unwrap();
        assert_eq!(s.push(half).bytes, Vec::<u8>::new());
        let out = s.finish();
        assert_eq!(out.bytes, half.to_vec());
        assert_eq!(out.unmasked, 1);
    }

    #[test]
    fn unframed_streams_are_only_counted() {
        let mut s = Scrubber::unframed(rules());
        let out = s.push(&frame(b"\x01Living Room Cans"));
        assert_eq!((out.masked, out.unmasked), (0, 1));
    }
}
