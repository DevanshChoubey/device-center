//! Tests for the Xiaomi scrubber.
//!
//! Every frame below is computed by hand from the algorithm (`redmiBudsSocket.js` `_encode`
//! :134-147, c7d169b): there is no checksum, so masking only changes payload bytes. Addresses
//! and serials are fictional.

use super::super::frame::{Decoder, decode_frame};
use super::super::messages::{ConfigSet, ConfigType, Message, Request, decode as decode_message};
use super::*;
use crate::sony::scrub::ScrubRules;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn scrubber() -> XiaomiScrubber {
    XiaomiScrubber::new(ScrubRules {
        address: OWN,
        names: vec![b"Pocket Buds".to_vec()],
    })
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// The device-info reply of Task 4 (`05 01 12 34 56 78 05 03 27 17 50 9d 04 07 50 c6 64`) and the
// noise-control config reply, framed by hand.
const DEVICE_INFO: &str =
    "fe dc ba 07 02 00 13 00 02 05 01 12 34 56 78 05 03 27 17 50 9d 04 07 50 c6 64 ef";
const ANC_REPLY: &str = "fe dc ba 04 f3 00 07 00 08 04 00 0b 01 0a ef";

#[test]
fn known_frames_pass_unchanged() {
    let mut s = scrubber();
    for f in [DEVICE_INFO, ANC_REPLY] {
        let raw = hex(f);
        let out = s.push(&raw);
        assert_eq!(out.bytes, raw);
        assert_eq!((out.masked, out.unmasked), (0, 0));
    }
}

// A serial reply (config 27) with the fictional serial "1234", computed by hand.
#[test]
fn serial_reply_is_masked() {
    let mut s = scrubber();
    let out = s.push(&hex("fe dc ba 04 f3 00 09 00 08 05 00 27 31 32 33 34 ef"));
    assert_eq!(
        out.bytes,
        hex("fe dc ba 04 f3 00 09 00 08 05 00 27 00 00 00 00 ef")
    );
    assert_eq!((out.masked, out.unmasked), (1, 0));
    assert!(!contains(&out.bytes, b"1234"));
}

#[test]
fn unknown_opcode_payload_is_masked() {
    let mut s = scrubber();
    let out = s.push(&hex("fe dc ba 04 08 00 04 00 05 aa bb ef"));
    assert_eq!(out.bytes, hex("fe dc ba 04 08 00 04 00 05 00 00 ef"));
    assert_eq!((out.masked, out.unmasked), (1, 0));
}

#[test]
fn address_in_either_order_is_masked() {
    let forward = OWN;
    let mut reversed = OWN;
    reversed.reverse();
    // A known (opcode F3 config 0b) payload holding the address both ways, after one byte.
    let mut payload = vec![0x10, 0x00, 0x0b];
    payload.extend_from_slice(&forward);
    payload.extend_from_slice(&reversed);
    let mut raw = vec![0xfe, 0xdc, 0xba, 0x04, 0xf3, 0x00];
    raw.push(u8::try_from(payload.len() + 2).unwrap());
    raw.extend_from_slice(&[0x00, 0x08]);
    raw.extend_from_slice(&payload);
    raw.push(0xef);
    let mut s = scrubber();
    let out = s.push(&raw);
    assert!(!contains(&out.bytes, &forward));
    assert!(!contains(&out.bytes, &reversed));
    assert_eq!(out.bytes.len(), raw.len());
    assert_eq!((out.masked, out.unmasked), (2, 0));
    assert!(decode_frame(&out.bytes).is_ok());
}

#[test]
fn split_frames_scrub_the_same() {
    let raw = hex("fe dc ba 04 f3 00 09 00 08 05 00 27 31 32 33 34 ef");
    let whole = scrubber().push(&raw);
    let mut s = scrubber();
    let mut bytes = Vec::new();
    let (mut masked, mut unmasked) = (0, 0);
    for b in &raw {
        let o = s.push(&[*b]);
        bytes.extend(o.bytes);
        masked += o.masked;
        unmasked += o.unmasked;
    }
    assert_eq!(bytes, whole.bytes);
    assert_eq!((masked, unmasked), (whole.masked, whole.unmasked));
}

#[test]
fn stray_bytes_are_counted_not_claimed_masked() {
    let mut s = scrubber();
    let out = s.push(&[0x01, 0x02, 0x03]);
    assert_eq!((out.bytes, out.masked, out.unmasked), (vec![1, 2, 3], 0, 1));
    let out = s.push(&hex(ANC_REPLY));
    assert_eq!(out.unmasked, 0);
}

#[test]
fn a_partial_frame_at_the_end_is_passed_and_counted() {
    let mut s = scrubber();
    let whole = hex(ANC_REPLY);
    let half = whole.get(..whole.len() - 4).unwrap();
    assert_eq!(s.push(half), Scrubbed::default());
    let out = s.finish();
    assert_eq!(out.bytes, half.to_vec());
    assert!(out.unmasked >= 1);
}

#[test]
fn a_frame_with_a_bad_trailer_is_counted_unmasked() {
    let mut raw = hex("fe dc ba 04 f3 00 09 00 08 05 00 27 31 32 33 34 ef");
    let last = raw.len() - 1;
    raw[last] = 0x00;
    let out = scrubber().push(&raw);
    assert!(out.unmasked >= 1);
    assert_eq!(out.bytes, raw);
}

#[test]
fn masking_twice_changes_nothing_more() {
    let masked = hex("fe dc ba 04 f3 00 09 00 08 05 00 27 00 00 00 00 ef");
    let out = scrubber().push(&masked);
    assert_eq!(out.bytes, masked);
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

// The list of opcodes that pass must hold every opcode `messages.rs` decodes and every opcode a
// `Request` sends, or recordings would blank a message we understand.
#[test]
fn the_known_opcodes_cover_every_decoded_and_requested_opcode() {
    for opcode in 0..=u8::MAX {
        for kind in [0x04u8, 0x07, 0xC0, 0xC7] {
            let frame = Frame {
                kind,
                opcode,
                status: (!is_request(kind)).then_some(0),
                seq: 0,
                payload: vec![0x41; 40],
            };
            if !matches!(decode_message(&frame), Ok(Message::Unknown { .. })) {
                assert!(KNOWN_OPCODES.contains(&opcode), "{opcode:#04x}");
            }
        }
    }
    let requests = [
        Request::AuthChallenge([0; 16]),
        Request::AuthAnswer {
            seq: 0,
            response: [0; 16],
        },
        Request::AuthConfirm,
        Request::AuthConfirmAck { seq: 0 },
        Request::StatusAck {
            opcode: 0x0E,
            seq: 0,
        },
        Request::StatusAck {
            opcode: 0xF4,
            seq: 0,
        },
        Request::DeviceInfo,
        Request::RunInfo,
        Request::Get(ConfigType::Anc),
        Request::Set(ConfigSet::EqPreset(0)),
    ];
    for r in requests {
        let frame = r.frame(0).unwrap();
        assert!(KNOWN_OPCODES.contains(&frame.opcode), "{r:?}");
    }
    // Every listed opcode is used by something we decode or send.
    for opcode in KNOWN_OPCODES {
        let decoded = [0x04u8, 0x07, 0xC0, 0xC7].into_iter().any(|kind| {
            let f = Frame {
                kind,
                opcode,
                status: (!is_request(kind)).then_some(0),
                seq: 0,
                payload: vec![0x41; 40],
            };
            !matches!(decode_message(&f), Ok(Message::Unknown { .. }))
        });
        assert!(decoded, "{opcode:#04x}");
    }
    let _ = Decoder::new();
}
