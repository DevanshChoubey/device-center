//! TOZO's products on Airoha's own SDK: the chip's RACE messages over its serial service, as JBL's.
//!
//! derived-upstream: PairFree 67877f47, `docs/tozo/PROTOCOL.md` section 10.1 (TOZO 5.5.2: `AirohaBlemanager`,
//! `HeadsetAirohaControl.getAnc` and `setAncSetting`, `libmmi1562`). Tried on no real one by us or, that anybody says, by them.

use super::frame::Frame;
use super::models::Model;
use super::{Ask, Heard, jbl};

const LEADER: u16 = 0x0CD4;
const BATTERY: u16 = 0x0CD6;

/// Which earbud leads, and the battery of that one. The other's is reached through a command that passes others on, which is
/// not sent.
pub(super) fn opening() -> Vec<Ask> {
    vec![
        Ask::read(LEADER),
        Ask {
            command: BATTERY,
            payload: vec![0],
        },
    ]
}

/// Noise control is closed (see `tozo_airoha_tests.rs`). Only the battery of the earbud that was asked about is taken.
pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    if frame.command == BATTERY && !matches!(frame.payload.as_slice(), [_, 0, ..]) {
        return Vec::new();
    }
    jbl::heard(model, frame)
}
