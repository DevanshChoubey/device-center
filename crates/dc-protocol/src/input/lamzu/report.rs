//! The reports: how one is built, what answers it, and which ones may be sent.

use super::{
    ASKS, BATTERY, BUTTON, DEBOUNCE, DPI, LIFT, PAIRED, PROFILE, RATE, RIPPLE, SLEEP, SPLIT, STAGE,
    STRAIGHT, SYNC, buttons,
};
/// How long the question for a button says its answer is: five bytes in front and ten of the button.
const BUTTON_ASKED: u8 = 15;

/// The length of a report.
pub(super) const LENGTH: usize = 64;
/// How many bytes are in front of what a command has with it: the state, a zero, target, length, class and command.
pub(super) const HEAD: usize = 6;
/// The answer is there.
const READY: u8 = 0xA1;
/// A receiver of Glorious does not reach its mouse, for a moment or at all (`OpenMouse` `ef29e64d`, `docs/glorious-series-one-pro.md`, 2.4).
const NO_LINK: u8 = 0xA4;
/// The target that is the mouse, and the one that knows which mouse the receiver has.
const MOUSE: u8 = 2;
const LINK: u8 = 1;
/// The profiles of these mice.
pub(super) const PROFILES: u8 = 3;
/// The numbers for 125, 250, 500, 1000, 2000, 4000 and 8000 times a second.
pub(super) const RATES: [(u16, u8); 7] = [
    (125, 0x08),
    (250, 0x04),
    (500, 0x02),
    (1000, 0x01),
    (2000, 0x20),
    (4000, 0x40),
    (8000, 0x80),
];
/// The heights that are offered, in tenths of a millimetre, and how each is written.
pub(super) const HEIGHTS: [(u8, u8); 3] = [(7, 0x87), (10, 1), (20, 2)];
/// The lowest and the highest resolution of any of these mice.
pub(super) const LOWEST: u16 = 50;
const HIGHEST: u16 = 50_000;
/// The most stages of any of these mice.
pub(super) const STAGES: u8 = 6;
/// The longest delay of a button, in milliseconds.
pub(super) const LONGEST_DELAY: u8 = 15;
/// The times until it sleeps, in seconds. The last is never, which only one of the two makers has.
pub(super) const TIMES: [u16; 14] = [
    10, 30, 60, 120, 180, 300, 600, 900, 1200, 1500, 1800, 2400, 3600, 0xFFFF,
];

/// How many bytes `command` is said to have. The apps have these numbers in a list, and for a question it is how long the answer is.
fn length(command: u16, data: usize) -> u8 {
    match command {
        PROFILE => 1,
        PAIRED => 6,
        DPI => 10,
        SLEEP => 3,
        BUTTON => BUTTON_ASKED,
        c if c == BUTTON ^ ASKS => u8::try_from(data).unwrap_or(0),
        c if c == DPI ^ ASKS => 26,
        c if c & ASKS != 0 => 2,
        _ => u8::try_from(data).unwrap_or(0),
    }
}

/// The report of `command` with `data`.
pub(super) fn report(command: u16, data: &[u8]) -> Vec<u8> {
    let target = if command == PAIRED { LINK } else { MOUSE };
    let [class, number] = command.to_be_bytes();
    let mut report = vec![0, 0, target, length(command, data.len()), class, number];
    report.extend_from_slice(data);
    report.resize(LENGTH, 0);
    report
}

/// What one report is to a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reply {
    /// The answer, from what the command has with it on.
    Value(Vec<u8>),
    /// The mouse is not ready: read again.
    Busy,
    /// The mouse does not take this, or the answer is one to an older question.
    Other,
}

/// What `said` is to `asked`.
pub(super) fn reply(asked: &[u8], said: &[u8]) -> Reply {
    let Some((state, rest)) = said.split_first().filter(|_| said.len() == LENGTH) else {
        return Reply::Other;
    };
    if *state < READY || *state == NO_LINK {
        return Reply::Busy;
    }
    // Target, class and command; the length is that of the answer.
    let same = |at: usize| rest.get(at) == asked.get(at.saturating_add(1));
    if *state != READY || !same(1) || !same(3) || !same(4) {
        return Reply::Other;
    }
    Reply::Value(said.get(HEAD..).unwrap_or_default().to_vec())
}

/// Whether `data`, without the zeros at its end, may go with `command`.
fn may(command: u16, data: &[u8]) -> bool {
    let zero = |from: usize| data.iter().skip(from).all(|b| *b == 0);
    let Some(first) = data.first() else {
        return false;
    };
    let profile = (1..=PROFILES).contains(first);
    let second = data.get(1).copied().unwrap_or(0);
    match command {
        BATTERY | PROFILE => zero(0),
        PAIRED => *first == 2 && zero(1),
        DPI => profile && second == STAGES && zero(2),
        RATE | STAGE | STRAIGHT | LIFT | SYNC | RIPPLE | SPLIT | DEBOUNCE | SLEEP => {
            profile && zero(1)
        }
        // One button: its number, then the words for "all of it".
        BUTTON => {
            profile
                && buttons::readable(second)
                && matches!(data, [_, _, 0, 0xFF, 10, ..])
                && zero(5)
        }
        _ if command == BUTTON ^ ASKS => {
            profile
                && buttons::writable(second)
                && matches!(data, [_, _, 0, kind, length, ..]
                    if buttons::may_do(*kind, *length) && zero(5 + usize::from(*length)))
        }
        _ => profile && may_set(command | ASKS, second, data),
    }
}

/// The same for the change that belongs to `question`. The profile is checked.
fn may_set(question: u16, value: u8, data: &[u8]) -> bool {
    let zero = |from: usize| data.iter().skip(from).all(|b| *b == 0);
    match question {
        PROFILE => zero(1),
        RATE => RATES.iter().any(|r| r.1 == value) && zero(2),
        STAGE => (1..=STAGES).contains(&value) && zero(2),
        STRAIGHT | SYNC | RIPPLE => value <= 1 && zero(2),
        // A WLmouse has a third byte, which goes back as it was.
        LIFT => HEIGHTS.iter().any(|h| h.1 == value) && zero(3),
        DEBOUNCE => value <= LONGEST_DELAY && zero(2),
        SLEEP => {
            let low = data.get(2).copied().unwrap_or(0);
            TIMES.contains(&u16::from_be_bytes([value, low])) && zero(3)
        }
        DPI => {
            let used = usize::from(value).saturating_mul(4);
            let all = data.get(2..).unwrap_or_default();
            let (stages, rest) = all.split_at_checked(used).unwrap_or_default();
            let fits = |b: &[u8; 2]| (LOWEST..=HIGHEST).contains(&u16::from_be_bytes(*b));
            (1..=STAGES).contains(&value)
                && !stages.is_empty()
                && stages.as_chunks::<2>().0.iter().all(fits)
                && rest.iter().all(|b| *b == 0)
        }
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [0, 0, target, said, class, number, data @ ..] = bytes else {
        return None;
    };
    let command = u16::from_be_bytes([*class, *number]);
    let right = if command == PAIRED { LINK } else { MOUSE };
    // How long a change is, is one of two for the height.
    let long = match command {
        c if c == LIFT ^ ASKS => matches!(said, 2 | 3),
        c if c == PROFILE ^ ASKS => *said == 1,
        c if c == SLEEP ^ ASKS => *said == 3,
        // Five bytes in front of those of the button, as many as it says itself.
        c if c == BUTTON ^ ASKS => data.get(4).is_some_and(|n| *said == n.saturating_add(5)),
        c => *said == length(c, 2),
    };
    let ours = bytes.len() == LENGTH && *target == right && long;
    (ours && may(command, data)).then_some(command)
}
