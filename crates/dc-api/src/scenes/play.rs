//! What a game changes, and how it goes back. It sends nothing itself: the app asks it what to do and tells it the answers.
//!
//! - Before anything is sent, the value the device has is on the disk ([`Held`]). Without that nothing is sent.
//! - At the end of the game, when the app closes, and at the next start after a crash, each value goes back, once, where the
//!   device still has the one of the game. What the person changed meanwhile stays.
//! - What did not go back is named, and stays on the disk until the person asks for it, or the device says the old value.
//! - When two games run, the one that was started last counts. A game must be missing in two looks to have ended.
//! - A device that slept or was off forgets what it does not store. When it is back during the same game and says the old
//!   value, it gets the game's once more ([`AGAIN_AN_HOUR`]), but only if it had the game's when it was last seen before.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use dc_core::{DeviceId, Timestamp};
use serde::{Deserialize, Serialize};

use super::file::{FileError, MAX_BYTES};
use super::item::{Item, Memory};
use super::library::{Group, Library, MAX_ITEMS};
use super::place::Place;
use super::run::{By, Do, Run, State, Why};
use super::store::StoreError;
use super::words;
use crate::disk;
use crate::{ApiError, WriteOutcome};

/// The file of the values from before a game, in the data folder.
pub const HELD_FILE: &str = "games-before.json";
/// Why nothing is set when the disk cannot be written.
const NOT_KEPT: &str = "the value from before could not be saved on this computer";
/// How often in an hour a device gets the values of a game again after it was away.
pub(super) const AGAIN_AN_HOUR: usize = 6;
const HOUR_MS: i64 = 3_600_000;
/// How long the devices have to appear after the start of the app, before what a crash left goes back.
const APPEAR_MS: i64 = 30_000;
/// How often the devices with values of a game are read while it runs, to notice that they forgot them.
const LOOK_MS: i64 = 120_000;

/// One value that a game set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldItem {
    /// The device.
    pub id: DeviceId,
    /// What it was called, for when it is not here.
    pub device: String,
    /// What it was set to before.
    pub before: Item,
    /// What the game set, as the device said it afterwards.
    pub now: Item,
    /// Whether the device is known to forget it without power, so that it may get it again.
    pub forgets: bool,
    /// Whether it could not go back when the game ended: it waits for the person.
    pub waits: bool,
}

/// What a game changed, as it is on the disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    /// The game's name in the person's list.
    pub game: String,
    /// The values, in the order they were set.
    pub items: Vec<HeldItem>,
}

/// What `file` in `dir` holds, [`HELD_FILE`] or [`super::DARK_FILE`]; `None` when nothing is held.
///
/// # Errors
/// [`StoreError`].
pub fn load_held(dir: &Path, file: &str) -> Result<Option<Held>, StoreError> {
    crate::ui_guard::may_block("scenes::load_held");
    let bytes = match disk::read(&dir.join(file), MAX_BYTES) {
        Ok(bytes) => bytes.ok_or(FileError::NotOurs)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let held: Held = serde_json::from_slice(&bytes).map_err(|_| FileError::NotOurs)?;
    let sound = |i: &HeldItem| {
        let game = |item: &Item| Group::Games.takes(item) && super::models::in_range(item);
        game(&i.before) && game(&i.now) && words::title(&i.before) == words::title(&i.now)
    };
    if held.items.len() > MAX_ITEMS || !held.items.iter().all(sound) {
        return Err(FileError::NotOurs.into());
    }
    Ok(Some(held).filter(|h| !h.items.is_empty()))
}

/// Keeps `held` in `file` of `dir`, or that nothing is held.
///
/// # Errors
/// [`StoreError::Io`].
pub fn save_held(dir: &Path, file: &str, held: Option<&Held>) -> Result<(), StoreError> {
    crate::ui_guard::may_block("scenes::save_held");
    let Some(held) = held.filter(|h| !h.items.is_empty()) else {
        return match std::fs::remove_file(dir.join(file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            Ok(()) | Err(_) => Ok(()),
        };
    };
    let text = serde_json::to_string_pretty(held).map_err(|_| FileError::NotOurs)?;
    Ok(disk::replace(dir, file, &text)?)
}

/// What to do now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Read the settings of this device, then call [`Play::was_read`].
    Read(DeviceId),
    /// Keep this on the disk ([`save_held`]), then call [`Play::kept`].
    Keep(Option<Held>),
    /// Send this change in the form that is not stored, then call [`Play::answered`].
    Set(DeviceId, Item),
}

/// A value that did not go back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// The device.
    pub device: String,
    /// The setting.
    pub title: String,
}

/// How it stands, for the pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands<'a> {
    /// No game is on, and nothing is to be said.
    Nothing,
    /// A game is on; whether its values could not be kept, so that nothing was changed.
    On(&'a str, &'a Run, bool),
    /// It ended, and its values go back.
    GoingBack(&'a str, &'a Run),
    /// It ended, and this is what came of it.
    Ended(&'a str, &'a Run),
}

/// What the devices have now of the game that is on ([`Play::standing`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// How many settings.
    pub set: usize,
    /// Of how many.
    pub of: usize,
    /// What is to be said of the others, a sentence each.
    pub notes: Vec<String>,
}

impl Standing {
    /// "1 of 2 set."
    #[must_use]
    pub fn line(&self) -> String {
        format!("{} of {} set.", self.set, self.of)
    }

    /// What becomes of them, if there are any.
    #[must_use]
    pub fn end(&self) -> Option<&'static str> {
        match self.set {
            0 => None,
            1 => Some("It goes back when the game ends."),
            _ => Some("They go back when it ends."),
        }
    }
}

/// What the app is doing for the games.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Phase {
    /// The app started and waits for the first look and for its devices.
    #[default]
    Waking,
    /// No game is on.
    Idle,
    /// A game's values are put on, or are.
    On(Run),
    /// They go back.
    Back(Run),
    /// They went back, as far as they could.
    Ended(Run),
}

/// How far the reading of a device is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Look {
    /// None is on its way.
    #[default]
    Rests,
    /// It was asked for.
    Asked,
    /// It is there, and nobody looked at it yet.
    Answered,
}

/// What a device said when it was last looked at during a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Watched {
    /// It had every value of the game.
    had_all: bool,
    /// It was away since.
    away: bool,
    /// How far a reading of it is.
    look: Look,
    /// When it is read again.
    look_at: i64,
    /// When it got the values again.
    again: Vec<i64>,
}

/// Whether the devices are read meanwhile, to notice that they forgot their values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Care {
    #[default]
    Looks,
    Rests,
}

/// The games in the app's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Play {
    /// The followed games that run, in the order they started.
    running: Vec<String>,
    /// Those that were missing in the last look.
    missing: BTreeSet<String>,
    looked: bool,
    woke_at: Option<Timestamp>,
    phase: Phase,
    held: Option<Held>,
    /// What waits for the disk.
    keeping: Option<(DeviceId, Item)>,
    /// How many writings the disk has not answered.
    writing: usize,
    /// Whether the last writing failed: nothing more is set for this game.
    not_kept: bool,
    /// The devices with values of the game.
    watched: BTreeMap<DeviceId, Watched>,
    /// Those that get them again.
    again: Option<Run>,
    /// The last device that got them again, and when.
    again_at: Option<(DeviceId, Timestamp)>,
    /// What the person changed here during the game.
    by_hand: BTreeSet<(DeviceId, String)>,
    closing: bool,
    /// See [`Play::of_the_screen`].
    care: Care,
    /// The devices that got back what was left once they were here again.
    returned: BTreeSet<DeviceId>,
}

/// What the device says now of the setting of `item`.
fn says(places: &[Place], id: DeviceId, item: &Item) -> Option<Item> {
    let place = places.iter().find(|p| p.id == id && p.away.is_none())?;
    let title = words::title(item);
    let found = place.found.iter().find(|f| f.title == title)?;
    found.now.clone().ok()
}

fn has(place: &Place, item: &Item) -> bool {
    let title = words::title(item);
    let mut found = place.found.iter();
    found.any(|f| f.title == title && f.now.as_ref() == Ok(item))
}

impl Play {
    /// The games with what the disk still holds.
    #[must_use]
    pub fn new(held: Option<Held>) -> Self {
        Self {
            phase: match held {
                Some(_) => Phase::Waking,
                None => Phase::Idle,
            },
            held,
            ..Self::default()
        }
    }

    /// The lights of the screen ([`super::dark`]) with what the disk still holds. No device is read meanwhile: that could keep it awake all night.
    #[must_use]
    pub fn of_the_screen(held: Option<Held>) -> Self {
        Self {
            care: Care::Rests,
            ..Self::new(held)
        }
    }

    /// A light that did not come back, as of a keyboard that slept when the screen came on, gets it when its device is here again, once for each
    /// time. Nobody is asked: a dark keyboard says nothing of why.
    pub fn bring_back(&mut self, places: &[Place]) {
        let here = |id: &DeviceId| places.iter().any(|p| p.id == *id && p.away.is_none());
        self.returned.retain(here);
        if !matches!(self.phase, Phase::Ended(_) | Phase::Idle) || self.closing {
            return;
        }
        let waits = self.held.iter().flat_map(|h| &h.items);
        let waits = waits.filter(|i| i.waits).map(|i| i.id);
        let back: BTreeSet<DeviceId> = waits
            .filter(|id| here(id) && !self.returned.contains(id))
            .collect();
        if !back.is_empty() {
            self.returned.extend(back);
            self.put_back(places);
        }
    }

    /// One look: these of the followed games run.
    pub fn looked(&mut self, running: &[String]) {
        self.looked = true;
        self.running
            .retain(|g| running.contains(g) || self.missing.insert(g.clone()));
        for game in running {
            self.missing.remove(game);
            if !self.running.contains(game) {
                self.running.push(game.clone());
            }
        }
        let still = &self.running;
        self.missing.retain(|g| still.contains(g));
    }

    /// Nobody looks any more: the person turned it off, or the system does not show its programs.
    pub fn no_looks(&mut self) {
        self.running.clear();
        self.missing.clear();
        self.looked = true;
    }

    /// The game whose values should be on.
    fn wish<'a>(&'a self, library: &Library) -> Option<&'a str> {
        if self.closing {
            return None;
        }
        let follows = |g: &&String| library.get(Group::Games, g).is_some_and(|s| s.by_program);
        self.running.iter().rev().find(follows).map(String::as_str)
    }

    /// The other followed games that run beside the one that counts.
    #[must_use]
    pub fn others(&self) -> Vec<&str> {
        let on = match self.stands() {
            Stands::On(name, ..) => name,
            Stands::Nothing | Stands::GoingBack(..) | Stands::Ended(..) => return Vec::new(),
        };
        let all = self.running.iter().map(String::as_str);
        all.filter(|g| *g != on).collect()
    }

    /// The last device that slept or was off during this game and got its values again, and when.
    #[must_use]
    pub const fn set_again(&self) -> Option<(DeviceId, Timestamp)> {
        self.again_at
    }

    /// How it stands.
    #[must_use]
    pub fn stands(&self) -> Stands<'_> {
        match &self.phase {
            Phase::Waking | Phase::Idle => Stands::Nothing,
            Phase::On(run) => Stands::On(run.name(), run, self.not_kept),
            Phase::Back(run) => Stands::GoingBack(run.name(), run),
            Phase::Ended(run) => Stands::Ended(run.name(), run),
        }
    }

    /// What of the game that is on the devices have now, as far as this app knows (rule A1): not what was set once.
    #[must_use]
    pub fn standing(&self, places: &[Place]) -> Option<Standing> {
        let Phase::On(run) = &self.phase else {
            return None;
        };
        let (mut set, mut notes) = (0_usize, run.failures());
        for step in run.steps().iter().filter(|s| s.state == State::Set) {
            let place = places.iter().find(|p| Some(p.id) == step.id);
            let away = place.map_or(Some("is not here"), |p| p.away);
            let by_hand = step
                .id
                .is_some_and(|id| self.by_hand.contains(&(id, step.title.clone())));
            let note = if let Some(words) = away {
                format!("{} {words} now.", step.device)
            } else if by_hand && place.is_some_and(|p| !has(p, &step.item)) {
                let (title, device) = (&step.title, &step.device);
                format!("You changed {title} on {device} yourself, so it stays.")
            } else {
                set = set.saturating_add(1);
                continue;
            };
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        Some(Standing {
            set,
            of: run.count().1,
            notes,
        })
    }

    /// Whether there is nothing to do and nothing to look at: no game is on or runs, and nothing is held.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        matches!(self.phase, Phase::Idle | Phase::Ended(_))
            && self.held.is_none()
            && self.running.is_empty()
    }

    /// Whether the values of a game are on, so that the program in front switches nothing.
    #[must_use]
    pub fn is_on(&self) -> bool {
        matches!(self.phase, Phase::On(_) | Phase::Back(_))
    }

    /// What did not go back, and waits for the person.
    #[must_use]
    pub fn left(&self) -> Vec<Left> {
        let items = self.held.iter().flat_map(|h| &h.items);
        let all = items.filter(|i| i.waits).map(|i| Left {
            device: i.device.clone(),
            title: words::title(&i.before),
        });
        all.collect()
    }

    /// The game of [`Play::left`].
    #[must_use]
    pub fn left_by(&self) -> Option<&str> {
        self.held.as_ref().map(|h| h.game.as_str())
    }

    /// The person asks for what did not go back.
    pub fn put_back(&mut self, places: &[Place]) {
        if matches!(self.phase, Phase::Ended(_) | Phase::Idle) {
            for item in self.held.iter_mut().flat_map(|h| &mut h.items) {
                item.waits = false;
            }
            self.go_back(places);
        }
    }

    /// The person has seen how the last game ended.
    pub fn seen(&mut self) {
        if matches!(self.phase, Phase::Ended(_)) {
            self.phase = Phase::Idle;
        }
    }

    /// The app closes: everything goes back now.
    pub fn close(&mut self, places: &[Place]) {
        self.closing = true;
        if matches!(self.phase, Phase::On(_)) {
            self.go_back(places);
        }
    }

    /// Whether nothing is on its way, so that the app can close. What waits for the noise control's rest does not hold it: it
    /// goes back at the next start.
    #[must_use]
    pub fn is_done(&self) -> bool {
        match &self.phase {
            Phase::Waking | Phase::Idle | Phase::Ended(_) => self.keeping.is_none(),
            Phase::On(_) => false,
            Phase::Back(run) => run.done() || run.only_waits(),
        }
    }

    fn go_back(&mut self, places: &[Place]) {
        let Some(held) = &self.held else {
            self.phase = Phase::Idle;
            return;
        };
        // What waits for the person since an earlier game still does.
        let mine = held.items.iter().filter(|i| !i.waits);
        let mine: Vec<HeldItem> = mine.cloned().collect();
        self.phase = Phase::Back(Run::back(&held.game, &mine, places));
        self.again = None;
        self.keeping = None;
        self.watched.clear();
    }

    /// What to do now. Each act is to be done once. `resting`: devices whose noise control was changed a short while ago;
    /// `alone`: those that did not take the last change nobody asked for by hand; `busy`: another change of it waits.
    pub fn due(
        &mut self,
        library: &Library,
        places: &[Place],
        now: Timestamp,
        limits: (&BTreeSet<DeviceId>, &BTreeSet<DeviceId>),
        busy: &dyn Fn(DeviceId) -> bool,
    ) -> Vec<Act> {
        if self.keeping.is_some() {
            return Vec::new();
        }
        self.wake(places, now);
        self.turn(library, places);
        // With every device away nothing is left to wait for.
        if matches!(&self.phase, Phase::Back(run) if run.done()) {
            self.end_back();
        }
        let mut acts = self.forget_what_is_back(places);
        acts.extend(self.watch(places, now, busy));
        let run = match &mut self.phase {
            Phase::Waking | Phase::Idle | Phase::Ended(_) => return acts,
            Phase::On(run) if run.done() => match &mut self.again {
                Some(run) => run,
                None => return acts,
            },
            Phase::On(run) | Phase::Back(run) => run,
        };
        run.rest(limits.0.clone());
        run.leave_alone(limits.1.clone());
        for step in run.due(places, busy) {
            acts.push(match step {
                Do::Read(id) => Act::Read(id),
                Do::Set(id, item) => match self.keep_before(id, &item, places) {
                    None => Act::Set(id, item),
                    Some(act) => {
                        // One file: the devices behind this one wait for the next call.
                        self.keeping = Some((id, item));
                        acts.push(act);
                        break;
                    }
                },
            });
        }
        acts
    }

    /// Whether another call of [`Play::due`] is worth making at once.
    #[must_use]
    pub fn waits_for_disk(&self) -> bool {
        self.keeping.is_some()
    }

    /// After the start: a game that still runs goes on, and what a crash left goes back once the devices are here.
    fn wake(&mut self, places: &[Place], now: Timestamp) {
        if self.phase != Phase::Waking {
            return;
        }
        let Some(held) = &self.held else {
            self.phase = Phase::Idle;
            return;
        };
        if held.items.iter().all(|i| i.waits) {
            self.phase = Phase::Idle;
            return;
        }
        if !self.looked {
            return;
        }
        let since = self.woke_at.get_or_insert(now).as_millis();
        let here = |i: &HeldItem| places.iter().any(|p| p.id == i.id && p.away.is_none());
        let waited = now.as_millis().saturating_sub(since) >= APPEAR_MS;
        if !waited && !held.items.iter().filter(|i| !i.waits).all(here) {
            return;
        }
        if self.running.last() == Some(&held.game) {
            // Its values are on, or are set where a device has forgotten them.
            self.phase = Phase::Idle;
            return;
        }
        self.go_back(places);
    }

    /// Goes from one game to another, or to none.
    fn turn(&mut self, library: &Library, places: &[Place]) {
        let wish = self.wish(library).map(str::to_owned);
        match &self.phase {
            Phase::On(run) if wish.as_deref() == Some(run.name()) => return,
            Phase::On(run) => {
                // Its last answer first: a change on its way is not known to have been taken.
                let sent = |r: &Run| r.steps().iter().any(|s| s.state == State::Sent);
                if !sent(run) && !self.again.as_ref().is_some_and(sent) {
                    self.go_back(places);
                }
                return;
            }
            Phase::Back(run) if run.done() => self.end_back(),
            // What waits for its turn on some headphones is taken over by the next game.
            Phase::Back(run) if run.only_waits() && wish.is_some() => {}
            Phase::Waking | Phase::Back(_) => return,
            Phase::Idle | Phase::Ended(_) => {}
        }
        let scene = wish.and_then(|name| library.get(Group::Games, &name));
        if let Some(scene) = scene {
            if let Some(held) = &mut self.held {
                held.game.clone_from(&scene.name);
            }
            self.not_kept = false;
            self.by_hand.clear();
            self.watched.clear();
            self.again_at = None;
            self.phase = Phase::On(Run::new(scene, places, By::Game));
        }
    }

    /// Every value that could go back did: what is left is for the person.
    fn end_back(&mut self) {
        let Phase::Back(run) = &self.phase else {
            return;
        };
        self.phase = Phase::Ended(run.clone());
    }

    /// Drops what needs no putting back any more, and has the disk forget it: what went back, what the person changed, and
    /// what a device that waits for the person says it has again.
    fn forget_what_is_back(&mut self, places: &[Place]) -> Vec<Act> {
        let Some(held) = &mut self.held else {
            return Vec::new();
        };
        let before = held.items.clone();
        match &self.phase {
            Phase::Waking | Phase::On(_) => return Vec::new(),
            Phase::Back(run) | Phase::Ended(run) if !run.steps().is_empty() => {
                let over = |i: &HeldItem| {
                    let title = words::title(&i.before);
                    let step = run
                        .steps()
                        .iter()
                        .find(|s| s.id == Some(i.id) && words::title(&s.item) == title);
                    step.is_some_and(|s| matches!(s.state, State::Set | State::Not(Why::Changed)))
                };
                held.items.retain(|i| !over(i));
            }
            Phase::Idle | Phase::Back(_) | Phase::Ended(_) => {}
        }
        if matches!(self.phase, Phase::Ended(_)) && !self.closing {
            for item in &mut held.items {
                item.waits = true;
            }
        }
        held.items
            .retain(|i| !i.waits || says(places, i.id, &i.before).as_ref() != Some(&i.before));
        if held.items.is_empty() {
            self.held = None;
            return vec![self.keep()];
        }
        if held.items == before {
            return Vec::new();
        }
        vec![self.keep()]
    }

    fn keep(&mut self) -> Act {
        self.writing = self.writing.saturating_add(1);
        Act::Keep(self.held.clone())
    }

    /// The value the device has, to be kept before `item` is sent; `None` when the disk has it, or on the way back.
    fn keep_before(&mut self, id: DeviceId, item: &Item, places: &[Place]) -> Option<Act> {
        let Phase::On(run) = &self.phase else {
            return None;
        };
        let title = words::title(item);
        let is = |i: &&HeldItem| i.id == id && words::title(&i.before) == title;
        let now = says(places, id, item)?;
        let mut held = self.held.clone().unwrap_or_else(|| Held {
            game: run.name().to_owned(),
            items: Vec::new(),
        });
        if let Some(old) = held.items.iter().find(is) {
            // Left by an earlier game: its value from before is the person's, unless they chose another since.
            if old.now == now || old.before == now {
                let mut old = old.clone();
                old.now = item.clone();
                old.waits = false;
                if held.items.contains(&old) {
                    return None;
                }
                held.items.retain(|i| !is(&i));
                held.items.push(old);
                self.held = Some(held);
                return Some(self.keep());
            }
            held.items.retain(|i| !is(&i));
        }
        let device = places.iter().find(|p| p.id == id);
        let found = device.and_then(|p| p.found.iter().find(|f| f.title == title));
        held.items.push(HeldItem {
            id,
            device: device.map_or_else(String::new, |p| p.name.clone()),
            before: now,
            now: item.clone(),
            forgets: item.memory(found.and_then(|f| f.kept(item))) == Memory::NotStored,
            waits: false,
        });
        self.held = Some(held);
        Some(self.keep())
    }

    /// The disk has what was asked, or could not be written. The change that waited for it, to be sent now.
    pub fn kept(&mut self, written: bool) -> Option<(DeviceId, Item)> {
        self.writing = self.writing.saturating_sub(1);
        // The last writing has everything the ones before it had.
        if self.writing > 0 {
            return None;
        }
        let (id, item) = self.keeping.take()?;
        if written {
            return Some((id, item));
        }
        self.not_kept = true;
        if let Some(held) = &mut self.held {
            let title = words::title(&item);
            held.items
                .retain(|i| i.id != id || words::title(&i.before) != title);
        }
        let error = ApiError::Refused { reason: NOT_KEPT };
        if let Phase::On(run) = &mut self.phase {
            run.answered(id, &Err(error.clone()));
            run.give_up(&error);
        }
        self.again = None;
        None
    }

    /// The reading of [`Act::Read`] ended.
    pub fn was_read(&mut self, id: DeviceId, result: &Result<(), ApiError>) {
        if let Some(watched) = self.watched.get_mut(&id)
            && watched.look == Look::Asked
        {
            watched.look = Look::Answered;
        }
        for run in self.runs() {
            run.was_read(id, result);
        }
    }

    fn runs(&mut self) -> impl Iterator<Item = &mut Run> {
        let main = match &mut self.phase {
            Phase::On(run) | Phase::Back(run) => Some(run),
            Phase::Waking | Phase::Idle | Phase::Ended(_) => None,
        };
        main.into_iter().chain(&mut self.again)
    }

    /// The device answered a change. What it says now is what goes back later; the disk hears of it.
    pub fn answered(
        &mut self,
        id: DeviceId,
        item: &Item,
        result: &Result<WriteOutcome, ApiError>,
        places: &[Place],
    ) -> Option<Act> {
        for run in self.runs() {
            run.answered(id, result);
        }
        let on = matches!(self.phase, Phase::On(_));
        let says =
            // One that was not stored is there all the same, so it has to go back.
            says(places, id, item).filter(|_| {
                let there = Ok(WriteOutcome::Confirmed);
                on && (*result == there || *result == Ok(WriteOutcome::NotStored))
            })?;
        let title = words::title(item);
        let held = self.held.as_mut()?;
        let one = held
            .items
            .iter_mut()
            .find(|i| i.id == id && words::title(&i.before) == title)?;
        if one.now == says {
            return None;
        }
        one.now = says;
        Some(self.keep())
    }

    /// The person changed this setting here: it does not get the game's value again.
    pub fn changed_by_hand(&mut self, id: DeviceId, item: &Item) {
        for run in self.runs() {
            run.changed_by_hand(id, item);
        }
        self.by_hand.insert((id, words::title(item)));
    }

    /// Looks after the devices that have values of the game and forget them.
    fn watch(
        &mut self,
        places: &[Place],
        now: Timestamp,
        busy: &dyn Fn(DeviceId) -> bool,
    ) -> Vec<Act> {
        let (Phase::On(run), Some(held)) = (&self.phase, &self.held) else {
            return Vec::new();
        };
        if !run.done() || self.not_kept || self.care == Care::Rests {
            return Vec::new();
        }
        if self.again.as_ref().is_some_and(Run::done) {
            self.again = None;
        }
        let now = now.as_millis();
        let mut acts = Vec::new();
        let ids: BTreeSet<DeviceId> = held
            .items
            .iter()
            .filter(|i| i.forgets)
            .map(|i| i.id)
            .collect();
        for id in ids {
            let mine: Vec<&HeldItem> = held
                .items
                .iter()
                .filter(|i| i.id == id && i.forgets)
                .collect();
            let has = |f: &dyn Fn(&HeldItem) -> bool| mine.iter().all(|i| f(i));
            let new = !self.watched.contains_key(&id);
            let watched = self.watched.entry(id).or_default();
            if new {
                watched.look_at = now.saturating_add(LOOK_MS);
                watched.had_all = has(&|i| says(places, id, &i.now).as_ref() == Some(&i.now));
            }
            if places.iter().all(|p| p.id != id || p.away.is_some()) {
                watched.away = true;
                watched.look = Look::Rests;
                watched.look_at = now;
                continue;
            }
            if watched.look == Look::Asked || self.again.is_some() || busy(id) {
                continue;
            }
            if watched.look_at <= now {
                watched.look_at = now.saturating_add(LOOK_MS);
                watched.look = Look::Asked;
                acts.push(Act::Read(id));
                continue;
            }
            if watched.look != Look::Answered {
                continue;
            }
            watched.look = Look::Rests;
            let all_now = has(&|i| says(places, id, &i.now).as_ref() == Some(&i.now));
            let all_before = has(&|i| says(places, id, &i.now).as_ref() == Some(&i.before));
            let by_hand = mine
                .iter()
                .any(|i| self.by_hand.contains(&(id, words::title(&i.now))));
            watched.again.retain(|at| now.saturating_sub(*at) < HOUR_MS);
            if watched.away
                && watched.had_all
                && all_before
                && !by_hand
                && watched.again.len() < AGAIN_AN_HOUR
            {
                watched.again.push(now);
                self.again_at = Some((id, Timestamp::from_millis(now)));
                self.again = Some(Run::again(run.name(), &mine, places));
            } else {
                watched.had_all = all_now;
            }
            watched.away = false;
        }
        acts
    }

    /// When [`Play::due`] has something to do by itself.
    #[must_use]
    pub fn due_at(&self) -> Option<Timestamp> {
        match &self.phase {
            Phase::Waking => {
                let since = self.woke_at.filter(|_| self.held.is_some())?;
                Some(Timestamp::from_millis(
                    since.as_millis().saturating_add(APPEAR_MS),
                ))
            }
            Phase::On(_) => {
                let looks = self
                    .watched
                    .values()
                    .filter(|w| w.look != Look::Asked && !w.away);
                looks.map(|w| w.look_at).min().map(Timestamp::from_millis)
            }
            Phase::Idle | Phase::Back(_) | Phase::Ended(_) => None,
        }
    }

    /// Whether a run waits for the rest of the noise control.
    #[must_use]
    pub fn only_waits(&self) -> bool {
        match &self.phase {
            Phase::On(run) | Phase::Back(run) => !run.done() && run.only_waits(),
            Phase::Waking | Phase::Idle | Phase::Ended(_) => false,
        }
    }

    /// Whether a change of `item` counts for the rest of the noise control.
    #[must_use]
    pub fn rests(item: &Item) -> bool {
        item.memory(None) == Memory::Often
    }
}
