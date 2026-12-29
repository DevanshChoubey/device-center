// Uses the frame layout ported from BudsLink (https://github.com/maniacx/BudsLink),
// boseBuds/boseBudsSocket.js (_encodeBose :104-114, _extractMessage :129-148, _parseAllBTDevices
// :1098-1123, _parseBTDeviceInfo :1130-1142) and the function ids of boseBudsConfig.js
// (CommandType :38-77), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Masking host addresses, host names, mode names and serial numbers inside a recorded Bose byte
//! stream, for `dcx record` fixtures (rule D7).
//!
//! A [`BoseScrubber`] takes one direction of one link, chunk by chunk, and walks frames with the
//! length rule of [`super::frame`]. Header bytes are never changed, so the stream still frames.
//!
//! - **Kept payloads**: the functions [`super::messages`] decodes, which carry no personal data.
//!   The device's own address (both byte orders, and in text) and every name in the rules are
//!   still masked inside them, as the Sony scrubber's search does. Each pattern masked counts
//!   once in [`Scrubbed::masked`].
//! - **Every other function** (device management `04xx`, serial `0007`, product name `0102`,
//!   audio-mode configs `1F06`, anything unknown): every payload byte becomes `00`. Such
//!   a frame counts once in [`Scrubbed::masked`] if it held anything.
//! - A partial frame left at [`BoseScrubber::finish`] is zeroed whole and counts once in
//!   [`Scrubbed::unmasked`]. A frame is held back until its last byte arrives.

use std::fmt;

use super::messages::function as f;
use crate::sony::scrub::{Hit, NAME_MASK, RAW_PLACEHOLDER, ScrubRules, Scrubbed, Scrubber};

/// Functions whose payload holds no personal data and passes.
const KEPT: [u16; 25] = [
    f::FIRMWARE,
    f::BATTERY,
    f::CHARGING,
    f::IN_EAR,
    f::EQ,
    f::ANR,
    f::AUDIO_MODE_CURRENT,
    f::CNC,
    f::SPATIAL,
    f::DUAL_CONNECTION,
    f::SIDETONE,
    f::AUTO_ANSWER,
    f::AUTO_PAUSE,
    f::AUTO_TRANSPARENCY,
    f::VOICE_PROMPTS,
    f::AUTO_POWER_OFF,
    f::NOTIFICATIONS,
    f::ALERTS,
    f::BUTTONS,
    f::KEEP_LEVEL,
    f::IN_EAR_SETTINGS,
    f::OFF_WHEN_STILL,
    f::FLIP_TO_OFF,
    f::AUTO_VOLUME,
    f::TOUCH_CONTROLS,
];

const HEADER: usize = 4;

/// Masks one direction of one Bose link. See the module documentation.
#[derive(Clone)]
pub struct BoseScrubber {
    /// For its rules and placeholder numbering only; it never sees the stream as frames.
    inner: Scrubber,
    /// An unfinished frame.
    pending: Vec<u8>,
}

/// No rules (they hold the device's address) and no bytes in the output.
impl fmt::Debug for BoseScrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BoseScrubber")
    }
}

impl BoseScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new(rules: ScrubRules) -> Self {
        Self {
            inner: Scrubber::unframed(rules),
            pending: Vec::new(),
        }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        self.pending.extend_from_slice(bytes);
        while let Some(&len) = self.pending.get(3) {
            let total = HEADER.saturating_add(usize::from(len));
            if self.pending.len() < total {
                break;
            }
            let mut frame: Vec<u8> = self.pending.drain(..total).collect();
            self.frame(&mut frame, &mut out);
        }
        out
    }

    /// Ends the stream: a frame still held back is zeroed whole and counted as unmasked.
    pub fn finish(&mut self) -> Scrubbed {
        let mut out = Scrubbed::default();
        let fragment = std::mem::take(&mut self.pending);
        if !fragment.is_empty() {
            out.bytes = vec![0; fragment.len()];
            out.unmasked = 1;
        }
        out
    }

    fn frame(&mut self, frame: &mut [u8], out: &mut Scrubbed) {
        let function = match frame {
            [hi, lo, ..] => u16::from_be_bytes([*hi, *lo]),
            _ => 0,
        };
        if let Some(payload) = frame.get_mut(HEADER..) {
            if KEPT.contains(&function) {
                out.masked = out.masked.saturating_add(self.mask_patterns(payload));
            } else if payload.iter().any(|&b| b != 0) {
                payload.fill(0);
                out.masked = out.masked.saturating_add(1);
            }
        }
        out.bytes.extend_from_slice(frame);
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

    const ADDR: [u8; 6] = [0x02, 0, 0, 0xaa, 0, 0x03];

    fn scrubber() -> BoseScrubber {
        BoseScrubber::new(ScrubRules {
            address: ADDR,
            names: vec![b"Pocket Buds".to_vec(), b"Desk Laptop".to_vec()],
        })
    }

    /// A frame with the length computed (the header rule, `_encodeBose`).
    fn frame(function: u16, op: u8, payload: &[u8]) -> Vec<u8> {
        let [hi, lo] = function.to_be_bytes();
        let mut v = vec![hi, lo, op, u8::try_from(payload.len()).unwrap()];
        v.extend_from_slice(payload);
        v
    }

    fn zeroed(mut f: Vec<u8>) -> Vec<u8> {
        for b in f.iter_mut().skip(4) {
            *b = 0;
        }
        f
    }

    fn contains(h: &[u8], n: &[u8]) -> bool {
        h.windows(n.len()).any(|w| w == n)
    }

    // derived-upstream: boseBudsSocket.js _parseAllBTDevices (:1098-1123), _parseBTDeviceInfo
    // (:1130-1142), c7d169b, computed by hand: a count byte then 6-byte addresses plus flags; the
    // info reply holds an address, flags and the host's name. Addresses and names are fictional.
    #[test]
    fn device_list_and_info_are_masked() {
        let list = frame(
            0x0404,
            3,
            &[0x02, 0x02, 0, 0, 0xaa, 0, 0x01, 0x02, 0, 0, 0xaa, 0, 0x02],
        );
        let mut info_payload = vec![0x02, 0, 0, 0xaa, 0, 0x01, 0x01, 0, 0];
        info_payload.extend_from_slice(b"Desk Laptop");
        let info = frame(0x0405, 3, &info_payload);
        let mut s = scrubber();
        let out = s.push(&[list.clone(), info.clone()].concat());
        assert_eq!(out.bytes, [zeroed(list), zeroed(info)].concat());
        assert_eq!((out.masked, out.unmasked), (2, 0));
        assert_eq!(s.finish(), Scrubbed::default());
    }

    // derived-upstream: boseBudsConfig.js CommandType SERIAL 0x0007, PRODUCT_NAME 0x0102,
    // AUDIOMODE_CONFIG 0x1F06 (:38-77), c7d169b: not in the kept list, so zeroed.
    #[test]
    fn serial_product_name_and_mode_config_are_masked() {
        for function in [0x0007u16, 0x0102, 0x1f06] {
            let f = frame(function, 3, b"Pocket Buds 12345");
            let out = scrubber().push(&f);
            assert_eq!(out.bytes, zeroed(f), "{function:#06x}");
            assert_eq!(out.masked, 1);
        }
    }

    // derived-upstream: the Task 4 frames (battery _parseBatteryLevel :510-550, firmware
    // _parseFirmware :480-489), c7d169b, computed by hand.
    #[test]
    fn battery_and_firmware_are_kept() {
        let battery = frame(0x0202, 3, &[0x46, 0, 0, 2, 0x41, 0, 0, 1, 0x32, 0, 0, 3]);
        let firmware = frame(0x0005, 3, b"1.2.3");
        let both = [battery, firmware].concat();
        let out = scrubber().push(&both);
        assert_eq!(out.bytes, both);
        assert_eq!((out.masked, out.unmasked), (0, 0));
    }

    // derived-doc: Sony scrubber's address search (`sony::scrub`), reused; fictional address
    // 02:00:00:00:00:01 and name from the rules.
    #[test]
    fn address_inside_kept_payload_is_masked() {
        let mut s = scrubber();
        let direct = frame(0x0005, 3, &[0x02, 0, 0, 0xaa, 0, 0x03]);
        let reversed = frame(0x0005, 3, &[0x03, 0, 0xaa, 0, 0, 0x02]);
        let named = frame(0x0005, 3, b"Pocket Buds");
        for f in [direct, reversed, named.clone()] {
            let out = s.push(&f);
            assert_eq!(out.masked, 1, "{f:?}");
            assert_eq!(out.bytes.get(..4), f.get(..4));
            assert_ne!(out.bytes.get(4..), f.get(4..));
        }
        let out = scrubber().push(&named);
        assert!(!contains(&out.bytes, b"Pocket Buds"));
    }

    #[test]
    fn frames_split_across_pushes() {
        let list = frame(0x0404, 3, &[0x02, 0x02, 0, 0, 0xaa, 0, 0x01]);
        let whole = scrubber().push(&list);
        let mut s = scrubber();
        let mut bytes = Vec::new();
        let mut masked = 0;
        for b in &list {
            let out = s.push(&[*b]);
            bytes.extend(out.bytes);
            masked += out.masked;
        }
        assert_eq!(bytes, whole.bytes);
        assert_eq!(masked, whole.masked);
    }

    #[test]
    fn partial_frame_at_finish_is_unmasked() {
        let mut s = scrubber();
        assert_eq!(s.push(&[0x04, 0x04, 0x03]).bytes, Vec::<u8>::new());
        let out = s.finish();
        assert_eq!(out.bytes, vec![0, 0, 0]);
        assert_eq!((out.masked, out.unmasked), (0, 1));
    }
}
