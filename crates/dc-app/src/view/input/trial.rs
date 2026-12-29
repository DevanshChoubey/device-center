//! "Try it" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation): the row on the page of
//! a mouse or keyboard, its page, and the banner of a trial that was cut off. No egui.

use std::time::Instant;

use dc_api::input_devices::{
    ANSWER_WITHIN, Because, InputState, Opened, StuckBy, Trial, TrialStage, TrialView, Trials,
    trial_goes_back, trial_old_value, trial_version, trial_ways, trial_words,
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
/// The same two where the old value goes back in any case.
pub const WORKED: &str = "Yes, it worked";
/// See [`WORKED`].
pub const DID_NOT: &str = "No, it did not";
/// The title over the question.
pub const DID_IT: &str = "Did it work?";
/// The title over what the sources leave open.
pub const NOT_CERTAIN: &str = "What is not certain";
/// The title over the four steps.
pub const WILL_HAPPEN: &str = "What will happen";

/// What is tried, on which kind of device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// On a mouse or keyboard.
    Input(Trial),
    /// On earbuds or headphones: a model has at most one.
    Buds,
    /// On a gaming headset: the same.
    Headset,
}

/// What a trial opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// On a mouse or keyboard.
    Input(Opened),
    /// On earbuds or headphones.
    Buds(dc_api::buds_trials::BudsOpened),
    /// On a gaming headset.
    Headset(dc_api::headsets::HeadsetOpened),
}

/// What the page, the row and the banner ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialIntent {
    /// Start it, with this one of the possible values.
    Start(DeviceId, Which, u8),
    /// Whether it worked.
    Answer(bool),
    /// Show the page as it is before a start, for this value.
    Again(u8),
    /// Put the old value back that is not back yet.
    PutBack,
    /// Forget it, and leave the device as it is.
    Leave,
    /// Close again what a trial opened on this device.
    Close(DeviceId, Open),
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
    /// The question, the line under it, and how long there is to answer it.
    pub question: Option<(&'static str, &'static str, String)>,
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

/// Leads there.
const BACK: &str = "Back to the device";
/// When the old value is offered after a failure.
pub(crate) const STARTS: &str = "the next time it starts";
/// The title of the third step.
pub(crate) const ASKS: &str = "The device is asked whether it has it";
const LEAVE_IN: &str = "Leave the device connected.";
const REPORT_NOTE: &str = "It has no names, addresses or serial numbers in it. Device Center sends it to nobody. If you send it to \
                           us, it helps to open this setting for everybody with this model.";
/// The same after anything but a yes.
const REPORT_NOTE_NO: &str = "It has no names, addresses or serial numbers in it. Device Center sends it to nobody. If you send it to \
                              us, it helps to find out how this model is set.";

/// The words of a trial, for its page.
#[derive(Debug, Clone)]
pub(crate) struct About<'a> {
    /// The device.
    pub(crate) id: DeviceId,
    /// "keyboard", "earbuds": whatever comes after "your" and "every".
    pub(crate) it: &'static str,
    /// Whether that is a word for several: "the earbuds say".
    pub(crate) many: bool,
    pub(crate) which: Which,
    pub(crate) title: &'static str,
    pub(crate) unsure: &'static str,
    /// What is left open once the first value did not work.
    pub(crate) other: &'static str,
    pub(crate) change: &'static str,
    /// The value that is tried, in words.
    pub(crate) value: &'a str,
    pub(crate) question: &'static str,
    /// The line under the question.
    pub(crate) only_you: &'static str,
    pub(crate) then: &'static str,
    /// What to take care of; `None` when no harm is known and nothing else is to be said.
    pub(crate) care: Option<&'static str>,
    /// What can fail in the middle, and when the old value is offered then.
    pub(crate) fails: &'static str,
    pub(crate) finds: &'static str,
    /// Whether the device is there.
    pub(crate) ready: bool,
    /// What it has now, in words.
    pub(crate) now: Option<String>,
    /// What is said of saving it instead.
    pub(crate) saved: Option<&'static str>,
    /// The title of the third step.
    pub(crate) asks: &'static str,
    /// The values that can be tried.
    pub(crate) ways: &'static [u8],
    /// Whether the new value stays after a yes. Else the old one goes back all the same.
    pub(crate) stays: bool,
    /// Whom a yes counts for: "every keyboard".
    pub(crate) every: &'static str,
}

/// How far a trial is, whatever kind of device it is on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ran<'a> {
    pub(crate) stage: TrialStage,
    pub(crate) old: &'a str,
    pub(crate) report: Option<&'a String>,
    pub(crate) way: u8,
}

/// What the hub knows besides.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Around<'a> {
    pub(crate) way: Option<u8>,
    pub(crate) waits: bool,
    pub(crate) failed: Option<&'a str>,
    pub(crate) note: Option<&'a Note>,
}

impl About<'_> {
    fn says(&self) -> &'static str {
        if self.many { "say" } else { "says" }
    }
}

fn lower(title: &str) -> String {
    let mut letters = title.chars();
    let first = letters.next().map(|c| c.to_lowercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// Builds the page.
#[must_use]
pub fn trial_page(s: &Shown, trial: Trial, state: TrialState<'_>, now: Instant) -> TrialPage {
    let words = trial_words(trial);
    let about = About {
        id: s.peripheral.id,
        it: word(s),
        many: false,
        which: Which::Input(trial),
        title: words.title,
        unsure: words.unsure,
        other: words.other,
        change: words.change,
        value: words.value,
        question: words.question,
        only_you: words.how.unwrap_or(
            "The device says that it has the new value. Only you can see whether it does what it should.",
        ),
        care: words.care,
        then: words.then,
        fails: "the cable or the computer",
        finds: STARTS,
        ready: s.state == InputState::On,
        now: trial_old_value(trial, s),
        saved: None,
        asks: ASKS,
        ways: trial_ways(trial),
        stays: !trial_goes_back(trial),
        every: if word(s) == "keyboard" {
            "every keyboard"
        } else {
            "every mouse"
        },
    };
    let ran = state.view.map(|view| Ran {
        stage: view.stage,
        old: &view.old,
        report: view.report.as_ref(),
        way: view.way,
    });
    let around = Around {
        way: state.way,
        waits: state.waits,
        failed: state.failed,
        note: state.note,
    };
    page_of(&about, ran, around, now)
}

/// The page of a trial on any kind of device.
pub(crate) fn page_of(
    about: &About<'_>,
    ran: Option<Ran<'_>>,
    around: Around<'_>,
    now: Instant,
) -> TrialPage {
    let head = format!("{TRY}: {}", lower(about.title));
    let page = match ran {
        None => before(about, around),
        Some(ran) => running(about, ran, around, now),
    };
    TrialPage { head, ..page }
}

/// What a yes, a no and nothing at all mean.
fn how_to_answer(about: &About<'_>) -> String {
    if about.stays {
        format!(
            "You have {} seconds. Without a yes the old value goes back, also when you leave this page or close Device \
             Center.",
            ANSWER_WITHIN.as_secs()
        )
    } else {
        let keys = if about.care.is_some() {
            ", and need no key for it"
        } else {
            ""
        };
        format!(
            "You have {} seconds{keys}. The old value goes back in any case. A yes opens the setting for you.",
            ANSWER_WITHIN.as_secs()
        )
    }
}

fn before(about: &About<'_>, around: Around<'_>) -> TrialPage {
    let it = about.it;
    let first = about.ways.first().copied().unwrap_or_default();
    let way = around.way.unwrap_or(first);
    let own = about.saved.map(str::to_owned);
    let saved = own.unwrap_or_else(|| {
        about.now.as_ref().map_or_else(
            || {
                let has = if about.many { "have" } else { "has" };
                format!("What the {it} {has} now is kept on this computer.")
            },
            |old| {
                let says = about.says();
                format!("The {it} {says}: {old}. That is kept on this computer.")
            },
        )
    });
    let steps = vec![
        ("The old value is saved", saved),
        ("One change is sent", about.change.to_owned()),
        (
            about.asks,
            "If not, the old value goes back at once.".to_owned(),
        ),
        ("You say whether it worked", how_to_answer(about)),
    ];
    let start = TrialButton {
        enabled: about.ready && !around.waits,
        ..button(TRY, true, TrialIntent::Start(about.id, about.which, way))
    };
    let like = if about.many {
        format!("these {it} or ones like them")
    } else {
        format!("this {it} or one like it")
    };
    TrialPage {
        lead: Some(format!(
            "You can find out on your own {it} whether Device Center can set this. {}",
            about.care.map_or_else(
                || format!("No harm from it is known on {like}."),
                str::to_owned
            )
        )),
        unsure: Some(if way == first {
            about.unsure
        } else {
            about.other
        }),
        steps,
        notice: around.failed.map(|why| Banner {
            warn: true,
            title: "It can't be tried now.".to_owned(),
            text: sentence(why),
        }),
        buttons: if about.which == Which::Headset && around.failed.is_some() {
            vec![button(BACK, false, TrialIntent::Device(about.id))]
        } else {
            vec![
                start,
                button("Cancel", false, TrialIntent::Device(about.id)),
            ]
        },
        footnote: Some(format!(
            "If {} fails in the middle, Device Center offers to put the old value back {}.",
            about.fails, about.finds
        )),
        ..TrialPage::default()
    }
}

fn running(about: &About<'_>, ran: Ran<'_>, around: Around<'_>, now: Instant) -> TrialPage {
    let waiting = |text| TrialPage {
        wait: Some(text),
        footnote: Some(LEAVE_IN.to_owned()),
        ..TrialPage::default()
    };
    match ran.stage {
        TrialStage::Sending => {
            waiting("Saving the old value, sending the change and asking the device\u{2026}")
        }
        TrialStage::PuttingBack => waiting("Putting the old value back\u{2026}"),
        TrialStage::Asking { until } => {
            let left = until.saturating_duration_since(now).as_secs();
            let answer = |label, worked| TrialButton {
                enabled: !around.waits,
                ..button(label, false, TrialIntent::Answer(worked))
            };
            TrialPage {
                question: Some((
                    about.question,
                    about.only_you,
                    format!("The old value goes back in {left} seconds."),
                )),
                buttons: if about.stays {
                    vec![answer(YES, true), answer(NO, false)]
                } else {
                    vec![answer(WORKED, true), answer(DID_NOT, false)]
                },
                footnote: Some("Not sure? Choose No. You can try it again.".to_owned()),
                ..TrialPage::default()
            }
        }
        TrialStage::Kept | TrialStage::Back(_) => ended(about, ran, around),
        TrialStage::Stuck(_) | TrialStage::Unfinished => stuck(about, ran, around),
    }
}

/// `main`: nothing else on the page is more likely wanted.
fn files(ran: Ran<'_>, main: bool) -> Vec<TrialButton> {
    if ran.report.is_none() {
        return Vec::new();
    }
    vec![
        button("Save report", main, TrialIntent::Save),
        button("Copy report", false, TrialIntent::Copy),
    ]
}

fn note(around: Around<'_>) -> Option<(String, bool)> {
    around.note.map(|note| match note {
        Note::Copied => ("Copied. Paste it into a message.".to_owned(), false),
        Note::Saved(file) => (format!("Saved in your Downloads folder as {file}."), false),
        Note::NotSaved => (
            "The report could not be saved in your Downloads folder. Copy it instead.".to_owned(),
            true,
        ),
    })
}

/// How it ended, in words.
fn end(about: &About<'_>, ran: Ran<'_>) -> (String, String) {
    let (it, old, says) = (about.it, ran.old, about.says());
    let has = format!("The {it} {says}: {old}.");
    match ran.stage {
        TrialStage::Back(Because::Late) => (
            format!(
                "No answer in {} seconds, so the old value is back.",
                ANSWER_WITHIN.as_secs()
            ),
            has,
        ),
        TrialStage::Back(Because::NotTaken) => (
            format!("The {it} did not take the change."),
            if about.many {
                format!("They were asked again and have their old value: {old}.")
            } else {
                format!("It was asked again and has its old value: {old}.")
            },
        ),
        TrialStage::Back(Because::No | Because::CutOff) => {
            ("The old value is back.".to_owned(), has)
        }
        TrialStage::Kept
        | TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => (
            if about.stays {
                "It works, and it stays.".to_owned()
            } else {
                "It works, and it is open now.".to_owned()
            },
            format!(
                "{} This counts for {} of this model with this firmware on this computer. After an update of the \
                     firmware it is closed again.",
                about.then, about.every
            ),
        ),
    }
}

fn ended(about: &About<'_>, ran: Ran<'_>, around: Around<'_>) -> TrialPage {
    let kept = ran.stage == TrialStage::Kept;
    let (title, text) = end(about, ran);
    let mut ways = about.ways.iter().skip_while(|w| **w != ran.way);
    let next = ways.nth(1).copied();
    let again = match ran.stage {
        TrialStage::Back(Because::Late) => {
            Some(button("Try it again", true, TrialIntent::Again(ran.way)))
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
    let back = button(BACK, kept, TrialIntent::Device(about.id));
    let buttons = if kept {
        std::iter::once(back).chain(files(ran, false)).collect()
    } else {
        let main = again.is_none();
        let first = again.into_iter().chain(files(ran, main));
        first.chain(std::iter::once(back)).collect()
    };
    let about_report = if kept { REPORT_NOTE } else { REPORT_NOTE_NO };
    TrialPage {
        notice: Some(Banner {
            warn: ran.stage == TrialStage::Back(Because::NotTaken),
            title,
            text,
        }),
        buttons,
        note: note(around),
        report: ran.report.cloned(),
        footnote: ran.report.is_some().then(|| about_report.to_owned()),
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

fn stuck(about: &About<'_>, ran: Ran<'_>, around: Around<'_>) -> TrialPage {
    let by = match ran.stage {
        TrialStage::Stuck(by) => todo(by),
        TrialStage::Unfinished
        | TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Kept
        | TrialStage::Back(_) => "The trial was cut off.".to_owned(),
    };
    let back = TrialButton {
        enabled: !around.waits,
        ..button("Put it back", true, TrialIntent::PutBack)
    };
    TrialPage {
        notice: Some(Banner {
            warn: true,
            title: "The old value is not back yet.".to_owned(),
            text: format!(
                "It may still have the value that was tried: {}. {by}",
                about.value
            ),
        }),
        buttons: std::iter::once(back).chain(files(ran, false)).collect(),
        note: note(around),
        footnote: Some(format!(
            "The old value is kept on this computer until the device says that it has it again. It was: {}.",
            ran.old
        )),
        ..TrialPage::default()
    }
}

/// The banner on Home and on the page of the device while an old value is not back. Not while the trial itself runs.
#[must_use]
pub fn cut_off(view: &TrialView) -> Option<(Banner, Vec<(&'static str, TrialIntent)>)> {
    left_open(&view.name, trial_words(view.trial).title, view.stage)
}

/// The same for any kind of device.
pub(crate) fn left_open(
    name: &str,
    title: &str,
    stage: TrialStage,
) -> Option<(Banner, Vec<(&'static str, TrialIntent)>)> {
    let title = lower(title);
    let back = ("Put it back", TrialIntent::PutBack);
    let leave = ("Leave it as it is", TrialIntent::Leave);
    let banner = |title, text| Banner {
        warn: true,
        title,
        text,
    };
    match stage {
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
