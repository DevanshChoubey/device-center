//! The reports: how one is built, what answers it, and which ones may be sent.

use super::{
    BATTERY, CHARGING, COUNT, DPI, LIFT, ONLINE, PAIRED, PROFILE, RATE, SLEEP, STAGE, SYNC,
    change_of,
};

/// The number of the report.
pub(super) const REPORT: u8 = 6;
/// Its length, with the number.
pub(super) const LENGTH: usize = 16;
/// Where what goes with a command begins, and what an answer says.
const HEAD: usize = 8;
/// The most stages.
pub(super) const STAGES: u8 = 4;
/// The highest number of a profile that is believed.
const PROFILES: u8 = 8;
/// The rates, each with its number.
pub(super) const RATES: [(u16, u8); 4] = [(1000, 1), (2000, 2), (4000, 3), (8000, 4)];
/// The heights: low, medium and high.
pub(super) const HEIGHTS: u8 = 3;
/// The most minutes until it sleeps.
pub(super) const MINUTES: u8 = 15;

/// Whether `command` is about the profile in use.
fn has_profile(command: u16) -> bool {
    !matches!(command, CHARGING | BATTERY | ONLINE | PAIRED | PROFILE)
}

/// The report of `command` with `data`. The profile is left out where the command has none.
pub(super) fn report(command: u16, profile: u8, data: &[u8]) -> Vec<u8> {
    let command_byte = u8::try_from(command).unwrap_or(0);
    let count = u8::try_from(data.len()).unwrap_or(0);
    let profile = if has_profile(command) { profile } else { 0 };
    let mut report = vec![REPORT, command_byte, 0, 0, 1, 0, count, profile];
    report.extend_from_slice(data);
    report.resize(LENGTH, 0);
    report
}

/// What `said` answers to `asked`. `None` for the answer to something else, and for the question itself, which can still lie there. While the mouse
/// sleeps its receiver says only zeros behind the number (`SoraV3Battery` `dd67cfdc`, `protocol.py` 20-25).
pub(super) fn reply<'a>(asked: &[u8], said: &'a [u8]) -> Option<&'a [u8]> {
    let ours = said.len() == LENGTH && said.get(..2) == asked.get(..2) && said != asked;
    said.get(HEAD..).filter(|_| ours)
}

/// Whether `report` answers the question `asked`. For the program that lets nothing else through (`dc-mouse-helper`).
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    command_of(asked).is_some() && reply(asked, report).is_some()
}

/// Whether `data`, of which `count` bytes are used, may go with `command`.
fn may(command: u16, count: u8, data: &[u8]) -> bool {
    let rest = data.iter().skip(count.into()).all(|b| *b == 0);
    let [first, low, high, tenth, ..] = data else {
        return false;
    };
    let stage = *first < STAGES;
    let one = count == 1;
    rest && match command {
        CHARGING | BATTERY | ONLINE | PAIRED | PROFILE | RATE | LIFT | SYNC | SLEEP | STAGE
        | COUNT => count == 0,
        DPI => one && stage,
        c if c == change_of(DPI) => {
            let value = u16::from_le_bytes([*low, *high]);
            count == 4 && stage && *tenth == 0 && (1..=26_000).contains(&value)
        }
        c if c == change_of(STAGE) => one && stage,
        c if c == change_of(RATE) => one && RATES.iter().any(|r| r.1 == *first),
        c if c == change_of(LIFT) => one && *first < HEIGHTS,
        c if c == change_of(SYNC) => one && *first <= 1,
        c if c == change_of(SLEEP) => one && (1..=MINUTES).contains(first),
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [REPORT, command, 0, 0, 1, 0, count, profile, data @ ..] = bytes else {
        return None;
    };
    let command = u16::from(*command);
    let right = if has_profile(command) {
        (1..=PROFILES).contains(profile)
    } else {
        *profile == 0
    };
    let ours = bytes.len() == LENGTH && right && may(command, *count, data);
    ours.then_some(command)
}

/// The profile in an answer to [`PROFILE`].
pub(super) fn profile(said: &[u8]) -> Option<u8> {
    said.first().copied().filter(|p| (1..=PROFILES).contains(p))
}
