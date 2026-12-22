// The masking rules are ours; the packet layouts are those of `super::messages`.

//! Masking a recorded AirPods stream, for `dcx record` fixtures (rule D7).
//!
//! One chunk of an L2CAP link is one packet. A packet passes whole only when it is one this app
//! sends or decodes, at its exact length: the handshake and its answer, the request for reports, a
//! battery report, an ear detection report, and the noise control and conversational awareness
//! settings. Every other packet
//! keeps its header and opcode (six bytes) and the rest becomes `00`, counted once in
//! [`Scrubbed::masked`]: the device info packet (`1D`) holds the name and serial numbers, and the
//! device sends it as soon as reports are asked for.

use super::guard::encode;
use super::messages::{Message, NoiseMode, Request, decode};
use crate::sony::scrub::Scrubbed;

/// How many bytes of a packet we do not know are kept.
const KEPT: usize = 6;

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
        let mut bytes = packet.to_vec();
        let mut masked = 0;
        if let Some(rest) = bytes.get_mut(KEPT..)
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

    /// Ends the stream: nothing is held back.
    #[must_use]
    pub fn finish(&mut self) -> Scrubbed {
        Scrubbed::default()
    }
}

fn passes(packet: &[u8]) -> bool {
    match decode(packet) {
        Message::HandshakeAck => packet.len() == 4,
        Message::Battery(Ok(_))
        | Message::NoiseControl(_)
        | Message::ConversationalAwareness(_)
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
}
