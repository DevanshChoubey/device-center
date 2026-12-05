// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`_buildFrame` :65-72, `processData` :100-141) and cambridgeBuds/cambridgeBudsConfig.js (:8-21),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Cambridge Audio's GAIA frames (`crate::gaia`), with its vendor id.

pub use crate::gaia::{Decoder, Frame};
pub(super) use crate::gaia::{Piece, parse, take};

/// The vendor id of Cambridge Audio.
pub const VENDOR: u16 = 0x0B9E;

/// The bytes of a Cambridge Audio request; `None` when the payload does not fit. Only the guard
/// calls it.
pub(super) fn assemble(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    crate::gaia::assemble(VENDOR, command, payload)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn frame(command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: Sa1-t/a100-anc-widget docs/battery-protocol.md, the frame a real A100 sent
    // (https://github.com/Sa1-t/a100-anc-widget/blob/9583b5184c901557521b30cc452ec4bd497cbd60/docs/battery-protocol.md#L48),
    // read 2026-12-05
    const BATTERY: [u8; 17] = [
        0xFF, 3, 0, 9, 0x0B, 0x9E, 1, 3, 1, 0, 0, 0, 0x62, 0x64, 0x4E, 0, 0,
    ];

    #[test]
    fn a_captured_frame_decodes_however_it_is_split() {
        let expected = vec![frame(0x0103, &[1, 0, 0, 0, 98, 100, 78, 0, 0])];
        assert_eq!(Decoder::new().push(&BATTERY), expected);
        let mut d = Decoder::new();
        let got: Vec<Frame> = BATTERY.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(got, expected);
    }

    // derived-upstream: cambridgeBudsSocket.js processData :100-141, c7d169b (both flags; bytes
    // before the start byte are dropped)
    #[test]
    fn flags_move_the_payload_and_junk_is_dropped() {
        let mut d = Decoder::new();
        let mut bytes = vec![0x00, 0x12];
        bytes.extend([0xFF, 4, 2, 0, 1, 0x0B, 0x9E, 3, 9, 1]);
        // a checksum: dropped whole, and the next frame still decodes
        bytes.extend([0xFF, 4, 1, 1, 0x0B, 0x9E, 3, 9, 0, 0x5A]);
        bytes.extend([0xFF, 3, 0, 1, 0x0B, 0x9E, 1, 0x0E, 2]);
        assert_eq!(d.push(&bytes), [frame(0x0309, &[1]), frame(0x010E, &[2])]);
    }

    proptest! {
        #[test]
        fn what_is_assembled_decodes(command in any::<u16>(), payload in proptest::collection::vec(any::<u8>(), 0..=255)) {
            let raw = assemble(command, &payload).unwrap();
            prop_assert_eq!(Decoder::new().push(&raw), vec![frame(command, &payload)]);
        }

        #[test]
        fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..4096), split in 1usize..64) {
            let mut d = Decoder::new();
            for chunk in bytes.chunks(split) {
                let _ = d.push(chunk);
            }
        }
    }
}
