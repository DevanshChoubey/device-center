//! Tests for the Sennheiser scrubber.
//!
//! The frames are written out by hand from the layout `ff 03 ‖ length (u16 BE) ‖ vendor ‖ command ‖
//! payload` (`senhBudsSocket.js:113-128`, c7d169b); masking keeps every length, so each expected
//! frame differs from its input only in the payload bytes. The serials, names and addresses are
//! fictional.

use proptest::prelude::*;

use super::super::frame::Frame;
use super::super::request::{Request, Write};
use super::super::values::{AudioMode, AutoPowerOff};
use super::*;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Pocket Buds".to_vec()],
    }
}

fn scrubber() -> SennheiserScrubber {
    SennheiserScrubber::new(rules())
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// derived-upstream: senhBudsConfig.js:26-29 (QCOM 0x001D, serial reply 0x0103), c7d169b
const SERIAL: &str = "ff 03 00 06 00 1d 01 03 53 4e 31 32 33 34";
const SERIAL_MASKED: &str = "ff 03 00 06 00 1d 01 03 2a 2a 2a 2a 2a 2a";
// derived-upstream: senhBudsConfig.js:190-191 (paired-device info reply 0x1501), c7d169b; fictional name
const PAIRED_INFO: &str = "ff 03 00 04 04 95 15 01 6e 61 6d 65";
const PAIRED_INFO_MASKED: &str = "ff 03 00 04 04 95 15 01 2a 2a 2a 2a";
// derived-upstream: senhBudsConfig.js:181-182 (paired-device list reply 0x1500, not read by dc), c7d169b
const PAIRED_LIST: &str = "ff 03 00 03 04 95 15 00 01 02 03";
const PAIRED_LIST_MASKED: &str = "ff 03 00 03 04 95 15 00 00 00 00";
// derived-upstream: senhBudsConfig.js:41-43 (battery level reply 0x0703), c7d169b
const BATTERY: &str = "ff 03 00 01 04 95 07 03 50";

#[test]
fn serials_paired_info_and_unknown_payloads_are_masked() {
    let mut s = scrubber();
    let input = [SERIAL, PAIRED_INFO, PAIRED_LIST].map(hex).concat();
    let out = s.push(&input);
    let want = [SERIAL_MASKED, PAIRED_INFO_MASKED, PAIRED_LIST_MASKED]
        .map(hex)
        .concat();
    assert_eq!(out.bytes, want);
    assert_eq!((out.masked, out.unmasked), (3, 0));
    assert!(!contains(&out.bytes, b"SN12"));
    assert!(!contains(&out.bytes, b"name"));
    assert_eq!(s.finish(), Scrubbed::default());
}

#[test]
fn known_frames_pass_byte_for_byte() {
    let mut s = scrubber();
    let frame = hex(BATTERY);
    assert_eq!(
        s.push(&frame),
        Scrubbed {
            bytes: frame,
            masked: 0,
            unmasked: 0
        }
    );
}

#[test]
fn a_known_command_with_a_payload_that_does_not_fit_still_passes() {
    // Four battery bytes is not a battery reply, but the command is one we read.
    let mut s = scrubber();
    let frame = hex("ff 03 00 04 04 95 07 03 01 02 03 04");
    assert_eq!(s.push(&frame).bytes, frame);
}

#[test]
fn address_in_both_orders_is_masked_in_a_known_frame() {
    // The model-id reply (0x1306) holding the device's own address forward, then reversed.
    let mut s = scrubber();
    let out = s.push(&hex(
        "ff 03 00 0c 04 95 13 06 02 00 00 00 00 07 07 00 00 00 00 02",
    ));
    assert_eq!(
        out.bytes,
        hex("ff 03 00 0c 04 95 13 06 02 00 00 00 00 01 01 00 00 00 00 02")
    );
    assert_eq!((out.masked, out.unmasked), (2, 0));
    assert!(!contains(&out.bytes, &OWN));
}

#[test]
fn a_known_frame_holding_a_name_is_masked_at_the_same_length() {
    let mut s = scrubber();
    let mut input = hex("ff 03 00 0b 04 95 13 06");
    input.extend_from_slice(b"Pocket Buds");
    let out = s.push(&input);
    let mut want = hex("ff 03 00 0b 04 95 13 06");
    want.extend_from_slice(&[b'*'; 11]);
    assert_eq!(out.bytes, want);
    assert_eq!(out.masked, 1);
}

#[test]
fn split_frame_is_masked_once_complete() {
    let mut s = scrubber();
    let whole = hex(SERIAL);
    let (a, b) = whole.split_at(5);
    assert_eq!(s.push(a), Scrubbed::default());
    let second = s.push(b);
    assert_eq!(second.bytes, hex(SERIAL_MASKED));
    assert_eq!((second.masked, second.unmasked), (1, 0));
}

#[test]
fn a_payload_holding_the_header_bytes_stays_one_frame() {
    // An EQ reply whose gains read `ff 03 00 00 00` must not be cut at the inner header.
    let mut s = scrubber();
    let frame = hex("ff 03 00 05 04 95 11 02 ff 03 00 00 00");
    assert_eq!(
        s.push(&frame),
        Scrubbed {
            bytes: frame,
            masked: 0,
            unmasked: 0
        }
    );
}

#[test]
fn a_trailing_ff_is_held_for_the_next_chunk() {
    let mut s = scrubber();
    let mut input = hex(BATTERY);
    let last = input.split_off(1);
    // First chunk is only the first header byte: held back, nothing emitted.
    assert_eq!(s.push(&input), Scrubbed::default());
    let out = s.push(&last);
    assert_eq!(out.bytes, hex(BATTERY));
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

#[test]
fn stray_bytes_are_counted_across_chunks_never_claimed_masked() {
    let mut s = scrubber();
    let first = s.push(b"Pocket");
    let second = s.push(b" Buds");
    assert_eq!((first.masked, first.unmasked), (0, 1));
    assert_eq!((second.masked, second.unmasked), (0, 1));
    assert_eq!(second.bytes, b" Buds".to_vec());
    // A frame ends the run; bytes after it are a new run.
    assert_eq!(s.push(&hex(PAIRED_LIST)).unmasked, 0);
    assert_eq!(s.push(b"zz").unmasked, 1);
}

#[test]
fn bytes_with_no_header_are_counted() {
    let mut s = scrubber();
    let out = s.push(&[0x01, 0x02, 0x03]);
    assert_eq!((out.bytes, out.masked, out.unmasked), (vec![1, 2, 3], 0, 1));
}

#[test]
fn a_length_over_the_cap_is_stray_and_the_next_frame_is_still_masked() {
    let mut s = scrubber();
    let mut input = hex("ff 03 04 01 04 95 00 00");
    input.extend(hex(SERIAL));
    let out = s.push(&input);
    assert!(out.bytes.ends_with(&hex(SERIAL_MASKED)));
    assert_eq!(out.masked, 1);
    assert!(out.unmasked >= 1, "{out:?}");
}

#[test]
fn a_partial_frame_at_the_end_is_passed_and_counted() {
    let mut s = scrubber();
    let whole = hex(SERIAL);
    let half = whole.get(..whole.len() - 3).unwrap();
    assert_eq!(s.push(half), Scrubbed::default());
    let out = s.finish();
    assert_eq!(out.bytes, half.to_vec());
    assert!(out.unmasked >= 1);
    assert_eq!(out.masked, 0);
}

#[test]
fn masking_twice_changes_nothing_more() {
    let mut s = scrubber();
    let out = s.push(&hex(SERIAL_MASKED));
    assert_eq!(out.bytes, hex(SERIAL_MASKED));
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

// Every command dc sends, and the reply it reads, must pass; or recordings would
// blank a message we understand.
#[test]
fn every_command_we_read_or_send_is_known() {
    let mut commands = Vec::new();
    for request in Request::READS {
        commands.push(request.reply_command());
    }
    let writes = [
        Write::Anc(true),
        Write::Adaptive(true),
        Write::NoiseLevel(1),
        Write::AudioMode(AudioMode::Eq),
        Write::EqBand {
            index: 0,
            gain_tenths: 0,
        },
        Write::BassBoost(true),
        Write::Sidetone(1),
        Write::ComfortCall(true),
        Write::PauseOnTransparency(true),
        Write::OnHeadDetection(true),
        Write::SmartPause(true),
        Write::AutoAnswer(true),
        Write::AutoPowerOff(AutoPowerOff::Never),
    ];
    for write in writes {
        commands.push(write.command() | 0x0100);
    }
    commands.push(Request::Register(0).reply_command());
    for command in commands {
        let frame = Frame {
            vendor: VENDOR_SENH,
            command,
            payload: vec![1],
        };
        assert_eq!(policy(&frame), Policy::Known, "{command:#06x}");
    }
    // The personal replies are never known.
    for (vendor, command) in [
        (VENDOR_QCOM, QCOM_SERIAL_RET),
        (VENDOR_SENH, PAIRED_INFO_RET),
    ] {
        let frame = Frame {
            vendor,
            command,
            payload: vec![1],
        };
        assert_eq!(policy(&frame), Policy::Personal);
    }
}

proptest! {
    #[test]
    fn output_length_equals_input_length(
        chunks in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..64), 0..20),
    ) {
        let mut s = scrubber();
        let mut input = 0usize;
        let mut output = 0usize;
        for chunk in &chunks {
            input = input.saturating_add(chunk.len());
            output = output.saturating_add(s.push(chunk).bytes.len());
        }
        output = output.saturating_add(s.finish().bytes.len());
        prop_assert_eq!(input, output);
    }
}
