//! Tests for the Soundcore scrubber.
//!
//! The masked frames below are computed by an independent script (not this code): the fictional
//! values are replaced and the checksum is the sum modulo 256 of the other bytes
//! (`soundcoreConfig.js` `checksum`/`buildPacket` :73-86, c7d169b). The serial, addresses and
//! names are fictional. The frames in and out are the Task 4 fixtures.

use super::*;
use crate::soundcore::frame::Frame;
use crate::soundcore::frame::encode;
use crate::soundcore::messages::Request;

mod personal;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

// derived-upstream: soundcoreSocket.js _handleState :133-171 and the config serial offset 16..32
// of deviceConfigs/Liberty-4-NC.js, c7d169b; fictional values
const STATE: &str = "09 ff 00 00 01 01 01 a9 00 00 00 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d4";
const STATE_MASKED: &str = "09 ff 00 00 01 01 01 a9 00 00 00 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff ff 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 9f";
// derived-upstream: soundcoreConfig.js decodeDualDevices :115-139, c7d169b; fictional hosts
const HOSTS: &str = "09 ff 00 00 01 0b 01 35 00 01 01 13 01 02 00 00 00 00 0a 44 65 73 6b 20 4c 61 70 74 6f 70 16 00 02 00 00 00 00 0b 50 6f 63 6b 65 74 20 50 68 6f 6e 65 00 00 26";
const HOSTS_MASKED: &str = "09 ff 00 00 01 0b 01 35 00 01 01 13 01 02 00 00 00 00 01 48 6f 73 74 20 31 00 00 00 00 00 16 00 02 00 00 00 00 02 48 6f 73 74 20 32 00 00 00 00 00 00 00 00 5c";
// An unknown command (0x0a0a) with body 01 02 03, and the same masked.
const UNKNOWN: &str = "09 ff 00 00 01 0a 0a 0d 00 01 02 03 30";
const UNKNOWN_MASKED: &str = "09 ff 00 00 01 0a 0a 0d 00 00 00 00 2a";
const LDAC: &str = "09 ff 00 00 01 01 7f 0b 00 00 94";
const SOUND_MODES: &str = "09 ff 00 00 01 06 01 11 00 01 32 01 01 00 01 00 57";

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Pocket Buds".to_vec()],
    }
}

fn scrubber() -> SoundcoreScrubber {
    SoundcoreScrubber::new(rules())
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn decoded_ok(bytes: &[u8], dir: Direction) -> bool {
    decode_frame(dir, bytes).is_ok()
}

#[test]
fn serial_hosts_and_unknown_bodies_are_masked() {
    let mut s = scrubber();
    let mut input = hex(STATE);
    input.extend(hex(HOSTS));
    input.extend(hex(UNKNOWN));
    let out = s.push(&input);
    let mut want = hex(STATE_MASKED);
    want.extend(hex(HOSTS_MASKED));
    want.extend(hex(UNKNOWN_MASKED));
    assert_eq!(out.bytes, want);
    assert_eq!((out.masked, out.unmasked), (3, 0));
    assert!(!contains(&out.bytes, b"3947FICTION00001"));
    assert!(!contains(&out.bytes, b"Desk Laptop"));
    assert!(!contains(&out.bytes, b"Pocket Phone"));
    assert!(!contains(&out.bytes, &[0x02, 0, 0, 0, 0, 0x0a]));
    assert!(!contains(&out.bytes, &[0x02, 0, 0, 0, 0, 0x0b]));
    for raw in [STATE_MASKED, HOSTS_MASKED, UNKNOWN_MASKED] {
        assert!(decoded_ok(&hex(raw), Direction::DeviceToHost));
    }
    assert_eq!(s.finish(), Scrubbed::default());
}

#[test]
fn known_frames_pass_byte_for_byte() {
    let mut s = scrubber();
    let mut input = hex(LDAC);
    input.extend(hex(SOUND_MODES));
    let model = SOUNDCORE_MODELS.first().unwrap();
    let requests = [
        Request::GetState,
        Request::GetLdac,
        Request::GetHosts,
        Request::SetFlag(crate::soundcore::models::Flag::TouchTone, true),
        Request::SetFlag(crate::soundcore::models::Flag::LowBatteryPrompt, false),
        Request::SetAutoPowerOff(crate::soundcore::messages::SoundcoreAutoPowerOff::Off),
    ];
    for request in &requests {
        let frame = request.frame(model).unwrap();
        input.extend(encode(Direction::HostToDevice, &frame).unwrap());
    }
    let out = s.push(&input);
    assert_eq!(out.bytes, input);
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

#[test]
fn every_flag_and_set_command_is_known() {
    // Every command a Request can send is known to the scrubber, so a recorded write is not
    // zeroed. The flag commands come from the model table, not from this module.
    let model = SOUNDCORE_MODELS.first().unwrap();
    for slot in model.layout.flags {
        let command = u16::from_be_bytes(slot.command);
        assert_eq!(
            policy(Direction::HostToDevice, command, 1),
            Policy::Known,
            "{command:#06x}"
        );
    }
}

#[test]
fn address_in_both_orders_is_masked() {
    let mut body = hex(STATE).get(9..168).unwrap().to_vec();
    body.get_mut(60..66).unwrap().copy_from_slice(&OWN);
    let mut reversed = OWN;
    reversed.reverse();
    body.get_mut(80..86).unwrap().copy_from_slice(&reversed);
    let raw = encode(
        Direction::DeviceToHost,
        &Frame {
            command: 0x0101,
            body,
        },
    )
    .unwrap();
    let out = scrubber().push(&raw);
    assert!(!contains(&out.bytes, &OWN));
    assert!(!contains(&out.bytes, &reversed));
    assert!(decoded_ok(&out.bytes, Direction::DeviceToHost));
    assert_eq!(out.masked, 1);
}

#[test]
fn split_frame_is_masked_once_complete() {
    let mut s = scrubber();
    let input = hex(STATE);
    let (a, b) = input.split_at(40);
    let first = s.push(a);
    assert_eq!(first, Scrubbed::default());
    let second = s.push(b);
    assert_eq!(second.bytes, hex(STATE_MASKED));
    assert_eq!(second.masked, 1);
}

#[test]
fn bad_checksum_frame_is_counted_unmasked() {
    let mut bad = hex(LDAC);
    if let Some(last) = bad.last_mut() {
        *last = 0x95;
    }
    let out = scrubber().push(&bad);
    assert_eq!(out.bytes, bad);
    assert_eq!(out.masked, 0);
    assert!(out.unmasked >= 1);
}

#[test]
fn unwalkable_hosts_tail_is_zeroed_and_counted() {
    // An entry whose length runs past the page: nothing after the page header is kept.
    let mut body = vec![1, 1, 0x30, 1, 2, 0, 0, 0, 0, 9, b'x', b'y', b'z', b'w'];
    let masked = mask_hosts(&mut body);
    assert_eq!(masked, 1);
    assert_eq!(body, vec![1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn state_of_an_unknown_length_is_zeroed() {
    const UNKNOWN_LENGTH: usize = 157;
    // a row of this length would make the test check something else
    assert!(
        SOUNDCORE_MODELS
            .iter()
            .all(|m| m.layout.body_len != UNKNOWN_LENGTH)
    );
    let frame = Frame {
        command: 0x0101,
        body: vec![0x41; UNKNOWN_LENGTH],
    };
    let raw = encode(Direction::DeviceToHost, &frame).unwrap();
    let out = scrubber().push(&raw);
    let got = decode_frame(Direction::DeviceToHost, &out.bytes).unwrap();
    assert!(got.body.iter().all(|b| *b == 0));
    assert_eq!(out.masked, 1);
}

// our rule D7: the wire guard refuses to send this command, and a recording that holds it (made by
// another app) must still be masked, not passed through.
#[test]
fn a_recorded_command_we_never_send_is_masked() {
    let frame = Frame {
        command: 0x0B83,
        body: OWN.to_vec(),
    };
    assert!(encode(Direction::HostToDevice, &frame).is_err());
    let raw = assemble(Direction::HostToDevice, &frame).unwrap();
    let out = scrubber().push(&raw);
    assert!(!contains(&out.bytes, &OWN));
    assert_eq!(out.bytes.len(), raw.len());
}

// our rule D7: the serial number of the AeroClip starts two bytes earlier than in the other states, as its
// state has no charging bytes. observed, second hand: captures/a3388_01.49.txt (the serial number is fictional).
#[test]
fn the_serial_of_a_shorter_head_is_masked() {
    let capture = include_str!("../captures/a3388_01.49.txt");
    let body = hex(capture
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap());
    let frame = Frame {
        command: 0x0101,
        body: body.clone(),
    };
    let out = scrubber().push(&encode(Direction::DeviceToHost, &frame).unwrap());
    let got = decode_frame(Direction::DeviceToHost, &out.bytes)
        .unwrap()
        .body;
    assert!(contains(&body, b"3388FICTION00001"));
    // the digits of the model code stay, or the recording could not be read again; the rest is the number of one device
    assert_eq!(got.get(14..30), Some(&b"3388************"[..]));
    assert_eq!(got.get(..14), body.get(..14));
    assert_eq!(got.get(30..), body.get(30..));
}

// A state without a serial number has nothing to mask there, and none of it is taken for one.
#[test]
fn a_state_without_a_serial_passes() {
    let capture = include_str!("../captures/a3909_01.28.txt");
    let body = hex(capture
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap());
    let frame = Frame {
        command: 0x0101,
        body,
    };
    let raw = encode(Direction::DeviceToHost, &frame).unwrap();
    assert_eq!(scrubber().push(&raw).bytes, raw);
}
