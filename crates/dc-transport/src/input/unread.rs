//! Input reports that are not looked at: those of the keyboard that an ASUS receiver can carry beside the mouse.
//!
//! The systems hand over every report of the interface, so one that nobody asked for cannot be kept away. It is overwritten and dropped
//! here, by its number alone, before anything else has it. Nothing here logs.

use std::time::{Duration, Instant};

use dc_protocol::input::{Model, is_left_unread};

/// The next reports of `model` that may be looked at, waiting at most `limit` in all. `read` waits as long as it is told for whatever
/// comes; when nothing did, that is the end.
///
/// # Errors
/// That of `read`.
pub(super) fn only_ours<E>(
    model: &Model,
    limit: Duration,
    mut read: impl FnMut(Duration) -> Result<Vec<Vec<u8>>, E>,
) -> Result<Vec<Vec<u8>>, E> {
    let began = Instant::now();
    loop {
        let mut came = read(limit.saturating_sub(began.elapsed()))?;
        let silent = came.is_empty();
        came.retain_mut(|report| may_be_looked_at(model, report));
        if silent || !came.is_empty() || began.elapsed() >= limit {
            return Ok(came);
        }
    }
}

/// Whether `report` may go on. One that may not is all zeros afterwards.
fn may_be_looked_at(model: &Model, report: &mut [u8]) -> bool {
    let number = report.first();
    let left = number.is_some_and(|number| is_left_unread(model, *number));
    if left {
        report.fill(0);
        std::hint::black_box(report);
    }
    !left
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use dc_protocol::input::find;

    use super::*;

    const OMNI: (u16, u16) = (0x0B05, 0x1ACE);
    /// Made up: a key of the keyboard under its number, and the numbers that `RIGStats` and others name for its events.
    const KEY: [u8; 9] = [2, 0, 0, 0x16, 0, 0, 0, 0, 0];

    fn model(ids: (u16, u16)) -> &'static Model {
        find(ids.0, ids.1).unwrap()
    }

    #[test]
    fn what_a_keyboard_sends_is_zeros_before_anything_sees_it() {
        for number in (0..=u8::MAX).filter(|n| ![1, 3].contains(n)) {
            let mut report = KEY;
            report[0] = number;
            assert!(!may_be_looked_at(model(OMNI), &mut report), "{number}");
            assert_eq!(report, [0; 9], "{number}");
        }
        for number in [1, 3] {
            let mut report = KEY;
            report[0] = number;
            let before = report;
            assert!(may_be_looked_at(model(OMNI), &mut report));
            assert_eq!(report, before);
        }
    }

    #[test]
    fn only_the_answer_of_the_mouse_comes_out_from_between_keys() {
        let answer = vec![3, 0x12, 7];
        let mut says: VecDeque<Vec<Vec<u8>>> = [
            vec![KEY.to_vec()],
            vec![KEY.to_vec(), KEY.to_vec()],
            vec![KEY.to_vec(), answer.clone(), KEY.to_vec()],
        ]
        .into();
        let next = |_| Ok::<_, ()>(says.pop_front().unwrap_or_default());
        let got = only_ours(model(OMNI), Duration::from_secs(5), next);
        assert_eq!(got, Ok(vec![answer]));
        assert_eq!(says.len(), 0);
    }

    #[test]
    fn a_keyboard_that_never_stops_does_not_hold_it_and_silence_ends_it() {
        let began = Instant::now();
        let typing = |_| Ok::<_, ()>(vec![KEY.to_vec()]);
        let got = only_ours(model(OMNI), Duration::from_millis(30), typing);
        assert_eq!(got, Ok(Vec::new()));
        assert!(began.elapsed() < Duration::from_secs(5));
        let mut asked = 0;
        let silent = |_| {
            asked += 1;
            Ok::<_, ()>(Vec::new())
        };
        let got = only_ours(model(OMNI), Duration::from_secs(5), silent);
        assert_eq!((got, asked), (Ok(Vec::new()), 1));
        let gone = |_| Err("gone");
        assert_eq!(only_ours(model(OMNI), Duration::ZERO, gone), Err("gone"));
    }

    // A mouse by its cable has no number in front of its reports, and other makers have others for their answers.
    #[test]
    fn nothing_is_dropped_of_any_other_device() {
        for ids in [(0x0B05, 0x1C0C), (0x373B, 0x101B), (0x046D, 0xC547)] {
            for number in 0..=u8::MAX {
                let mut report = KEY;
                report[0] = number;
                assert!(may_be_looked_at(model(ids), &mut report), "{number}");
            }
        }
    }
}
