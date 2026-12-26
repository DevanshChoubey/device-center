//! "Try it" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation): the row on the page of
//! a mouse or keyboard, its page, and the banner of a trial that was cut off. No egui.

use std::time::Instant;

use dc_api::input_devices::{
    ANSWER_WITHIN, Because, InputState, Opened, StuckBy, Trial, TrialStage, TrialView, Trials,
    trial_old_value, trial_version, trial_ways, trial_words,
};
use dc_core::DeviceId;

use super::{Banner, InputGroup, InputRow, Shown, word};
use crate::checks::Note;
use crate::view::kit::sentence;

/// The title of the group on the page of the device.
pub const UNCERTAIN: &str = "Not certain on this model";
/// The same once a trial opened something.
pub const OPENED: &str = "Opened by you";
/// After it was closed.
pub const CLOSED: &str = "Closed again. The device keeps the value it has.";
/// The button that starts a trial, and in the row the way to its page.
pub const TRY: &str = "Try it";
/// Keeps the value.
pub const YES: &str = "Yes, keep it";
/// Puts the old one back.
pub const NO: &str = "No, put it back";
/// The title over the question.
pub const DID_IT: &str = "Did it work?";
/// The title over what the sources leave open.
pub const NOT_CERTAIN: &str = "What is not certain";
/// The title over the four steps.
pub const WILL_HAPPEN: &str = "What will happen";

/// What the page, the row and the banner ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialIntent {
    /// Start it, with this one of the possible values.
    Start(DeviceId, Trial, u8),
    /// Whether it worked.
    Answer(bool),
    /// Show the page as it is before a start, for this value.
    Again(u8),
    /// Put the old value back that is not back yet.
    PutBack,
    /// Forget it, and leave the device as it is.
    Leave,
    /// Close again what a trial opened on this device.
    Close(DeviceId, Opened),
    /// Go to the page of the device.
    Device(DeviceId),
    /// Copy the report.
    Copy,
    /// Save it in the Downloads folder.
    Save,
}

/// What the hub knows of a trial, for its page.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrialState<'a> {
    /// The trial of this device, while it runs or when it just ended.
    pub view: Option<&'a TrialView>,
    /// The value that is tried next; `None` for the first one.
    pub way: Option<u8>,
    /// Something was asked and is not answered yet.
    pub waits: bool,
    /// Why nothing was sent.
    pub failed: Option<&'a str>,
    /// What became of the report.
    pub note: Option<&'a Note>,
}

/// A button of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialButton {
    /// Its text.
    pub label: &'static str,
    /// Whether it is the main one. Neither answer to "Did it work?" is.
    pub main: bool,
    /// Whether it can be clicked.
    pub enabled: bool,
    /// What it does.
    pub does: TrialIntent,
}

fn button(label: &'static str, main: bool, does: TrialIntent) -> TrialButton {
    TrialButton {
        label,
        main,
        enabled: true,
        does,
    }
}

/// The page of a trial, in the order it is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrialPage {
    /// The head.
    pub head: String,
    /// The line under it.
    pub lead: Option<String>,
    /// What is not certain.
    pub unsure: Option<&'static str>,
    /// What will happen: title and line of each step.
    pub steps: Vec<(&'static str, String)>,
    /// A line with a spinner.
    pub wait: Option<&'static str>,
    /// The question, and how long there is to answer it.
    pub question: Option<(&'static str, String)>,
    /// How it ended.
    pub notice: Option<Banner>,
    /// The buttons.
    pub buttons: Vec<TrialButton>,
    /// Under the buttons; `true` for a failure.
    pub note: Option<(String, bool)>,
    /// The report.
    pub report: Option<String>,
    /// The last line.
    pub footnote: Option<String>,
}

const LEAVE_IN: &str = "Leave the device connected.";
const REPORT_NOTE: &str = "It has no names, addresses or serial numbers in it. Device Center sends it to nobody. If you send it to \
                           us, it helps to open this setting for everybody with this model.";

fn lower(title: &str) -> String {
    let mut letters = title.chars();
    let first = letters.next().map(|c| c.to_lowercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// Builds the page.
#[must_use]
pub fn trial_page(s: &Shown, trial: Trial, state: TrialState<'_>, now: Instant) -> TrialPage {
    let head = format!("{TRY}: {}", lower(trial_words(trial).title));
    let page = match state.view {
        None => before(s, trial, state),
        Some(view) => running(s, view, state, now),
    };
    TrialPage { head, ..page }
}

fn before(s: &Shown, trial: Trial, state: TrialState<'_>) -> TrialPage {
    let (it, words, ways) = (word(s), trial_words(trial), trial_ways(trial));
    let id = s.peripheral.id;
    let first = ways.first().copied().unwrap_or_default();
    let way = state.way.unwrap_or(first);
    let old = trial_old_value(trial, s);
    let saved = old.map_or_else(
        || format!("What the {it} has now is kept on this computer."),
        |old| format!("The {it} says: {old}. That is kept on this computer."),
    );
    let steps = vec![
        ("The old value is saved", saved),
        ("One change is sent", words.change.to_owned()),
        (
            "The device is asked whether it has it",
            "If not, the old value goes back at once.".to_owned(),
        ),
        (
            "You say whether it worked",
            format!(
                "You have {} seconds. Without a yes the old value goes back, also when you leave this page or close Device \
                 Center.",
                ANSWER_WITHIN.as_secs()
            ),
        ),
    ];
    let start = TrialButton {
        enabled: s.state == InputState::On && !state.waits,
        ..button(TRY, true, TrialIntent::Start(id, trial, way))
    };
    TrialPage {
        lead: Some(format!(
            "You can find out on your own {it} whether Device Center can set this. No harm from it is known on this {it} or \
             one like it."
        )),
        unsure: Some(if way == first { words.unsure } else { words.other }),
        steps,
        notice: state.failed.map(|why| Banner {
            warn: true,
            title: "It can't be tried now.".to_owned(),
            text: sentence(why),
        }),
        buttons: vec![start, button("Cancel", false, TrialIntent::Device(id))],
        footnote: Some(
            "If the cable or the computer fails in the middle, Device Center offers to put the old value back the next time \
             it starts."
                .to_owned(),
        ),
        ..TrialPage::default()
    }
}

fn running(s: &Shown, view: &TrialView, state: TrialState<'_>, now: Instant) -> TrialPage {
    let waiting = |text| TrialPage {
        wait: Some(text),
        footnote: Some(LEAVE_IN.to_owned()),
        ..TrialPage::default()
    };
    match view.stage {
        TrialStage::Sending => {
            waiting("Saving the old value, sending the change and asking the device\u{2026}")
        }
        TrialStage::PuttingBack => waiting("Putting the old value back\u{2026}"),
        TrialStage::Asking { until } => {
            let left = until.saturating_duration_since(now).as_secs();
            let answer = |label, worked| TrialButton {
                enabled: !state.waits,
                ..button(label, false, TrialIntent::Answer(worked))
            };
            TrialPage {
                question: Some((
                    trial_words(view.trial).question,
                    format!("The old value goes back in {left} seconds."),
                )),
                buttons: vec![answer(YES, true), answer(NO, false)],
                footnote: Some("Not sure? Choose No. You can try it again.".to_owned()),
                ..TrialPage::default()
            }
        }
        TrialStage::Kept | TrialStage::Back(_) => ended(s, view, state),
        TrialStage::Stuck(_) | TrialStage::Unfinished => stuck(view, state),
    }
}

fn files(view: &TrialView) -> Vec<TrialButton> {
    if view.report.is_none() {
        return Vec::new();
    }
    vec![
        button("Save report", false, TrialIntent::Save),
        button("Copy report", false, TrialIntent::Copy),
    ]
}

fn note(state: TrialState<'_>) -> Option<(String, bool)> {
    state.note.map(|note| match note {
        Note::Copied => ("Copied. Paste it into a message.".to_owned(), false),
        Note::Saved(file) => (format!("Saved in your Downloads folder as {file}."), false),
        Note::NotSaved => (
            "The report could not be saved in your Downloads folder. Copy it instead.".to_owned(),
            true,
        ),
    })
}

fn ended(s: &Shown, view: &TrialView, state: TrialState<'_>) -> TrialPage {
    let (it, old) = (word(s), &view.old);
    let kept = view.stage == TrialStage::Kept;
    let (title, text) = match view.stage {
        TrialStage::Back(Because::Late) => (
            format!(
                "No answer in {} seconds, so the old value is back.",
                ANSWER_WITHIN.as_secs()
            ),
            format!("The {it} says: {old}."),
        ),
        TrialStage::Back(Because::NotTaken) => (
            format!("The {it} did not take the change."),
            format!("It was asked again and has its old value: {old}."),
        ),
        TrialStage::Back(Because::No | Because::CutOff) => (
            "The old value is back.".to_owned(),
            format!("The {it} says: {old}."),
        ),
        TrialStage::Kept
        | TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => (
            "It works, and it stays.".to_owned(),
            format!(
                "{} This counts for every {it} of this model with this firmware on this computer. After an update of the firmware it is \
                 closed again.",
                trial_words(view.trial).then
            ),
        ),
    };
    let ways = trial_ways(view.trial);
    let next = ways.iter().skip_while(|w| **w != view.way).nth(1).copied();
    let again = match view.stage {
        TrialStage::Back(Because::Late) => {
            Some(button("Try it again", true, TrialIntent::Again(view.way)))
        }
        TrialStage::Back(Because::No | Because::NotTaken) => {
            next.map(|way| button("Try the other number", true, TrialIntent::Again(way)))
        }
        TrialStage::Back(Because::CutOff)
        | TrialStage::Kept
        | TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => None,
    };
    let back = button("Back to the device", kept, TrialIntent::Device(view.device));
    let buttons = if kept {
        std::iter::once(back).chain(files(view)).collect()
    } else {
        let first = again.into_iter().chain(files(view));
        first.chain(std::iter::once(back)).collect()
    };
    TrialPage {
        notice: Some(Banner {
            warn: view.stage == TrialStage::Back(Because::NotTaken),
            title,
            text,
        }),
        buttons,
        note: note(state),
        report: view.report.clone(),
        footnote: view.report.is_some().then(|| REPORT_NOTE.to_owned()),
        ..TrialPage::default()
    }
}

/// What to do so that the old value can go back.
fn todo(by: StuckBy) -> String {
    match by {
        StuckBy::Away => {
            "The device does not answer. Connect it again, then put the old value back.".to_owned()
        }
        StuckBy::OtherProfile(profile) => format!(
            "The device uses another profile now. Choose profile {} on it, then put the old value back.",
            u16::from(profile).saturating_add(1)
        ),
        StuckBy::OtherDevice => {
            "This is another device, or it got other firmware. Connect the one that was tried."
                .to_owned()
        }
        StuckBy::NotTaken => {
            "The device still says something else. Connect it again, then put the old value back."
                .to_owned()
        }
    }
}

fn stuck(view: &TrialView, state: TrialState<'_>) -> TrialPage {
    let by = match view.stage {
        TrialStage::Stuck(by) => todo(by),
        TrialStage::Unfinished
        | TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Kept
        | TrialStage::Back(_) => "The trial was cut off.".to_owned(),
    };
    let back = TrialButton {
        enabled: !state.waits,
        ..button("Put it back", true, TrialIntent::PutBack)
    };
    TrialPage {
        notice: Some(Banner {
            warn: true,
            title: "The old value is not back yet.".to_owned(),
            text: format!(
                "It may still have the value that was tried: {}. {by}",
                trial_words(view.trial).value
            ),
        }),
        buttons: std::iter::once(back).chain(files(view)).collect(),
        note: note(state),
        footnote: Some(format!(
            "The old value is kept on this computer until the device says that it has it again. It was: {}.",
            view.old
        )),
        ..TrialPage::default()
    }
}

/// The banner on Home and on the page of the device while an old value is not back. Not while the trial itself runs.
#[must_use]
pub fn cut_off(view: &TrialView) -> Option<(Banner, Vec<(&'static str, TrialIntent)>)> {
    let words = trial_words(view.trial);
    let (name, title) = (&view.name, lower(words.title));
    let back = ("Put it back", TrialIntent::PutBack);
    let leave = ("Leave it as it is", TrialIntent::Leave);
    let banner = |title, text| Banner {
        warn: true,
        title,
        text,
    };
    match view.stage {
        TrialStage::Unfinished => Some((
            banner(
                format!("A trial on {name} was not finished."),
                format!(
                    "The {title} may still have the value that was tried. Put the old value back?"
                ),
            ),
            vec![back, leave],
        )),
        TrialStage::Stuck(by) => Some((
            banner(
                format!("The old value of {name} is not back yet."),
                format!("It is the {title}. {}", todo(by)),
            ),
            vec![back, leave],
        )),
        TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Kept
        | TrialStage::Back(_) => None,
    }
}

/// The groups on the page of the device: what a trial opened, and what can be tried.
#[must_use]
pub fn trial_groups(s: &Shown, trials: &Trials, closed: bool) -> Vec<InputGroup> {
    let it = word(s);
    let opened = trials.opened.iter().map(|o| {
        let version = trial_version(o.trial, o.firmware);
        InputRow::Button {
            title: trial_words(o.trial).title.to_owned(),
            sub: format!("Opened by you, for every {it} of this model with firmware {version}."),
            label: "Close it again",
            does: TrialRow::Close(o.clone()),
        }
    });
    let can = trials.can.iter().map(|t| InputRow::Button {
        title: trial_words(*t).title.to_owned(),
        sub: format!(
            "It is not certain how to set it on this model. Find out on your {it}: the old value goes back unless you say that \
             it worked."
        ),
        label: "Try it\u{2026}",
        does: TrialRow::Open(*t),
    });
    let group = |title, rows: Vec<InputRow>| InputGroup {
        title,
        rows,
        note: closed.then_some(CLOSED).filter(|_| title == UNCERTAIN),
    };
    let all = [
        group(OPENED, opened.collect()),
        group(UNCERTAIN, can.collect()),
    ];
    all.into_iter().filter(|g| !g.rows.is_empty()).collect()
}

/// What a button of [`trial_groups`] does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialRow {
    /// Opens the page of this trial.
    Open(Trial),
    /// Closes this again.
    Close(Opened),
}
