//! The Haylou S40.
//!
//! derived-upstream: two projects whose authors each have one. HL Control 5066d36 (GPL-3.0, `haylou_control.py`: the serial
//! port, "confirmed working") and `santiagorelancio/haylou-s40-windows` a2a335e (MIT, `docs/PROTOCOLO-S40.md`: Bluetooth LE,
//! each value written and read back). Where they differ (the number of noise control in a report), what the second one
//! recorded counts.

use dc_core::Part;

use super::frame::Frame;
use super::qcy::attributes;
use super::words::What;
use super::{Ask, Cell, Heard, level};

/// What the high byte of a command is here: the operation.
pub(super) const INFO: u8 = 0x02;
pub(super) const SET: u8 = 0x08;
pub(super) const STATE: u8 = 0x09;
const REPORT: u8 = 0x0E;

const BATTERY: u16 = 0x0202;

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(BATTERY)]
}

pub(super) fn heard(frame: &Frame) -> Vec<Heard> {
    let [operation, number] = frame.command.to_be_bytes();
    if operation != 0 {
        return value(operation, number, &frame.payload)
            .into_iter()
            .collect();
    }
    // Several values in one message: only the headphones' own reports are read so.
    attributes(&frame.payload)
        .into_iter()
        .filter(|_| number == REPORT)
        .filter_map(|(id, bytes)| value(REPORT, id, bytes))
        .collect()
}

fn value(operation: u8, number: u8, bytes: &[u8]) -> Option<Heard> {
    let [byte] = *bytes else { return None };
    let what = match (operation, number) {
        (INFO, 0x02) | (REPORT, 0x05) => {
            return Some(Heard::Battery(Cell {
                part: Part::Single,
                level: level(byte),
                charging: None,
            }));
        }
        (STATE, 0x09) | (REPORT, 0x08) => What::Noise,
        (STATE, 0x0B) => What::GameMode,
        (STATE, 0x11) => What::TwoDevices,
        (STATE, 0x14) => What::WindNoise,
        _ => return None,
    };
    // `FF` is a setting that the headphones do not have.
    (byte != 0xFF).then_some(Heard::Setting(what, byte))
}
