//! The reports: how one is built, what answers it, and which ones may be sent.

use super::{
    ASKS, BATTERY, BUTTON, DPI, LIFT, NAME, RATE_BY_CABLE, RATE_THROUGH_AIR, RECEIVER, SLEEP,
    STAGE, SYNC, buttons,
};

/// The number of the report.
pub(super) const REPORT: u8 = 3;
/// Its length, with the number.
pub(super) const LENGTH: usize = 64;
/// Where what goes with a command begins, and what an answer says.
const HEAD: usize = 4;
/// The stages there is room for.
pub(super) const STAGES: u8 = 6;
/// The lowest and the highest resolution, and the distance between two.
pub(super) const RESOLUTIONS: (u16, u16, u16) = (100, 26_000, 50);
/// The rates.
pub(super) const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// The highest rate by the cable.
pub(super) const MOST_BY_CABLE: u16 = 1000;
/// The heights in tenths of a millimetre, each by its number.
pub(super) const HEIGHTS: [u8; 2] = [7, 10];
/// The longest time until it sleeps, in minutes; 0 is never.
pub(super) const MOST_MINUTES: u32 = 60;
/// A minute in the mouse's milliseconds.
pub(super) const MINUTE: u32 = 60_000;

/// The report of `command` with `data`.
pub(super) fn report(command: u16, data: &[u8]) -> Vec<u8> {
    let [target, number] = command.to_be_bytes();
    let count = u8::try_from(data.len()).unwrap_or(0);
    let mut report = vec![REPORT, target, number, count];
    report.extend_from_slice(data);
    report.resize(LENGTH, 0);
    report
}

/// What `said` answers to `asked`. `None` for the answer to something else, and for the question itself, which has the same first three bytes: it can
/// still lie there. A receiver says only zeros for a mouse that sleeps.
pub(super) fn reply<'a>(asked: &[u8], said: &'a [u8]) -> Option<&'a [u8]> {
    let ours = said.len() == LENGTH && said.get(..3) == asked.get(..3) && said != asked;
    // The answer about another stage or button has the same first three bytes, too, but says which one it is of.
    let of_stage = [DPI, BUTTON]
        .iter()
        .any(|c| asked.get(1..3) == Some(&c.to_be_bytes()[..]));
    let ours = ours && (!of_stage || said.get(HEAD) == asked.get(HEAD));
    let count = usize::from(*said.get(3)?);
    said.get(HEAD..HEAD.checked_add(count)?).filter(|_| ours)
}

/// Whether `data` may go with `command`.
fn may(command: u16, data: &[u8]) -> bool {
    match (command, data) {
        (
            BATTERY | RECEIVER | SLEEP | LIFT | RATE_BY_CABLE | RATE_THROUGH_AIR | STAGE | SYNC,
            [],
        )
        | (NAME, [1]) => true,
        (DPI, [stage]) => *stage < STAGES,
        (BUTTON, [button]) => buttons::readable(*button),
        _ => may_set(command | ASKS, data),
    }
}

/// The same for the change that belongs to `question`.
fn may_set(question: u16, data: &[u8]) -> bool {
    match (question, data) {
        // One button, never the left or the right one.
        (BUTTON, [button, action @ ..]) => {
            let action = <[u8; 5]>::try_from(action);
            buttons::writable(*button) && action.is_ok_and(buttons::may_do)
        }
        (RATE_BY_CABLE | RATE_THROUGH_AIR, [high, low]) => {
            let rate = u16::from_be_bytes([*high, *low]);
            let most = if question == RATE_BY_CABLE {
                MOST_BY_CABLE
            } else {
                u16::MAX
            };
            RATES.contains(&rate) && rate <= most
        }
        (LIFT, [height]) => usize::from(*height) < HEIGHTS.len(),
        (SYNC, [on]) => *on <= 1,
        // The time, and another one that goes back as it was.
        (SLEEP, [a, b, c, d, _, _, _, _]) => {
            let time = u32::from_be_bytes([*a, *b, *c, *d]);
            time.is_multiple_of(MINUTE) && time <= MOST_MINUTES.saturating_mul(MINUTE)
        }
        // A stage that is there, with its two colours as they were.
        (DPI, [stage, high, low, _, _, _, _, _, _]) => {
            let (least, most, step) = RESOLUTIONS;
            let dpi = u16::from_be_bytes([*high, *low]);
            *stage < STAGES && (least..=most).contains(&dpi) && dpi.is_multiple_of(step)
        }
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let [REPORT, target, number, count, rest @ ..] = bytes else {
        return None;
    };
    let command = u16::from_be_bytes([*target, *number]);
    let (data, zeros) = rest.split_at_checked(usize::from(*count))?;
    let ours = bytes.len() == LENGTH && zeros.iter().all(|b| *b == 0) && may(command, data);
    // A question, or a change that is on the list.
    let known = command & ASKS != 0 || super::SENT.iter().any(|s| s.command == command);
    (ours && known).then_some(command)
}
