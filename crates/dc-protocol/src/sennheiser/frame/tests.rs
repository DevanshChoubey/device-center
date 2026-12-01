use proptest::prelude::*;

use super::{Decoder, Frame, FrameError, MAX_PAYLOAD, encode};

const BATTERY_RET: [u8; 9] = [0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x07, 0x03, 0x50];

fn frames(results: Vec<Result<Frame, FrameError>>) -> Vec<Frame> {
    results.into_iter().map(|r| r.expect("frame")).collect()
}

#[test]
fn encodes_model_id_get() {
    // derived-upstream: senhBudsSocket.js:113-128 (header ff 03, length u16 BE, vendor, command), c7d169b
    assert_eq!(
        encode(0x0495, 0x1206, &[]).expect("encode"),
        [0xff, 0x03, 0x00, 0x00, 0x04, 0x95, 0x12, 0x06]
    );
}

#[test]
fn encodes_register() {
    // derived-upstream: senhBudsSocket.js:113-128, c7d169b
    assert_eq!(
        encode(0x0495, 0x0007, &[0x03]).expect("encode"),
        [0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x00, 0x07, 0x03]
    );
}

#[test]
fn decodes_model_id_ret() {
    // derived-upstream: senhBudsSocket.js:149-190 (`_extractMessage`, `_parseMessage`), c7d169b
    let bytes = [
        0xff, 0x03, 0x00, 0x09, 0x04, 0x95, 0x13, 0x06, 0x4d, 0x34, 0x41, 0x45, 0x42, 0x54, 0x20,
        0x30, 0x32,
    ];
    let got = frames(Decoder::new().push(&bytes));
    assert_eq!(
        got,
        [Frame {
            vendor: 0x0495,
            command: 0x1306,
            payload: b"M4AEBT 02".to_vec()
        }]
    );
}

#[test]
fn decodes_split_across_pushes() {
    // derived-upstream: senhBudsSocket.js:130-147 (`processData` buffers across reads), c7d169b
    let mut decoder = Decoder::new();
    let mut got = Vec::new();
    for byte in BATTERY_RET {
        got.extend(frames(decoder.push(&[byte])));
    }
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].payload, [0x50]);
    assert_eq!(decoder.skipped(), 0);
}

#[test]
fn two_frames_in_one_push() {
    // derived-upstream: senhBudsSocket.js:133-146 (loop until no message), c7d169b
    let bytes = [BATTERY_RET, BATTERY_RET].concat();
    assert_eq!(frames(Decoder::new().push(&bytes)).len(), 2);
}

#[test]
fn skips_garbage_before_header() {
    // derived-upstream: senhBudsSocket.js:152-154 (scan forward to the header), c7d169b
    let bytes = [&[0x00, 0x11, 0xff][..], &BATTERY_RET].concat();
    let mut decoder = Decoder::new();
    assert_eq!(frames(decoder.push(&bytes)).len(), 1);
    assert_eq!(decoder.skipped(), 3);
}

#[test]
fn ff_ff_03_still_finds_the_header() {
    // Our rule: a lone ff is not a header, and the ff before a real header is garbage.
    let bytes = [&[0xff][..], &BATTERY_RET].concat();
    let mut decoder = Decoder::new();
    assert_eq!(frames(decoder.push(&bytes)).len(), 1);
    assert_eq!(decoder.skipped(), 1);
}

#[test]
fn trailing_ff_is_kept_across_pushes() {
    // Our rule: an ff at the end of a read may be the first byte of the next header.
    let mut decoder = Decoder::new();
    assert_eq!(decoder.push(&[0x00, 0xff]).len(), 0);
    assert_eq!(decoder.skipped(), 1);
    assert_eq!(frames(decoder.push(&BATTERY_RET[1..])).len(), 1);
    assert_eq!(decoder.skipped(), 1);
}

#[test]
fn payload_containing_ff03_decodes_whole() {
    // Deviation from senhBudsSocket.js:164-175, which resyncs on an ff 03 inside the announced
    // length and so cuts this frame short. We trust the length.
    let bytes = [
        0xff, 0x03, 0x00, 0x05, 0x04, 0x95, 0x11, 0x02, 0xff, 0x03, 0x00, 0x00, 0x00,
    ];
    let got = frames(Decoder::new().push(&bytes));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].command, 0x1102);
    assert_eq!(got[0].payload, [0xff, 0x03, 0x00, 0x00, 0x00]);
}

#[test]
fn too_long_is_error_then_resyncs() {
    // Our rule (cap, not in upstream): 0x0401 = 1025 bytes is more than MAX_PAYLOAD.
    let bytes = [
        &[0xff, 0x03, 0x04, 0x01, 0x04, 0x95, 0x00, 0x00][..],
        &BATTERY_RET,
    ]
    .concat();
    let mut decoder = Decoder::new();
    let got = decoder.push(&bytes);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], Err(FrameError::TooLong { len: 1025 }));
    assert_eq!(got[1].as_ref().expect("frame").payload, [0x50]);
}

#[test]
fn encode_refuses_a_payload_over_the_cap() {
    assert_eq!(
        encode(0x0495, 0x0007, &vec![0; MAX_PAYLOAD + 1]),
        Err(FrameError::TooLong {
            len: MAX_PAYLOAD + 1
        })
    );
    assert!(encode(0x0495, 0x0007, &vec![0; MAX_PAYLOAD]).is_ok());
}

proptest! {
    #[test]
    fn roundtrip(
        vendor in any::<u16>(),
        command in any::<u16>(),
        payload in proptest::collection::vec(any::<u8>(), 0..=MAX_PAYLOAD),
    ) {
        let bytes = encode(vendor, command, &payload).expect("encode");
        let got = Decoder::new().push(&bytes);
        prop_assert_eq!(got, vec![Ok(Frame { vendor, command, payload })]);
    }

    #[test]
    fn never_panics_and_stays_bounded(
        chunks in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..300), 0..40),
    ) {
        let mut decoder = Decoder::new();
        for chunk in &chunks {
            let _ = decoder.push(chunk);
            prop_assert!(decoder.buffered() <= MAX_PAYLOAD + 8);
        }
    }
}
