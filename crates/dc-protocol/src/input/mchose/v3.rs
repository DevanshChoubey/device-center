//! The V3 family: report 0x4D with a checksum. Only the information with the battery is asked for.
//!
//! derived-upstream: alexfrih/mchose-linux `9d6ee203` `src/v3.rs`, OpenMouse-Project/mouse-protocol `da38edb5`
//! `src/mchose/v3.ts`; both say reads were tried on an A7 V3 Ultra+ by its receiver.

use std::time::Duration;

/// The number of the report.
pub const NUMBER: u8 = 0x4D;
/// The reports the interface must take.
pub const REPORTS: &[(u8, usize)] = &[(NUMBER, LENGTH)];
/// The length of a report without its number.
pub const LENGTH: usize = 63;
/// An answer can take about a second.
pub const LIMIT: Duration = Duration::from_millis(1500);

/// Reading what the device is and how full its battery is.
pub const INFO: u16 = 0x0900;

const VERSION: u8 = 0x01;
const CHECKED: u8 = 0x01;
/// Version, flags, length, command, business code and sequence.
const HEADER: usize = 7;

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |a, b| a ^ b)
}

/// The question for [`INFO`].
#[must_use]
pub fn question() -> Vec<u8> {
    let [low, high] = INFO.to_le_bytes();
    let head = [VERSION, CHECKED, 0, low, high, 0, 0];
    let mut report = vec![NUMBER];
    report.extend(head);
    report.push(xor(head.get(1..).unwrap_or_default()));
    report.resize(LENGTH.saturating_add(1), 0);
    report
}

/// What the information says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    /// Whether the mouse is on the air. A receiver answers for one that is not.
    pub linked: bool,
    /// In percent; `None` when it says none.
    pub percent: Option<u8>,
    /// Whether it charges.
    pub charging: Option<bool>,
}

/// Reads an answer to [`question`]; `None` for another report, a rejection or a wrong checksum.
#[must_use]
pub fn power(report: &[u8]) -> Option<Power> {
    let [NUMBER, body @ ..] = report else {
        return None;
    };
    let length = usize::from(*body.get(2)?);
    let end = HEADER.checked_add(length)?;
    let command = u16::from_le_bytes([*body.get(3)?, *body.get(4)?]);
    let checked = body.get(1)? & CHECKED != 0;
    if command != INFO || checked && *body.get(end)? != xor(body.get(1..end)?) {
        return None;
    }
    let data = body.get(HEADER..end)?;
    let [v0, v1, _, _, _, _, _, _, _, _, status, charge, level, _, ..] = data else {
        return None;
    };
    if !super::VENDORS.contains(&u16::from_le_bytes([*v0, *v1])) {
        return None;
    }
    Some(Power {
        linked: *status != 0,
        percent: (1..=100).contains(level).then_some(*level),
        charging: Some(*charge != 0),
    })
}

/// The command of `bytes`, when it is exactly the report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    (bytes == question()).then_some(INFO)
}
