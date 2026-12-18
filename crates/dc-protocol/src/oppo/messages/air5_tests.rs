//! Tests of the noise control pushes of the OPPO Enco Air5 (`06D810`). Every expected value is
//! typed out from the private notes (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::*;
use crate::oppo::models::{NoiseMode, model_by_product_id};

fn push(payload: &[u8]) -> Result<Message, MessageError> {
    decode(&Frame {
        command: 0x0204,
        seq: 0,
        payload: payload.to_vec(),
    })
}

// derived-private: PN-OPPO-426 (owner-tested, firmware `116.116.101`): after Smart the buds push
// `03 01 01 80`, and the mask of a mode is the byte it was set with: Off `01`, Transparency `04`.
#[test]
fn air5_pushes_read_as_the_mode_that_was_set() {
    let air5 = model_by_product_id(0x06_D810).unwrap();
    let mode_of = |payload: &[u8]| match push(payload) {
        Ok(Message::NoiseControl { event }) => air5.mode_of_event(&event),
        other => panic!("not a noise control push: {other:?}"),
    };
    assert_eq!(mode_of(&[0x03, 0x01, 0x01, 0x01]), Some(NoiseMode::Off));
    assert_eq!(
        mode_of(&[0x03, 0x01, 0x01, 0x04]),
        Some(NoiseMode::Transparency)
    );
    assert!(matches!(
        mode_of(&[0x03, 0x01, 0x01, 0x80]),
        Some(NoiseMode::NoiseCancelling { .. })
    ));
}

// derived-private: PN-OPPO-426: after Smart the buds also push `03 04 01 <mask>` (`20` came with
// HeyMelody's "Auto: Moderate"): the strength Smart chose, not the mode. It is skipped, never read
// as the mode (docs/oppo-id-audit.md).
#[test]
fn air5_strength_push_is_not_the_mode() {
    assert_eq!(
        push(&[0x03, 0x04, 0x01, 0x20]),
        Ok(Message::Unknown {
            command: 0x0204,
            len: 4
        })
    );
}
