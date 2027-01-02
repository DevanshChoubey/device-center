//! Skullcandy's Rail and Rail ANC: Airoha's RACE messages on Airoha's chips, as JBL's.
//!
//! derived-upstream: PairFree 67877f47, `docs/skullcandy/PROTOCOL.md` sections 9, 14 and 16, which read the Skullcandy app 5.0.6 and
//! its SDK (`device/config/c.java`, configurations `T70` and `T80_PLUS`; `api/audio/data/anc/requestProvider/c.java` and
//! `transparency/requestProvider/c.java`). Tried on no real one by us or, that anybody says, by them.

use super::frame::Frame;
use super::models::Model;
use super::{Ask, Heard, jbl};

const LEADER: u16 = 0x0CD4;
const BATTERY: u16 = 0x0CD6;
const CASE: u16 = 0x000B;

/// Which earbud leads, the battery of that one, and the case's. The other earbud's battery comes only when the app has asked to be
/// told of changes, which is not sent here.
pub(super) fn opening() -> Vec<Ask> {
    vec![
        Ask::read(LEADER),
        Ask {
            command: BATTERY,
            payload: vec![0],
        },
        Ask::read(CASE),
    ]
}

/// Noise control is closed: the reading writes filter 4 for the outside sound and reads 9 to 11 as it, and on these chips 4 is
/// a noise cancelling filter, so neither can be trusted. Only the battery of the earbud that was asked about is taken.
pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    if frame.command == BATTERY && !matches!(frame.payload.as_slice(), [_, 0, ..]) {
        return Vec::new();
    }
    jbl::heard(model, frame)
}
