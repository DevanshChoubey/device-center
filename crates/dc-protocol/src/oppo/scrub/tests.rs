//! Tests for the OPPO scrubber.
//!
//! Every frame below is computed by hand from the algorithm (independent script): `aa`,
//! `totalLen = 7 + payLen`, `00 00`, command (little-endian), sequence number, `payLen`
//! (little-endian), payload, no checksum (`opoBudsSocket.js` `_encode` :150-176, c7d169b). The
//! addresses and names are fictional.

use super::*;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Desk Laptop".to_vec()],
    }
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn scrub(frame: &str) -> Scrubbed {
    OppoScrubber::new(rules()).push(&hex(frame))
}

// derived-upstream: opoBudsSocket.js _parseData :317-418 (0x8106 battery reply) and _encode,
// c7d169b, computed by hand from the algorithm (independent script)
const BATTERY: &str = "aa 0f 00 00 06 81 05 08 00 00 03 01 48 02 c1 03 28";
// derived-upstream: opoBudsSocket.js _parseNotificationEvent :420-505 (event 0x01) and _encode,
// c7d169b, computed by hand from the algorithm (independent script)
const BATTERY_PUSH: &str = "aa 0f 00 00 04 02 00 08 00 01 03 01 47 02 41 03 28";
// A request we send: SET noise control (0x0404), computed by hand (independent script).
const SET_NOISE: &str = "aa 0a 00 00 04 04 07 03 00 01 01 02";
// The acknowledgement of that SET (0x8404, status 0), computed by hand (independent script).
const ACK: &str = "aa 08 00 00 04 84 07 01 00 00";
// Multi-connect (0x8112, 20 payload bytes with a fictional address `cc bb aa 00 00 02` and the
// name "Desk Laptop"), computed by hand (independent script).
const MULTI: &str =
    "aa 1b 00 00 12 81 09 14 00 00 01 cc bb aa 00 00 02 0b 44 65 73 6b 20 4c 61 70 74 6f 70";
const MULTI_MASKED: &str =
    "aa 1b 00 00 12 81 09 14 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00";
// Custom EQ (0x8506): the payload becomes zeros.
const CUSTOM_EQ: &str = "aa 0c 00 00 06 85 04 05 00 01 02 03 04 05";
const CUSTOM_EQ_MASKED: &str = "aa 0c 00 00 06 85 04 05 00 00 00 00 00 00";
// An unknown command (0x8999).
const UNKNOWN: &str = "aa 0a 00 00 99 89 04 03 00 07 08 09";
const UNKNOWN_MASKED: &str = "aa 0a 00 00 99 89 04 03 00 00 00 00";
// An event push with a code we do not decode (0x02, in-ear).
const IN_EAR: &str = "aa 0d 00 00 04 02 00 06 00 02 01 01 00 02 01";
const IN_EAR_MASKED: &str = "aa 0d 00 00 04 02 00 06 00 00 00 00 00 00 00";
// Firmware version reply (0x8105): "BT,1.2.3.4" plus junk and trailing NULs; only the selected
// part "1.2.3.4" stays, with both length fields fixed.
const VERSION: &str = "aa 15 00 00 05 81 04 0e 00 00 00 42 54 2c 31 2e 32 2e 33 2e 34 00 00";
const VERSION_SCRUBBED: &str = "aa 10 00 00 05 81 04 09 00 00 00 31 2e 32 2e 33 2e 34";
// Firmware version reply in triples: the frame of Gadgetbridge@a0948ee1
// OppoHeadphonesProtocolTest.java:18 (OPPO Enco Air), whose version the test expects as
// "160.160.827" (:21). Only that text stays: payload `00 0a` + 11 bytes = 0x0d, total
// 7 + 0x0d = 0x14, computed by hand from the framing algorithm above.
const VERSION_TRIPLES: &str = "aa 4f 00 00 05 81 f3 48 00 00 0a 31 2c 31 2c 31 2c 31 2c 32 2c 31 36 30 2c 31 2c 33 2c 38 38 38 2c 31 2c 34 2c 30 2c 32 2c 31 2c 31 2c 32 2c 32 2c 31 36 30 2c 32 2c 33 2c 38 38 38 2c 32 2c 34 2c 30 2c 33 2c 31 2c 31 2c 33 2c 32 2c 38 32 37 00";
const VERSION_TRIPLES_SCRUBBED: &str =
    "aa 14 00 00 05 81 f3 0d 00 00 0a 31 36 30 2e 31 36 30 2e 38 32 37";
// A multi-operation acknowledgement (0x840B) carries an address: masked to zeros.
const MULTI_ACK: &str = "aa 0d 00 00 0b 84 07 06 00 cc bb aa 00 00 02";
const MULTI_ACK_MASKED: &str = "aa 0d 00 00 0b 84 07 06 00 00 00 00 00 00 00";

#[test]
fn keeps_battery_reply() {
    for frame in [BATTERY, BATTERY_PUSH, SET_NOISE, ACK] {
        let out = scrub(frame);
        assert_eq!(out.bytes, hex(frame), "{frame}");
        assert_eq!((out.masked, out.unmasked), (0, 0), "{frame}");
    }
}

#[test]
fn masks_multi_connect_payload() {
    let out = scrub(MULTI);
    assert_eq!(out.bytes, hex(MULTI_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    let out = scrub(MULTI_ACK);
    assert_eq!(out.bytes, hex(MULTI_ACK_MASKED));
}

#[test]
fn masks_unknown_commands() {
    let out = scrub(UNKNOWN);
    assert_eq!(out.bytes, hex(UNKNOWN_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    let out = scrub(IN_EAR);
    assert_eq!(out.bytes, hex(IN_EAR_MASKED));
}

#[test]
fn masks_custom_eq_0506() {
    let out = scrub(CUSTOM_EQ);
    assert_eq!(out.bytes, hex(CUSTOM_EQ_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
}

#[test]
fn version_keeps_only_selected_part() {
    let out = scrub(VERSION);
    assert_eq!(out.bytes, hex(VERSION_SCRUBBED));
    assert_eq!(out.unmasked, 0);
    // Scrubbing the scrubbed frame changes nothing.
    let again = scrub(VERSION_SCRUBBED);
    assert_eq!(again.bytes, hex(VERSION_SCRUBBED));
}

#[test]
fn the_device_address_in_a_known_payload_is_masked() {
    // A battery push whose payload carries the own address in binary (fictional): masked.
    let mut frame = hex(BATTERY_PUSH);
    frame.splice(9..9, OWN);
    let total = u8::try_from(frame.len() - 2).unwrap();
    frame[1] = total;
    frame[7] += 6;
    let out = OppoScrubber::new(rules()).push(&frame);
    assert_eq!(out.masked, 1);
    assert!(!out.bytes.windows(6).any(|w| w == OWN));
    assert_eq!(out.bytes.len(), frame.len());
}

#[test]
fn version_in_triples_keeps_the_joined_version_and_stays_stable() {
    let out = scrub(VERSION_TRIPLES);
    assert_eq!(out.bytes, hex(VERSION_TRIPLES_SCRUBBED));
    let again = scrub(VERSION_TRIPLES_SCRUBBED);
    assert_eq!(again.bytes, hex(VERSION_TRIPLES_SCRUBBED));
}

#[test]
fn stray_bytes_and_bad_frames_are_counted() {
    let mut bytes = vec![0x11, 0x22];
    bytes.extend(hex(BATTERY));
    let out = OppoScrubber::new(rules()).push(&bytes);
    assert_eq!(out.bytes, bytes);
    assert_eq!(out.unmasked, 1);
    // Lengths that disagree: not a frame.
    let bad = hex("aa 0a 00 00 06 81 05 08 00 01 02 03");
    let out = OppoScrubber::new(rules()).push(&bad);
    assert_eq!(out.bytes, bad);
    assert!(out.unmasked >= 1);
}

#[test]
fn scrub_split_frames() {
    let mut stream = hex(BATTERY);
    stream.extend(hex(MULTI));
    stream.extend(hex(VERSION));
    stream.extend(hex(CUSTOM_EQ));
    let mut expected = hex(BATTERY);
    expected.extend(hex(MULTI_MASKED));
    expected.extend(hex(VERSION_SCRUBBED));
    expected.extend(hex(CUSTOM_EQ_MASKED));
    let whole = OppoScrubber::new(rules()).push(&stream);
    assert_eq!(whole.bytes, expected);
    for size in 1..stream.len() {
        let mut s = OppoScrubber::new(rules());
        let mut bytes = Vec::new();
        let (mut masked, mut unmasked) = (0, 0);
        for chunk in stream.chunks(size) {
            let out = s.push(chunk);
            bytes.extend(out.bytes);
            masked += out.masked;
            unmasked += out.unmasked;
        }
        let out = s.finish();
        bytes.extend(out.bytes);
        assert_eq!(bytes, expected, "chunk size {size}");
        assert_eq!((masked, unmasked), (whole.masked, 0), "chunk size {size}");
    }
}

#[test]
fn a_frame_cut_off_at_the_end_is_passed_and_counted() {
    let mut s = OppoScrubber::new(rules());
    let part = hex(MULTI);
    let held = s.push(part.get(..10).unwrap());
    assert_eq!(held.bytes, Vec::<u8>::new());
    let out = s.finish();
    assert_eq!(out.bytes, part[..10]);
    assert!(out.unmasked >= 1);
}

// A reply of more than 120 bytes has a two-byte length (observed on an Air 7 Pro, see the frame tests).
#[test]
fn a_long_unknown_reply_is_masked() {
    let mut bytes = hex("aa ca 01 00 00 1e 81 21 c3 00");
    let head = bytes.len();
    bytes.extend([0x41; 195]);
    let out = OppoScrubber::new(rules()).push(&bytes);
    assert_eq!(out.bytes.get(..head), bytes.get(..head));
    assert!(out.bytes.iter().skip(head).all(|b| *b == 0));
    assert_eq!(
        (out.bytes.len(), out.masked, out.unmasked),
        (bytes.len(), 1, 0)
    );
}

// A piece of a longer message can hold the middle of a name or an address.
#[test]
fn a_piece_of_a_message_is_masked() {
    let out = scrub("aa 08 02 00 01 44 65 73 6b 20");
    assert_eq!(out.bytes, hex("aa 08 02 00 01 00 00 00 00 00"));
    assert_eq!((out.masked, out.unmasked), (1, 0));
}

// Events 0F and 10 can carry an address (spizganed/QuickBuds docs/OPPO-PROTOCOL.md at 3f8e25c1fc, section 10).
#[test]
fn events_we_do_not_read_are_masked() {
    let out = scrub("aa 0a 00 00 04 02 00 03 00 0f 04 01");
    assert_eq!(out.bytes, hex("aa 0a 00 00 04 02 00 03 00 00 00 00"));
}
