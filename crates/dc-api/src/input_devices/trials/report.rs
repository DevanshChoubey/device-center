//! The report of a trial: text for the person to read, save or send. It has the model, never the device: no id, no port, no
//! name a person gave, no address and no serial number.

use std::fmt::Write as _;
use std::time::Duration;

use dc_protocol::input::trial::{Before, Heard, version, ways};

use super::store::Running;
use super::{TrialStage, words};
use crate::check::{FOOT, System, head};

fn hex(bytes: &[u8]) -> String {
    let all: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    all.join(" ")
}

/// `said` is what the person answered, and after how long; `back` how the old value went back.
pub(super) fn text(
    running: &Running,
    tried: &Heard,
    said: Option<(bool, Duration)>,
    back: Option<(TrialStage, &Heard)>,
) -> String {
    let before = &running.before;
    let result = match said {
        Some((true, _)) => "It works.",
        Some((false, _)) => "It does not work.",
        None if tried.has_it => "Nobody said whether it works.",
        None => "The device did not take it.",
    };
    let (vendor, product) = running.ids;
    let trial = words::trial_words(before.trial);
    let mut text = head(&format!("{}: {result}", trial.title), &System::read());
    // Writing to a `String` cannot fail.
    let _ = writeln!(
        text,
        "Brand and model: {}\nProduct id: {vendor:04X}:{product:04X}, model number {}",
        running.name, before.model
    );
    let _ = writeln!(text, "Firmware: {}", version(before.trial, before.firmware));
    let number = if ways(before.trial).len() > 1 {
        format!(", number {}", running.way)
    } else {
        String::new()
    };
    let _ = writeln!(text, "Not certain: {}", trial.unsure);
    let _ = writeln!(text, "\nTried: {}{number}", trial.value);
    let _ = writeln!(text, "Before: {}", hex(before.old()));
    let _ = writeln!(
        text,
        "Sent: {}",
        tried.sent.as_deref().map_or("nothing".to_owned(), sent)
    );
    let answer = |a: Option<&[u8]>| a.map_or("nothing".to_owned(), hex);
    let _ = writeln!(text, "Answered: {}", answer(tried.after.as_deref()));
    let _ = match said {
        Some((yes, after)) => {
            let word = if yes { "yes" } else { "no" };
            writeln!(text, "The person said: {word}, after {} s", after.as_secs())
        }
        None => writeln!(text, "The person said: nothing"),
    };
    let _ = match back {
        None => writeln!(text, "Put back: no, it was kept"),
        Some((TrialStage::Back(_), heard)) => {
            let now = heard
                .after
                .as_deref()
                .or(heard.before.as_ref().map(Before::old));
            writeln!(text, "Put back: yes, read again: {}", answer(now))
        }
        Some((_, heard)) => {
            writeln!(
                text,
                "Put back: not confirmed, read again: {}",
                answer(heard.after.as_deref())
            )
        }
    };
    text.push_str(FOOT);
    text
}

/// A report without the zeros at its end.
fn sent(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .rposition(|b| *b != 0)
        .map_or(0, |at| at.saturating_add(1));
    hex(bytes.get(..end).unwrap_or_default())
}
