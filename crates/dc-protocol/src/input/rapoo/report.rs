//! The reports: how one is built, and which ones may be sent.

use super::buttons;
use super::models::Line;
use super::{BATTERY, DPI_X, DPI_Y, INFO, RATE, READ, READ_PROFILE, SENSOR, STAGE, TIMES, WRITE};
use crate::input::Plug;

/// The number of the reports of the `nRF54` mice, and their length with it.
pub(super) const NORDIC: (u8, usize) = (6, 33);
/// The same of all others.
pub(super) const OTHER: (u8, usize) = (0xBA, 32);
/// The link of what goes through a receiver.
const THROUGH_AIR: u8 = 0xA5;
/// That of what goes through the cable.
const BY_CABLE: u8 = 0xFF;
/// The command that reads the memory.
const READS: u8 = 0xA4;
/// The one that writes it.
const WRITES: u8 = 0xA5;
/// Where the first profile begins, how long each is, and how many there are.
const PROFILES: u32 = 0x600;
const PROFILE: u32 = 0x400;
/// See [`PROFILES`].
pub(super) const MOST_PROFILES: u8 = 8;
/// Where it says which profile is used.
const IN_USE: u32 = 0x10C;

/// The stages of a mouse.
pub(super) const STAGES: usize = 7;
/// The lowest and the highest resolution of any of these mice.
pub(super) const LOWEST: u16 = 50;
/// See [`LOWEST`].
const HIGHEST: u16 = 60_000;
/// The numbers for 125, 250, 500, 1000, 2000, 4000 and 8000 times a second.
pub(super) const RATES: [(u16, u8); 7] = [
    (125, 0x08),
    (250, 0x04),
    (500, 0x02),
    (1000, 0x01),
    (2000, 0x84),
    (4000, 0x82),
    (8000, 0x81),
];
/// The heights: from 1, in steps of a tenth of a millimetre.
pub(super) const HEIGHTS: u8 = 11;
/// The minutes until it sleeps.
pub(super) const MINUTES: std::ops::RangeInclusive<u8> = 2..=120;

/// What is read of a profile, in this order: the place, and how many bytes.
pub(super) const PARTS: [(u16, u8); 6] = [
    (RATE, 4),
    (SENSOR, 4),
    (DPI_X, 16),
    (STAGE, 4),
    (TIMES, 4),
    (DPI_Y, 16),
];

/// Where the button with the number `button` is, from the start of a profile.
pub(super) fn button_place(button: u8) -> u16 {
    u16::from(button).saturating_mul(4)
}

/// The number of the button at `place`.
fn button_at(place: u16) -> Option<u8> {
    let button = u8::try_from(place / 4).ok()?;
    (place.is_multiple_of(4) && button < 15).then_some(button)
}

/// Where `place` of `profile` is.
fn address(profile: u8, place: u16) -> u32 {
    let start = PROFILE.saturating_mul(u32::from(profile));
    PROFILES
        .saturating_add(start)
        .saturating_add(u32::from(place))
}

/// The report of `command` in `profile`, with `data` to write.
pub(super) fn report(line: Line, plug: Plug, command: u16, profile: u8, data: &[u8]) -> Vec<u8> {
    let (number, length) = line.report();
    let way = if plug == Plug::Cable {
        BY_CABLE
    } else {
        THROUGH_AIR
    };
    let mut report = vec![number, way];
    let place = command & 0xFFF;
    match command & 0xF000 {
        _ if command == READ_PROFILE => {
            report.extend([READS, 4]);
            report.extend(IN_USE.to_le_bytes());
        }
        READ => {
            let part = PARTS.iter().find(|p| p.0 == place);
            let button = button_at(place).filter(|b| buttons::readable(*b));
            let length = part.map_or(button.map_or(0, |_| 4), |p| p.1);
            report.extend([READS, length]);
            report.extend(address(profile, place).to_le_bytes());
        }
        WRITE => {
            report.extend([WRITES, u8::try_from(data.len()).unwrap_or(0)]);
            report.extend(address(profile, place).to_le_bytes());
            report.extend_from_slice(data);
        }
        _ => report.push(command.to_le_bytes()[0]),
    }
    report.resize(length, 0);
    report
}

/// The place of stage `at` in [`DPI_X`] or [`DPI_Y`], for a mouse that takes one stage alone.
pub(super) fn stage_place(list: u16, at: usize) -> u16 {
    let at = u16::try_from(at).unwrap_or(0);
    list.saturating_add(at.saturating_mul(2))
}

/// Whether `rest`, everything behind the command, is zeros.
fn empty(rest: &[u8]) -> bool {
    rest.iter().all(|b| *b == 0)
}

/// The profile and the place at an address, when it is in a profile.
fn split(address: u32) -> Option<(u8, u16)> {
    let from = address.checked_sub(PROFILES)?;
    let profile = u8::try_from(from / PROFILE).ok()?;
    let place = u16::try_from(from % PROFILE).ok()?;
    (profile < MOST_PROFILES).then_some((profile, place))
}

/// The command that `data` at `place` is, when a mouse of ours takes it. `alone`: it takes one stage by itself, and not all of them.
fn writes(place: u16, data: &[u8], alone: bool) -> Option<u16> {
    if let (Some(button), &[a, b, c, d]) = (button_at(place), data) {
        let ours = buttons::writable(button) && buttons::may_write([a, b, c, d]);
        return ours.then_some(WRITE | place);
    }
    let resolution = |b: &[u8; 2]| (LOWEST..=HIGHEST).contains(&u16::from_le_bytes(*b));
    let unused = |b: &[u8; 2]| matches!(u16::from_le_bytes(*b), 0 | u16::MAX);
    let of_list = |list: u16| {
        let end = stage_place(list, STAGES);
        ((list..end).contains(&place) && place.is_multiple_of(2)).then_some(list)
    };
    let (known, fits) = match (place, data) {
        (RATE, [code, _, _, _]) => (RATE, RATES.iter().any(|r| r.1 == *code)),
        (SENSOR, [height, sync, _, _]) => (SENSOR, (1..=HEIGHTS).contains(height) && *sync <= 1),
        (STAGE, [stage, _, _, _]) => (STAGE, usize::from(*stage) < STAGES),
        (TIMES, [_, _, minutes, _]) => (TIMES, MINUTES.contains(minutes)),
        (DPI_X | DPI_Y, [stages @ .., last, _]) if stages.len() == 14 && !alone => {
            let all = stages.as_chunks::<2>().0;
            let used = all.iter().take(usize::from(*last).saturating_add(1));
            let fits = all.iter().all(|b| resolution(b) || unused(b));
            // The list forward and back need not say how many are used.
            let last = usize::from(*last) < STAGES || place == DPI_Y;
            (place, last && fits && used.into_iter().all(resolution))
        }
        (_, [low, high]) if alone => {
            let list = of_list(DPI_X).or_else(|| of_list(DPI_Y))?;
            (list, resolution(&[*low, *high]))
        }
        _ => return None,
    };
    fits.then_some(WRITE | known)
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [number, link @ (THROUGH_AIR | BY_CABLE), command, rest @ ..] = bytes else {
        return None;
    };
    let nordic = (*number, bytes.len()) == NORDIC;
    if !nordic && (*number, bytes.len()) != OTHER {
        return None;
    }
    match (*command, rest) {
        // Only a receiver is asked which mouse it has.
        (0xA3, _) => (nordic && *link == THROUGH_AIR && empty(rest)).then_some(INFO),
        (0xAA, _) => empty(rest).then_some(BATTERY),
        (READS, [length, a, b, c, d, rest @ ..]) if empty(rest) => {
            let address = u32::from_le_bytes([*a, *b, *c, *d]);
            if (address, *length) == (IN_USE, 4) {
                return nordic.then_some(READ_PROFILE);
            }
            let (profile, place) = split(address)?;
            let button = button_at(place).filter(|b| buttons::readable(*b));
            let known = (PARTS.contains(&(place, *length)) || button.is_some() && *length == 4)
                && (nordic || profile == 0);
            known.then_some(READ | place)
        }
        (WRITES, [length, a, b, c, d, rest @ ..]) => {
            let (profile, place) = split(u32::from_le_bytes([*a, *b, *c, *d]))?;
            let (data, rest) = rest.split_at_checked(usize::from(*length))?;
            let ours = empty(rest) && (nordic || profile == 0);
            writes(place, data, nordic).filter(|_| ours)
        }
        _ => None,
    }
}

/// Whether `report` can be the answer to `asked`: one of the same kind and no longer. It does not say which question it answers.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    command_of(asked).is_some()
        && report.len() > 1
        && report.len() <= asked.len()
        && report.first() == asked.first()
}
