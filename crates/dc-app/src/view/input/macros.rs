//! The pages of the macros that a mouse stores and plays by itself, as plain data (design/mock/macros.js).
//!
//! What is in the mouse is always what it last said. What a macro presses is the person's own: it is shown on the page of
//! that macro and nowhere else, and never logged.

use dc_api::ApiError;
use dc_api::input_devices::{
    InputMacros, InputSnapshot, InputState, KeyAction, KeyPosition, MACRO_TOO_LONG, MacroEnd,
    MacroId, MacroPlay, MacroPress, MacroStage, MacroStep, MacroThere, MacroUse, NO_MACRO_MEMORY,
    StoredMacro,
};
use dc_core::{Freshness, Reading};

use super::keys::small;
use super::names::{self, full_name};
use super::page::{off_note, refusal, with};
use super::{ReadEnd, Shown};
use crate::input_macros::{Draft, From, MOST_TRIES, MacroAsk, MacroState, Missed};
use crate::route::{InputSub, Route};
use crate::view::headset::Banner;
use crate::view::kit::sentence;
use crate::view::notices::{About, Alert, AlertKind, AlertSub, Attention, Event, Key, Notice};
use crate::view::time::{Now, day_time};

/// The head of the page, and the row that leads to it.
pub const HEAD: &str = "Macros";
/// The start of the line under that row.
const ROW: &str = "Keys that the mouse presses by itself, without Device Center";
/// Under the head.
pub const WORKS: &str =
    "A macro is stored in the mouse. It works without Device Center, also on another computer.";
/// The rest of what the person is to know before the first one.
const NOTES: &str = "Some games forbid macros and can ban you for them. The maker's program may write over a macro. Anyone \
                     who has the mouse can play it, so do not put a password in it.";
/// The same in one line, on the pages where nothing is made.
pub const SHORT: &str = "Stored in the mouse. Some games forbid macros.";
/// Under the kinds of action, beside those that this app does while it runs.
pub const KIND: &str = "Stored in the mouse, works without Device Center";
/// While they are read.
pub const READING: &str = "Asking the mouse for its macros\u{2026}";
/// They could not be.
pub(super) const UNREAD: &str = "The macros of this mouse could not be read.";
/// The same on the page of the buttons.
pub(super) const UNREAD_HERE: &str =
    "The macros of this mouse could not be read. The page Macros says why.";
const AGAIN: &str = "A place is free again when no button uses its macro and you delete it.";

/// A row: its title, the line under it and whether that is a warning, and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The title.
    pub title: String,
    /// The line under it.
    pub sub: Option<String>,
    /// Whether that line is about something wrong.
    pub wrong: bool,
    /// The value at the right.
    pub value: Option<String>,
}

fn line(title: &str, sub: &str, value: Option<String>) -> Line {
    Line {
        title: title.to_owned(),
        sub: (!sub.is_empty()).then(|| sub.to_owned()),
        wrong: false,
        value,
    }
}

/// The page of the macros of a mouse.
#[derive(Debug, Clone, PartialEq)]
pub enum MacrosPage {
    /// They are being read.
    Loading,
    /// There are none to show: why, and whether to offer another reading.
    Notice(Banner, bool),
    /// Nothing: the banner of the page says why.
    Nothing,
    /// The macros.
    Shown(Box<MacrosView>),
}

/// What is on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct MacrosView {
    /// How the last change ended.
    pub said: Option<Banner>,
    /// Reading them again failed: why. There is a button to try it once more.
    pub unread: Option<Banner>,
    /// The values are old, or are being read again.
    pub old: Option<String>,
    /// Those that this app stored.
    pub stored: Vec<(MacroId, Line)>,
    /// What else is in the mouse.
    pub others: Line,
    /// How many places are left.
    pub room: Line,
}

/// "Presses 3 keys, 2 times".
pub(super) fn what(m: &StoredMacro) -> String {
    let steps = m.made_of.steps();
    let is_key = |s: &MacroStep| matches!(s.press, MacroPress::Key(_));
    let part = if steps.iter().all(is_key) {
        "key"
    } else {
        "step"
    };
    let n = steps.len();
    let s = if n == 1 { "" } else { "s" };
    let how = match m.made_of.play() {
        MacroPlay::WhileHeld => "again while the button is held".to_owned(),
        MacroPlay::Times(1) => "once".to_owned(),
        MacroPlay::Times(times) => format!("{times} times"),
    };
    let presses = if part == "key" { "Presses" } else { "Does" };
    format!("{presses} {n} {part}{s}, {how}")
}

/// The name of a button.
fn button(s: &InputSnapshot, position: KeyPosition) -> String {
    let offers = s.keys.iter().flat_map(|k| &k.offers);
    let mut offers = offers.filter(|o| o.position == position);
    offers.next().map_or_else(
        || format!("Button {}", position.of_layer().1),
        |o| match names::layer(o) {
            Some(_) => o.name.clone(),
            None => full_name(o),
        },
    )
}

fn profile_in_use(s: &InputSnapshot) -> Option<u8> {
    Some(s.keys.as_ref()?.map.value()?.profile)
}

/// "Thumb button", and where else.
fn on_in_words(s: &InputSnapshot, on: &[MacroUse]) -> String {
    let used = profile_in_use(s);
    let name = |u: &MacroUse| {
        let name = button(s, u.position);
        if used == Some(u.profile) {
            name
        } else if u.profile == 0 {
            format!("{name}, not stored")
        } else {
            format!("{name} in profile {}", u.profile)
        }
    };
    if on.is_empty() {
        "No button has it".to_owned()
    } else {
        on.iter().map(name).collect::<Vec<_>>().join(", ")
    }
}

fn stored_line(s: &InputSnapshot, m: &StoredMacro) -> Line {
    let (sub, wrong) = match m.there {
        MacroThere::Whole => (
            format!("{} \u{b7} {}", what(m), on_in_words(s, &m.on)),
            false,
        ),
        MacroThere::Part => {
            let part = "Only a part of it is in the mouse. No button has it.";
            (part.to_owned(), true)
        }
        MacroThere::Other => ("Something else is in its place now.".to_owned(), true),
        MacroThere::Gone => ("It is not in this mouse any more.".to_owned(), true),
        MacroThere::Unsure => ("It could not be read now.".to_owned(), true),
        MacroThere::Damaged => ("Its place in the mouse is damaged.".to_owned(), true),
    };
    Line {
        wrong,
        ..line(&m.name, &sub, None)
    }
}

/// How many places are left.
fn room(m: &InputMacros) -> Line {
    let nothing_there = m.others == 0 && m.stored.is_empty();
    if let Some(why) = m.unsure.filter(|_| m.free == 0) {
        // The banner says it as a warning, and has "Try again".
        return line("Room", &sentence(why), Some("Not known now".to_owned()));
    }
    if m.free > 0 {
        let free = if m.free == m.most {
            format!("{} places free", m.free)
        } else {
            format!("{} of {} places free", m.free, m.most)
        };
        let sub = if m.stored.is_empty() {
            "Each macro takes one place."
        } else {
            AGAIN
        };
        return line("Room", sub, Some(free));
    }
    let sub = if nothing_there {
        "This mouse does not tell which places are free, so nothing is stored.".to_owned()
    } else if m.unread {
        format!("Every place is used, or could not be read. {AGAIN}")
    } else {
        format!("The mouse takes no more macros. {AGAIN}")
    };
    Line {
        wrong: true,
        ..line("Room", &sub, Some("None free".to_owned()))
    }
}

/// The line under the row that leads to the macros; `None` for a mouse whose macros are not known here.
pub(super) fn row_sub(s: &InputSnapshot) -> Option<String> {
    if !s.stores_macros {
        return None;
    }
    let more = match s.macros.as_ref() {
        None => return Some(ROW.to_owned()),
        Some(Reading::Unsupported { reason }) if reason == NO_MACRO_MEMORY => {
            "This mouse has no memory for them".to_owned()
        }
        Some(Reading::Unsupported { .. }) => "Not possible with this mouse".to_owned(),
        Some(Reading::Error(_)) => "Not read".to_owned(),
        Some(Reading::Value { value, .. }) => match value.stored.len() {
            0 => "None stored here".to_owned(),
            n => format!("{n} stored by Device Center"),
        },
    };
    Some(format!("{ROW} \u{b7} {more}"))
}

fn banner(warn: bool, title: &str, text: String) -> Banner {
    Banner {
        warn,
        title: title.to_owned(),
        text,
    }
}

/// Whether what was read is not current, and why.
fn old(s: &InputSnapshot, read: ReadEnd<'_>, now: &Now) -> Option<String> {
    match s.macros.as_ref()? {
        Reading::Value {
            freshness: Freshness::Stale { since },
            ..
        } if s.state != InputState::On => Some(format!(
            "Values from {}. {}",
            day_time(*since, now),
            off_note(s)
        )),
        Reading::Value { .. } if s.state != InputState::On => Some(off_note(s)),
        Reading::Value {
            freshness: Freshness::Stale { since },
            ..
        } if matches!(read, Some(Err(_))) => {
            Some(format!("Values from {}.", day_time(*since, now)))
        }
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        } => Some(READING.to_owned()),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The macros, when they can be shown; else the page in place of them.
fn known<'a>(s: &'a InputSnapshot, read: ReadEnd<'_>) -> Result<&'a InputMacros, MacrosPage> {
    let unread = |why: &str| {
        let text = format!("{why} Nothing was changed.");
        MacrosPage::Notice(banner(true, UNREAD, text), true)
    };
    match (&s.macros, &s.state, read) {
        (Some(Reading::Value { value, .. }), _, _) => Ok(value),
        (Some(Reading::Unsupported { reason }), _, _) => {
            let text = format!(
                "{} An action of Device Center can press keys for you, but only while Device Center is running.",
                sentence(reason)
            );
            let title = if reason == NO_MACRO_MEMORY {
                "This mouse has no memory for macros."
            } else {
                "No macro can be stored in this mouse."
            };
            Err(MacrosPage::Notice(banner(false, title, text), false))
        }
        (_, InputState::On, Some(Err(error))) => Err(unread(&refusal(error))),
        (Some(Reading::Error(_)), InputState::On, _) => Err(unread(
            "What was read is not complete, so nothing is stored.",
        )),
        (None, InputState::On, _) | (_, InputState::NotReadYet, _) => Err(MacrosPage::Loading),
        (
            _,
            InputState::Off
            | InputState::NoAnswer
            | InputState::NoAccess
            | InputState::Unplugged
            | InputState::Failed(_),
            _,
        ) => Err(MacrosPage::Nothing),
    }
}

/// The page of the macros.
#[must_use]
pub fn macros_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    state: MacroState<'_>,
    now: &Now,
) -> MacrosPage {
    let m = match known(s, read) {
        Ok(m) => m,
        Err(page) => return page,
    };
    let over = match state {
        MacroState::Ended(MacroAsk::Delete(which, name), Ok(MacroEnd::Done)) => {
            let text = format!("{name} is not in the mouse any more.");
            Some((*which, banner(false, "Deleted.", text)))
        }
        MacroState::Ended(MacroAsk::Hide(which, name), Ok(MacroEnd::Done)) => {
            let text = format!(
                "{name} is not in this list any more. If it turns up in this mouse again, it is shown again."
            );
            Some((*which, banner(false, "Entry hidden.", text)))
        }
        MacroState::Ended(..) | MacroState::Waiting(_) | MacroState::Nothing => None,
    };
    let stored = m.stored.iter();
    let stored = stored.filter(|m| over.as_ref().is_none_or(|(which, _)| m.id != *which));
    let others = match m.others {
        0 => line("Macros from other programs", "", Some("None".to_owned())),
        n => {
            let sub = "Device Center does not show, change or delete them.";
            line("Macros from other programs", sub, Some(n.to_string()))
        }
    };
    MacrosPage::Shown(Box::new(MacrosView {
        unread: match (read, old(s, read, now)) {
            (Some(Err(error)), Some(_)) if s.state == InputState::On => {
                Some(banner(true, UNREAD, refusal(error)))
            }
            (Some(Ok(()) | Err(_)) | None, Some(_)) => None,
            // It is not full: something could not be told, and can be at the next reading.
            (_, None) => m.unsure.filter(|_| m.free == 0).map(|_| {
                let title = "Nothing can be stored now.";
                let text = "Which places of this mouse are free is not known.".to_owned();
                banner(true, title, text)
            }),
        },
        old: old(s, read, now),
        stored: stored.map(|m| (m.id, stored_line(s, m))).collect(),
        others,
        room: room(m),
        said: over.map(|(_, said)| said),
    }))
}

/// What a click on the page of one macro can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneAct {
    /// Make a new one from it.
    Again,
    /// Ask whether to delete it.
    Delete,
    /// Take it from the list. It is not in the mouse.
    Hide,
    /// Read the macros once more.
    Read,
}

/// A step as its keys and the wait after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepLine {
    /// The keys, held together.
    pub keys: Vec<String>,
    /// The wait, "0.05 s".
    pub wait: String,
    /// The same in milliseconds.
    pub wait_ms: u16,
}

/// The page of one macro.
#[derive(Debug, Clone, PartialEq)]
pub struct OneView {
    /// Its name.
    pub name: String,
    /// What is wrong with it, or how the last change ended.
    pub said: Vec<Banner>,
    /// The values are old, or are being read again.
    pub old: Option<String>,
    /// A change of it waits.
    pub waits: Option<String>,
    /// The button over its rows.
    pub act: Option<OneAct>,
    /// Whether anything can be asked for now.
    pub enabled: bool,
    /// What it presses, and how often; none for one that is not there whole.
    pub does: Option<(Vec<StepLine>, String)>,
    /// The rows in its place, each with its button.
    pub todo: Vec<(Line, Option<OneAct>)>,
    /// The buttons that play it, each with the one of the profile in use that a click opens.
    pub on: Vec<(Line, Option<KeyPosition>)>,
    /// The line under them.
    pub on_note: Option<String>,
    /// Whether the mouse has it, or a part of it.
    pub in_mouse: bool,
}

/// The keys of a step, one chip each.
#[must_use]
pub fn step_line(step: &MacroStep) -> StepLine {
    let keys = match step.press {
        MacroPress::Key(key) => names::chips(key),
        MacroPress::Mouse(button) => vec![names::action_name(KeyAction::Mouse(button))],
        MacroPress::Media(key) => vec![names::action_name(KeyAction::Media(key))],
    };
    StepLine {
        keys,
        wait: seconds(step.wait_ms),
        wait_ms: step.wait_ms,
    }
}

/// "0.05 s".
#[must_use]
pub fn seconds(ms: u16) -> String {
    let (whole, rest) = (ms.div_euclid(1_000), ms.rem_euclid(1_000));
    if rest == 0 {
        return format!("{whole} s");
    }
    let rest = format!("{rest:03}");
    format!("{whole}.{} s", rest.trim_end_matches('0'))
}

fn plays(play: MacroPlay) -> String {
    match play {
        MacroPlay::WhileHeld => "Again while the button is held".to_owned(),
        MacroPlay::Times(1) => "Once".to_owned(),
        MacroPlay::Times(times) => format!("{times} times"),
    }
}

/// What to do about one of which only a part is there.
fn half(m: &StoredMacro) -> Vec<(Line, Option<OneAct>)> {
    let store = line("Store it again", "It gets a new place in the mouse.", None);
    let sub = if m.can_delete {
        "It takes one place. It can be deleted while the mouse stays plugged in.".to_owned()
    } else {
        let why = m.stays.map_or_default(sentence);
        format!("It takes one place and stays there. {why}")
    };
    let part = line("The part in the mouse", sub.trim_end(), None);
    vec![
        (store, Some(OneAct::Again)),
        (part, m.can_delete.then_some(OneAct::Delete)),
    ]
}

/// What to do about one that is not in the mouse any more.
fn gone() -> Vec<(Line, Option<OneAct>)> {
    let store = line("Store it again", "It gets a new place in the mouse.", None);
    let sub =
        "It goes from this list. If the macro turns up in this mouse again, it is shown again.";
    vec![
        (store, Some(OneAct::Again)),
        (line("This entry", sub, None), Some(OneAct::Hide)),
    ]
}

/// The page of the macro `which`; `None` when it is not in the mouse any more, or not known yet.
#[must_use]
pub fn one_page(
    s: &InputSnapshot,
    which: MacroId,
    (read, state): (ReadEnd<'_>, MacroState<'_>),
    now: &Now,
) -> Option<OneView> {
    let all = s.macros.as_ref()?.value()?;
    let m = all.stored.iter().find(|m| m.id == which)?;
    let mut said: Vec<Banner> = what_is_wrong(m.there).into_iter().collect();
    let of_it = |ask: &MacroAsk| matches!(ask, MacroAsk::Delete(id, _) | MacroAsk::Hide(id, _) if *id == which);
    let mut waits = None;
    match state {
        MacroState::Waiting(MacroAsk::Hide(id, _)) if *id == which => {
            waits = Some("Taking it from the list\u{2026}".to_owned());
        }
        MacroState::Ended(MacroAsk::Hide(id, _), Err(error)) if *id == which => {
            said.push(banner(true, "The entry stays.", refusal(error)));
        }
        MacroState::Waiting(ask) if of_it(ask) => {
            waits = Some(
                "Reading every button and the macro once more, then deleting it\u{2026}".to_owned(),
            );
        }
        MacroState::Ended(ask, Err(error)) if of_it(ask) => {
            said.push(banner(true, "Not deleted.", refusal(error)));
        }
        MacroState::Ended(ask, Ok(end)) if of_it(ask) && *end != MacroEnd::Done => {
            let text = "The mouse did not confirm that the macro is gone. What is there now is read again.";
            said.push(banner(true, "Not confirmed.", text.to_owned()));
        }
        MacroState::Waiting(_) | MacroState::Ended(..) | MacroState::Nothing => {}
    }
    let old = old(s, read, now);
    let enabled = old.is_none() && !matches!(state, MacroState::Waiting(_));
    let whole = m.there == MacroThere::Whole;
    let (on, on_note) = where_it_is(s, m);
    Some(OneView {
        name: m.name.clone(),
        said,
        old,
        waits,
        act: whole.then_some(if m.can_delete {
            OneAct::Delete
        } else {
            OneAct::Again
        }),
        enabled,
        does: (m.there != MacroThere::Part).then(|| {
            let steps = m.made_of.steps().iter().map(step_line);
            (steps.collect(), plays(m.made_of.play()))
        }),
        todo: match m.there {
            MacroThere::Part => half(m),
            MacroThere::Other | MacroThere::Gone | MacroThere::Damaged => gone(),
            MacroThere::Unsure => vec![(
                line("Read the macros again", "It can be over in a moment.", None),
                Some(OneAct::Read),
            )],
            MacroThere::Whole => Vec::new(),
        },
        on,
        on_note,
        in_mouse: match m.there {
            MacroThere::Whole | MacroThere::Part | MacroThere::Unsure => true,
            MacroThere::Other | MacroThere::Gone | MacroThere::Damaged => false,
        },
    })
}

/// What is to be said of one that is not there whole.
fn what_is_wrong(there: MacroThere) -> Option<Banner> {
    let (title, text) = match there {
        MacroThere::Whole => return None,
        MacroThere::Part => (
            "Only a part of it is in the mouse.",
            "Storing it was cut off. No button has it, and every button does what it did before.",
        ),
        MacroThere::Other => (
            "Something else is in its place now.",
            "Another program wrote there. Device Center leaves it alone and does not delete it.",
        ),
        MacroThere::Gone => (
            "It is not in this mouse any more.",
            "Another program deleted it, or this is another mouse of the same model.",
        ),
        MacroThere::Damaged => (
            "Its place in the mouse is damaged.",
            "The macro can't be read there, and that won't change by itself. You can store it again in a new place.",
        ),
        MacroThere::Unsure => (
            "It could not be read now.",
            "What is in its place is not known, so it is not given to a button and not deleted.",
        ),
    };
    Some(banner(true, title, text.to_owned()))
}

type Places = (Vec<(Line, Option<KeyPosition>)>, Option<String>);

fn where_it_is(s: &InputSnapshot, m: &StoredMacro) -> Places {
    let none = |sub: &str| vec![(line("No button has it", sub, None), None)];
    match m.there {
        MacroThere::Part | MacroThere::Unsure => (Vec::new(), None),
        MacroThere::Gone if !m.on.is_empty() => {
            let sub = "It plays nothing there.";
            let row = |u: &MacroUse| (line(&button(s, u.position), sub, None), None);
            (m.on.iter().map(row).collect(), None)
        }
        MacroThere::Other | MacroThere::Gone | MacroThere::Damaged => {
            (none("No button can get it any more."), None)
        }
        MacroThere::Whole if m.on.is_empty() => (
            none("Choose a button on the page of the buttons, then Macros."),
            None,
        ),
        MacroThere::Whole => {
            let used = profile_in_use(s);
            let row = |u: &MacroUse| {
                let here = used == Some(u.profile);
                let sub = if here {
                    "In the profile in use".to_owned()
                } else if u.profile == 0 {
                    "What the mouse does now, without having stored it".to_owned()
                } else {
                    format!("In profile {}", u.profile)
                };
                let line = line(&button(s, u.position), &sub, None);
                (line, here.then_some(u.position))
            };
            let back = "Put the original of the button back there. Then the macro can be deleted.";
            (m.on.iter().map(row).collect(), Some(back.to_owned()))
        }
    }
}

/// How storing the new macro stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Storing {
    /// It was not asked for yet: whether it can be, and why it was refused.
    Not(Option<Banner>),
    /// Its step, from 1 to 3, and what happens.
    Step(u8, String),
    /// It ended without the button: what happened, whether to offer another try, and whether to lead to the buttons.
    Ended {
        /// What happened.
        said: Banner,
        /// "Try again".
        again: bool,
        /// "Open…" the page of the buttons.
        buttons: bool,
    },
}

/// The page of a new macro.
#[derive(Debug, Clone, PartialEq)]
pub struct NewView {
    /// Its name.
    pub name: String,
    /// The button, with what it does now.
    pub button: Option<Line>,
    /// The buttons to choose from, when it was not begun at one, with the one that is chosen.
    pub buttons: Vec<(KeyPosition, String, bool)>,
    /// How many places are left.
    pub room: Line,
    /// Played while the button is held.
    pub held: bool,
    /// How many times it is played.
    pub times: u8,
    /// The keys.
    pub steps: Vec<StepLine>,
    /// Whether keys are heard now.
    pub recording: bool,
    /// What else is to be said of the keys.
    pub notes: Vec<Line>,
    /// Whether "Store in the mouse" can be used.
    pub ready: bool,
    /// How storing it stands.
    pub storing: Storing,
    /// The footnote.
    pub footnote: String,
}

/// The macro of `draft`: whether the mouse can have it, and what to say when it cannot.
fn fits(m: Option<&InputMacros>, draft: &Draft) -> Result<(), Option<Line>> {
    if draft.steps.is_empty() {
        return Err(None);
    }
    let wrong = |title: &str, sub: &str| {
        Err(Some(Line {
            wrong: true,
            ..line(title, sub, None)
        }))
    };
    let fewer = "Remove some keys, or play it fewer times.";
    let made = match draft.made() {
        Ok(made) => made,
        Err(why) => {
            return wrong(
                &sentence(&why.to_string()),
                "Remove some keys or shorten a wait.",
            );
        }
    };
    match m.map(|m| m.fits(&made)) {
        None => Err(None),
        Some(Ok(())) => Ok(()),
        Some(Err(ApiError::Refused { reason })) if reason == MACRO_TOO_LONG => {
            wrong("Too long for this mouse", fewer)
        }
        Some(Err(error)) => wrong("This mouse can't take it", &refusal(&error)),
    }
}

/// What the button does now, and what of it can be put back.
fn of_button(s: &InputSnapshot, position: KeyPosition) -> Option<String> {
    let keys = s.keys.as_ref()?;
    let does = keys.map.value()?.action(position);
    let own = s.macro_on(position);
    let own = own.map(|m| format!("the macro {}", m.name));
    let does = own.or_else(|| does.map(names::in_a_sentence))?;
    if keys.no_original.contains(&position) {
        return Some(format!("Does now: {does}."));
    }
    let first = keys.changed.iter().find(|b| b.position == position);
    let back = first.map_or_else(
        || "You can put that back at any time.".to_owned(),
        |first| {
            let original = names::in_a_sentence(first.action);
            format!("You can put its original back at any time: {original}.")
        },
    );
    Some(format!("Does now: {does}. {back}"))
}

/// The page of the macro that is being made.
#[must_use]
pub fn new_page(s: &InputSnapshot, draft: &Draft, state: MacroState<'_>) -> NewView {
    let macros = s.macros.as_ref().and_then(Reading::value);
    let current = matches!(
        s.macros,
        Some(Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        })
    );
    let fits = fits(macros, draft);
    let mut notes: Vec<Line> = fits.clone().err().flatten().into_iter().collect();
    let combo = |step: &MacroStep| match step.press {
        MacroPress::Key(key) => key.modifiers() != 0,
        MacroPress::Mouse(_) => true,
        MacroPress::Media(_) => false,
    };
    if macros.is_some_and(|m| m.combos_not_tried) && draft.steps.iter().any(combo) {
        let sub = "Nobody is known to have tried them in a macro of such a mouse. It counts only when the mouse gives the \
                   macro back unchanged.";
        notes.push(line("Ctrl, Shift, Alt and Win are not tried", sub, None));
    }
    let chosen = draft.position.map(|position| Line {
        value: Some(button(s, position)),
        ..line("Button", &of_button(s, position).unwrap_or_default(), None)
    });
    let offers = s.keys.iter().flat_map(|k| &k.offers);
    let free = offers.filter(|o| o.read_only.is_none());
    let buttons = free.map(|o| {
        let on = draft.position == Some(o.position);
        (o.position, button(s, o.position), on)
    });
    let has_room = macros.is_some_and(|m| m.free > 0);
    let free_now = !matches!(state, MacroState::Waiting(_)) && s.state == InputState::On;
    let mut room = macros.map_or_else(|| line("Room", "", Some("Not read yet".to_owned())), room);
    if has_room {
        room.sub = Some("Each macro takes one place.".to_owned());
    }
    NewView {
        name: draft.name.clone(),
        button: chosen,
        buttons: match draft.from {
            From::Buttons => Vec::new(),
            From::Macros => buttons.collect(),
        },
        room,
        held: draft.held,
        times: draft.times,
        steps: draft.steps.iter().map(step_line).collect(),
        recording: draft.recording,
        notes,
        ready: fits.is_ok()
            && has_room
            && current
            && free_now
            && !draft.recording
            && draft.position.is_some()
            && !draft.name.trim().is_empty(),
        storing: storing(s, draft, state),
        footnote: {
            let all = format!("{WORKS} {NOTES}");
            let not_tried = macros.filter(|m| m.not_tried);
            with(all, not_tried.and_then(|_| s.macros_not_tried()))
        },
    }
}

/// What is behind the bell of a macro that could not be stored, or not deleted, after its page was left.
pub(crate) fn attention(inputs: &[Shown], missed: Option<&Missed>) -> Attention {
    let about = About::Change("Macro".to_owned());
    let mut out = Attention::default();
    let others = inputs.iter().map(|s| s.peripheral.id);
    let others = others.filter(|id| missed.is_none_or(|m| m.device != *id));
    out.over.extend(others.map(|device| Key {
        device,
        about: about.clone(),
    }));
    let Some(missed) = missed else { return out };
    let mouse = &missed.mouse;
    let not_stored = missed.deleting.as_ref().map_or_else(
        || format!("The new macro was not stored in {mouse}"),
        |name| format!("The macro {name} was not deleted from {mouse}"),
    );
    let (title, sub) = match &missed.end {
        // The page of the buttons and its notice say this one.
        Ok(MacroEnd::Done | MacroEnd::ButtonNotConfirmed) => return out,
        Ok(MacroEnd::NotKept | MacroEnd::CutOff) if missed.deleting.is_some() => (
            not_stored,
            "The mouse did not confirm that it is gone.".to_owned(),
        ),
        Ok(MacroEnd::NotKept) => (
            not_stored,
            "It stayed busy, or gave something else back. No button was changed.".to_owned(),
        ),
        Ok(MacroEnd::CutOff) => (
            not_stored,
            "It was cut off. No button was changed. A part of it may be in the mouse.".to_owned(),
        ),
        Ok(MacroEnd::ButtonRefused(why)) => (
            format!("The new macro is stored in {mouse}, but its button was not changed"),
            refusal(why),
        ),
        Err(error) => (not_stored, refusal(error)),
    };
    let there = inputs.iter().any(|s| s.peripheral.id == missed.device);
    out.alerts.push(Alert {
        kind: AlertKind::NotConfirmed,
        title,
        sub: AlertSub::Text(sub),
        target: there.then_some(Route::Input(missed.device, InputSub::Macros)),
        notice: Notice::new(missed.device, about, Event::Asked(missed.nth.to_string())),
    });
    out
}

fn storing(s: &InputSnapshot, draft: &Draft, state: MacroState<'_>) -> Storing {
    let button = draft.position.map_or_else(
        || "button".to_owned(),
        |position| small(&button(s, position)),
    );
    let ended = |title: &str, text: String, again, buttons| Storing::Ended {
        said: banner(true, title, text),
        again,
        buttons,
    };
    let end = match state {
        MacroState::Waiting(MacroAsk::Store) => {
            let (step, text) = match s.macro_stage {
                Some(MacroStage::Storing | MacroStage::Deleting) | None => {
                    (1, "Storing the macro\u{2026}".to_owned())
                }
                Some(MacroStage::ReadingBack) => (2, "Reading it back\u{2026}".to_owned()),
                Some(MacroStage::Button) => (
                    3,
                    format!("Waiting for the mouse to confirm the {button}\u{2026}"),
                ),
            };
            return Storing::Step(step, text);
        }
        MacroState::Ended(MacroAsk::Store, end) => end,
        MacroState::Waiting(_) | MacroState::Ended(..) | MacroState::Nothing => {
            return Storing::Not(None);
        }
    };
    match end {
        Ok(MacroEnd::Done) => Storing::Not(None),
        Ok(MacroEnd::NotKept) if draft.not_kept >= MOST_TRIES => ended(
            "The mouse did not keep the macro three times in a row.",
            format!(
                "It is not tried again. The {button} is unchanged. Those that failed may still take a place; Macros shows \
                 them."
            ),
            false,
            false,
        ),
        Ok(MacroEnd::NotKept) => ended(
            "The mouse did not keep the macro.",
            format!(
                "It stayed busy, or gave something else back. The {button} is unchanged. The one that failed may still take a \
                 place, and each new try takes another."
            ),
            true,
            false,
        ),
        Ok(MacroEnd::CutOff) => {
            let title = if s.state == InputState::On {
                "The mouse stopped answering while the macro was stored."
            } else {
                "The mouse was unplugged or went away while the macro was stored."
            };
            let text = format!(
                "The {button} is unchanged. A part of the macro may be in the mouse; Macros shows it when the mouse answers."
            );
            ended(title, text, false, false)
        }
        Ok(MacroEnd::ButtonNotConfirmed) => ended(
            "The macro is stored, but the button did not take it.",
            format!(
                "The mouse did not confirm the {button}. Open the page of the buttons to see what it does now."
            ),
            false,
            true,
        ),
        Ok(MacroEnd::ButtonRefused(why)) => ended(
            "The macro is stored, but the button was not changed.",
            format!("{} Macros shows the macro.", refusal(why)),
            false,
            true,
        ),
        Err(error) => Storing::Not(Some(banner(true, "Nothing was stored.", refusal(error)))),
    }
}
