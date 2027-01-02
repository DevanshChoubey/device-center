//! The reports: how one is built, what answers it, and which ones may be sent.

use super::buttons;
use super::talk::Reply;
use super::{
    BOOSTER, BUTTONS, FIELD, LENGTH, LIGHT, MOUSE, PAIRS, POWER, PROFILE, RECEIVER, SAVE, SENSOR,
    SET_BUTTON, SET_LIGHT, SET_POWER, SET_PROFILE,
};

/// What a mouse says that sleeps, is out of reach, or does not take this.
const REFUSED: [u8; 2] = [0xFF, 0xAA];
/// The first byte of a change of the sensor, and the second.
const SENSOR_CHANGE: [u8; 2] = [0x51, 0x31];
/// What stands for the whole sleep time, never.
pub(super) const NEVER: u8 = 0xFF;
/// The highest resolution of any of these mice, 42000, in steps of 50 counted from 0.
const MOST_DPI: u16 = 839;
/// The brightest a light can be.
const MOST_LIGHT: u8 = 100;
/// The number of all zones together.
pub(super) const EVERY_ZONE: u8 = 3;
/// What a light does when it is off.
pub(super) const DARK: u8 = 0xF0;

/// The two bytes that go out for `command`.
fn start(command: u16) -> Vec<u8> {
    match command.checked_sub(FIELD) {
        Some(field @ 0..=0xFF) => vec![SENSOR_CHANGE[0], SENSOR_CHANGE[1], field.to_le_bytes()[0]],
        _ => command.to_be_bytes().to_vec(),
    }
}

/// The report of `command` with `rest` behind it, for an interface whose reports to the mouse have the number `number`.
#[must_use]
pub(super) fn report(number: u8, command: u16, rest: &[u8]) -> Vec<u8> {
    let number = if command == PAIRS { RECEIVER } else { number };
    let mut report = vec![number];
    report.extend(start(command));
    report.extend_from_slice(rest);
    report.resize(whole(number), 0);
    report
}

/// How long a report with this number is, with it.
fn whole(number: u8) -> usize {
    if number == 0 {
        LENGTH.saturating_add(1)
    } else {
        LENGTH
    }
}

/// The report without its number, when it has one of ours and the right length.
fn body(report: &[u8]) -> Option<(u8, &[u8])> {
    let (number, body) = report.split_first()?;
    let known = [0, RECEIVER, MOUSE].contains(number) && report.len() == whole(*number);
    known.then_some((*number, body))
}

/// The command of a report without its number, and what follows it.
fn split(body: &[u8]) -> Option<(u16, &[u8])> {
    let (first, rest) = body.split_first_chunk::<2>()?;
    if *first == SENSOR_CHANGE {
        let (field, rest) = rest.split_first()?;
        return Some((FIELD.checked_add(u16::from(*field))?, rest));
    }
    let command = u16::from_be_bytes(*first);
    // The numbers of the fields are ours: no report begins with them.
    (command >> 8 != FIELD >> 8).then_some((command, rest))
}

/// What `report` is to `asked`, both with their number. An answer repeats the command and what selects a part of it. A mouse also says
/// things by itself, such as `12 00 09` when its profile changes, and a receiver can repeat an older answer. `any_zone`: this mouse says
/// zone 0 whichever light it was asked for.
pub(super) fn reply(asked: &[u8], report: &[u8], any_zone: bool) -> Reply {
    let (Some((number, question)), Some((from, said))) = (body(asked), body(report)) else {
        return Reply::Other;
    };
    if number != from {
        return Reply::Other;
    }
    if said.starts_with(&REFUSED) {
        return Reply::Refused;
    }
    // What the receiver carries begins with how many it is.
    let long = if number == RECEIVER { 2 } else { 3 };
    let same = said.get(..long) == question.get(..long);
    let zone = any_zone && question.starts_with(&LIGHT.to_be_bytes());
    if !(same || zone && said.get(..3) == Some(&[0x12, 0x03, 0])) {
        return Reply::Other;
    }
    // One mouse puts the refusal behind the question (`SHD-ISAC/rog-harpe-mac` `b089491e`, `tests/test_protocol.c` 57).
    if said.get(4..6) == Some(&REFUSED[..]) {
        return Reply::Refused;
    }
    Reply::Value(said.to_vec())
}

/// Whether `report` answers `asked`, both with their number; also when it says that the mouse sleeps. For the helper program: none of the
/// mice behind the Omni receiver says another zone than it was asked for.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    reply(asked, report, false) != Reply::Other
}

/// Whether `rest`, without the zeros at its end, may follow `command`.
fn may(command: u16, rest: &[u8]) -> bool {
    let zero = |from: usize| rest.iter().skip(from).all(|b| *b == 0);
    match (command, rest) {
        // Of the buttons, the one group that every mouse with these has.
        (PROFILE | POWER | PAIRS | SAVE | BUTTONS, _) => zero(0),
        // One button, never the left or the right one, to what a source says or the mouse had.
        (SET_BUTTON, [0, 0, source, 1, code, kind, ..]) => {
            buttons::writable_source(*source) && buttons::may_do(*code, *kind) && zero(6)
        }
        (SENSOR, [part, ..]) => matches!(part, 0 | 2 | 3) && zero(1),
        (LIGHT, [zone, ..]) => *zone < EVERY_ZONE && zero(1),
        (BOOSTER, [2, ..]) => zero(1),
        (SET_PROFILE, [profile, ..]) => *profile < 5 && zero(1),
        (
            SET_LIGHT,
            [
                zone,
                0,
                effect,
                brightness,
                _,
                _,
                _,
                direction,
                colours,
                _,
                ..,
            ],
        ) => {
            *zone <= EVERY_ZONE
                && matches!(*effect, 0..=4 | DARK)
                && *brightness <= MOST_LIGHT
                && *direction <= 1
                && *colours <= 1
                && zero(10)
        }
        (SET_POWER, [0, 0, sleep, 0, warning, kind, full, ..]) => {
            matches!(*sleep, 0..=4 | NEVER)
                && *warning <= 100
                && *kind <= 1
                && *full <= 1
                && zero(7)
        }
        (_, _) => command
            .checked_sub(FIELD)
            .is_some_and(|field| may_set(field, rest)),
    }
}

/// The same for a field of the sensor.
fn may_set(field: u16, rest: &[u8]) -> bool {
    let [0, low, high, colour @ ..] = rest else {
        return false;
    };
    let one = |fits: bool| fits && *high == 0 && colour.iter().all(|b| *b == 0);
    match field {
        0..=3 => {
            u16::from_le_bytes([*low, *high]) <= MOST_DPI && colour.iter().skip(3).all(|b| *b == 0)
        }
        4 => one(*low <= 6),
        5 => one(*low <= 7),
        6 => one(*low <= 1),
        9 => one((1..=4).contains(low)),
        10 => one((2..=4).contains(low)),
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly a report we build: to the receiver itself only the question what it carries, and to a
/// mouse everything else.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let (number, body) = body(bytes)?;
    let (command, rest) = split(body)?;
    let right = match command {
        PAIRS => number == RECEIVER,
        // Only a receiver that carries more than one device has it.
        BOOSTER => number == MOUSE,
        _ => number != RECEIVER,
    };
    (right && may(command, rest)).then_some(command)
}
