//! The noise pushes of a Headphone (a): type `0x6003`, the known push with bit 15 cleared.

use super::*;

// provenance: observed, by others (no Nothing hardware here): "Captured Headphone (a) mode-change
// notifications (command 0x6003)", bestK1ngArthur/swift-nothing-ear
// `Tests/SwiftNothingEarTests/NothingHeadphoneATests.swift` L6-11, commit
// 24f389136c5771d3df12c00b0b9e566cc13786e5, read 2026-12-20. The CRC covers the payload alone.
#[test]
fn a_mode_changed_on_the_headset_is_read() {
    for (wire, raw) in [
        ("55 20 03 03 60 03 00 00 01 04 00 70 93", 0x04),
        ("55 20 03 03 60 03 00 00 01 05 00 71 03", 0x05),
        ("55 20 03 03 60 03 00 00 01 07 00 70 63", 0x07),
    ] {
        let frames = Decoder::new().push(&bytes(wire));
        let [Ok(frame)] = frames.as_slice() else {
            panic!("{wire}: {frames:?}");
        };
        assert_eq!(decode(frame), Ok(Message::Anc(raw)), "{wire}");
        assert!(kind::is_listed(frame.kind));
    }
}
