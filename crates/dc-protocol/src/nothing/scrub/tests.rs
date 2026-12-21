//! Tests for the Nothing scrubber.
//!
//! Every frame below is computed by an independent script from the algorithm (CRC-16/MODBUS over
//! the bytes before the CRC, low byte first; `nothingBudsSocket.js` `_encode` :104-121,
//! `nothingBudsConfig.js` `crc16Ansi` :137-178, c7d169b). The serial, hosts and addresses are
//! fictional.

use super::*;
use crate::nothing::frame::Decoder;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Phone".to_vec()],
    }
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn scrub_all(chunks: &[&[u8]]) -> Scrubbed {
    let mut scrubber = NothingScrubber::new(rules());
    let mut all = Scrubbed::default();
    for chunk in chunks {
        let part = scrubber.push(chunk);
        all.bytes.extend(part.bytes);
        all.masked = all.masked.saturating_add(part.masked);
        all.unmasked = all.unmasked.saturating_add(part.unmasked);
    }
    let rest = scrubber.finish();
    all.bytes.extend(rest.bytes);
    all.masked = all.masked.saturating_add(rest.masked);
    all.unmasked = all.unmasked.saturating_add(rest.unmasked);
    all
}

// The serial (type 0x4006, fictional "SH10ABCDEF") and a connected-hosts reply (0x4028, host
// 02:00:00:00:00:07 named "Phone"), then each after masking (all `*`).
const SERIAL: &str = "55 60 01 06 40 0f 00 30 01 31 2c 34 2c 53 48 31 30 41 42 43 44 45 46 fc c7";
const SERIAL_MASKED: &str =
    "55 60 01 06 40 0f 00 30 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 13 33";
const HOSTS: &str = "55 60 01 28 40 10 00 31 00 00 01 01 02 00 00 00 00 07 05 50 68 6f 6e 65 78 82";
const HOSTS_MASKED: &str =
    "55 60 01 28 40 10 00 31 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a f9 18";
const UNKNOWN: &str = "55 60 01 99 40 03 00 32 01 02 03 8e ef";
const UNKNOWN_MASKED: &str = "55 60 01 99 40 03 00 32 00 00 00 9e 4e";
const BATTERY: &str = "55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80";
const FIRMWARE: &str = "55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25";

#[test]
fn serial_and_host_list_are_masked() {
    let out = scrub_all(&[&hex(SERIAL), &hex(HOSTS)]);
    assert_eq!(out.bytes, [hex(SERIAL_MASKED), hex(HOSTS_MASKED)].concat());
    assert_eq!(out.masked, 2);
    assert_eq!(out.unmasked, 0);
    assert!(!contains(&out.bytes, b"SH10ABCDEF"));
    assert!(!contains(&out.bytes, &OWN));
    let mut reversed = OWN;
    reversed.reverse();
    assert!(!contains(&out.bytes, &reversed));
    assert!(!contains(&out.bytes, b"Phone"));
}

#[test]
fn unknown_payload_is_zeroed_and_crc_valid() {
    let out = scrub_all(&[&hex(UNKNOWN)]);
    assert_eq!(out.bytes, hex(UNKNOWN_MASKED));
    let frames = Decoder::new().push(&out.bytes);
    assert_eq!(frames.len(), 1);
    let frame = frames[0].as_ref().unwrap();
    assert_eq!(frame.kind, 0x4099);
    assert_eq!(frame.payload, [0, 0, 0]);
    assert_eq!(out.masked, 1);
}

#[test]
fn a_frame_without_crc_stays_without_crc() {
    let out = scrub_all(&[&hex("55 40 01 99 40 03 00 32 01 02 03")]);
    assert_eq!(out.bytes, hex("55 40 01 99 40 03 00 32 00 00 00"));
}

// The ear (1) sets the CRC bit and sends no CRC (capture in `frame/tests/no_crc.rs`): a masked frame
// keeps its length, and the one after it is still found.
#[test]
fn an_announced_crc_that_is_missing_is_not_added() {
    let out = scrub_all(&[&hex("55 60 01 99 40 03 00 32 01 02 03"), &hex(BATTERY)]);
    let mut want = hex("55 60 01 99 40 03 00 32 00 00 00");
    want.extend(hex(BATTERY));
    assert_eq!(out.bytes, want);
}

#[test]
fn known_frames_pass_unchanged() {
    let stream = [hex(BATTERY), hex(FIRMWARE)].concat();
    let out = scrub_all(&[&stream]);
    assert_eq!(out.bytes, stream);
    assert_eq!(out.masked, 0);
    assert_eq!(out.unmasked, 0);
}

#[test]
fn address_in_both_orders_is_masked() {
    // A firmware reply (type 0x4042) whose payload holds the address in both byte orders.
    let before = "55 60 01 42 40 0d 00 07 76 02 00 00 00 00 07 07 00 00 00 00 02 58 22";
    let after = "55 60 01 42 40 0d 00 07 76 02 00 00 00 00 01 01 00 00 00 00 02 3e 44";
    let out = scrub_all(&[&hex(before)]);
    assert_eq!(out.bytes, hex(after));
    assert_eq!(out.masked, 2);
}

#[test]
fn split_chunks_come_out_joined() {
    let stream = [hex(SERIAL), hex(BATTERY)].concat();
    let single: Vec<&[u8]> = stream.chunks(1).collect();
    let out = scrub_all(&single);
    assert_eq!(out.bytes, [hex(SERIAL_MASKED), hex(BATTERY)].concat());
}

#[test]
fn bytes_that_do_not_frame_are_zeroed() {
    // Stray bytes, a start byte with a bad CRC, then a good frame, then a partial frame.
    let mut bad_crc = hex(BATTERY);
    *bad_crc.last_mut().unwrap() = 0x81;
    let mut stream = hex("de ad");
    stream.extend(&bad_crc);
    stream.extend(hex(FIRMWARE));
    stream.extend(hex("55 60 01 07"));
    let out = scrub_all(&[&stream]);
    assert_eq!(out.bytes.len(), stream.len());
    // Only the start byte of the bad frame is dropped; the rest is stray bytes, so all of it is
    // zeroed (nothing of the bad frame's content survives).
    let lead = 2 + bad_crc.len();
    assert!(out.bytes.iter().take(lead).all(|&b| b == 0));
    assert!(contains(&out.bytes, &hex(FIRMWARE)));
    assert!(!contains(&out.bytes, &hex("55 60 01 07")));
    assert!(out.masked >= 1);
}

#[test]
fn debug_output_names_nothing() {
    assert_eq!(
        format!("{:?}", NothingScrubber::new(rules())),
        "NothingScrubber"
    );
}
