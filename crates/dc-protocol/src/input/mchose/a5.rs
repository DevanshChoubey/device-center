//! The first A5 and AX5: feature reports of 64 bytes without a number. A command is a page and a number; the question for a
//! setting has the highest bit of the number set.
//!
//! derived-upstream, facts only: `Wangpinglan/mchose-linux` `5f5ad5fa` `PROTOCOL.md` (the maker's Windows driver 2.0.6.6,
//! with an A5 Pro beside it) and `OpenMouse-Project/mouse-protocol` `da38edb5` `src/drivers/mchose/a5-gen1-hid.ts` (an A5 Pro
//! Max). `Klegus/mchose-macos` reads the same driver another way for the sleep time and the resolutions; two real mice
//! answered as the first two say.

use std::time::Duration;

/// The length of a report.
pub const LENGTH: usize = 64;
/// How long the mouse needs before an answer can be read; the maker's driver waits 30 ms.
pub const WAIT: Duration = Duration::from_millis(35);
/// How long it gets to take a change.
pub const SETTLE: Duration = Duration::from_millis(100);

/// The numbers of the commands start with this, so that they are not those of another protocol; page and number follow.
const OF_A5: u16 = 0xA000;
/// The firmware, with which mouse it is.
pub const FIRMWARE: u16 = OF_A5 | 0x0081;
/// The battery.
pub const BATTERY: u16 = OF_A5 | 0x0083;
/// The profile in use.
pub const PROFILE: u16 = OF_A5 | 0x0085;
/// The sleep time.
pub const SLEEP: u16 = OF_A5 | 0x0087;
/// The key delay.
pub const DEBOUNCE: u16 = OF_A5 | 0x0088;
/// The polling rate.
pub const RATE: u16 = OF_A5 | 0x0180;
/// The resolutions.
pub const DPI: u16 = OF_A5 | 0x0181;
/// The stage in use.
pub const ACTIVE: u16 = OF_A5 | 0x0182;
/// Straight lines.
pub const STRAIGHT: u16 = OF_A5 | 0x0184;
/// The lift-off height.
pub const LIFT: u16 = OF_A5 | 0x0188;
/// Setting the sleep time.
pub const SET_SLEEP: u16 = OF_A5 | 0x0007;
/// Setting the key delay.
pub const SET_DEBOUNCE: u16 = OF_A5 | 0x0008;
/// Setting the polling rate.
pub const SET_RATE: u16 = OF_A5 | 0x0100;
/// Setting the resolutions.
pub const SET_DPI: u16 = OF_A5 | 0x0101;
/// Setting the stage in use.
pub const SET_ACTIVE: u16 = OF_A5 | 0x0102;
/// Setting straight lines.
pub const SET_STRAIGHT: u16 = OF_A5 | 0x0104;
/// Setting the lift-off height.
pub const SET_LIFT: u16 = OF_A5 | 0x0108;

/// The stages there are.
pub const STAGES: usize = 6;
/// The rates by their code. 0 is a rate that was never set.
pub const RATES: [(u8, u16); 7] = [
    (0x08, 125),
    (0x04, 250),
    (0x02, 500),
    (0x01, 1000),
    (0x20, 2000),
    (0x40, 4000),
    (0x80, 8000),
];
/// The fewest and the most seconds until it sleeps.
pub const SLEEPS: (u16, u16) = (60, 1800);
/// The longest wait for a button, in milliseconds.
pub const MOST_DEBOUNCE: u8 = 15;
/// The resolutions.
pub const RESOLUTIONS: (u16, u16) = (50, 26000);

/// Where what a command is about begins, in a question and in an answer.
const HEAD: usize = 6;
/// The answer to a command it took starts with this.
const TAKEN: u8 = 0xA1;

/// How many bytes the maker's driver says that a question is about.
fn length_of(command: u16) -> Option<u8> {
    Some(match command {
        FIRMWARE => 16,
        DPI => 10,
        BATTERY | SLEEP | DEBOUNCE | ACTIVE => 2,
        PROFILE | RATE | STRAIGHT | LIFT => 1,
        _ => return None,
    })
}

/// The report of `command` with `data`.
#[must_use]
pub fn report(command: u16, data: &[u8]) -> Vec<u8> {
    let length = length_of(command).or(u8::try_from(data.len()).ok());
    let [page, number] = (command & 0x0FFF).to_be_bytes();
    let mut report = vec![0, 0, 2, length.unwrap_or(0), page, number];
    report.extend_from_slice(data);
    report.resize(LENGTH, 0);
    report
}

/// What the report `asked` got as its answer, from the byte behind the command on; `None` for the answer to another one.
#[must_use]
pub fn answer<'a>(asked: &[u8], report: &'a [u8]) -> Option<&'a [u8]> {
    let ours = report.len() == LENGTH
        && report.first() == Some(&TAKEN)
        && report.get(4..HEAD) == asked.get(4..HEAD);
    report.get(HEAD..).filter(|_| ours)
}

/// Whether `report` answers the question `asked`. The protocol has no checksum. So this rests on: the whole length, the first
/// byte, which is A1 in an answer and 0 in every question, page and command repeated, and for the resolutions the profile
/// that was asked about. An answer from before to the same question cannot be told apart.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    let command = command_of(asked).filter(|c| length_of(*c).is_some());
    let Some((command, said)) = command.zip(answer(asked, report)) else {
        return false;
    };
    command != DPI || said.first() == asked.get(HEAD)
}

/// The number the mouse gives itself with its firmware: its USB id by cable.
#[must_use]
pub fn product(firmware: &[u8]) -> Option<u16> {
    let id = firmware.get(4..6)?;
    Some(u16::from_be_bytes([*id.first()?, *id.get(1)?]))
}

/// Whether `data` may be sent with `command`.
fn may(command: u16, data: &[u8]) -> bool {
    let rest = |from: usize| data.iter().skip(from).all(|b| *b == 0);
    let profile = |p: &u8| (1..=5).contains(p);
    match (command, data) {
        (FIRMWARE | BATTERY | PROFILE | SLEEP | RATE | STRAIGHT | LIFT, _) => rest(0),
        (DEBOUNCE | ACTIVE, [p, ..]) => profile(p) && rest(1),
        (DPI, [p, count, ..]) => profile(p) && usize::from(*count) == STAGES && rest(2),
        (SET_SLEEP, [high, low, ..]) => {
            let seconds = u16::from_be_bytes([*high, *low]);
            (SLEEPS.0..=SLEEPS.1).contains(&seconds) && rest(2)
        }
        (SET_DEBOUNCE, [p, ms, ..]) => profile(p) && *ms <= MOST_DEBOUNCE && rest(2),
        (SET_RATE, [code, ..]) => RATES.iter().any(|(c, _)| c == code) && rest(1),
        (SET_ACTIVE, [p, stage, ..]) => {
            profile(p) && (1..=STAGES).contains(&usize::from(*stage)) && rest(2)
        }
        (SET_STRAIGHT, [on, ..]) => *on <= 1 && rest(1),
        (SET_LIFT, [mm, ..]) => matches!(mm, 1 | 2) && rest(1),
        (SET_DPI, [p, count, stages @ ..]) => {
            let used = usize::from(*count);
            // Each resolution twice.
            let mut all = stages.as_chunks::<4>().0.iter().take(used);
            profile(p)
                && (1..=STAGES).contains(&used)
                && all.all(|s| {
                    let dpi = u16::from_be_bytes([s[0], s[1]]);
                    s[..2] == s[2..] && (RESOLUTIONS.0..=RESOLUTIONS.1).contains(&dpi)
                })
                && rest(used.saturating_mul(4).saturating_add(2))
        }
        _ => false,
    }
}

/// The command of `bytes`, when it is a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [0, 0, 2, length, page @ 0..=1, number, data @ ..] = bytes else {
        return None;
    };
    let command = OF_A5 | u16::from_be_bytes([*page, *number]);
    let right = match command {
        SET_DPI => data.get(1)?.checked_mul(4)?.checked_add(2)?,
        SET_SLEEP | SET_DEBOUNCE | SET_ACTIVE => 2,
        SET_RATE | SET_STRAIGHT | SET_LIFT => 1,
        question => length_of(question)?,
    };
    (bytes.len() == LENGTH && *length == right && may(command, data)).then_some(command)
}
