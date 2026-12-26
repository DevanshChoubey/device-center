//! The reports of the family: how they are made, and which of them the guard knows.
//!
//! A builder makes only what is inside the limits here. The keyboard checks none of them itself
//! (monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md` lines 1344 to 1407).

use super::{REPORT, keymap, mouse};

/// Reads the model id, by cable and through a receiver.
pub(super) const INFO: u8 = 0x8F;
/// Sends the next report to the device named in its argument (receiver).
pub(super) const SELECT: u8 = 0xF6;
/// Reads the state of a receiver.
pub(super) const STATUS: u8 = 0xF7;
/// Fetches the answer a receiver holds.
pub(super) const FETCH: u8 = 0xFC;
/// The argument of [`SELECT`] that means the keyboard.
pub(super) const KEYBOARD: u8 = 0x0A;

/// The argument of [`SELECT`] that means the mouse (`OpenMouse-Project/mouse-protocol` da38edb5, `src/gearhub/index.ts`
/// line 81; `codewithwan/innox2-mac` 50500d13, `Protocol.swift` line 9).
pub(super) const MOUSE: u8 = 0x05;

/// Report rate (newer boards).
pub(super) const GET_RATE: u8 = 0x83;
/// Active profile (newer boards).
pub(super) const GET_PROFILE: u8 = 0x84;
/// Active profile (older boards).
pub(super) const GET_PROFILE_OLD: u8 = 0x85;
/// Debounce (newer boards).
pub(super) const GET_DEBOUNCE: u8 = 0x86;
/// Main light.
pub(super) const GET_LIGHT: u8 = 0x87;
/// The light at the sides, laid out as the main light (newer boards).
pub(super) const GET_SIDES: u8 = 0x88;
/// Options (newer boards).
pub(super) const GET_OPTIONS: u8 = 0x89;
/// Sleep timers on newer boards, debounce on older ones.
pub(super) const GET_SLEEP: u8 = 0x91;
/// Sleep timers (older boards).
pub(super) const GET_SLEEP_OLD: u8 = 0x92;

/// Switches the profile (newer boards).
pub(super) const SET_PROFILE: u8 = 0x04;
/// The same (older boards). On a newer one it switches the lights.
pub(super) const SET_PROFILE_OLD: u8 = 0x05;
/// Sets the debounce (newer boards). On an older one it sets the options.
pub(super) const SET_DEBOUNCE: u8 = 0x06;
/// Sets the options (newer boards). On an older one it overwrites the keys, so a board must first have proved that
/// it answers [`GET_OPTIONS`] as a newer one.
pub(super) const SET_OPTIONS: u8 = 0x09;
/// Sets the main light.
pub(super) const SET_LIGHT: u8 = 0x07;
/// Sets the light at the sides (newer boards). Only in a trial, or where one showed that it works.
pub(super) const SET_SIDES: u8 = 0x08;
/// The last effect of the light at the sides that needs nothing from the computer.
const LAST_SIDES: u8 = 5;
/// Sets the sleep timers (newer boards), the debounce (older boards).
pub(super) const SET_SLEEP: u8 = 0x11;

/// The most profiles a keyboard was seen to have.
pub(super) const PROFILES: u8 = 4;
/// The highest brightness.
pub(super) const BRIGHTEST: u8 = 4;
/// The highest byte for the speed: 4 on newer boards, 5 on older ones.
const SLOWEST: u8 = 5;
/// The highest effect that needs nothing from the computer; the ones above do.
pub(super) const LAST_EFFECT: u8 = 19;
/// The highest direction or style of an effect.
const LAST_STYLE: u8 = 3;
/// The longest timer, in seconds (`GKihlstadius/hallboard` e44694eb, `hallboard/settings.py` lines 20 to 23).
pub(super) const LONGEST: u16 = 64_800;
/// The maker's app sends this for white. Plain white comes back as grey (`STACKSKB/byakko` b5dfb924,
/// `Research/configuration-fault-verification.md` lines 306 to 348; `hallboard/protocol.py` line 40).
pub(super) const WHITE: [u8; 3] = [0xFA, 0xFF, 0xFA];

/// The byte that makes `bytes` add up to FF.
pub(super) fn check(bytes: &[u8]) -> u8 {
    !bytes.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b))
}

/// The report of `command` with its one argument.
pub(super) fn packet(command: u8, argument: u8) -> Vec<u8> {
    packet_with(command, [argument, 0, 0, 0])
}

/// The report of `command` with up to four arguments.
pub(super) fn packet_with(command: u8, arguments: [u8; 4]) -> Vec<u8> {
    let [a, b, c, d] = arguments;
    let start = [command, a, b, c, d, 0, 0];
    let mut report = start.to_vec();
    report.push(check(&start));
    report.resize(REPORT, 0);
    report
}

/// Switches to `profile` with `command`, the one of the board's set; `None` when it is not one of the four that were
/// seen on boards of both.
fn set_profile(command: u8, profile: u8) -> Option<Vec<u8>> {
    (profile < PROFILES).then(|| packet(command, profile))
}

/// As [`set_profile`], for a board of the newer set.
pub(super) fn set_profile_new(profile: u8) -> Option<Vec<u8>> {
    set_profile(SET_PROFILE, profile)
}

/// As [`set_profile`], for a board of the older set.
pub(super) fn set_profile_old(profile: u8) -> Option<Vec<u8>> {
    set_profile(SET_PROFILE_OLD, profile)
}

/// The longest debounce that is set: the makers' apps of `hallboard` (`hallboard/settings.py` line 19) and of
/// `PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux` 1f28144e (`ui/PROTOCOLLO.md`) end there, sharkfin too.
pub(super) const DEBOUNCE_MAX: u8 = 10;

/// Sets the debounce.
pub(super) fn set_debounce(ms: u8) -> Option<Vec<u8>> {
    (ms <= DEBOUNCE_MAX).then(|| packet(SET_DEBOUNCE, ms))
}

/// The same for the older set, whose report is the one that sets the sleep timers on a newer board. Byte 1 is 0 and
/// the value is in byte 2 (sharkfin 5402ec28, `docs/PROTOCOL.md` lines 429 to 439; `alkaiyali/keydous-nj81-linux`
/// 9853de72, `keydous/protocol.py` lines 144 to 152).
pub(super) fn set_debounce_old(ms: u8) -> Option<Vec<u8>> {
    (1..=DEBOUNCE_MAX)
        .contains(&ms)
        .then(|| packet_with(SET_SLEEP, [0, ms, 0, 0]))
}

/// The options, bytes 1 to 5 of their report and of the answer: system, Fn layer, guard against a slip, steadiness
/// of the quick trigger, W A S D swapped with the arrows.
pub(super) type Options = [u8; 5];

/// The options in an answer; `None` when byte 6 holds something no source knows.
pub(super) fn options(report: &[u8]) -> Option<Options> {
    let known = report.get(6) == Some(&0);
    let options = report.get(1..)?.first_chunk::<5>()?;
    known.then_some(*options)
}

/// Sets the options; `None` when one is out of its range.
pub(super) fn set_options(options: Options) -> Option<Vec<u8>> {
    let fits = options
        .iter()
        .zip([3, 1, 1, 5, 1])
        .all(|(o, max)| *o <= max);
    let mut start = vec![SET_OPTIONS];
    start.extend(options);
    start.push(0);
    let mut report = start.clone();
    report.push(check(&start));
    report.resize(REPORT, 0);
    fits.then_some(report)
}

/// Bytes 1 and 2 of the sleep report. What they mean is not known, so they go back as they came
/// (`monsgeek-m1-v5-tmr-iso-driver-linux` 1f28144e, `ui/PROTOCOLLO.md`).
pub(super) fn sleep_head(report: &[u8]) -> Option<[u8; 2]> {
    report.get(1..)?.first_chunk::<2>().copied()
}

/// Sets all four timers, in the order of the report.
pub(super) fn set_sleep(head: [u8; 2], timers: [u16; 4]) -> Option<Vec<u8>> {
    if timers.iter().any(|t| *t > LONGEST) {
        return None;
    }
    // The check covers only the first seven bytes, not the timers behind it.
    let [first, second] = head;
    let mut report = packet_with(SET_SLEEP, [first, second, 0, 0]);
    report.truncate(8);
    report.extend(timers.iter().flat_map(|t| t.to_le_bytes()));
    report.resize(REPORT, 0);
    Some(report)
}

/// The light as it is on the wire, bytes 1 to 7 of its report and of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RawLight {
    pub(super) effect: u8,
    pub(super) speed: u8,
    pub(super) brightness: u8,
    /// High half: direction or style. Low half: which colours.
    pub(super) kind: u8,
    pub(super) rgb: [u8; 3],
}

/// Sets the light; `None` for a value that is not safe on every board.
pub(super) fn set_light(light: RawLight) -> Option<Vec<u8>> {
    let RawLight {
        effect,
        speed,
        brightness,
        kind,
        rgb,
    } = light;
    let fits = (1..=LAST_EFFECT).contains(&effect)
        && speed <= SLOWEST
        && brightness <= BRIGHTEST
        && kind >> 4 <= LAST_STYLE
        && kind & 0x0F <= 8
        && rgb != [0xFF; 3];
    if !fits {
        return None;
    }
    let [r, g, b] = rgb;
    let mut report = vec![SET_LIGHT, effect, speed, brightness, kind, r, g, b];
    report.push(check(&report));
    report.resize(REPORT, 0);
    Some(report)
}

/// Sets the light at the sides, laid out and checked as the main one, with fewer effects.
pub(super) fn set_sides(light: RawLight) -> Option<Vec<u8>> {
    if light.effect > LAST_SIDES || light.speed > BRIGHTEST {
        return None;
    }
    let mut report = set_light(light)?;
    report.truncate(8);
    *report.first_mut()? = SET_SIDES;
    report.push(check(&report));
    report.resize(REPORT, 0);
    Some(report)
}

/// Whether `bytes` is exactly a report of [`set_sides`]. [`command_of`] does not know it.
pub(in crate::input) fn is_set_sides(bytes: &[u8]) -> bool {
    let built = raw_light(bytes).and_then(set_sides);
    built.is_some_and(|b| bytes == b)
}

/// The light in bytes 1 to 7 of `report`.
pub(super) fn raw_light(report: &[u8]) -> Option<RawLight> {
    let &[_, effect, speed, brightness, kind, r, g, b] = report.first_chunk::<8>()?;
    Some(RawLight {
        effect,
        speed,
        brightness,
        kind,
        rgb: [r, g, b],
    })
}

/// Four timers that start at byte `from` of `report`.
pub(super) fn timers(report: &[u8], from: usize) -> Option<[u16; 4]> {
    let bytes = report.get(from..)?.first_chunk::<8>()?;
    let (pairs, _) = bytes.as_chunks::<2>();
    let mut timers = [0; 4];
    for (timer, pair) in timers.iter_mut().zip(pairs) {
        *timer = u16::from_le_bytes(*pair);
    }
    Some(timers)
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let command = *bytes.first()?;
    let built = match command {
        SELECT => {
            let place = *bytes.get(1)?;
            [KEYBOARD, MOUSE]
                .contains(&place)
                .then(|| packet(command, place))
        }
        STATUS | FETCH | INFO | GET_RATE | GET_PROFILE | GET_PROFILE_OLD | GET_DEBOUNCE
        | GET_LIGHT | GET_SIDES | GET_OPTIONS | GET_SLEEP | GET_SLEEP_OLD => {
            Some(packet(command, 0))
        }
        SET_PROFILE => set_profile_new(*bytes.get(1)?),
        SET_PROFILE_OLD => set_profile_old(*bytes.get(1)?),
        SET_DEBOUNCE => set_debounce(*bytes.get(1)?),
        SET_OPTIONS => set_options(options(bytes)?),
        SET_SLEEP => set_sleep(sleep_head(bytes)?, timers(bytes, 8)?),
        SET_LIGHT => set_light(raw_light(bytes)?),
        _ => None,
    };
    let ours = built.is_some_and(|b| bytes == b) || keymap::is_ours(bytes) || mouse::is_ours(bytes);
    ours.then_some(u16::from(command))
}
