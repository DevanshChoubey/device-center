// The frame layout is shared with Cambridge Audio (`crate::gaia`). The vendor id is a fact from
// BudsLink (https://github.com/maniacx/BudsLink), senhBuds/senhBudsConfig.js (:21-24), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, seen in frames of a real Momentum 4
// (skurtz97/momentum-anc docs/protocol.md, read 2026-12-05).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Sennheiser's GAIA frames, with its vendor id. Requests go out as version 3; answers come as
//! version 3 or 4 and both decode.

pub use crate::gaia::{Decoder, Frame};
pub(super) use crate::gaia::{Piece, parse, take};

/// The vendor id of Sennheiser.
pub const VENDOR: u16 = 0x0495;

/// The bytes of a Sennheiser request; `None` when the payload does not fit. Only the guard calls it.
pub(super) fn assemble(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    crate::gaia::assemble(VENDOR, command, payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: skurtz97/momentum-anc docs/protocol.md L72-L73 (a real Momentum 4) and
    // sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol README.md L241-L243 (a real Momentum
    // True Wireless 4, answering with version 4), read 2026-12-05
    #[test]
    fn captured_frames_round_trip() {
        assert_eq!(
            assemble(0x0603, &[]).unwrap(),
            [0xFF, 3, 0, 0, 0x04, 0x95, 0x06, 0x03]
        );
        assert_eq!(
            assemble(0x1A04, &[1]).unwrap(),
            [0xFF, 3, 0, 1, 0x04, 0x95, 0x1A, 0x04, 1]
        );
        assert_eq!(
            assemble(0x0007, &[3]).unwrap(),
            [0xFF, 3, 0, 1, 0x04, 0x95, 0x00, 0x07, 3]
        );
        let mut bytes = vec![0xFF, 3, 0, 1, 0x04, 0x95, 0x07, 0x03, 0x5A];
        bytes.extend([0xFF, 4, 0, 3, 0x04, 0x95, 0x06, 0x83, 0x50, 0x50, 0x3C]);
        bytes.extend([0xFF, 4, 0, 0, 0x04, 0x95, 0x01, 0x07]);
        let mut d = Decoder::new();
        let got: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(
            got,
            [
                frame(0x0703, &[0x5A]),
                frame(0x0683, &[0x50, 0x50, 0x3C]),
                frame(0x0107, &[]),
            ]
        );
    }
}
