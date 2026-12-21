//! Tests for the Nothing frame codec.

use super::*;
use proptest::prelude::*;

mod no_crc;

fn bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
        .collect()
}

fn decode_all(chunks: &[&[u8]]) -> Vec<Result<Frame, FrameError>> {
    let mut decoder = Decoder::new();
    chunks.iter().flat_map(|c| decoder.push(c)).collect()
}

// Frames below are derived-upstream: nothingBudsSocket.js:104-121 (_encode) and
// nothingBudsConfig.js:137-178 (crc16Ansi), c7d169b, computed by hand from the algorithm
// (independent script, plan Task 3/4); device-side control bytes (`60 01`) are copied from the
// encoder, not observed.
const BATTERY_REPLY: &str = "55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80";
const FIRMWARE_REPLY: &str = "55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25";

// derived-doc: https://reveng.sourceforge.io/crc-catalogue/16.htm#crc.cat.crc-16-modbus, 2026-11-30
// (check value of CRC-16/MODBUS over "123456789").
#[test]
fn crc_check_value() {
    assert_eq!(crc16(b"123456789"), 0x4B37);
}

// derived-upstream: nothingBudsConfig.js:137-138 (the first eight entries of crc16AnsiTab), c7d169b.
// A table entry is the CRC of a single byte value with no init: entry n is the reflected-polynomial
// remainder of n, so the CRC of the one byte n under init 0xFFFF xor the entry for 0xFF ^ n.
#[test]
fn crc_table_head() {
    let table = [
        0x0000_u16, 0xC0C1, 0xC181, 0x0140, 0xC301, 0x03C0, 0x0280, 0xC241,
    ];
    for (n, entry) in table.iter().enumerate() {
        let n = u8::try_from(n).expect("small index");
        // crc16 of [x] with init 0xFFFF is table[(0xFF ^ x)] ^ 0x00FF; pick x so the index is n.
        let x = 0xFF ^ n;
        assert_eq!(crc16(&[x]), entry ^ 0x00FF, "table entry {n}");
    }
}

// derived-upstream: nothingBudsSocket.js:104-121, nothingBudsConfig.js:137-178, c7d169b, computed by
// hand from the algorithm (independent script).
#[test]
fn encode_init_frames() {
    assert_eq!(
        encode(0xC001, 1, &[]).unwrap(),
        bytes("55 60 01 01 c0 00 00 01 24 df")
    );
    assert_eq!(
        encode(0xF001, 2, &[]).unwrap(),
        bytes("55 60 01 01 f0 00 00 02 6b de")
    );
    assert_eq!(
        encode(0xC01C, 3, &[]).unwrap(),
        bytes("55 60 01 1c c0 00 00 03 49 1c")
    );
}

// derived-upstream: as encode_init_frames (ANC_SET payload [01 mode 00], nothingBudsSocket.js:550-554).
#[test]
fn encode_anc_set() {
    assert_eq!(
        encode(0xF00F, 0x0d, &[1, 1, 0]).unwrap(),
        bytes("55 60 01 0f f0 03 00 0d 01 01 00 fa 87")
    );
}

#[test]
fn encode_refuses_a_payload_over_the_cap() {
    assert!(encode(0xF00F, 1, &vec![0; MAX_PAYLOAD_BYTES]).is_ok());
    assert_eq!(
        encode(0xF00F, 1, &vec![0; MAX_PAYLOAD_BYTES + 1]),
        Err(FrameError::TooLong {
            len: MAX_FRAME_BYTES + 1
        })
    );
}

// derived-upstream: as encode_init_frames; receive side nothingBudsSocket.js:137-173.
#[test]
fn decode_battery_reply() {
    let frames = decode_all(&[&bytes(BATTERY_REPLY)]);
    assert_eq!(
        frames,
        vec![Ok(Frame {
            control: 0x0160,
            kind: 0x4007,
            seq: 4,
            payload: bytes("03 02 48 03 41 04 a8"),
        })]
    );
}

// derived-upstream: nothingBudsSocket.js:145-150 (a CRC follows iff control & 0x20), c7d169b; frame
// bytes computed by hand (independent script).
#[test]
fn decode_without_crc() {
    let frames = decode_all(&[&bytes("55 40 01 07 40 03 00 04 01 06 50")]);
    assert_eq!(
        frames,
        vec![Ok(Frame {
            control: 0x0140,
            kind: 0x4007,
            seq: 4,
            payload: bytes("01 06 50"),
        })]
    );
}

// Plan call 8: upstream never checks a read CRC; we do (deviation).
#[test]
fn bad_crc_is_rejected_and_resyncs() {
    let mut bad = bytes(BATTERY_REPLY);
    *bad.last_mut().unwrap() = 0x81;
    let mut stream = bad;
    stream.extend(bytes(FIRMWARE_REPLY));
    let frames = decode_all(&[&stream]);
    assert_eq!(frames.len(), 2);
    assert!(matches!(
        frames[0],
        Err(FrameError::BadCrc {
            kind: 0x4007,
            found: 0x8126,
            ..
        })
    ));
    let firmware = frames[1].as_ref().unwrap();
    assert_eq!(firmware.kind, 0x4042);
    assert_eq!(firmware.payload, b"2.0.9.98");
}

// observed, by others (no Nothing hardware here): replies of a CMF Buds Pro 2 (B172, firmware
// 1.0.1.74), aneesh-pradhan/buddy `tests/test_protocol.cpp` L36-40, commit
// 9a6aec9e9f6b0bd7f8311c94bbb36794d23e22eb (MIT), read 2026-12-05. These buds send the CRC of the
// payload alone; arslanovngc/nada `VERIFIED.md` L31, commit 415eb84, found the same on 154 of 154
// frames of its own capture.
#[test]
fn a_crc_over_the_payload_alone_is_accepted() {
    let cases = [
        (
            "55 20 01 42 40 08 00 00 31 2e 30 2e 31 2e 37 34 d8 35",
            0x4042,
        ),
        ("55 20 01 1e 40 06 00 00 02 01 00 01 01 00 6c 69", 0x401E),
        ("55 20 01 4e 40 02 00 00 01 0a 80 27", 0x404E),
        ("55 20 01 07 40 05 00 00 02 02 64 03 5f 5d 6f", 0x4007),
    ];
    for (wire, kind) in cases {
        let frames = decode_all(&[&bytes(wire)]);
        assert_eq!(frames.len(), 1, "{wire}");
        assert_eq!(frames[0].as_ref().map(|f| f.kind), Ok(kind), "{wire}");
    }
    // An acknowledgement (no payload) and a push without a CRC, joined as captured.
    let frames = decode_all(&[&bytes(
        "55 20 01 0f 70 00 00 00 ff ff 55 00 01 03 e0 03 00 00 01 07 00",
    )]);
    let kinds: Vec<u16> = frames.into_iter().map(|f| f.unwrap().kind).collect();
    assert_eq!(kinds, [0x700F, 0xE003]);
}

#[test]
fn a_crc_that_matches_neither_form_is_rejected() {
    let frames = decode_all(&[&bytes("55 20 01 4e 40 02 00 00 01 0a 80 28")]);
    assert!(matches!(
        frames[0],
        Err(FrameError::BadCrc { kind: 0x404E, .. })
    ));
}

#[test]
fn split_and_joined_chunks() {
    let mut stream = bytes(BATTERY_REPLY);
    stream.extend(bytes(FIRMWARE_REPLY));
    let joined = decode_all(&[&stream]);
    let single: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(decode_all(&single), joined);
    assert_eq!(joined.len(), 2);
    assert!(joined.iter().all(Result::is_ok));
}

#[test]
fn garbage_before_frame_is_skipped() {
    let mut stream = bytes("00 ff 12");
    stream.extend(bytes(BATTERY_REPLY));
    let frames = decode_all(&[&stream]);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].as_ref().unwrap().kind, 0x4007);
}

#[test]
fn oversize_length_is_rejected() {
    // A header announcing a payload of 1500 bytes (0x05dc), then a good frame.
    let mut stream = bytes("55 60 01 01 c0 dc 05 01");
    stream.extend(bytes(FIRMWARE_REPLY));
    let frames = decode_all(&[&stream]);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0], Err(FrameError::TooLong { len: 1510 }));
    assert_eq!(frames[1].as_ref().unwrap().kind, 0x4042);
}

#[test]
fn an_unfinished_frame_waits() {
    let mut decoder = Decoder::new();
    let stream = bytes(BATTERY_REPLY);
    assert_eq!(decoder.push(&stream[..10]).len(), 0);
    assert_eq!(decoder.push(&stream[10..]).len(), 1);
}

// derived-upstream: nothingBudsSocket.js:105 (`this._seq >= 250 ? 1 : this._seq + 1`), c7d169b.
#[test]
fn seq_wraps_at_250() {
    assert_eq!(next_seq(0), 1);
    assert_eq!(next_seq(249), 250);
    assert_eq!(next_seq(250), 1);
    assert_eq!(next_seq(255), 1);
}

#[test]
fn error_text_names_no_payload() {
    assert_eq!(
        FrameError::BadCrc {
            kind: 0x4007,
            expected: 1,
            found: 2
        }
        .to_string(),
        "bad CRC on message 0x4007 (computed 0x0001, frame has 0x0002)"
    );
    assert_eq!(
        FrameError::TooLong { len: 1510 }.to_string(),
        "frame too long (1510 bytes)"
    );
}

proptest! {
    // Round trip: what the encoder builds, the decoder reads back, in any chunking.
    #[test]
    fn encode_decode_round_trip(
        kind in any::<u16>(),
        seq in any::<u8>(),
        payload in proptest::collection::vec(any::<u8>(), 0..=64),
        split in 1usize..16,
    ) {
        let wire = frame_bytes(kind, seq, &payload).unwrap();
        let chunks: Vec<&[u8]> = wire.chunks(split).collect();
        let frames = decode_all(&chunks);
        prop_assert_eq!(
            frames,
            vec![Ok(Frame { control: 0x0160, kind, seq, payload })]
        );
    }

    // The decoder never panics, and keeps at most one frame's worth of bytes.
    #[test]
    fn decoder_never_panics(data in proptest::collection::vec(any::<u8>(), 0..4096)) {
        let mut decoder = Decoder::new();
        for chunk in data.chunks(37) {
            let _ = decoder.push(chunk);
            prop_assert!(decoder.pending.len() < MAX_FRAME_BYTES + 37);
        }
    }
}
