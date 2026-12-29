//! "Try it" on earbuds and headphones (design/mock/try-it.js `budsPage` and `bpages`, approved 2026-12-26 by the coordinator, under
//! the owner's delegation): the row on the page of the device, the setting once it is open, and the words of its page. No egui.

use std::time::Instant;

use dc_api::DeviceSnapshot;
use dc_api::buds_trials::{
    BudsOpened, BudsTrial, BudsTrialView, BudsTrials, BudsValue, buds_trial_words, buds_value_now,
};
use dc_core::DeviceClass;

use super::device::link_is_connected;
use super::galaxy::WriteLine;
use super::input::trial::{ASKS, About, Around, Ran, STARTS, TrialPage, Which, page_of};
use super::kit::{Choice, Opt, Page, Row, sentence};
use crate::buds_trials::Change;

/// Under the values of an opened setting.
pub const MARKED: &str = "The one that is marked is what the device last said it has.";
/// The button that closes it.
pub const CLOSE: &str = "Close it again";
/// The button that leads to the page of the trial.
pub const OPEN: &str = "Try it\u{2026}";

fn it(s: &DeviceSnapshot) -> &'static str {
    if s.class == Some(DeviceClass::Headphones) {
        "headphones"
    } else {
        "earbuds"
    }
}

/// The row of what can be tried: its title and the line under it.
#[must_use]
pub fn row(s: &DeviceSnapshot, trial: BudsTrial) -> (&'static str, String) {
    let sub = format!(
        "It is not certain how to set it on this model. Find out on your {}: the old value goes back unless you say that it \
         worked.",
        it(s)
    );
    (buds_trial_words(trial).title, sub)
}

/// The setting that a trial opened, with its values. What is marked is what `s` says, as on the rest of the page; nothing while
/// that is not known.
#[must_use]
pub fn opened(
    s: &DeviceSnapshot,
    opened: &BudsOpened,
    values: &[(BudsValue, bool)],
    change: Option<&Change>,
) -> Choice<BudsValue> {
    let waits = match change {
        Some(Change::Waits(value)) => Some(*value),
        Some(Change::NotConfirmed(_) | Change::Refused(_)) | None => None,
    };
    let now = buds_value_now(s).filter(|_| link_is_connected(s));
    let options = values.iter().map(|(value, _)| Opt {
        label: upper(value.word()),
        on: now == Some(*value),
        pending: waits == Some(*value),
        target: *value,
    });
    let (line, retry) = match change {
        None => (WriteLine::None, None),
        Some(Change::Waits(value)) => {
            let text = format!("Asking for {}\u{2026}", value.word());
            (WriteLine::Waiting(text), None)
        }
        Some(Change::NotConfirmed(value)) => {
            let text = format!("The {} did not confirm the change.", it(s));
            (WriteLine::NotConfirmed { text }, Some(*value))
        }
        Some(Change::Refused(why)) => (WriteLine::Refused(sentence(why)), None),
    };
    Choice {
        title: buds_trial_words(opened.trial).title.to_owned(),
        sub: Some(format!(
            "For all {} of this model with firmware {}.",
            it(s),
            opened.firmware
        )),
        options: options.collect(),
        enabled: link_is_connected(s) && waits.is_none(),
        notes: Vec::new(),
        line,
        retry,
    }
}

/// The brand's page without what the group of the opened setting now says better: the row that shows the same setting, and the
/// line that the model has nothing to change.
#[must_use]
pub fn beside(page: Page, opened: &BudsOpened) -> Page {
    let title = match opened.trial {
        // The strip of the CMF Buds sets more than this trial opened, and shows the same reading.
        BudsTrial::WeakerCancelling => None,
        BudsTrial::NoiseMode | BudsTrial::Equalizer => Some(buds_trial_words(opened.trial).title),
    };
    let Page::Groups {
        mut groups,
        footnote,
    } = page
    else {
        return page;
    };
    for group in &mut groups {
        group
            .rows
            .retain(|r| title.is_none() || title_of(r) != title);
    }
    groups.retain(|g| !g.rows.is_empty());
    let changes = groups.iter().flat_map(|g| &g.rows).any(can_change);
    // How old the values are stays.
    let dated = |note: String| {
        let (from, _) = note.split_once(". ")?;
        let dated = from.starts_with("Values from ") && !groups.is_empty();
        dated.then(|| format!("{from}."))
    };
    let footnote = if changes {
        footnote
    } else {
        footnote.and_then(dated)
    };
    Page::Groups { groups, footnote }
}

fn title_of(row: &Row) -> Option<&str> {
    match row {
        Row::ModeStrip(_) => Some("Noise control"),
        Row::Choice(c) => Some(&c.title),
        Row::Switch(s) => Some(&s.title),
        Row::Slider(s) => Some(&s.title),
        Row::Value(v) => Some(&v.title),
        Row::Reason(_) => None,
    }
}

fn can_change(row: &Row) -> bool {
    match row {
        Row::ModeStrip(_) | Row::Choice(_) | Row::Switch(_) | Row::Slider(_) => true,
        Row::Value(_) | Row::Reason(_) => false,
    }
}

fn upper(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

/// The page of the trial of this device. `None` when nothing can be tried on it, and no trial of it is under way or just over.
#[must_use]
pub(crate) fn page(
    s: &DeviceSnapshot,
    trials: &BudsTrials,
    view: Option<&BudsTrialView>,
    around: Around<'_>,
    now: Instant,
) -> Option<TrialPage> {
    let trial = view.map(|v| v.trial).or(trials.can)?;
    let words = buds_trial_words(trial);
    let old = view.map(|v| v.old.word());
    let about = About {
        id: s.id,
        it: it(s),
        many: true,
        which: Which::Buds,
        title: words.title,
        unsure: words.unsure,
        other: words.unsure,
        change: words.change,
        value: view.map_or("another value", |v| v.value.word()),
        question: words.question,
        care: None,
        only_you: "The device says that it has the new value. Only you can hear whether it does what it should.",
        then: words.then,
        fails: "the connection or the computer",
        finds: STARTS,
        ready: link_is_connected(s) && trials.can.is_some(),
        now: None,
        saved: None,
        asks: ASKS,
        ways: &[0],
        stays: true,
        every: if it(s) == "earbuds" {
            "all earbuds"
        } else {
            "all headphones"
        },
    };
    let ran = view.zip(old).map(|(view, old)| Ran {
        stage: view.stage,
        old,
        report: view.report.as_ref(),
        way: 0,
    });
    Some(page_of(&about, ran, around, now))
}
