//! Shokz: the app's own frame, `A5 5A`, a length, a CRC and fields of four bytes each.
//!
//! derived-upstream: PairFree 67877f47, `docs/shokz/PROTOCOL.md` and `data/shokz/research/FINDINGS.md` (sections 1, 3 and 5), which
//! read the Shokz app 6.3.0 (`CommonDeviceSppCmdUtil`, `CommonDeviceDataUtilNew` and the screens). Gadgetbridge
//! (`service/devices/shokz`, a96c488) asks the batteries the same way and reads one level as `(raw + 1) * 10`, raw 0 to 9, which the
//! app does too. Tried on no real one by us or, that anybody says, by them.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::What;
use super::{Ask, Cell, Heard, level};

/// A question for what a command has: the id. A change is the id with this bit; what the earbuds send of their own has bit 15.
pub(super) const CHANGE: u16 = 0x4000;
pub(super) const REPORTED: u16 = 0x8000;

const BATTERY: u16 = 0x03;
const FIRMWARE: u16 = 0x02;
const CASE: u16 = 0x0B;
/// What the earbuds send of their own when a battery changes.
const BATTERY_REPORT: u16 = REPORTED | 3;
const CASE_REPORT: u16 = REPORTED | 7;

/// Whose reply has its value at the first byte: the switches of the `OpenMeet`. Every other has a status of 0 before it.
const NO_STATUS: [u16; 3] = [0x13, 0x14, 0x15];

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(FIRMWARE), Ask::read(BATTERY)]
}

/// The case, where the earbuds have one whose level the app reads as a percentage.
pub(super) fn batteries(model: &Model) -> Vec<Ask> {
    match model.body {
        Body::Earbuds => vec![Ask::read(CASE)],
        Body::Headphones | Body::EarbudsOnly | Body::OneLevel => Vec::new(),
    }
}

/// A level as it is sent: 1 to 9 are 20 to 100. 0 is not known: the app's formula makes it 10, but the same project's session
/// takes 1 and above alone, and an unknown level is never shown as one.
fn step(raw: u8) -> Option<u8> {
    (1..=9)
        .contains(&raw)
        .then(|| raw.saturating_add(1).saturating_mul(10))
}

fn cell(part: Part, raw: u8) -> Heard {
    Heard::Battery(Cell {
        part,
        level: step(raw),
        charging: None,
    })
}

/// The levels of the earbuds, or of the one battery of a neckband or headset (the first).
fn buds(model: &Model, left: u8, right: u8) -> Vec<Heard> {
    match model.body {
        Body::Earbuds | Body::EarbudsOnly => vec![cell(Part::Left, left), cell(Part::Right, right)],
        Body::Headphones | Body::OneLevel => vec![cell(Part::Single, left)],
    }
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    match (frame.command, body) {
        (BATTERY, [0, left, right, ..]) | (BATTERY_REPORT, [left, right, ..]) => {
            buds(model, *left, *right)
        }
        // A neckband may send one level alone.
        (BATTERY, [0, one]) => buds(model, *one, *one)
            .into_iter()
            .filter(|_| matches!(model.body, Body::Headphones | Body::OneLevel))
            .collect(),
        // The case tells a percentage.
        (CASE, [0, percent, ..]) | (CASE_REPORT, [percent, ..]) => vec![Heard::Battery(Cell {
            part: Part::Case,
            level: level(*percent),
            charging: None,
        })],
        (FIRMWARE, [0, text @ ..]) => super::text(text)
            .map(|version| Heard::Firmware {
                code: None,
                version,
            })
            .into_iter()
            .collect(),
        _ => setting(model, frame),
    }
}

fn setting(model: &Model, frame: &Frame) -> Vec<Heard> {
    let value = if NO_STATUS.contains(&frame.command) {
        frame.payload.first()
    } else {
        match frame.payload.as_slice() {
            [0, value, ..] => Some(value),
            _ => None,
        }
    };
    let Some(value) = value else {
        return Vec::new();
    };
    model
        .offers()
        .filter(|o| {
            super::commands::of(model.protocol, o.what).is_some_and(|c| c.read == frame.command)
        })
        .map(|o| Heard::Setting(o.what, *value))
        .collect()
}

/// A change carries its value and three bytes of 0.
pub(super) fn change(_what: What, byte: u8) -> Vec<u8> {
    vec![byte, 0, 0, 0]
}
