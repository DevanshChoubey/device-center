// Facts (vendor ids, frame versions) from the projects named in `docs/vivo-id-audit.md`; the frame
// layout is shared with Cambridge Audio and Sennheiser (`crate::gaia`).

//! vivo's GAIA frames. Two vendor ids are used: the generic one for the greeting only, and vivo's.
//! The frame version matters: earbuds ignore a request with the wrong one, without an error.

pub use crate::gaia::{Decoder, Frame};
pub(super) use crate::gaia::{Piece, parse, take};

/// vivo's vendor id.
pub const VENDOR: u16 = 0x001B;
/// The vendor id of the greeting.
pub const GREETING_VENDOR: u16 = 0x000A;

/// The bytes of a request; `None` when the payload does not fit. Only the guard calls it.
pub(super) fn assemble(version: u8, vendor: u16, command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    crate::gaia::assemble_version(version, vendor, command, payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: derived-doc: silverpoetry/HyperEars docs/vivo-tws-air3-pro-protocol.md L19-L21 at
    // 4b5ab1a (frames of a real vivo TWS Air3 Pro), read 2026-12-21
    #[test]
    fn captured_frames_round_trip() {
        assert_eq!(
            assemble(4, GREETING_VENDOR, 0x0300, &[]).unwrap(),
            [0xFF, 4, 0, 0, 0, 0x0A, 3, 0]
        );
        assert_eq!(
            assemble(3, VENDOR, 0x0230, &[]).unwrap(),
            [0xFF, 3, 0, 0, 0, 0x1B, 2, 0x30]
        );
        let mut bytes = vec![0xFF, 3, 0, 4, 0, 0x0A, 0x83, 0, 0, 3, 3, 1];
        bytes.extend([0xFF, 3, 0, 5, 0, 0x1B, 0x82, 7, 0, 0x53, 0x52, 0x5F, 0]);
        let mut d = Decoder::new();
        let got: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(
            got,
            [
                Frame {
                    vendor: GREETING_VENDOR,
                    command: 0x8300,
                    payload: vec![0, 3, 3, 1]
                },
                Frame {
                    vendor: VENDOR,
                    command: 0x8207,
                    payload: vec![0, 0x53, 0x52, 0x5F, 0]
                },
            ]
        );
    }
}
