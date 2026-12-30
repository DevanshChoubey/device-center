// The masking rules are ours; the packet layouts are those of `super::messages`.

//! Masking a recorded AirPods stream, for `dcx record` fixtures (rule D7).
//!
//! One chunk of an L2CAP link is one packet. A packet passes whole only when it is one this app
//! sends or decodes, at its exact length: the handshake and its answer, the request for reports, a
//! battery report, an ear detection report, and the noise control and conversational awareness
//! settings. Every other packet
//! keeps its header and opcode (six bytes; none of a header we do not know) and the rest becomes `00`, counted once in
//! [`Scrubbed::masked`]: the device info packet (`1D`) holds the name and serial numbers, and the
//! device sends it as soon as reports are asked for.
//!
//! Type `58` carries the microphone's sound, which must never be printed (`docs/airpods-microphone.md`). This
//! app never asks for it; the packet is masked all the same, in a recording and by [`mask_sound`] in
//! `dcx --trace-frames`. A packet that may be sound counts as sound.

use super::guard::encode;
use super::messages::{Message, NoiseMode, Request, decode};
use crate::sony::scrub::Scrubbed;

/// The type of the packets with the microphone's sound.
const MICROPHONE: u8 = 0x58;
/// The packets of that type known to hold no sound: the microphone's start and stop, here only to be
/// recognised. Nothing in this app can send them. From librepods-org/librepods pull request 655,
/// commit 99b0e580a93f2a26647f89816895ca1e5f70a3ec, `linux-rust/src/bluetooth/aacp.rs:30-36`.
const MICROPHONE_CONTROL: [&[u8]; 2] = [
    &[
        0x04, 0x00, 0x04, 0x00, 0x58, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x01, 0x82, 0x00, 0x00,
        0x00, 0x04, 0x96, 0x00,
    ],
    &[
        0x04, 0x00, 0x04, 0x00, 0x58, 0x00, 0x00, 0x00, 0x02, 0x00, 0x03, 0x01,
    ],
];

/// Masks one direction of one link.
#[derive(Debug, Clone, Default)]
pub struct AirpodsScrubber;

impl AirpodsScrubber {
    /// A scrubber for one direction of a link.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Takes the next packet.
    #[must_use]
    pub fn push(&mut self, packet: &[u8]) -> Scrubbed {
        if passes(packet) {
            return Scrubbed {
                bytes: packet.to_vec(),
                ..Scrubbed::default()
            };
        }
        mask(packet)
    }

    /// Ends the stream: nothing is held back.
    #[must_use]
    pub fn finish(&mut self) -> Scrubbed {
        Scrubbed::default()
    }
}

/// `packet` for `dcx --trace-frames`: whole, unless it holds or may hold the microphone's sound. Then
/// only its type, subtype and length are left.
#[must_use]
pub fn mask_sound(packet: &[u8]) -> Scrubbed {
    if may_be_sound(packet) {
        return mask(packet);
    }
    Scrubbed {
        bytes: packet.to_vec(),
        ..Scrubbed::default()
    }
}

/// Whether the microphone's sound cannot be ruled out: type `58` in any but the known control forms, or a
/// packet whose header or type we cannot read.
fn may_be_sound(packet: &[u8]) -> bool {
    match packet {
        [0x00 | 0x01 | 0x04, 0x00, 0x04, 0x00] => false,
        [0x00 | 0x01 | 0x04, 0x00, 0x04, 0x00, kind, 0x00, ..] if *kind != MICROPHONE => false,
        _ => !MICROPHONE_CONTROL.contains(&packet),
    }
}

/// `packet` with everything after its header, type and (type `58`) subtype zeroed; all of it when the
/// header is not one we know.
fn mask(packet: &[u8]) -> Scrubbed {
    let kept = match packet {
        [0x04, 0x00, 0x04, 0x00, MICROPHONE, ..] => 8,
        [0x00 | 0x01 | 0x04, 0x00, 0x04, 0x00, ..] => 6,
        _ => 0,
    };
    let mut bytes = packet.to_vec();
    let mut masked = 0;
    if let Some(rest) = bytes.get_mut(kept..)
        && rest.iter().any(|b| *b != 0)
    {
        rest.fill(0);
        masked = 1;
    }
    Scrubbed {
        bytes,
        masked,
        unmasked: 0,
    }
}

fn passes(packet: &[u8]) -> bool {
    if MICROPHONE_CONTROL.contains(&packet) {
        return true;
    }
    match decode(packet) {
        Message::HandshakeAck => packet.len() == 4,
        Message::Battery(Ok(_))
        | Message::NoiseControl(_)
        | Message::ConversationalAwareness(_)
        | Message::Tune(..)
        | Message::EarDetection(_) => true,
        Message::Battery(Err(_)) | Message::Other => [
            Request::Handshake,
            Request::Notifications,
            Request::SetNoiseControl(NoiseMode::Off),
            Request::SetNoiseControl(NoiseMode::NoiseCancelling),
            Request::SetNoiseControl(NoiseMode::Transparency),
        ]
        .into_iter()
        .any(|r| encode(r).is_ok_and(|p| p == packet)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // rule D7; the packets are those of the `messages` and `guard` tests
    #[test]
    fn known_packets_pass_whole() {
        for p in [
            "00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00",
            "01 00 04 00",
            "04 00 04 00 0f 00 ff ff ff ff",
            "04 00 04 00 04 00 03 02 01 64 02 01 04 01 63 01 01 08 01 11 02 01",
            "04 00 04 00 09 00 0d 02 00 00 00",
            "04 00 04 00 09 00 28 01 00 00 00",
            // Masked, this would say that both earbuds are in the ear.
            "04 00 04 00 06 00 00 01",
        ] {
            let p = hex(p);
            let out = AirpodsScrubber::new().push(&p);
            assert_eq!((out.bytes, out.masked, out.unmasked), (p, 0, 0));
        }
    }

    #[test]
    fn everything_else_keeps_only_its_header() {
        // a device info packet with a name, a longer handshake answer, an earbud role report
        for (p, kept) in [
            ("04 00 04 00 1d 00 41 69 72 00", 6),
            ("01 00 04 00 05 06 07", 6),
            ("04 00 04 00 08 00 01 02", 6),
        ] {
            let p = hex(p);
            let out = AirpodsScrubber::new().push(&p);
            assert_eq!(out.bytes[..kept], p[..kept]);
            assert!(out.bytes[kept..].iter().all(|b| *b == 0));
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
        let short = hex("04 00 04 00 1d");
        assert_eq!(AirpodsScrubber::new().push(&short).bytes, short);
        assert_eq!(AirpodsScrubber::new().finish(), Scrubbed::default());
    }

    /// Synthetic: only the first eight bytes and the frame layout (timestamp, length, frame) are facts.
    /// derived-doc: librepods-org/librepods pull request 655, commit
    /// 99b0e580a93f2a26647f89816895ca1e5f70a3ec, `linux-rust/src/bluetooth/aacp_audio.rs:4-41`, read
    /// 2026-12-22. The rest is `A5`, which stands for sound.
    fn sound() -> Vec<u8> {
        let mut p = hex("04 00 04 00 58 00 01 00");
        p.resize(200, 0xA5);
        p
    }

    /// The two ways a frame is printed: a recording, and `--trace-frames`.
    fn both(packet: &[u8]) -> [Scrubbed; 2] {
        [AirpodsScrubber::new().push(packet), mask_sound(packet)]
    }

    #[test]
    fn microphone_sound_keeps_only_type_subtype_and_length() {
        for out in both(&sound()) {
            assert_eq!(out.bytes[..8], hex("04 00 04 00 58 00 01 00"));
            assert_eq!(out.bytes.len(), 200);
            assert!(out.bytes[8..].iter().all(|b| *b == 0));
            assert_eq!((out.masked, out.unmasked), (1, 0));
        }
    }

    #[test]
    fn a_packet_that_may_be_sound_is_masked() {
        for start in [
            // a subtype nobody names, one of a control form, a wide type
            "04 00 04 00 58 00 02 00",
            "04 00 04 00 58 00 00 00",
            "04 00 04 00 58 01 01 00",
            // the start and stop forms with something after them, and the start form cut short
            "04 00 04 00 58 00 00 00 09 00 00 01 82 00 00 00 04 96 00",
            "04 00 04 00 58 00 00 00 02 00 03 01",
            "04 00 04 00 58 00 00 00 09 00 00 01 82",
        ] {
            let mut p = hex(start);
            p.push(0xA5);
            for out in both(&p) {
                assert_eq!(out.bytes[..8], p[..8], "{start}");
                assert_eq!(out.bytes.len(), p.len(), "{start}");
                assert!(out.bytes[8..].iter().all(|b| *b == 0), "{start}");
            }
        }
        // A packet without a header we know keeps nothing but its length.
        for p in [
            "a5 a5 a5",
            "04 00 05 00 58 00 01 00 a5",
            "a5 a5 a5 a5 a5 a5 a5 a5 a5 a5",
        ] {
            let p = hex(p);
            for out in both(&p) {
                assert_eq!(out.bytes, vec![0; p.len()]);
                assert_eq!(out.masked, 1);
            }
        }
        // Too short to hold sound.
        for p in ["", "04 00 04 00 58", "04 00 04 00 58 00 01"] {
            for out in both(&hex(p)) {
                assert_eq!((out.bytes, out.masked), (hex(p), 0));
            }
        }
    }

    // derived-doc: the same commit, `linux-rust/src/bluetooth/aacp.rs:30-36`. They hold no sound.
    #[test]
    fn the_two_known_control_forms_pass_and_nothing_can_send_them() {
        for p in [
            "04 00 04 00 58 00 00 00 09 00 00 01 82 00 00 00 04 96 00",
            "04 00 04 00 58 00 00 00 02 00 03 01",
        ] {
            let p = hex(p);
            for out in both(&p) {
                assert_eq!((out.bytes, out.masked), (p.clone(), 0));
            }
        }
        assert!(crate::airpods::guard::SENT.iter().all(|s| s.id != 0x0458));
    }

    #[test]
    fn a_trace_keeps_every_packet_that_cannot_be_sound() {
        for p in [
            "00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00",
            "01 00 04 00",
            "01 00 04 00 05 00 07 08 09",
            "04 00 04 00 1d 00 41 69 72 00",
            "04 00 04 00 08 00 01 02",
        ] {
            let p = hex(p);
            let out = mask_sound(&p);
            assert_eq!((out.bytes, out.masked, out.unmasked), (p, 0, 0));
        }
    }
}
