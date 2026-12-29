//! The V3 family: report 0x4D with a checksum.
//!
//! derived-upstream, facts only: `alexfrih/mchose-linux` `9d6ee203` `PROTOCOL.md`, "The V3 family", and
//! `OpenMouse-Project/mouse-protocol` `da38edb5` `docs/mchose-protocol.md`, "The A7 V3 generation": two readings of the
//! maker's web app, which agree on every command used here. An A7 V3 Ultra+ answered the questions. Nobody is known to have
//! sent one of the changes.

use std::time::Duration;

use super::talk::Reply;

/// The number of the report.
pub const NUMBER: u8 = 0x4D;
/// The reports the interface must take.
pub const REPORTS: &[(u8, usize)] = &[(NUMBER, LENGTH)];
/// The length of a report without its number.
pub const LENGTH: usize = 63;
/// Whatever is not answered at once is answered after a second.
pub const LIMIT: Duration = Duration::from_millis(1500);
/// How long it gets to take a change. Nobody measured it, so it is asked several times.
pub const SETTLE: Duration = Duration::from_millis(400);

/// Reading what the device is and how full its battery is.
pub const INFO: u16 = 0x0900;
/// Reading the settings.
pub const SETTINGS: u16 = 0x0002;
/// Reading the resolutions.
pub const DPI: u16 = 0x0003;
/// Writing the settings.
pub const SET_SETTINGS: u16 = 0x0102;
/// Writing the resolutions.
pub const SET_DPI: u16 = 0x0103;

/// All that a receiver answers to [`INFO`] when it does not reach the mouse, after a second: `OpenMouse-Project/mouse-protocol`
/// `da38edb5`, `src/mchose/v3.ts` 770-782 and `src/drivers/mchose/v3-hid.ts` 78-90.
pub const AWAY: [u8; 1] = [0xFF];

const VERSION: u8 = 0x01;
const CHECKED: u8 = 0x01;
/// Version, flags, length, command, business code and sequence.
const HEADER: usize = 7;
/// The bytes of the settings. The last ten are not known: they go back as they came.
pub const SETTINGS_LENGTH: usize = 19;
/// The bytes of the resolutions.
pub const DPI_LENGTH: usize = 17;
/// The stages there are.
pub const STAGES: usize = 6;
/// The rates by their number in the mouse. The maker's app never writes 1.
pub const RATES: [(u8, u16); 6] = [
    (0, 125),
    (2, 500),
    (3, 1000),
    (4, 2000),
    (5, 4000),
    (6, 8000),
];
/// The longest wait for a button, in milliseconds.
pub const MOST_DEBOUNCE: u8 = 20;
/// The most minutes until it sleeps.
pub const MOST_SLEEP: u8 = 60;
/// The lowest resolution, and the highest of any of these mice.
pub const RESOLUTIONS: (u16, u16) = (200, 50000);
/// How many profiles are asked about.
const PROFILES: u8 = 4;

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |a, b| a ^ b)
}

/// The report of `command` with `data`.
#[must_use]
pub fn report(command: u16, data: &[u8]) -> Vec<u8> {
    let [low, high] = command.to_le_bytes();
    let length = u8::try_from(data.len()).unwrap_or(0);
    let mut body = vec![VERSION, CHECKED, length, low, high, 0, 0];
    body.extend_from_slice(data);
    body.push(xor(body.get(1..).unwrap_or_default()));
    let mut report = vec![NUMBER];
    report.extend(body);
    report.resize(LENGTH.saturating_add(1), 0);
    report
}

/// The data of a whole report with a right checksum, and its command.
fn data(report: &[u8]) -> Option<(u16, &[u8])> {
    let [NUMBER, body @ ..] = report else {
        return None;
    };
    let end = HEADER.checked_add(usize::from(*body.get(2)?))?;
    let command = u16::from_le_bytes([*body.get(3)?, *body.get(4)?]);
    let checked = body.get(1)? & CHECKED != 0;
    let right = !checked || *body.get(end)? == xor(body.get(1..end)?);
    let known = *body.first()? == VERSION && right;
    known.then_some((command, body.get(HEADER..end)?))
}

/// What `report` says to the question `asked`, which is `command`.
pub(super) fn reply(command: u16, asked: &[u8], report: &[u8]) -> Reply {
    // Command, length and flags 0, and FF as the sequence: the firmware refuses it.
    if matches!(report, [NUMBER, _, 0, 0, 0, 0, _, 0xFF, ..]) {
        return Reply::Refused;
    }
    let Some((_, value)) = data(report).filter(|(c, _)| *c == command) else {
        return Reply::Other;
    };
    let fits = match command {
        INFO => power(value).is_some() || value == AWAY,
        SETTINGS => value.len() == SETTINGS_LENGTH && value.first().is_some_and(|p| *p < PROFILES),
        // Of the profile that was asked for, and across.
        DPI => value.len() == DPI_LENGTH && data(asked).is_some_and(|(_, a)| value.starts_with(a)),
        _ => false,
    };
    if fits {
        Reply::Value(value.to_vec())
    } else {
        Reply::Other
    }
}

/// Whether `report` answers the question `asked`, both with their number: a report of the right length with the version and
/// checksum of this protocol and nothing behind it, of the same command, with the data that belongs to it, and of the
/// profile that was asked about. What the mouse says by itself has a command of its own (0600), and so has what follows a
/// change.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    let whole = |r: &[u8]| r.len() == LENGTH.saturating_add(1);
    // The version, a checksum that is there, and after the command the byte that is 0 when nothing went wrong. The one behind
    // it can differ (`mitsimi/mchose-tray` `f76a748b`, `PROTOCOL.md`).
    let plain = report.get(1..3) == Some(&[VERSION, CHECKED]) && report.get(6) == Some(&0);
    let Some(command) = command_of(asked).filter(|_| whole(asked)) else {
        return false;
    };
    let answered = matches!(reply(command, asked, report), Reply::Value(_));
    whole(report) && plain && answered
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

/// Reads the data of an answer to [`INFO`]. The number it has for the mouse is not that of its model: an A7 V3 Ultra+ and a
/// K7 V2 Ultra+ both gave the one of the A5 V3 Ultra+.
#[must_use]
pub fn power(data: &[u8]) -> Option<Power> {
    let [v0, v1, _, _, _, _, _, _, _, _, status, charge, level, _, ..] = data else {
        return None;
    };
    if u16::from_le_bytes([*v0, *v1]) != super::models::OWN {
        return None;
    }
    Some(Power {
        linked: *status != 0,
        percent: (1..=100).contains(level).then_some(*level),
        charging: match charge {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
    })
}

/// Whether `data` may be sent with `command`.
fn may(command: u16, data: &[u8]) -> bool {
    match (command, data) {
        (INFO | SETTINGS, []) => true,
        (DPI, [profile, 0]) => *profile < PROFILES,
        (
            SET_SETTINGS,
            [
                profile,
                cable,
                radio,
                sleep,
                mode,
                sensor,
                angle,
                left,
                right,
                ..,
            ],
        ) => {
            let link = |b: &u8| {
                usize::from(b & 0x0F) < STAGES && RATES.iter().any(|(code, _)| *code == b >> 4)
            };
            data.len() == SETTINGS_LENGTH
                && *profile < PROFILES
                && link(cable)
                && link(radio)
                && *sleep <= MOST_SLEEP
                && *mode <= 1
                // How hard the sensor works, and how far it is turned.
                && sensor & 3 != 3
                && super::hub::ANGLES.contains(&angle.cast_signed())
                && *left.max(right) <= MOST_DEBOUNCE
        }
        // Only of a mouse that has one resolution for both directions (the third byte).
        (SET_DPI, [profile, 0, 0, count, active, stages @ ..]) => {
            let used = usize::from(*count);
            let mut all = stages.as_chunks::<2>().0.iter().take(used);
            data.len() == DPI_LENGTH
                && *profile < PROFILES
                && (1..=STAGES).contains(&used)
                && active < count
                && all.all(|d| (RESOLUTIONS.0..=RESOLUTIONS.1).contains(&u16::from_le_bytes(*d)))
        }
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let (command, sent) = data(bytes)?;
    (may(command, sent) && report(command, sent) == bytes).then_some(command)
}
