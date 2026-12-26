//! The report of a trial on earbuds: text for the person to read, save or send. It has the model, never the device: no id, no
//! address, no name a person gave and no serial number.

use std::fmt::Write as _;
use std::time::Duration;

use super::store::Running;
use super::values::ways;
use super::{BudsValue, buds_trial_words};
use crate::check::{FOOT, System, head};
use crate::input_devices::TrialStage;

/// What was seen of one trial.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Seen {
    /// What the device said after the change.
    pub(super) after: Option<BudsValue>,
    /// What the person said, and after how long.
    pub(super) said: Option<(bool, Duration)>,
}

/// `back` is how the old value went back, and what the device said then; `None` when the new one was kept.
pub(super) fn text(
    running: &Running,
    seen: Seen,
    back: Option<(TrialStage, Option<BudsValue>)>,
) -> String {
    let words = buds_trial_words(running.is.trial);
    let result = match seen.said {
        Some((true, _)) => "It works.",
        Some((false, _)) => "It does not work.",
        None if seen.after == Some(running.new) => "Nobody said whether it works.",
        None => "The device did not take it.",
    };
    let sent = running.tried().and_then(|t| {
        let at = ways(t).iter().position(|w| *w == running.new)?;
        t.sends.get(at).copied()
    });
    let answer = |a: Option<BudsValue>| a.map_or("nothing", BudsValue::word);
    let mut text = head(&format!("{}: {result}", words.title), &System::read());
    // Writing to a `String` cannot fail.
    let _ = writeln!(
        text,
        "Model: {}\nFirmware: {}\nNot certain: {}\n\nTried: {}\nBefore: {}\nSent: {}\nAnswered: {}",
        running.is.model,
        running.is.firmware,
        words.unsure,
        running.new.word(),
        running.old.word(),
        sent.unwrap_or("not known"),
        answer(seen.after),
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
            writeln!(text, "Put back: yes, read again: {}", answer(now))
        }
        Some((_, now)) => writeln!(text, "Put back: not confirmed, read again: {}", answer(now)),
    };
    text.push_str(FOOT);
    text
}
