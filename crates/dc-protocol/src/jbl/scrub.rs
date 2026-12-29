// Uses the frame layout of `super::frame`; the masking rules are ours.

//! Masking a recorded JBL link, for `dcx record` fixtures (rule D7).
//!
//! A frame this app sends or reads passes whole, except the device information: its name becomes
//! `*`s, the paired device's own address becomes the recording's (`02:00:00:00:00:01`), any other
//! address zeros, and the unread bytes at its end zeros. Every other payload may hold anything (a
//! serial number, a name), so it becomes `00` bytes; each masked frame counts once in
//! [`Scrubbed::masked`]. Bytes that are no whole frame become `00` and count once in
//! [`Scrubbed::unmasked`]. Each chunk stands alone, as frames do.

use super::four;
use super::frame::{Piece, pieces};
use super::messages::{
    ACK, AUTO_PLAY, BALANCE, BATTERY, EQUALIZER, FEATURE, FEATURE_POWER_OFF, FEATURE_SPATIAL, INFO,
    INFO_REQUEST, LOW_VOLUME_EQ, NOISE, POWER_OFF, REFUSED, SPATIAL, STATUS, STATUS_REQUEST,
    VOICE_AWARE, VOICE_PROMPTS,
};
use crate::sony::scrub::Scrubbed;

/// The address the paired device has in a recording, as the frame holds it (last byte first).
const RECORDED: [u8; 6] = [0x01, 0, 0, 0, 0, 0x02];

/// Masks one direction of one link.
#[derive(Debug, Clone)]
pub struct JblScrubber {
    /// The paired device's address, as the frame holds it.
    own: [u8; 6],
}

impl JblScrubber {
    /// A scrubber for one direction of a link to the paired device at `address` (in the order it
    /// is written).
    #[must_use]
    pub fn new(address: [u8; 6]) -> Self {
        let mut own = address;
        own.reverse();
        Self { own }
    }

    /// Takes the next chunk.
    pub fn push(&mut self, chunk: &[u8]) -> Scrubbed {
        let mut out = Scrubbed::default();
        if four::is_one(chunk) {
            // These have the address the way it is written.
            let written = |mut address: [u8; 6]| {
                address.reverse();
                address
            };
            let (bytes, masked, unmasked) =
                four::scrub(chunk, written(self.own), written(RECORDED));
            out.bytes = bytes;
            out.masked = masked;
            out.unmasked = unmasked;
            return out;
        }
        for piece in pieces(chunk) {
            match piece {
                Piece::Frame(head, payload) => {
                    out.bytes.extend(head);
                    let command = head.get(1).copied().unwrap_or_default();
                    let shown = self.payload(command, payload);
                    if shown != payload {
                        out.masked = out.masked.saturating_add(1);
                    }
                    out.bytes.extend(shown);
                }
                Piece::Rest(rest) => {
                    out.bytes
                        .resize(out.bytes.len().saturating_add(rest.len()), 0);
                    out.unmasked = out.unmasked.saturating_add(1);
                }
            }
        }
        out
    }

    /// Ends the stream: nothing is held back.
    pub fn finish(&mut self) -> Scrubbed {
        Scrubbed::default()
    }

    fn payload(&self, command: u8, payload: &[u8]) -> Vec<u8> {
        match command {
            ACK | INFO_REQUEST | BATTERY | NOISE | SPATIAL | LOW_VOLUME_EQ | REFUSED
            | STATUS_REQUEST | STATUS | POWER_OFF | VOICE_PROMPTS | VOICE_AWARE | BALANCE
            | AUTO_PLAY
                if payload.len() <= 16 =>
            {
                payload.to_vec()
            }
            FEATURE if known_feature(payload) => payload.to_vec(),
            EQUALIZER => equalizer(payload),
            INFO => self.info(payload),
            _ => vec![0; payload.len()],
        }
    }

    fn info(&self, payload: &[u8]) -> Vec<u8> {
        let address = if payload.get(20..26) == Some(&self.own[..]) {
            RECORDED
        } else {
            [0; 6]
        };
        payload
            .iter()
            .enumerate()
            .map(|(i, byte)| match i {
                0..=15 => b'*',
                16..=19 | 26..=28 => *byte,
                20..=25 => i
                    .checked_sub(20)
                    .and_then(|n| address.get(n).copied())
                    .unwrap_or_default(),
                _ => 0,
            })
            .collect()
    }
}

/// The two features this app asks for, alone in their frame. Others are the name and the address.
fn known_feature(payload: &[u8]) -> bool {
    matches!(
        payload,
        [_, 0, FEATURE_POWER_OFF | FEATURE_SPATIAL]
            | [_, 0, FEATURE_POWER_OFF, 3, _, _, _]
            | [_, 0, FEATURE_SPATIAL, 2, _, _]
    )
}

/// An equalizer frame; what the device left after a curve that is off is zeroed.
fn equalizer(payload: &[u8]) -> Vec<u8> {
    let bands = usize::from(payload.get(15).copied().unwrap_or_default());
    let end = bands.saturating_mul(10).saturating_add(16);
    payload
        .iter()
        .enumerate()
        .map(|(i, byte)| if i < end { *byte } else { 0 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::frame::frames;
    use super::super::frame::tests::hex;
    use super::super::messages::{Message, decode};
    use super::*;

    const OWN: [u8; 6] = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];

    // rule D7; provenance: observed (Tune Flex 2, OpenHeadphones dfb48e8 src/protocol/jbl.rs:388,
    // the address replaced here)
    #[test]
    fn the_name_and_address_of_the_device_information_are_masked() {
        let frame = hex(
            "aa 12 1f 4a 42 4c 20 54 75 6e 65 20 46 6c 65 78 20 32 00 0e 21 00 64 \
             55 44 33 22 11 02 03 05 00 12 34",
        );
        let out = JblScrubber::new(OWN).push(&frame);
        assert_eq!((out.masked, out.unmasked), (1, 0));
        assert_eq!(out.bytes.len(), frame.len());
        assert_eq!(&out.bytes[3..19], [b'*'; 16]);
        assert_eq!(&out.bytes[32..], [0, 0]);
        let Message::Info(Ok(info)) = decode(&frames(&out.bytes)[0]) else {
            panic!("no information");
        };
        assert_eq!(info.address, [2, 0, 0, 0, 0, 1]);
        assert_eq!((info.product_id, info.firmware), (0x210E, [3, 5, 0]));

        let out = JblScrubber::new([9; 6]).push(&frame);
        assert_eq!(&out.bytes[23..29], [0; 6]);
    }

    // provenance: observed (Live 770NC, jblcli 0376a54 live770nc_capture.json; a serial number
    // frame with an invented number)
    #[test]
    fn known_frames_pass_and_everything_else_is_masked() {
        for known in [
            "aa250d0100005a5a0000000000000000",
            "aa a2 02 01 ff",
            "aa 91 07 12 01 00 02 01 03 00 aa 9d 03 02 01 01",
            "aa 00 02 9e 00",
            "aa 21 01 30 aa 33 03 01 1e 00 aa 93 02 05 01 aa 98 03 02 01 01 aa a8 05 02 01 01 02 64",
        ] {
            let bytes = hex(known);
            let out = JblScrubber::new(OWN).push(&bytes);
            assert_eq!((out.bytes, out.masked, out.unmasked), (bytes, 0, 0));
        }
        let out = JblScrubber::new(OWN).push(&hex("aa 94 04 02 41 42 43"));
        assert_eq!((out.bytes, out.masked), (hex("aa 94 04 00 00 00 00"), 1));
        let out = JblScrubber::new(OWN).push(b"\xAA\x94\x09name");
        assert_eq!((out.bytes, out.unmasked), (vec![0; 7], 1));
    }
}
