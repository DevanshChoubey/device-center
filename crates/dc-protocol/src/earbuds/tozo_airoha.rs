//! TOZO's products on Airoha's own SDK: the chip's RACE messages over its serial service, as JBL's.
//!
//! derived-upstream: PairFree 67877f47, `docs/tozo/PROTOCOL.md` section 10.1 (TOZO 5.5.2: `AirohaBlemanager`,
//! `HeadsetAirohaControl.getAnc` and `setAncSetting`, `libmmi1562`). Tried on no real one by us or, that anybody says, by them.

use super::frame::Frame;
use super::models::Model;
use super::words::What;
use super::{Ask, Heard, Protocol, jbl};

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

/// The state is the raw filter: 0 off, 1 to 3 noise cancelling, 9 the outside sound. Ours: 0, 1 and 2.
pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    if frame.command == jbl::NOISE {
        let state = match frame.payload.as_slice() {
            [5, 0, 0, 0, ..] => 0,
            [5, 0, 0, 1..=3, ..] => 1,
            [5, 0, 0, 9, ..] => 2,
            [5, 0, 0, ..] => return Vec::new(),
            [5, 0, _, ..] => return vec![Heard::Refused],
            _ => return Vec::new(),
        };
        return vec![Heard::Setting(What::Noise, state)];
    }
    jbl::heard(model, frame)
}

/// The app's forms: noise cancelling is filter 1, the outside sound filter 9 of kind 4. The app then writes a gain, which is
/// 0 for both; that second message is not sent, so a gain set in TOZO's own pattern stays.
pub(super) fn change(byte: u8) -> Vec<u8> {
    match byte {
        1 => vec![0, 0x0A, 1, 0, 1],
        2 => vec![0, 0x0A, 9, 4, 1],
        _ => vec![0, 0x0B, 1],
    }
}

/// Whether a change has a length that the app sends.
pub(super) fn fits(what: What, payload: &[u8]) -> bool {
    jbl::fits(Protocol::JblAb1562, what, payload)
}
