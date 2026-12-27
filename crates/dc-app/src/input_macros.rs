//! Macros that a mouse stores, as the app holds them: the one that is being made, the change that waits, and how the last
//! one ended (design/mock/macros.js).
//!
//! The keys of a macro are the person's own. They are heard only while a recording runs, only in this window, and are
//! dropped with the page. Nothing of them is logged; `Debug` says none of them.

use std::time::Instant;

use dc_api::ApiError;
use dc_api::input_devices::{
    HOLD_MS, KeyPosition, MACRO_NAME, MOST_STEPS, MOST_TIMES, MOST_WAIT_MS, Macro, MacroEnd,
    MacroId, MacroPlay, MacroPress, MacroStep, NoMacro, StoredMacro,
};
use dc_core::DeviceId;

use crate::input_devices::Answer;

/// The wait after a step that has none yet, and the smallest change of one.
pub const SHORT_WAIT_MS: u16 = 50;
/// After so many tries in a row that the mouse did not keep, no other is offered.
pub const MOST_TRIES: u8 = 3;

/// What a page about macros asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroIntent {
    /// Make a new one for this button.
    New(KeyPosition),
    /// Make a new one with the steps of this one.
    From(MacroId),
    /// Its name.
    Name(String),
    /// The button that is to play it.
    Button(KeyPosition),
    /// Whether it is played while the button is held, in place of a number of times.
    Held(bool),
    /// How many times.
    Times(u8),
    /// The wait after a step.
    Wait(usize, u16),
    /// Leave a step out.
    Remove(usize),
    /// Begin or end listening to the keys.
    Record(bool),
    /// These were pressed while it listens.
    Heard(Vec<MacroPress>),
    /// Store it, and give it to the button.
    Store,
    /// Give a button one that is in the mouse.
    Give(KeyPosition, MacroId),
    /// Ask whether to delete this one.
    AskDelete(MacroId),
    /// The dialog was confirmed.
    Delete,
    /// Take this one, which is not in the mouse, from the list.
    Hide(MacroId),
    /// Read the macros again.
    ReadAgain,
}

/// Where the page of a new macro was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// On the page of the buttons.
    Buttons,
    /// On the page of a macro.
    Macros,
}

/// The macro that is being made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The mouse it is for.
    pub device: DeviceId,
    /// The button that is to play it.
    pub position: Option<KeyPosition>,
    /// What the person calls it.
    pub name: String,
    /// What it presses.
    pub steps: Vec<MacroStep>,
    /// Played while the button is held.
    pub held: bool,
    /// Else so many times.
    pub times: u8,
    /// Whether keys are heard now.
    pub recording: bool,
    /// Where it was begun.
    pub from: From,
    /// When the last key was heard.
    heard: Option<Instant>,
    /// How many tries in a row the mouse did not keep.
    pub not_kept: u8,
}

impl Draft {
    fn new(device: DeviceId, position: Option<KeyPosition>, name: String, from: From) -> Self {
        Self {
            device,
            position,
            name,
            steps: Vec::new(),
            held: false,
            times: 1,
            recording: false,
            from,
            heard: None,
            not_kept: 0,
        }
    }

    /// A new one with what is in `stored`.
    fn again(device: DeviceId, stored: &StoredMacro, position: Option<KeyPosition>) -> Self {
        let made_of = &stored.made_of;
        let (held, times) = match made_of.play() {
            MacroPlay::WhileHeld => (true, 1),
            MacroPlay::Times(times) => (false, times),
        };
        Self {
            steps: made_of.steps().to_vec(),
            held,
            times,
            ..Self::new(device, position, stored.name.clone(), From::Macros)
        }
    }

    /// The macro, when it is within its limits.
    ///
    /// # Errors
    /// Why it is none.
    pub fn made(&self) -> Result<Macro, NoMacro> {
        let play = if self.held {
            MacroPlay::WhileHeld
        } else {
            MacroPlay::Times(self.times)
        };
        Macro::new(self.steps.clone(), play)
    }

    /// Takes in keys that were pressed at `now`. The pause before a key is the wait after the one before it.
    fn heard(&mut self, pressed: Vec<MacroPress>, now: Instant) {
        for press in pressed {
            let since = self.heard.map(|at| now.saturating_duration_since(at));
            if let (Some(since), Some(last)) = (since, self.steps.last_mut()) {
                last.wait_ms = pause(since.as_millis());
            }
            if self.steps.len() >= MOST_STEPS {
                self.recording = false;
                return;
            }
            self.steps.push(MacroStep {
                press,
                wait_ms: SHORT_WAIT_MS,
            });
            self.heard = Some(now);
        }
    }

    fn record(&mut self, on: bool) {
        if on {
            self.steps.clear();
        }
        self.recording = on;
        self.heard = None;
    }
}

/// The wait for a pause of so many milliseconds between two keys, in steps of [`SHORT_WAIT_MS`].
fn pause(ms: u128) -> u16 {
    let ms = u16::try_from(ms).unwrap_or(MOST_WAIT_MS);
    let ms = ms.saturating_sub(HOLD_MS);
    let half = SHORT_WAIT_MS.div_euclid(2);
    let steps = ms.saturating_add(half).div_euclid(SHORT_WAIT_MS);
    let near = steps.saturating_mul(SHORT_WAIT_MS);
    near.clamp(SHORT_WAIT_MS, MOST_WAIT_MS)
}

/// The next shorter or longer wait: in steps of 0.05 s, and of 0.5 s from one second on.
#[must_use]
pub fn next_wait(ms: u16, longer: bool) -> u16 {
    let step = match (ms, longer) {
        (0..1_000, true) | (0..=1_000, false) => SHORT_WAIT_MS,
        (1_000.., true) | (1_001.., false) => 500,
    };
    let next = if longer {
        ms.saturating_add(step)
    } else {
        ms.saturating_sub(step)
    };
    next.min(MOST_WAIT_MS)
}

/// What was asked of the macros of a mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroAsk {
    /// Store the one that is being made.
    Store,
    /// Give this button one.
    Give(KeyPosition, MacroId),
    /// Delete this one, which had this name.
    Delete(MacroId, String),
    /// Take this one from the list, which had this name.
    Hide(MacroId, String),
}

/// How it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroState<'a> {
    /// Nothing was asked, or its end no longer matters.
    Nothing,
    /// It has no answer yet.
    Waiting(&'a MacroAsk),
    /// It ended so.
    Ended(&'a MacroAsk, &'a Result<MacroEnd, ApiError>),
}

/// The macros' part of the hub.
#[derive(Default)]
pub(crate) struct MacroDesk {
    pub(crate) draft: Option<Draft>,
    pub(crate) asked: Option<(DeviceId, MacroAsk, Answer<MacroEnd>)>,
    pub(crate) ended: Option<(DeviceId, MacroAsk, Result<MacroEnd, ApiError>)>,
    /// The macro whose dialog "Delete?" is open.
    pub(crate) deleting: Option<(DeviceId, MacroId)>,
    /// Which page is open.
    pub(crate) page: MacroPage,
    /// How that ended, when it did not end well: the page that says it is not there any more.
    pub(crate) missed: Option<Missed>,
    /// How many of these there were, so that each is told by itself.
    misses: usize,
    /// Every key is heard at this time (tests); `None`: when it is.
    pub(crate) heard_at: Option<Instant>,
}

/// Where somebody sees how a change of the macros ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MacroPage {
    /// On no page about macros.
    #[default]
    None,
    /// That of a new one, for this mouse.
    New(DeviceId),
    /// That of all of them, or of one.
    Stored(DeviceId),
}

/// A new macro, or a delete, that failed after its page was left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missed {
    /// The mouse.
    pub device: DeviceId,
    /// What it is called.
    pub mouse: String,
    /// The name of the one that was to be deleted; `None` for a new one.
    pub deleting: Option<String>,
    /// How it ended.
    pub end: Result<MacroEnd, ApiError>,
    /// Which one this is.
    pub nth: usize,
}

impl MacroDesk {
    /// How what was asked of `device` stands.
    pub(crate) fn state(&self, device: DeviceId) -> MacroState<'_> {
        match (&self.asked, &self.ended) {
            (Some((id, ask, _)), _) if *id == device => MacroState::Waiting(ask),
            (_, Some((id, ask, end))) if *id == device => MacroState::Ended(ask, end),
            (Some(_) | None, Some(_) | None) => MacroState::Nothing,
        }
    }

    pub(crate) fn begin(&mut self, device: DeviceId, position: KeyPosition, nth: usize) {
        let name = format!("Macro {nth}");
        self.draft = Some(Draft::new(device, Some(position), name, From::Buttons));
        self.ended = None;
    }

    pub(crate) fn begin_from(
        &mut self,
        device: DeviceId,
        stored: &StoredMacro,
        position: Option<KeyPosition>,
    ) {
        self.draft = Some(Draft::again(device, stored, position));
        self.ended = None;
    }

    /// Changes the one that is being made. While it is being stored it stays as it is.
    pub(crate) fn edit(&mut self, change: MacroIntent, now: Instant) {
        if self.asked.is_some() {
            return;
        }
        let Some(draft) = &mut self.draft else { return };
        match change {
            MacroIntent::Name(name) => draft.name = name.chars().take(MACRO_NAME).collect(),
            MacroIntent::Button(position) => draft.position = Some(position),
            MacroIntent::Held(held) => draft.held = held,
            MacroIntent::Times(times) => draft.times = times.clamp(1, MOST_TIMES),
            MacroIntent::Wait(step, ms) => {
                if let Some(step) = draft.steps.get_mut(step) {
                    step.wait_ms = ms.min(MOST_WAIT_MS);
                }
            }
            MacroIntent::Remove(step) if step < draft.steps.len() => {
                draft.steps.remove(step);
            }
            MacroIntent::Record(on) => draft.record(on),
            MacroIntent::Heard(pressed) if draft.recording => draft.heard(pressed, now),
            MacroIntent::Remove(_)
            | MacroIntent::Heard(_)
            | MacroIntent::New(_)
            | MacroIntent::From(_)
            | MacroIntent::Store
            | MacroIntent::Give(..)
            | MacroIntent::AskDelete(_)
            | MacroIntent::Delete
            | MacroIntent::Hide(_)
            | MacroIntent::ReadAgain => {}
        }
    }

    /// Takes in an answer, when there is one: the device it is of.
    pub(crate) fn poll(&mut self) -> Option<DeviceId> {
        let (_, _, answer) = self.asked.as_ref()?;
        let end = answer()?;
        let (device, ask, _) = self.asked.take()?;
        if let Some(draft) = &mut self.draft
            && ask == MacroAsk::Store
        {
            draft.not_kept = if end == Ok(MacroEnd::NotKept) {
                draft.not_kept.saturating_add(1)
            } else {
                0
            };
        }
        self.ended = Some((device, ask, end));
        Some(device)
    }

    /// Forgets the one that is being made, and how the last change ended: their page was left.
    pub(crate) fn leave(&mut self) {
        if self.asked.is_none() {
            self.draft = None;
        }
    }

    /// Keeps how storing the new macro or deleting one ended, when nobody saw it: that a button did not take it is told with
    /// the buttons.
    pub(crate) fn note_missed(&mut self, mouse: String) {
        let Some((device, ask, end)) = &self.ended else {
            return;
        };
        let (seen, deleting) = match ask {
            MacroAsk::Store => (MacroPage::New(*device), None),
            MacroAsk::Delete(_, name) => (MacroPage::Stored(*device), Some(name.clone())),
            MacroAsk::Give(..) | MacroAsk::Hide(..) => return,
        };
        let told = matches!(end, Ok(MacroEnd::Done | MacroEnd::ButtonNotConfirmed));
        if self.page == seen || told {
            return;
        }
        self.misses = self.misses.saturating_add(1);
        self.missed = Some(Missed {
            device: *device,
            mouse,
            deleting,
            end: end.clone(),
            nth: self.misses,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dc_api::input_devices::KeyStroke;

    use super::*;

    fn key(usage: u8) -> MacroPress {
        MacroPress::Key(KeyStroke::new(0, usage).unwrap())
    }

    fn draft() -> MacroDesk {
        let mut desk = MacroDesk::default();
        desk.begin(DeviceId::from_bytes([1; 16]), KeyPosition(4), 1);
        desk
    }

    fn waits(desk: &MacroDesk) -> Vec<u16> {
        let steps = &desk.draft.as_ref().unwrap().steps;
        steps.iter().map(|s| s.wait_ms).collect()
    }

    #[test]
    fn the_pause_before_a_key_is_the_wait_after_the_one_before() {
        let mut desk = draft();
        let start = Instant::now();
        // Nothing is heard before the click on Record.
        desk.edit(MacroIntent::Heard(vec![key(4)]), start);
        assert_eq!(waits(&desk), [0_u16; 0]);
        desk.edit(MacroIntent::Record(true), start);
        for ms in [0, 10, 240, 20_000] {
            desk.edit(
                MacroIntent::Heard(vec![key(4)]),
                start + Duration::from_millis(ms),
            );
        }
        assert_eq!(waits(&desk), [50, 200, 5_000, 50]);
        desk.edit(MacroIntent::Record(false), start);
        desk.edit(MacroIntent::Heard(vec![key(4)]), start);
        assert_eq!(waits(&desk).len(), 4);
        // Recorded again, it begins with nothing.
        desk.edit(MacroIntent::Record(true), start);
        assert_eq!(waits(&desk), [0_u16; 0]);
    }

    #[test]
    fn a_recording_ends_at_the_most_steps() {
        let mut desk = draft();
        let now = Instant::now();
        desk.edit(MacroIntent::Record(true), now);
        desk.edit(MacroIntent::Heard(vec![key(4); MOST_STEPS + 3]), now);
        let draft = desk.draft.unwrap();
        assert_eq!((draft.steps.len(), draft.recording), (MOST_STEPS, false));
    }

    #[test]
    fn a_wait_goes_in_small_steps_and_then_in_larger_ones() {
        for (from, longer, to) in [
            (0, false, 0),
            (0, true, 50),
            (950, true, 1_000),
            (1_000, true, 1_500),
            (1_500, false, 1_000),
            (1_000, false, 950),
            (5_000, true, 5_000),
        ] {
            assert_eq!(next_wait(from, longer), to, "{from} {longer}");
        }
    }

    #[test]
    fn tries_that_were_not_kept_are_counted_in_a_row() {
        let mut desk = draft();
        let mut store = |end: Result<MacroEnd, ApiError>| {
            let answer: Answer<MacroEnd> = Box::new(move || Some(end.clone()));
            desk.asked = Some((DeviceId::from_bytes([1; 16]), MacroAsk::Store, answer));
            desk.poll();
            desk.draft.as_ref().unwrap().not_kept
        };
        assert_eq!(store(Ok(MacroEnd::NotKept)), 1);
        assert_eq!(store(Ok(MacroEnd::NotKept)), 2);
        assert_eq!(store(Ok(MacroEnd::CutOff)), 0);
        assert_eq!(store(Ok(MacroEnd::NotKept)), 1);
    }

    #[test]
    fn debug_says_nothing_of_the_keys() {
        let mut desk = draft();
        let now = Instant::now();
        desk.edit(MacroIntent::Record(true), now);
        desk.edit(MacroIntent::Heard(vec![key(0x1D)]), now);
        let one = format!("{:?}", desk.draft.as_ref().unwrap().steps);
        desk.edit(MacroIntent::Record(true), now);
        desk.edit(MacroIntent::Heard(vec![key(0x04)]), now);
        assert_eq!(one, format!("{:?}", desk.draft.unwrap().steps));
        let heard = |usage| format!("{:?}", MacroIntent::Heard(vec![key(usage)]));
        assert_eq!(heard(0x1D), heard(0x04));
    }
}
