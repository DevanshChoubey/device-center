//! Replies that announce a CRC and carry none, as the ear (1) sends them.

use super::*;

// provenance: observed, by others (no Nothing hardware here): the replies of a Nothing ear (1)
// (B181, firmware 0.6700.1.88), back to back in one read; Shaykhy/NothingBar `Tests/main.swift`
// L27-34 and `PROTOCOL.md` ("Replies have no CRC"), commit
// 3dada21c6ec194cb1e4b375641c3e82f3fe04b88, read 2026-12-21. A second client run on an ear (1)
// says the same: iamsaqibs/EarPanel `Link.cs` L74, commit 5577f558cbc6850a0a4223566ebe4603e5ae57a2
// ("frequently omits the checksum despite the flag"); the two share no code.
const REPLIES: [(&str, u16, &str); 6] = [
    (
        "55 60 01 07 40 05 00 01 02 02 5a 03 5a",
        0x4007,
        "02 02 5a 03 5a",
    ),
    ("55 60 01 1e 40 03 00 02 01 05 00", 0x401E, "01 05 00"),
    ("55 60 01 1f 40 01 00 03 00", 0x401F, "00"),
    ("55 60 01 41 40 01 00 05 01", 0x4041, "01"),
    (
        "55 60 01 42 40 0b 00 06 30 2e 36 37 30 30 2e 31 2e 38 38",
        0x4042,
        "30 2e 36 37 30 30 2e 31 2e 38 38",
    ),
    // a push: it announces no CRC and has none
    (
        "55 00 01 01 e0 05 00 00 02 02 5a 03 5a",
        0xE001,
        "02 02 5a 03 5a",
    ),
];

fn expected() -> Vec<(u16, Vec<u8>)> {
    REPLIES
        .iter()
        .map(|(_, kind, payload)| (*kind, bytes(payload)))
        .collect()
}

fn read(frames: Vec<Result<Frame, FrameError>>) -> Vec<(u16, Vec<u8>)> {
    frames
        .into_iter()
        .map(|f| f.map(|f| (f.kind, f.payload)).expect("a frame"))
        .collect()
}

#[test]
fn replies_joined_in_one_read() {
    let stream: Vec<u8> = REPLIES.iter().flat_map(|(wire, ..)| bytes(wire)).collect();
    assert_eq!(read(decode_all(&[&stream])), expected());
    // the same bytes one at a time
    let single: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(read(decode_all(&single)), expected());
}

#[test]
fn a_reply_alone_is_taken_once_the_crc_did_not_come() {
    for (wire, kind, payload) in &REPLIES[..5] {
        let mut decoder = Decoder::new();
        assert_eq!(decoder.push(&bytes(wire)), vec![], "{wire}");
        assert!(decoder.lacks_only_crc(), "{wire}");
        let frame = decoder.take_without_crc().expect("a frame");
        assert_eq!((frame.kind, frame.payload), (*kind, bytes(payload)));
        assert!(!decoder.lacks_only_crc());
        assert_eq!(decoder.take_without_crc(), None);
    }
}

// A frame cut anywhere else is not whole, and one whose CRC is wrong is still rejected.
#[test]
fn only_a_whole_payload_counts() {
    let whole = bytes(BATTERY_REPLY);
    for cut in 0..whole.len() {
        let mut decoder = Decoder::new();
        assert_eq!(decoder.push(&whole[..cut]), vec![]);
        assert_eq!(decoder.lacks_only_crc(), cut == whole.len() - 2, "{cut}");
    }
    let frames = decode_all(&[&bytes("55 60 01 1f 40 01 00 03 00 12 34")]);
    assert!(matches!(
        frames[0],
        Err(FrameError::BadCrc { kind: 0x401F, .. })
    ));
}
