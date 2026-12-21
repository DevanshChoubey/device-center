//! Tests for the Galaxy scrubber.
//!
//! Every frame below is computed by hand from the algorithm (independent script): CRC-16/XMODEM
//! over `id ‖ payload`, low byte first (`galaxyBudsSocket.js` `_checksum`/`_encode`, c7d169b).
//! The serial numbers and addresses are fictional.

use super::super::frame::{Framing, decode_frame};
use super::super::messages::{Message, Request, decode};
use super::super::models::{GALAXY_MODELS, GalaxyModelId};
use super::*;
use crate::galaxy::frame::Frame;
use crate::sony::scrub::ScrubRules;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Pocket Buds".to_vec()],
    }
}

fn scrubber() -> GalaxyScrubber {
    GalaxyScrubber::new(rules(), Framing::Standard)
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn decoded(bytes: &[u8]) -> Frame {
    decode_frame(Framing::Standard, bytes).unwrap()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// derived-upstream: galaxyBudsSocket.js _parseCradleSerial :241-247 (payload[9..20]) and
// _encode, c7d169b, computed by hand from the algorithm (independent script); fictional serial
const CRADLE: &str =
    "fd 17 00 cd 00 00 00 00 00 00 00 00 00 52 31 39 30 41 42 43 44 45 46 47 38 e5 dd";
// derived-upstream: galaxyBudsSocket.js _parseDebugSerial :234-239 and _encode, c7d169b,
// computed by hand from the algorithm (independent script); fictional serials
const DEBUG: &str =
    "fd 19 00 29 52 31 39 30 4c 4c 4c 4c 4c 4c 4c 52 31 39 30 52 52 52 52 52 52 52 c9 6b dd";
// An unknown id (0xEE) with payload 01 02 03, computed by hand (independent script).
const UNKNOWN: &str = "fd 06 00 ee 01 02 03 81 47 dd";
// The same three frames after masking, computed by hand (independent script): the payloads
// become `*` (serials) and zeros (unknown id), id and length kept.
const CRADLE_MASKED: &str =
    "fd 17 00 cd 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a d2 68 dd";
const DEBUG_MASKED: &str =
    "fd 19 00 29 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 11 b3 dd";
const UNKNOWN_MASKED: &str = "fd 06 00 ee 00 00 00 b0 26 dd";

#[test]
fn serials_and_unknown_payloads_are_masked() {
    let mut s = scrubber();
    let mut input = hex(CRADLE);
    input.extend(hex(DEBUG));
    input.extend(hex(UNKNOWN));
    let out = s.push(&input);
    let mut want = hex(CRADLE_MASKED);
    want.extend(hex(DEBUG_MASKED));
    want.extend(hex(UNKNOWN_MASKED));
    assert_eq!(out.bytes, want);
    assert_eq!((out.masked, out.unmasked), (3, 0));
    // No serial byte survives, and every frame still decodes with a valid CRC.
    assert!(!contains(&out.bytes, b"R190"));
    assert!(!contains(&out.bytes, b"ABCDEFG"));
    for raw in [CRADLE_MASKED, DEBUG_MASKED, UNKNOWN_MASKED] {
        let f = decoded(&hex(raw));
        assert_eq!(Some(&f.id), hex(raw).get(3));
    }
    assert_eq!(s.finish(), Scrubbed::default());
}

// An unknown-id frame and a 0x61 frame (known id), each holding `02:00:00:00:00:07` forward and
// reversed, computed by hand (independent script). The 0x61 payload has them at [13..19] and
// [19..25].
const UNKNOWN_ADDR: &str = "fd 12 00 ee 01 02 02 00 00 00 00 07 03 07 00 00 00 00 02 12 36 dd";
const KNOWN_ADDR: &str = "fd 1c 00 61 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 02 00 00 00 00 07 \
                          07 00 00 00 00 02 16 ad dd";
// After masking: the device's own address is `02:00:00:00:00:01`, reversed `01:00:00:00:00:02`
// (computed by hand, independent script).
const KNOWN_ADDR_MASKED: &str = "fd 1c 00 61 10 11 12 13 14 15 16 17 18 19 1a 1b 1c 02 00 00 00 \
                                 00 01 01 00 00 00 00 02 d2 81 dd";

#[test]
fn address_in_both_orders_is_masked() {
    let forward = OWN;
    let mut reversed = OWN;
    reversed.reverse();
    let mut s = scrubber();
    let mut input = hex(UNKNOWN_ADDR);
    input.extend(hex(KNOWN_ADDR));
    let out = s.push(&input);
    assert!(!contains(&out.bytes, &forward));
    assert!(!contains(&out.bytes, &reversed));
    let (unknown, known) = out.bytes.split_at(hex(UNKNOWN_ADDR).len());
    assert_eq!(decoded(unknown).payload, vec![0; 15]);
    assert_eq!(known, hex(KNOWN_ADDR_MASKED));
    // One unknown payload, two addresses in the known one.
    assert_eq!((out.masked, out.unmasked), (3, 0));
}

// derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :526-690 (Pro branch),
// _encode, c7d169b, computed by hand from the algorithm (independent script); the same frame as
// the Task 3 messages tests use. Values fictional.
const PRO_STATUS: &str = "fd 28 00 61 09 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 00 00 00 \
        00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 47 30 dd";

#[test]
fn known_frames_pass_byte_for_byte() {
    let mut s = scrubber();
    let status = hex(PRO_STATUS);
    assert_eq!(
        s.push(&status),
        Scrubbed {
            bytes: status,
            masked: 0,
            unmasked: 0
        }
    );
    // A battery push (0x60).
    let push = hex("fd 0b 00 60 00 47 41 00 00 11 28 00 21 e8 dd");
    assert_eq!(
        s.push(&push),
        Scrubbed {
            bytes: push,
            masked: 0,
            unmasked: 0
        }
    );
}

#[test]
fn a_known_frame_holding_a_name_is_masked_at_the_same_length() {
    // A 0x68 frame whose payload holds the fictional name; computed by hand (independent script).
    let mut s = scrubber();
    let out = s.push(&hex(
        "fd 0e 00 68 50 6f 63 6b 65 74 20 42 75 64 73 52 92 dd",
    ));
    assert_eq!(out.masked, 1);
    assert_eq!(
        out.bytes,
        hex("fd 0e 00 68 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a fc 1d dd")
    );
}

#[test]
fn split_frame_is_masked_once_complete() {
    let mut s = scrubber();
    let whole = hex(CRADLE);
    let (a, b) = whole.split_at(10);
    let first = s.push(a);
    assert_eq!(first, Scrubbed::default());
    let second = s.push(b);
    assert_eq!(second.bytes, hex(CRADLE_MASKED));
    assert_eq!((second.masked, second.unmasked), (1, 0));
}

#[test]
fn bad_crc_frame_is_counted_unmasked() {
    let mut s = scrubber();
    let mut bad = hex(CRADLE);
    let last = bad.len().saturating_sub(3);
    if let Some(b) = bad.get_mut(last) {
        *b = b.wrapping_add(1);
    }
    let out = s.push(&bad);
    assert_eq!(out.bytes, bad);
    assert_eq!(out.masked, 0);
    assert!(out.unmasked >= 1, "{out:?}");
}

#[test]
fn a_good_frame_after_a_bad_one_is_still_masked() {
    let mut s = scrubber();
    let mut input = hex(CRADLE);
    let last = input.len().saturating_sub(3);
    if let Some(b) = input.get_mut(last) {
        *b = b.wrapping_add(1);
    }
    let bad_len = input.len();
    input.extend(hex(CRADLE));
    let out = s.push(&input);
    assert_eq!(
        out.bytes.get(bad_len..),
        Some(hex(CRADLE_MASKED).as_slice())
    );
    assert_eq!(out.masked, 1);
    assert!(out.unmasked >= 1);
}

// derived-upstream: galaxyBudsSocket.js _decode header :92-94, c7d169b, computed by hand from the
// algorithm (independent script):
// the header's flag bits (0x10 in the second header byte) are kept.
#[test]
fn header_flag_bits_survive_scrubbing() {
    let mut s = scrubber();
    let raw = hex("fd 0b 10 60 00 47 41 00 00 11 28 00 21 e8 dd");
    let out = s.push(&raw);
    assert_eq!(out.bytes, raw);
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

#[test]
fn flag_bits_survive_masking_too() {
    // The unknown frame with the request bit set in the header, computed by hand (independent
    // script): header `06 10`, same body and CRC.
    let mut s = scrubber();
    let out = s.push(&hex("fd 06 10 ee 01 02 03 81 47 dd"));
    assert_eq!(out.bytes, hex("fd 06 10 ee 00 00 00 b0 26 dd"));
    assert_eq!(out.masked, 1);
}

// Legacy framing (`FE … EE`, `[type, size]`), computed by hand (independent script). Unobserved.
#[test]
fn legacy_framing_is_masked_too() {
    let mut s = GalaxyScrubber::new(rules(), Framing::Legacy);
    let out = s.push(&hex("fe 00 06 ee 01 02 03 81 47 ee"));
    assert_eq!(out.bytes, hex("fe 00 06 ee 00 00 00 b0 26 ee"));
    assert_eq!((out.masked, out.unmasked), (1, 0));
}

#[test]
fn stray_bytes_are_counted_across_chunks_never_claimed_masked() {
    let mut s = scrubber();
    // One contiguous run outside any frame counts once, even when it spans pushes; a pattern in
    // it counts as well.
    let first = s.push(b"Pocket");
    let second = s.push(b" Buds");
    assert_eq!((first.masked, first.unmasked), (0, 1));
    assert_eq!((second.masked, second.unmasked), (0, 1));
    assert_eq!(second.bytes, b" Buds".to_vec());
    // A frame ends the run; bytes after it are a new run.
    assert_eq!(s.push(&hex(UNKNOWN)).unmasked, 0);
    assert_eq!(s.push(b"zz").unmasked, 1);
}

#[test]
fn bytes_with_no_start_marker_are_counted() {
    let mut s = scrubber();
    let out = s.push(&[0x01, 0x02, 0x03]);
    assert_eq!((out.bytes, out.masked, out.unmasked), (vec![1, 2, 3], 0, 1));
}

// A standard header with FE/EE markers (`fe 17 00 …`) is what upstream as run sends and reads
// (docs/upstream-sync.md); the legacy `[type, size]` reading of it gives size 0, so no frame is
// found. The cradle serial frame of the brief with its markers changed, computed by hand from
// the algorithm (independent script): the CRC does not depend on the markers.
#[test]
fn a_mis_framed_stream_holding_a_serial_is_reported_unmasked() {
    let mut s = GalaxyScrubber::new(rules(), Framing::Legacy);
    let mut raw = hex(CRADLE);
    raw[0] = 0xfe;
    let last = raw.len() - 1;
    raw[last] = 0xee;
    let out = s.push(&raw);
    assert_eq!(out.masked, 0);
    assert!(out.unmasked >= 1, "{out:?}");
    assert_eq!(out.bytes, raw);
}

#[test]
fn a_partial_frame_at_the_end_is_passed_and_counted() {
    let mut s = scrubber();
    let whole = hex(CRADLE);
    let half = whole.get(..whole.len().saturating_sub(4)).unwrap();
    assert_eq!(s.push(half), Scrubbed::default());
    let out = s.finish();
    assert_eq!(out.bytes, half.to_vec());
    assert!(out.unmasked >= 1);
    assert_eq!(out.masked, 0);
}

#[test]
fn masking_twice_changes_nothing_more() {
    let mut s = scrubber();
    let out = s.push(&hex(CRADLE_MASKED));
    assert_eq!(out.bytes, hex(CRADLE_MASKED));
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

fn all_requests() -> Vec<Request> {
    use super::super::messages::{
        AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, NoiseControl, NoiseCycle,
        TouchAndHold,
    };
    let set = CycleSet {
        off: true,
        ambient: true,
        anc: true,
        adaptive: false,
    };
    vec![
        Request::ExtendedStatus,
        Request::ManagerInfo,
        Request::AllData,
        Request::SetNoiseControl(NoiseControl::Off),
        Request::SetAmbientLevel(1),
        Request::SetAncLevel(0),
        Request::SetEq(GalaxyEq::BassBoost),
        Request::SetTouchLock(true),
        Request::SetTouch(TouchAndHold { left: 1, right: 1 }),
        Request::SetNoiseCycle(NoiseCycle {
            left: set,
            right: set,
        }),
        Request::SetDetectConversations(true),
        Request::SetConversationTimeout(ConversationTimeout::Seconds5),
        Request::SetStereoBalance(1),
        Request::SetSidetone(true),
        Request::SetOneEarbud(true),
        Request::SetOutsideDoubleTap(true),
        Request::SetAmbientCustom(AmbientCustom {
            enabled: true,
            left: 0,
            right: 0,
            tone: 0,
        }),
        Request::SetLowLatency(true),
        Request::Find(true),
        Request::Find(false),
    ]
}

// The list of ids that pass must hold every id `messages.rs` decodes and every id a `Request`
// sends, or recordings would blank a message we understand.
#[test]
fn the_known_ids_cover_every_decoded_and_requested_id() {
    let pro = GALAXY_MODELS
        .iter()
        .find(|m| m.id == GalaxyModelId::BudsPro)
        .unwrap();
    for id in 0..=u8::MAX {
        let frame = Frame {
            id,
            payload: vec![0x41; 40],
        };
        if !matches!(decode(&frame, pro), Ok(Message::Unknown { .. })) {
            assert!(
                KNOWN_IDS.contains(&id) || ADDRESS_IDS.contains(&id),
                "decoded id {id:#04x} is not known"
            );
        }
    }
    let mut requested = Vec::new();
    for request in all_requests() {
        let mut sent = false;
        for model in &GALAXY_MODELS {
            if let Ok(frame) = request.frame(model) {
                assert!(
                    KNOWN_IDS.contains(&frame.id) || ADDRESS_IDS.contains(&frame.id),
                    "{request:?} sends id {:#04x}, which is not known",
                    frame.id
                );
                sent = true;
                requested.push(frame.id);
            }
        }
        assert!(sent, "{request:?} is sent by no model, the test is vacuous");
    }
    // Every id in the list is used by something we decode or send.
    for id in KNOWN_IDS {
        let decoded = !matches!(
            decode(
                &Frame {
                    id,
                    payload: vec![0x41; 40]
                },
                pro
            ),
            Ok(Message::Unknown { .. })
        );
        assert!(
            decoded || requested.contains(&id),
            "known id {id:#04x} is neither decoded nor requested"
        );
    }
    // Never a serial, and never a payload that holds the earbuds' addresses.
    assert!(!KNOWN_IDS.contains(&0x29) && !KNOWN_IDS.contains(&0xCD));
    for id in ADDRESS_IDS {
        assert!(!KNOWN_IDS.contains(&id), "{id:#04x}");
    }
}

// derived-doc: GalaxyBudsClient `DebugGetAllDataDecoder.cs`, commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6: after the version come the local and the peer
// Bluetooth address. The whole 0x26 payload is zeroed, the device's own address included, and
// the frame keeps its id and length. Frame bytes and CRCs computed by an independent script.
const ALL_DATA: &str = "fd 15 00 26 01 11 01 60 01 07 02 00 00 00 00 01 02 00 00 00 00 02 b1 c1 dd";
const ALL_DATA_MASKED: &str =
    "fd 15 00 26 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 ba 84 dd";

#[test]
fn all_data_payload_is_zeroed() {
    let mut s = scrubber();
    let out = s.push(&hex(ALL_DATA));
    assert_eq!(out.bytes, hex(ALL_DATA_MASKED));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    assert_eq!(decoded(&out.bytes).id, 0x26);
}
