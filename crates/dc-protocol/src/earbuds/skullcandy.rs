//! Skullcandy's Rail and Rail ANC: Airoha's RACE messages on Airoha's chips, as JBL's.
//!
//! derived-upstream: PairFree 67877f47, `docs/skullcandy/PROTOCOL.md` sections 9, 14 and 16, which read the Skullcandy app 5.0.6 and
//! its SDK (`device/config/c.java`, configurations `T70` and `T80_PLUS`; `api/audio/data/anc/requestProvider/c.java` and
//! `transparency/requestProvider/c.java`). Tried on no real one by us or, that anybody says, by them.

use super::frame::Frame;
use super::models::Model;
use super::words::What;
use super::{Ask, Heard, Protocol, jbl};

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

/// The state is one byte: 1 to 4 noise cancelling, 9 to 11 the outside sound, anything else off. Ours: 1, 2 and 0.
pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    if frame.command == jbl::NOISE {
        return match frame.payload.as_slice() {
            [5, 0, 0, filter, ..] => vec![Heard::Setting(What::Noise, state(*filter))],
            [5, 0, _, ..] => vec![Heard::Refused],
            _ => Vec::new(),
        };
    }
    jbl::heard(model, frame)
}

const fn state(filter: u8) -> u8 {
    match filter {
        1..=4 => 1,
        9..=11 => 2,
        _ => 0,
    }
}

/// The forms of the AB1562: noise cancelling is filter 3 of kind 0, the outside sound filter 4 of kind 4.
pub(super) fn change(byte: u8) -> Vec<u8> {
    match byte {
        1 => vec![0, 0x0A, 3, 0, 1],
        2 => vec![0, 0x0A, 4, 4, 1],
        _ => vec![0, 0x0B, 1],
    }
}

/// Whether a change has a length that the app sends.
pub(super) fn fits(what: What, payload: &[u8]) -> bool {
    jbl::fits(Protocol::JblAb1562, what, payload)
}
