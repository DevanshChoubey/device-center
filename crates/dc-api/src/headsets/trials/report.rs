//! The report of a trial on a headset: text for the person to read, save or send. It has the model, never the headset: no serial number, no name
//! a person gave.

use std::fmt::Write as _;

use super::{HEADSET_TRIAL, HEADSET_TRIAL_UNSURE, Running, Seen, words};
use crate::check::{FOOT, System, head};
use crate::input_devices::TrialStage;

/// `back` is how the old value went back, and what the headset said then; `None` when the new one was kept.
pub(super) fn text(
    running: &Running,
    seen: &Seen,
    back: Option<(TrialStage, Option<Vec<u8>>)>,
) -> String {
    let took = seen.after.as_ref() == Some(&running.new);
    let result = match seen.said {
        Some((true, _)) => "It works.",
        Some((false, _)) => "It does not work.",
        None if took => "Nobody said whether it works.",
        None => "The device did not take it.",
    };
    let answer = |a: &Option<Vec<u8>>| a.as_deref().map_or("nothing".to_owned(), words);
    let mut text = head(&format!("{HEADSET_TRIAL}: {result}"), &System::read());
    // Writing to a `String` cannot fail.
    let _ = writeln!(
        text,
        "Model: {} (1038:{:04x})\nFirmware: headset {}, dongle {}\nNot certain: {HEADSET_TRIAL_UNSURE}\n\nBefore: {}\nSent: 34 and ten bands, {}\nAnswered: {}",
        running.model,
        running.is.product,
        running.is.headset,
        running.is.dongle,
        words(&running.old),
        words(&running.new),
        answer(&seen.after),
    );
    let _ = match seen.said {
        Some((yes, after)) => {
            let word = if yes { "yes" } else { "no" };
            writeln!(text, "The person said: {word}, after {} s", after.as_secs())
        }
        None => writeln!(text, "The person said: nothing"),
    };
    let _ = match back {
        None => writeln!(text, "Put back: no, it was kept"),
        Some((TrialStage::Back(_), now)) => {
            writeln!(text, "Put back: yes, read again: {}", answer(&now))
        }
        Some((_, now)) => writeln!(
            text,
            "Put back: not confirmed, read again: {}",
            answer(&now)
        ),
    };
    text.push_str(FOOT);
    text
}
