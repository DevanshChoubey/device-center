//! The two switches of "Keyboards and lights" in the app's state (design/mock/key-notes.js): what the system says of the screen and of Caps Lock,
//! and lights that go off with the screen. The rules are `dc_api::scenes::Play`, as for games, with a file of its own.
//!
//! The system is asked only while a switch is on, or while the page that shows the switches is open.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use dc_api::desktop::polled::{Polled, Said};
use dc_api::input_devices::once_each;
use dc_api::scenes::{Act, Item, Play, SCREEN_OFF, Stands, dark};
use dc_core::DeviceId;

use super::AppCore;
use super::scenes::Written;
use crate::route::Route;
use crate::scenes::OnDisk;

/// How long closing the app waits for the lights to come back. What takes longer comes back at the next start.
const CLOSE_WITHIN: Duration = Duration::from_secs(4);
/// How long the note is shown.
const SHOWN_FOR: Duration = Duration::from_millis(1_600);

/// Asks the system for one state, until the answer is dropped.
pub type Ask = Box<dyn Fn() -> Polled<bool>>;

/// This part of the state.
#[derive(Default)]
pub(crate) struct DarkLights {
    ask_screen: Option<Ask>,
    ask_caps: Option<Ask>,
    screen: Option<Polled<bool>>,
    caps: Option<Polled<bool>>,
    /// What was said of the screen and of Caps Lock when it was last looked at.
    said: [Option<Said<bool>>; 2],
    /// What Caps Lock was then.
    caps_was: Option<bool>,
    /// What the note says, and since when.
    note: Option<(bool, Instant)>,
    play: Option<Play>,
    /// What was sent and has no answer.
    sent: BTreeMap<DeviceId, Item>,
    /// The devices that are read.
    reading: BTreeSet<DeviceId>,
    closing: Option<Instant>,
}

/// How one of the two switches stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// It can be turned on and off.
    Switch(bool),
    /// This system does not say it.
    NotHere,
}

impl DarkLights {
    /// Whether the lights are off, or on their way: nothing else changes them by itself meanwhile.
    pub(super) fn is_on(&self) -> bool {
        self.play.as_ref().is_some_and(Play::is_on)
    }

    pub(super) fn changed_by_hand(&mut self, id: DeviceId, item: &Item) {
        if let Some(play) = &mut self.play {
            play.changed_by_hand(id, item);
        }
    }
}

fn follow(slot: &mut Option<Polled<bool>>, ask: Option<&Ask>, wanted: bool) {
    match (wanted, &slot) {
        (true, None) => *slot = ask.map(|ask| ask()),
        (false, Some(_)) => *slot = None,
        (true, Some(_)) | (false, None) => {}
    }
}

fn stand(said: Option<&Polled<bool>>, on: bool) -> Stand {
    match said.map(Polled::said) {
        Some(Said::NotHere) => Stand::NotHere,
        Some(Said::NotYet | Said::Is(_)) | None => Stand::Switch(on),
    }
}

impl AppCore {
    /// Lets the app ask the system for the screen and for Caps Lock, once the person wants that. `None`: this desktop does not let it show the note.
    pub fn watch_keys_and_screen_with(&mut self, screen: Ask, caps: Option<Ask>) {
        self.dark.ask_screen = Some(screen);
        self.dark.ask_caps = caps;
    }

    /// How the switch of the note stands.
    #[must_use]
    pub fn caps_note(&self) -> Stand {
        if self.dark.ask_caps.is_none() {
            return Stand::NotHere;
        }
        stand(self.dark.caps.as_ref(), self.settings.prefs().caps_note)
    }

    /// How the switch of the lights stands.
    #[must_use]
    pub fn dark_lights(&self) -> Stand {
        if self.dark.ask_screen.is_none() {
            return Stand::NotHere;
        }
        stand(
            self.dark.screen.as_ref(),
            self.settings.prefs().dark_with_screen,
        )
    }

    /// How many of the devices that are here go dark, and how many have a light.
    #[must_use]
    pub fn dark_count(&self) -> (usize, usize) {
        let dark = dark(&self.scene_places(), &once_each(self.input_devices.list()));
        (dark.can, dark.lit)
    }

    /// What the note about Caps Lock says now, if it is to be seen.
    #[must_use]
    pub fn caps_says(&self) -> Option<bool> {
        self.dark.note.map(|(on, _)| on)
    }

    /// Whether there can be a note, so that its window is to be there.
    #[must_use]
    pub fn wants_caps_note(&self) -> bool {
        self.caps_note() == Stand::Switch(true)
    }

    /// When the note goes, from now.
    pub(super) fn note_ends_in(&self) -> Option<Duration> {
        let (_, since) = self.dark.note?;
        Some(SHOWN_FOR.saturating_sub(since.elapsed()))
    }

    fn look_at_caps(&mut self, now: Instant) -> bool {
        let wanted = self.settings.prefs().caps_note;
        let said = self.dark.caps.as_ref().map(Polled::said);
        let is = match said {
            Some(Said::Is(on)) if wanted => Some(on),
            Some(Said::Is(_) | Said::NotYet | Said::NotHere) | None => None,
        };
        let was = std::mem::replace(&mut self.dark.caps_was, is);
        let before = self.dark.note;
        match (was, is) {
            (Some(was), Some(on)) if was != on => self.dark.note = Some((on, now)),
            (_, None) => self.dark.note = None,
            (_, Some(_)) => {}
        }
        let over = |(_, since): (bool, Instant)| now.saturating_duration_since(since) >= SHOWN_FOR;
        if self.dark.note.is_some_and(over) {
            self.dark.note = None;
        }
        before != self.dark.note
    }

    /// What the system says. The answers are dropped once nobody wants them.
    pub(super) fn tick_keys_and_screen(&mut self) -> bool {
        let page = self.route == Route::Settings;
        let prefs = self.settings.prefs();
        let dark = &mut self.dark;
        follow(
            &mut dark.screen,
            dark.ask_screen.as_ref(),
            page || prefs.dark_with_screen,
        );
        follow(
            &mut dark.caps,
            dark.ask_caps.as_ref(),
            page || prefs.caps_note,
        );
        let said = [&dark.screen, &dark.caps].map(|p| p.as_ref().map(Polled::said));
        let news = std::mem::replace(&mut dark.said, said) != said;
        self.look_at_caps(Instant::now()) | news
    }

    /// The answers of the devices and the disk. Before the scenes, as for games.
    pub(super) fn tick_dark_answers(&mut self, writes: &[Written]) -> bool {
        if let Some(OnDisk(held)) = self.scenes.take_dark() {
            self.dark.play = Some(Play::of_the_screen(held));
        }
        let Some(mut play) = self.dark.play.take() else {
            return false;
        };
        let mut changed = false;
        for written in self.scenes.take_dark_holds() {
            if let Some((id, item)) = play.kept(written) {
                self.send_for_dark(&mut play, id, item);
            }
            changed = true;
        }
        let read: Vec<DeviceId> = self.dark.reading.iter().copied().collect();
        for id in read {
            if self.input_devices.reads_aside(id) {
                continue;
            }
            let answer = self.input_devices.aside_ended(id).cloned();
            play.was_read(id, &answer.unwrap_or(Ok(())));
            self.dark.reading.remove(&id);
            changed = true;
        }
        for (id, item) in std::mem::take(&mut self.dark.sent) {
            let Some(answer) = self.answer_to(id, &item, writes) else {
                self.dark.sent.insert(id, item);
                continue;
            };
            self.answered_program(id, &answer);
            if let Some(Act::Keep(held)) = play.answered(id, &item, &answer, &self.scene_places()) {
                self.scenes.hold_dark(held);
            }
            changed = true;
        }
        self.dark.play = Some(play);
        changed
    }

    /// What is due: the lights go off with the screen, and come back with it.
    pub(super) fn tick_dark(&mut self) -> bool {
        let Some(mut play) = self.dark.play.take() else {
            return false;
        };
        let off = self.dark.screen.as_ref().map(Polled::said) == Some(Said::Is(true));
        if off && self.settings.prefs().dark_with_screen {
            play.looked(&[SCREEN_OFF.to_owned()]);
        } else {
            // At once: a screen that is on says so for certain, unlike a program that is missing in one look.
            play.no_looks();
        }
        let mut changed = false;
        if !play.is_quiet() && !play.waits_for_disk() {
            let places = self.scene_places();
            play.bring_back(&places);
            // One that did not take a change is left alone when the lights go off, never when they come back.
            let goes_off = matches!(play.stands(), Stands::On(..) | Stands::Nothing);
            let alone = if goes_off {
                self.left_alone()
            } else {
                BTreeSet::new()
            };
            let resting = self.resting();
            let now = self.clock.now();
            let library = dark(&places, &once_each(self.input_devices.list())).library;
            let busy =
                |id| self.busy(id) || self.dark.sent.contains_key(&id) || self.games.sent_to(id);
            let due = play.due(&library, &places, now, (&resting, &alone), &busy);
            changed |= !due.is_empty();
            for act in due {
                match act {
                    Act::Read(id) => {
                        self.input_devices.read_aside(id, false);
                        self.dark.reading.insert(id);
                    }
                    Act::Keep(held) => self.scenes.hold_dark(held),
                    Act::Set(id, item) => self.send_for_dark(&mut play, id, item),
                }
            }
        }
        self.dark.play = Some(play);
        changed
    }

    fn send_for_dark(&mut self, play: &mut Play, id: DeviceId, item: Item) {
        if self.send_item(id, &item, true) {
            self.dark.sent.insert(id, item);
        } else {
            let gone = Err(dc_api::ApiError::NotConnected);
            // Nothing was confirmed, so there is nothing to keep.
            let _nothing = play.answered(id, &item, &gone, &[]);
        }
    }

    /// The app is about to close: the lights come back first. Whether it has to wait for that.
    pub(super) fn close_dark(&mut self) -> bool {
        let places = self.scene_places();
        let Some(play) = &mut self.dark.play else {
            return false;
        };
        let until = *self.dark.closing.get_or_insert_with(|| {
            play.close(&places);
            let now = Instant::now();
            now.checked_add(CLOSE_WITHIN).unwrap_or(now)
        });
        !play.is_done() && Instant::now() < until
    }

    /// Turns the note on or off.
    pub(crate) fn set_caps_note(&mut self, on: bool) {
        self.settings.update(|p| p.caps_note = on);
    }

    /// Has lights go off with the screen, or not.
    pub(crate) fn set_dark_with_screen(&mut self, on: bool) {
        self.settings.update(|p| p.dark_with_screen = on);
    }
}
