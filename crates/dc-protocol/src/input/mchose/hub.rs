//! The L7, M7, A7, A7 V2 and K7 families: numbered feature reports, every byte after the number inverted.
//!
//! derived-upstream, facts only: `alexfrih/mchose-linux` `9d6ee203` `PROTOCOL.md`, `michalzembron/MCHOSE-Tray` `3391b566`
//! `docs/PROTOCOL.md` (an A7 V2 Ultra), `Bagareal/myL7PRO` `3e825fd8` `PROTOCOL.md` (the maker's driver recorded on an
//! L7 Pro), `OpenMouse-Project/mouse-protocol` `da38edb5` (the same on an L7 Pro+), `HifumiDaisuki01/MchoseBatteryTray`
//! `1e20f9b6` `PROTOCOL.md` (the order of the bits).
//!
//! Each setting has a command of its own. The one that writes all of the configuration at once is never sent: it has the
//! left and the right button in it.

use std::time::Duration;

/// The number of the short report, and its length without the number.
pub const SHORT: (u8, usize) = (0x11, 20);
/// The same of the long one.
pub const LONG: (u8, usize) = (0x12, 64);
/// The reports the interface must have.
pub const REPORTS: &[(u8, usize)] = &[SHORT, LONG];
/// How long the mouse needs before an answer can be read.
pub const WAIT: Duration = Duration::from_millis(90);
/// How long it gets to take a change: `OpenMouse` found up to two seconds, and it is asked several times.
pub const SETTLE: Duration = Duration::from_millis(400);

/// Reading the battery, the link and which mouse it is.
pub const BATTERY: u16 = 0x1106;
/// Reading the configuration.
pub const CONFIG: u16 = 0x1267;
/// Setting the sleep time.
pub const SLEEP: u16 = 0x110A;
/// Setting the polling rate.
pub const RATE: u16 = 0x1141;
/// Setting the sensor.
pub const SENSOR: u16 = 0x1142;
/// Setting the key delay.
pub const DEBOUNCE: u16 = 0x1143;
/// Setting the resolutions.
pub const DPI: u16 = 0x1240;
/// Setting one button.
pub const BUTTON: u16 = 0x1252;

/// The bytes of the configuration.
pub const BLOCK: usize = 63;
/// The configuration.
pub type Block = [u8; BLOCK];
/// The stages there are.
pub const STAGES: usize = 6;
/// How far the sensor can be turned in the maker's app, in degrees. The mouse itself takes any number (`OpenMouse-Project/mouse-protocol`
/// ef29e64d, `docs/mchose-protocol.md` L454-L469).
pub const ANGLES: std::ops::RangeInclusive<i8> = -30..=30;
/// How long the mouse gets after a change of the angle or the mode, which it takes slowest of all (L471-L474 there: after 1.2 seconds it still said
/// the old one). Then it is asked several times.
pub const SLOW: Duration = Duration::from_millis(1600);
/// The rates, by their number.
pub const RATES: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];
/// The longest wait for a button, in milliseconds.
pub const MOST_DEBOUNCE: u8 = 20;
/// The most minutes until it sleeps.
pub const MOST_SLEEP: u8 = 100;
/// The lowest resolution, and the highest of any of these mice.
pub const RESOLUTIONS: (u16, u16) = (200, 42000);
/// The buttons that may be written: not the left (0) and the right one (2).
pub const WRITABLE: [u8; 4] = [1, 3, 4, 5];

/// Where a value is in the configuration: the links (cable, then receiver; the rate in the high half, the stage in the low),
/// a byte the mouse keeps for itself, the resolutions, how many of them are used, the sensor, the delay, the sleep time,
/// the buttons and the vertical resolutions.
pub(super) const AT_LINKS: usize = 1;
pub(super) const AT_OWN: usize = 3;
pub(super) const AT_X: usize = 4;
pub(super) const AT_COUNT: usize = 16;
pub(super) const AT_SENSOR: usize = 17;
pub(super) const AT_DEBOUNCE: usize = 18;
pub(super) const AT_SLEEP: usize = 19;
pub(super) const AT_BUTTONS: usize = 20;
pub(super) const AT_ANGLE: usize = 49;
pub(super) const AT_Y: usize = 51;

/// A report: `command` is the report number and the command byte, `arguments` follow it.
#[must_use]
pub fn report(command: u16, arguments: &[u8]) -> Vec<u8> {
    let [number, byte] = command.to_be_bytes();
    let length = if number == SHORT.0 { SHORT.1 } else { LONG.1 };
    let mut report = vec![number, !byte];
    report.extend(arguments.iter().map(|b| !b));
    report.resize(length.saturating_add(1), 0xFF);
    report
}

/// What follows the command in the answer to `command`, not inverted any more; `None` when the report answers
/// something else, or only repeats the question.
#[must_use]
pub fn answer(command: u16, report: &[u8]) -> Option<Vec<u8>> {
    let [number, byte] = command.to_be_bytes();
    let [n, echo, rest @ ..] = report else {
        return None;
    };
    let ours = *n == number && *echo == !byte;
    let data: Vec<u8> = rest.iter().map(|b| !b).collect();
    // Nothing but zeros either way: the question itself, or a mouse that is not ready.
    let empty = rest.iter().all(|b| *b == 0) || data.iter().all(|b| *b == 0);
    let fits = match command {
        BATTERY => power(&data).is_some(),
        CONFIG => block(&data).is_some(),
        _ => false,
    };
    (ours && !empty && fits).then_some(data)
}

/// Whether `report` answers the question `asked`, both with their number. The protocol has no checksum. So this rests on: the
/// number and whole length of the question, its command repeated, and what the command's answer must hold: for the battery one
/// of the two vendor ids, for the configuration counts, stages, rates and a resolution that there can be. The question itself
/// fails, because nothing but zeros follows its command. An answer from before to the same question cannot be told apart.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    let command = command_of(asked).filter(|c| matches!(*c, BATTERY | CONFIG));
    let same = report.len() == asked.len();
    same && command.is_some_and(|c| answer(c, report).is_some())
}

/// What the battery answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    /// The mouse's own number, through a receiver too.
    pub product: u16,
    /// Whether the receiver reaches it. On a cable this says nothing.
    pub linked: bool,
    /// In percent; `None` when it says none.
    pub percent: Option<u8>,
    /// Whether it charges.
    pub charging: Option<bool>,
}

/// Reads the answer to [`BATTERY`]: ids, firmware, flags, level and charging.
#[must_use]
pub fn power(data: &[u8]) -> Option<Power> {
    let [v0, v1, p0, p1, _, _, _, _, flags, level, charging, ..] = data else {
        return None;
    };
    let vendor = u16::from_le_bytes([*v0, *v1]);
    if ![super::models::OWN, super::models::REALTEK].contains(&vendor) {
        return None;
    }
    // Bits 0 to 2: 0 cable, 1 receiver, 2 Bluetooth, 6 asleep, 7 off. Bit 3: whether the receiver reaches the mouse;
    // without it the receiver repeats an old level.
    let away = matches!(flags & 0x07, 6 | 7);
    Some(Power {
        product: u16::from_le_bytes([*p0, *p1]),
        linked: flags & 0x08 != 0 && !away,
        percent: (1..=100).contains(level).then_some(*level),
        charging: match charging {
            0 => Some(false),
            1 => Some(true),
            // 2 was seen on a cable, and is not settled.
            _ => None,
        },
    })
}

/// The configuration in an answer to [`CONFIG`]; `None` when it does not look like one. Which stage a link uses can be
/// beyond those that are used: an A7 V2 was seen like that.
#[must_use]
pub fn block(data: &[u8]) -> Option<Block> {
    let block: Block = data.get(..BLOCK)?.try_into().ok()?;
    let links = [block[1], block[2]];
    let plausible = (1..=STAGES).contains(&usize::from(block[AT_COUNT]))
        && links.iter().all(|b| usize::from(b & 0x0F) < STAGES)
        && links.iter().all(|b| usize::from(b >> 4) < RATES.len())
        && u16::from_le_bytes([block[AT_X], block[AT_X + 1]]) >= 50;
    plausible.then_some(block)
}

/// Whether what follows the height changes one thing at most: ripple control, straight lines or motion sync (1 on, 2 off), the mode (1 to 3), or
/// the angle, which is there only after a 1. 0 leaves each as it is, and two fields are always 0.
fn is_one_change(fields: &[u8]) -> bool {
    let at = |i: usize| fields.get(i).copied().unwrap_or(0);
    let switches = [at(0), at(1), at(2)];
    let (mode, turns, angle) = (at(5), at(6), at(7).cast_signed());
    let changes = switches.into_iter().chain([mode, turns]);
    let fits = switches.iter().all(|s| *s <= 2) && mode <= 3 && turns <= 1;
    let angle_fits = angle == 0 || (turns == 1 && ANGLES.contains(&angle));
    changes.filter(|c| *c != 0).count() <= 1 && fits && angle_fits && (at(3), at(4)) == (0, 0)
}

/// Whether `plain`, what follows the command, may be sent with `command`.
fn may(command: u16, plain: &[u8]) -> bool {
    let rest = |from: usize| plain.iter().skip(from).all(|b| *b == 0);
    match (command, plain) {
        (BATTERY | CONFIG, _) => rest(0),
        (SLEEP, [0, 0, ..] | [1, 1..=MOST_SLEEP, ..]) => rest(2),
        // Of the other link 0 is sent, which leaves it alone.
        (RATE, [cable, radio, ..]) => {
            usize::from((*cable).max(*radio)) < RATES.len()
                && (*cable == 0 || *radio == 0)
                && rest(2)
        }
        (SENSOR, [height, fields @ ..]) => *height <= 2 && is_one_change(fields) && rest(9),
        (DEBOUNCE, [0..=MOST_DEBOUNCE, ..]) => rest(1),
        (DPI, [cable, radio, _, stages @ ..]) => {
            let Some((x, [count, 0xFF, y @ ..])) = stages.split_at_checked(2 * STAGES) else {
                return false;
            };
            let used = usize::from(*count);
            let fits = |table: &[u8]| {
                let mut stages = table.as_chunks::<2>().0.iter().take(used);
                stages.all(|d| (RESOLUTIONS.0..=RESOLUTIONS.1).contains(&u16::from_le_bytes(*d)))
            };
            (1..=STAGES).contains(&used)
                && cable.max(radio) < count
                && fits(x)
                && fits(y)
                && rest(5 + 4 * STAGES)
        }
        (BUTTON, [place, 0, kind, ..]) => WRITABLE.contains(place) && *kind <= 10 && rest(6),
        _ => false,
    }
}

/// The command of `bytes`, when it is a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [number, echo, rest @ ..] = bytes else {
        return None;
    };
    let whole = REPORTS.contains(&(*number, bytes.len().saturating_sub(1)));
    let command = u16::from_be_bytes([*number, !*echo]);
    let plain: Vec<u8> = rest.iter().map(|b| !b).collect();
    (whole && may(command, &plain)).then_some(command)
}
