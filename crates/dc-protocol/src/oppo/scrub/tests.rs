//! Tests for the OPPO scrubber.
//!
//! Every frame below is computed by hand from the algorithm (independent script): `aa`,
//! `totalLen = 7 + payLen`, `00 00`, command (little-endian), sequence number, `payLen`
//! (little-endian), payload, no checksum (`opoBudsSocket.js` `_encode` :150-176, c7d169b). The
//! addresses and names are fictional.

use super::*;
use crate::oppo::messages::Message;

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
// name "Desk Laptop"), computed by hand (independent script). It has no state, flags or name
// length, so it is not a list of the layout the earbuds send (derived-private: PN-OPPO-415): its
// `len` (0b) is not that of its name. Nothing in it is known to be a name, so all of it becomes
// `ff`, a status that is not 0. It used to become zeros, which a replay reads as a list of no
// device, a value the earbuds never reported (rule A1).
const MULTI: &str =
    "aa 1b 00 00 12 81 09 14 00 00 01 cc bb aa 00 00 02 0b 44 65 73 6b 20 4c 61 70 74 6f 70";
const MULTI_MASKED: &str =
    "aa 1b 00 00 12 81 09 14 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff";
// The dual connection device list (0x8112) as the earbuds send it (layout derived-private:
// PN-OPPO-415): status 00, count 02, then "Desk Laptop" (02:00:00:00:00:21, written reversed, len
// 0e, state 02, flags 05) and "Pocket Phone" (:22, len 0f, state 00, flags 02). Each address
// becomes the placeholder `02:00:00:00:00:01` (written reversed) and each name `*`; the status,
// count, lengths, states and flags stay, so a replay reads the same list with masked names (rule
// A1). Computed by hand (independent script).
const HOSTS: &str = "aa 34 00 00 12 81 09 2d 00 00 02 21 00 00 00 00 02 0e 02 05 0b 44 65 73 6b 20 \
    4c 61 70 74 6f 70 22 00 00 00 00 02 0f 00 02 0c 50 6f 63 6b 65 74 20 50 68 6f 6e 65";
const HOSTS_MASKED: &str = "aa 34 00 00 12 81 09 2d 00 00 02 01 00 00 00 00 02 0e 02 05 0b 2a 2a \
    2a 2a 2a 2a 2a 2a 2a 2a 2a 01 00 00 00 00 02 0f 00 02 0c 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a";
// The same list pushed (0x0204, event code 06, PN-OPPO-415): the code stays, the rest as above.
const HOSTS_PUSH: &str = "aa 34 00 00 04 02 00 2d 00 06 02 21 00 00 00 00 02 0e 02 05 0b 44 65 73 \
    6b 20 4c 61 70 74 6f 70 22 00 00 00 00 02 0f 00 02 0c 50 6f 63 6b 65 74 20 50 68 6f 6e 65";
const HOSTS_PUSH_MASKED: &str = "aa 34 00 00 04 02 00 2d 00 06 02 01 00 00 00 00 02 0e 02 05 0b 2a \
    2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 01 00 00 00 00 02 0f 00 02 0c 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a";
// Lists that do not decode (count 2, one entry): the reply becomes all `ff` (a status that is not
// 0), the push keeps its code and the rest becomes `ff` (a count of 255 with too few bytes), so
// neither replays as a list of no device.
const HOSTS_BROKEN: &str = "aa 1e 00 00 12 81 09 17 00 00 02 21 00 00 00 00 02 0e 02 05 0b 44 65 \
    73 6b 20 4c 61 70 74 6f 70";
const HOSTS_BROKEN_MASKED: &str = "aa 1e 00 00 12 81 09 17 00 ff ff ff ff ff ff ff ff ff ff ff ff ff \
    ff ff ff ff ff ff ff ff ff ff";
const HOSTS_PUSH_BROKEN: &str = "aa 1e 00 00 04 02 00 17 00 06 02 21 00 00 00 00 02 0e 02 05 0b 44 \
    65 73 6b 20 4c 61 70 74 6f 70";
const HOSTS_PUSH_BROKEN_MASKED: &str = "aa 1e 00 00 04 02 00 17 00 06 ff ff ff ff ff ff ff ff ff ff \
    ff ff ff ff ff ff ff ff ff ff ff ff";
// Custom EQ (0x8506): the payload becomes zeros.
const CUSTOM_EQ: &str = "aa 0c 00 00 06 85 04 05 00 01 02 03 04 05";
const CUSTOM_EQ_MASKED: &str = "aa 0c 00 00 06 85 04 05 00 00 00 00 00 00";
// The custom EQ list reply (0x8122) that the session reads: its preset names are the user's own
// ("Min" here), so only the name bytes become `*`; the status, count, flag, range, id, lengths,
// bands and gains stay, so a replay reads the same list (rule A1). The layout is derived-private:
// PN-OPPO-368; computed by hand (independent script).
const CUSTOM_EQ_LIST: &str = "aa 15 00 00 22 81 05 0e 00 00 01 01 fa 06 04 03 4d 69 6e 01 3e 00 02";
const CUSTOM_EQ_LIST_MASKED: &str =
    "aa 15 00 00 22 81 05 0e 00 00 01 01 fa 06 04 03 2a 2a 2a 01 3e 00 02";
// A list that does not decode (count 2, one preset): nothing in it is known to be a name, so the
// whole payload becomes `ff`, a status that is not 0, never a list of no preset.
const CUSTOM_EQ_BROKEN: &str =
    "aa 15 00 00 22 81 05 0e 00 00 02 01 fa 06 04 03 4d 69 6e 01 3e 00 02";
const CUSTOM_EQ_BROKEN_MASKED: &str =
    "aa 15 00 00 22 81 05 0e 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff";
// A list whose count (1) names one preset ("Min") while a second ("Bob", id 5, one band) follows:
// the second name is past every span the count gives, so the whole payload becomes `ff`, never a
// name left as it was (rule D7). Laid out by hand from derived-private: PN-OPPO-368 (independent
// script).
const CUSTOM_EQ_PAST_COUNT: &str = "aa 21 00 00 22 81 05 1a 00 00 01 01 fa 06 04 03 4d 69 6e 01 3e 00 02 \
    00 fa 06 05 03 42 6f 62 01 3e 00 02";
const CUSTOM_EQ_PAST_COUNT_MASKED: &str = "aa 21 00 00 22 81 05 1a 00 ff ff ff ff ff ff ff ff ff ff \
    ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff";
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

// Find my earbuds: the start `0400 01` and a refused acknowledgement `8400 02` carry no
// personal data and must replay as they were, never as a stop or a success (rule A1). Frames by
// hand from PN-OPPO-420's layout (`0400`, one byte; ack status first); the statuses are synthetic.
const FIND_START: &str = "aa 08 00 00 00 04 0c 01 00 01";
const FIND_REFUSED: &str = "aa 08 00 00 00 84 0c 01 00 02";
const FIND_ACK: &str = "aa 08 00 00 00 84 0c 01 00 00";

#[test]
fn find_frames_replay_as_they_were() {
    for frame in [FIND_START, FIND_REFUSED, FIND_ACK] {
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

fn decoded(bytes: &[u8]) -> Result<Message, crate::oppo::messages::MessageError> {
    crate::oppo::messages::decode(&decode_frame(bytes).unwrap())
}

#[test]
fn masks_only_the_addresses_and_names_of_the_dual_connection_list() {
    for (frame, masked) in [(HOSTS, HOSTS_MASKED), (HOSTS_PUSH, HOSTS_PUSH_MASKED)] {
        let out = scrub(frame);
        assert_eq!(out.bytes, hex(masked), "{frame}");
        assert_eq!((out.masked, out.unmasked), (1, 0), "{frame}");
        // The scrubbed frame decodes as the same list, the names masked.
        let (Ok(Message::Hosts(before)), Ok(Message::Hosts(after))) =
            (decoded(&hex(frame)), decoded(&out.bytes))
        else {
            panic!("not a list: {frame}");
        };
        let mut want = before;
        want[0].name = "*".repeat(11);
        want[1].name = "*".repeat(12);
        assert_eq!(after, want);
        // Scrubbing the scrubbed frame changes nothing.
        assert_eq!(scrub(masked).bytes, hex(masked));
        assert_eq!(scrub(masked).masked, 0);
    }
}

#[test]
fn a_dual_connection_list_that_does_not_decode_never_replays_as_a_list() {
    for (frame, masked) in [
        (HOSTS_BROKEN, HOSTS_BROKEN_MASKED),
        (HOSTS_PUSH_BROKEN, HOSTS_PUSH_BROKEN_MASKED),
        (MULTI, MULTI_MASKED),
    ] {
        let out = scrub(frame);
        assert_eq!(out.bytes, hex(masked), "{frame}");
        assert_eq!((out.masked, out.unmasked), (1, 0), "{frame}");
        assert!(
            decoded(&out.bytes).is_err(),
            "{frame}: {:?}",
            decoded(&out.bytes)
        );
    }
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
fn masks_only_the_names_of_the_custom_eq_list_reply_8122() {
    let out = scrub(CUSTOM_EQ_LIST);
    assert_eq!(out.bytes, hex(CUSTOM_EQ_LIST_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    // The scrubbed frame decodes as the same list, the name masked.
    let decode = |bytes: &[u8]| {
        let frame = decode_frame(bytes).unwrap();
        crate::oppo::messages::decode(&frame)
    };
    let (Ok(Message::CustomEq(before)), Ok(Message::CustomEq(after))) =
        (decode(&hex(CUSTOM_EQ_LIST)), decode(&out.bytes))
    else {
        panic!("not a list");
    };
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].name, "***");
    let mut want = before;
    want[0].name = "***".to_owned();
    assert_eq!(after, want);
    // Scrubbing the scrubbed frame changes nothing.
    assert_eq!(
        scrub(CUSTOM_EQ_LIST_MASKED).bytes,
        hex(CUSTOM_EQ_LIST_MASKED)
    );
}

#[test]
fn a_custom_eq_list_that_does_not_decode_never_replays_as_an_empty_list() {
    let out = scrub(CUSTOM_EQ_BROKEN);
    assert_eq!(out.bytes, hex(CUSTOM_EQ_BROKEN_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    let frame = decode_frame(&out.bytes).unwrap();
    assert!(
        matches!(
            crate::oppo::messages::decode(&frame),
            Err(crate::oppo::messages::MessageError::Status { .. })
        ),
        "{:?}",
        crate::oppo::messages::decode(&frame)
    );
}

#[test]
fn a_custom_eq_list_with_a_preset_past_its_count_keeps_no_name() {
    let out = scrub(CUSTOM_EQ_PAST_COUNT);
    assert_eq!(out.bytes, hex(CUSTOM_EQ_PAST_COUNT_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    assert!(!out.bytes.windows(3).any(|w| w == b"Bob" || w == b"Min"));
    // Scrubbing the scrubbed frame changes nothing.
    assert_eq!(
        scrub(CUSTOM_EQ_PAST_COUNT_MASKED).bytes,
        hex(CUSTOM_EQ_PAST_COUNT_MASKED)
    );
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

// Events 0F and 10 can carry an address (derived-private: PN-OPPO-36).
#[test]
fn events_we_do_not_read_are_masked() {
    let out = scrub("aa 0a 00 00 04 02 00 03 00 0f 04 01");
    assert_eq!(out.bytes, hex("aa 0a 00 00 04 02 00 03 00 00 00 00"));
}

// Gestures and the dual connection list read: the gesture table read `0108`, its
// reply `8108`, the write `0401` and its acknowledgement `8401`, and the empty list read `0112`
// carry no address or name, only bud, button, gesture and function bytes and a status
// (derived-private: PN-OPPO-248, PN-OPPO-415). They must replay as they were: zeroed, a write
// replays as a write of function `00` and a refused acknowledgement as a success (rule A1). Frames
// by hand from that layout: a left double tap to next (`01 01 02 06`), a right double tap to
// previous (`02 01 02 05`); the statuses are synthetic.
const GESTURE_READ: &str = "aa 07 00 00 08 01 0f 00 00";
const GESTURE_TABLE: &str = "aa 11 00 00 08 81 0f 0a 00 00 02 01 01 02 06 02 01 02 05";
const GESTURE_WRITE: &str = "aa 0c 00 00 01 04 0d 05 00 01 01 01 02 06";
const GESTURE_ACK: &str = "aa 08 00 00 01 84 0d 01 00 00";
const GESTURE_REFUSED: &str = "aa 08 00 00 01 84 0d 01 00 01";
const HOSTS_READ: &str = "aa 07 00 00 12 01 0e 00 00";

#[test]
fn gesture_frames_replay_as_they_were() {
    for frame in [
        GESTURE_READ,
        GESTURE_TABLE,
        GESTURE_WRITE,
        GESTURE_ACK,
        GESTURE_REFUSED,
        HOSTS_READ,
    ] {
        let out = scrub(frame);
        assert_eq!(out.bytes, hex(frame), "{frame}");
        assert_eq!((out.masked, out.unmasked), (0, 0), "{frame}");
    }
}

// Every command we send (`guard::SENT`) carries only what this app wrote, and none carries an
// address or a name, so each replays as it was, with a payload byte that is not zero. So does the
// acknowledgement of each SET (`04xx`, answered as `84xx`).
#[test]
fn every_command_we_send_and_every_set_acknowledgement_replays_as_it_was() {
    let sets = crate::oppo::guard::SENT
        .iter()
        .map(|s| s.command)
        .filter(|c| c & 0xFF00 == 0x0400)
        .map(|c| c | 0x8000);
    let commands = crate::oppo::guard::SENT
        .iter()
        .map(|s| s.command)
        .chain(sets)
        // the paced init's own requests, the batch among them
        .chain(crate::oppo::guard::INIT_SENT.iter().map(|s| s.command));
    for command in commands {
        let [low, high] = command.to_le_bytes();
        let frame = [SOF, 0x08, 0x00, 0x00, low, high, 0x01, 0x01, 0x00, 0x05];
        let out = OppoScrubber::new(rules()).push(&frame);
        assert_eq!(out.bytes, frame, "{command:04x}");
        assert_eq!((out.masked, out.unmasked), (0, 0), "{command:04x}");
    }
}

/// A frame with a one-byte length: `aa`, `7 + len`, `00 00`, command and length little-endian.
fn framed(command: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    let len = u8::try_from(payload.len()).unwrap();
    assert!(len < 121, "one-byte length only");
    let [low, high] = command.to_le_bytes();
    let mut out = vec![SOF, len.wrapping_add(7), 0, 0, low, high, seq, len, 0];
    out.extend_from_slice(payload);
    out
}

fn scrubbed(command: u16, payload: &[u8]) -> Vec<u8> {
    let out = OppoScrubber::new(rules()).push(&framed(command, 0x21, payload));
    assert_eq!(out.unmasked, 0);
    out.bytes
}

// The answers the session gives (derived-private: PN-OPPO-400; payloads typed out) hold nothing of
// the user's but the echo of the diagnostic push, so each replays as it was.
#[test]
fn every_answer_we_send_replays_as_it_was() {
    let cases: [(u16, &[u8]); 10] = [
        (0x8500, &[0x00, 0xBE, 0x6D, 0xEF, 0x6A]),
        (0x850C, &[0x00, 0x01, 0x00]),
        (0x851C, &[0x00, 0x00, 0x00]),
        (0x851D, &[0x01]),
        (0x8204, &[0x00, 0xF2]),
        (0x8204, &[0x00, 0xF4]),
        (0x8204, &[0x01, 0xF4]),
        (0x8204, b"\x00\xF4{}"),
        (0x8601, &[0x01]),
        (0x8014, &[0x01]),
    ];
    for (command, payload) in cases {
        assert_eq!(
            scrubbed(command, payload),
            framed(command, 0x21, payload),
            "{command:#06x} {payload:02x?}"
        );
    }
    for a in crate::oppo::guard::ANSWERED {
        assert!(
            a.command
                .is_none_or(|c| cases.iter().any(|(command, _)| *command == c)),
            "{}",
            a.what
        );
    }
    // not one of our answers: nothing in it is known
    assert_eq!(
        scrubbed(0x8601, &[0x01, 0x02]),
        framed(0x8601, 0x21, &[0x00, 0x00])
    );
}

// The connected devices push (`F2`): no source gives its layout, and its name says it may hold
// addresses and names. The code stays, or a replay would not ask for the answer; the rest is zeros.
#[test]
fn the_connected_devices_push_keeps_only_its_code() {
    assert_eq!(
        scrubbed(0x0204, b"\xF2\x01\xcc\xbb\xaa\x00\x00\x02Desk Laptop"),
        framed(0x0204, 0x21, &{
            let mut p = [0x00; 19];
            p[0] = 0xF2;
            p
        })
    );
}

// The diagnostic push (`F4`) is JSON of the earbuds' own making, so it can name anything. Only that
// it is JSON with a `cmd`, and how long that is, stays.
#[test]
fn the_diagnostic_push_and_its_echo_keep_no_text() {
    let cases: [(&[u8], &[u8]); 6] = [
        (
            b"\xF4{\"cmd\":\"log\",\"mac\":\"AA:BB:CC:DD:EE:FF\",\"user\":\"Min\"}",
            b"\xF4{\"cmd\":\"***\"}",
        ),
        // an escaped quote is two characters of the echo
        (b"\xF4{\"cmd\":\"a\\\"b\"}", b"\xF4{\"cmd\":\"****\"}"),
        (b"\xF4{\"cmd\":\"\"}", b"\xF4{\"cmd\":\"\"}"),
        (b"\xF4{\"user\":\"Min\"}", b"\xF4{}"),
        (b"\xF4Min's", b"\xF4\x00\x00\x00\x00\x00"),
        (b"\xF4", b"\xF4"),
    ];
    for (push, kept) in cases {
        assert_eq!(scrubbed(0x0204, push), framed(0x0204, 0x21, kept));
    }
    assert_eq!(
        scrubbed(0x8204, b"\x00\xF4{\"cmd\":\"Min\"}"),
        framed(0x8204, 0x21, b"\x00\xF4{\"cmd\":\"***\"}")
    );
}

// What makes a recording replay: the answer to the masked request is the masked answer, for every
// kind of request.
#[test]
fn the_answer_to_a_masked_request_is_the_masked_answer() {
    let requests: [(u16, &[u8]); 13] = [
        (0x0500, &[0xAC, 0x01, 0x00, 0x00]),
        (0x050C, &[0x07]),
        (0x051C, &[]),
        (0x051D, &[0x02]),
        (0x0204, &[0xF2, 0x01, 0x02]),
        (0x0204, b"\xF4{\"cmd\":\"log\",\"n\":[1,2]}"),
        (0x0204, b"\xF4{\"cmd\":\"a\\\"\\\\b\"}"),
        // the dual connection list: decoded, never answered
        (0x0204, &[0x06, 0x00]),
        (0x0204, &[0xF3, 0x00]),
        (0x0204, b"\xF4{\"a\":1}"),
        (0x0204, b"\xF4{cmd"),
        (0x0204, &[0xF4]),
        (0x0601, &[0x09]),
    ];
    let answer_to = |bytes: &[u8]| {
        let frame = decode_frame(bytes).unwrap();
        crate::oppo::answer::answer(&frame, Some(1)).map(|a| a.encode().unwrap())
    };
    for (command, payload) in requests {
        let request = framed(command, 0x21, payload);
        let expected = answer_to(&request).map(|a| OppoScrubber::new(rules()).push(&a).bytes);
        assert_eq!(
            answer_to(&scrubbed(command, payload)),
            expected,
            "{command:#06x} {payload:02x?}"
        );
    }
    // the diagnostic codes do get an answer, so the loop above compares more than `None`
    assert!(answer_to(&scrubbed(0x0204, &[0xF2])).is_some());
}

// The paced init's event codes: numbers only (derived-private: PN-OPPO-411).
#[test]
fn the_offered_event_codes_replay_as_they_were() {
    for (command, payload) in [
        (0x8200, &[0x00, 0x03, 0x01, 0x02, 0xF2][..]),
        (0x8201, &[0x00]),
        (0x8205, &[0x00]),
    ] {
        assert_eq!(scrubbed(command, payload), framed(command, 0x21, payload));
    }
}

/// One answer of a batch: command and length little-endian, then the reply's payload.
fn answer_item(command: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = command.to_le_bytes().to_vec();
    out.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn batch(count: u8, items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0x00, count];
    out.extend(items.concat());
    out
}

// A batch reply (0x812F, derived-private: PN-OPPO-412) is the replies it carries: each is masked as
// it is alone, and its length follows the version that is cut short.
#[test]
fn each_answer_of_a_batch_is_masked_as_it_is_alone() {
    // `VERSION`, `HOSTS` (one device) and `CUSTOM_EQ_LIST` above, and a battery reply
    let version = b"\x00\x00BT,1.2.3.4\x00\x00";
    let hosts = b"\x00\x01\x21\x00\x00\x00\x00\x02\x0e\x02\x05\x0bDesk Laptop";
    let custom = b"\x00\x01\x01\xfa\x06\x04\x03Min\x01\x3e\x00\x02";
    let battery = [0x00, 0x01, 0x01, 0x48];
    let given = batch(
        5,
        &[
            answer_item(0x0106, &battery),
            answer_item(0x0105, version),
            answer_item(0x0122, custom),
            answer_item(0x0112, hosts),
            // a command we do not read
            answer_item(0x0130, &[0x00, 0x05]),
        ],
    );
    let kept = batch(
        5,
        &[
            answer_item(0x0106, &battery),
            answer_item(0x0105, b"\x00\x001.2.3.4"),
            answer_item(0x0122, b"\x00\x01\x01\xfa\x06\x04\x03***\x01\x3e\x00\x02"),
            answer_item(
                0x0112,
                b"\x00\x01\x01\x00\x00\x00\x00\x02\x0e\x02\x05\x0b***********",
            ),
            answer_item(0x0130, &[0x00, 0x00]),
        ],
    );
    assert_eq!(scrubbed(0x812F, &given), framed(0x812F, 0x21, &kept));
}

// What a batch holds outside the answers it counts is not known: zeros. The frame still reads as the
// same answers.
#[test]
fn a_broken_batch_keeps_nothing_unknown() {
    let battery = answer_item(0x0106, &[0x00, 0x01, 0x01, 0x48]);
    let cases: [(Vec<u8>, Vec<u8>); 5] = [
        // bytes after the last counted answer
        (
            [batch(1, std::slice::from_ref(&battery)), b"Min".to_vec()].concat(),
            [batch(1, std::slice::from_ref(&battery)), vec![0; 3]].concat(),
        ),
        // an answer that runs past the end keeps its command and length
        (
            [
                batch(2, std::slice::from_ref(&battery)),
                b"\x22\x01\x40\x00Min".to_vec(),
            ]
            .concat(),
            [
                batch(2, std::slice::from_ref(&battery)),
                b"\x22\x01\x40\x00\x00\x00\x00".to_vec(),
            ]
            .concat(),
        ),
        // a batch in a batch
        (
            batch(1, &[answer_item(0x012F, b"\x00\x01Min")]),
            batch(1, &[answer_item(0x012F, &[0; 5])]),
        ),
        // another status
        (b"\x01\x01Min".to_vec(), vec![0x01, 0, 0, 0, 0]),
        (vec![0x00], vec![0x00]),
    ];
    for (given, kept) in cases {
        let before = decode_frame(&framed(0x812F, 0x21, &given)).unwrap();
        let out = scrubbed(0x812F, &given);
        assert_eq!(out, framed(0x812F, 0x21, &kept));
        assert_eq!(
            crate::oppo::init::unbatch(&decode_frame(&out).unwrap()).len(),
            crate::oppo::init::unbatch(&before).len()
        );
    }
}

// A change of a saved curve carries the preset's name, which is the person's own words.
#[test]
fn a_curve_change_keeps_its_bands_and_masks_the_name() {
    let payload = [
        0x02, 0xFA, 0x06, 0x04, 0x03, b'G', b'y', b'm', 0x01, 0x3E, 0x00, 0x02,
    ];
    let masked = scrubbed(0x0418, &payload);
    let mut wanted = payload;
    wanted[5..8].fill(b'*');
    assert!(masked.ends_with(&wanted), "{masked:02x?}");
    // A name that runs past the end cannot be placed: nothing of it stays.
    let broken = scrubbed(0x0418, &[0x02, 0xFA, 0x06, 0x04, 0x40, b'G']);
    assert!(broken.ends_with(&[0; 6]), "{broken:02x?}");
}
