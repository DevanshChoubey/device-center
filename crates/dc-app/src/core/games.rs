//! Games in the app's state (design/mock/games.js): when the system is asked which of them run, what is sent for them and what
//! goes back. The rules are `dc_api::scenes::Play`; which programs run is `dc_api::desktop::running`.
//!
//! The system is only asked while a game is switched on, or while the person adds one by starting it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use dc_api::desktop::running::{Running, RunningState, Started, in_sandbox};
use dc_api::scenes::{Act, Group, Item, Left, Play, Sign, Standing, Stands};
use dc_core::DeviceId;

use super::AppCore;
use super::scenes::{Written, draft};
use crate::route::Route;
use crate::scenes::{Kept, OnDisk, ScenesPage};
use crate::screens::games::GameIntent;

/// How long closing the app waits for the values from before a game to go back. What takes longer goes back at the next start.
const CLOSE_WITHIN: Duration = Duration::from_secs(4);

/// The games' part of the state.
#[derive(Default)]
pub(crate) struct Games {
    /// How the system is asked; none in a replay.
    start: Option<Box<dyn Fn(Vec<Sign>) -> Running>>,
    /// How it is asked what was started since.
    since: Option<Box<dyn Fn() -> Started>>,
    running: Option<Running>,
    /// What [`Self::running`] looks for: the names of the games, and how each is known.
    looks_for: Vec<(String, Sign)>,
    play: Option<Play>,
    /// What was sent and has no answer.
    sent: BTreeMap<DeviceId, Item>,
    /// The devices that are read.
    reading: BTreeSet<DeviceId>,
    /// What was started since the page was opened.
    started: Option<Started>,
    /// What is typed over the list of games.
    pub(crate) search: String,
    /// Until when the app waits before it closes.
    closing: Option<Instant>,
}

impl Games {
    pub(super) fn changed_by_hand(&mut self, id: DeviceId, item: &Item) {
        if let Some(play) = &mut self.play {
            play.changed_by_hand(id, item);
        }
    }

    /// Whether a change of this device is on its way.
    pub(super) fn sent_to(&self, id: DeviceId) -> bool {
        self.sent.contains_key(&id)
    }

    pub(super) fn is_on(&self) -> bool {
        self.play.as_ref().is_some_and(Play::is_on)
    }

    pub(super) fn only_waits(&self) -> bool {
        self.play.as_ref().is_some_and(Play::only_waits)
    }
}

impl AppCore {
    /// Lets the app ask the system which games run, and what was started, once the person wants that.
    pub fn watch_games_with(
        &mut self,
        start: Box<dyn Fn(Vec<Sign>) -> Running>,
        since: Box<dyn Fn() -> Started>,
    ) {
        self.games.start = Some(start);
        self.games.since = Some(since);
    }

    /// Whether this app can never see which programs run: it is in a Flatpak.
    #[must_use]
    pub fn no_games(&self) -> bool {
        let says = self.games.running.as_ref().map(Running::state);
        says == Some(RunningState::Sandbox) || self.games.start.is_some() && in_sandbox()
    }

    /// Whether the system was asked for its programs and did not show them.
    #[must_use]
    pub fn games_failed(&self) -> bool {
        self.games.running.as_ref().map(Running::state) == Some(RunningState::Failed)
    }

    /// How it stands with the games.
    #[must_use]
    pub fn game_stands(&self) -> Stands<'_> {
        self.games
            .play
            .as_ref()
            .map_or(Stands::Nothing, Play::stands)
    }

    /// What the devices have now of the game that is on.
    #[must_use]
    pub fn game_standing(&self) -> Option<Standing> {
        let play = self.games.play.as_ref()?;
        play.standing(&self.scene_places())
    }

    /// The device that slept during this game and got its values again, by name, and when.
    #[must_use]
    pub fn set_again(&self) -> Option<(String, dc_core::Timestamp)> {
        let (id, at) = self.games.play.as_ref()?.set_again()?;
        let place = self.scene_places().into_iter().find(|p| p.id == id)?;
        Some((place.name, at))
    }

    /// The other games that run beside the one that counts.
    #[must_use]
    pub fn other_games(&self) -> Vec<&str> {
        self.games.play.as_ref().map_or_else(Vec::new, Play::others)
    }

    /// What did not go back after a game, with its name.
    #[must_use]
    pub fn left_by_game(&self) -> Option<(&str, Vec<Left>)> {
        let play = self.games.play.as_ref()?;
        let left = play.left();
        (!left.is_empty()).then_some((play.left_by()?, left))
    }

    /// The names of the programs that were started since the page was opened.
    #[must_use]
    pub fn started_programs(&self) -> Vec<String> {
        self.games
            .started
            .as_ref()
            .map_or_else(Vec::new, Started::names)
    }

    /// What is typed over the list of games.
    #[must_use]
    pub fn game_search(&self) -> &str {
        &self.games.search
    }

    /// The answers of the devices and the disk to what a game asked for. Before the scenes: one can ask the same device next,
    /// and then its answer is gone.
    pub(super) fn tick_game_answers(&mut self, writes: &[Written]) -> bool {
        if let Some(OnDisk(held)) = self.scenes.take_held() {
            self.games.play = Some(Play::new(held));
        }
        let Some(mut play) = self.games.play.take() else {
            return false;
        };
        let mut changed = false;
        for written in self.scenes.take_holds() {
            if let Some((id, item)) = play.kept(written) {
                self.send_for_game(&mut play, id, item);
            }
            changed = true;
        }
        let read: Vec<DeviceId> = self.games.reading.iter().copied().collect();
        for id in read {
            if self.input_devices.reads_aside(id) {
                continue;
            }
            // A scene that waited for the same reading may have taken the answer: then it is there all the same.
            let answer = self.input_devices.aside_ended(id).cloned();
            play.was_read(id, &answer.unwrap_or(Ok(())));
            self.games.reading.remove(&id);
            changed = true;
        }
        for (id, item) in std::mem::take(&mut self.games.sent) {
            let Some(answer) = self.answer_to(id, &item, writes) else {
                self.games.sent.insert(id, item);
                continue;
            };
            self.answered_program(id, &answer);
            if let Stands::On(name, ..) = play.stands() {
                self.by_hand_from_now(Group::Games, name, &answer);
            }
            if let Some(Act::Keep(held)) = play.answered(id, &item, &answer, &self.scene_places()) {
                self.scenes.hold(held);
            }
            changed = true;
        }
        self.games.play = Some(play);
        changed
    }

    /// The part of a tick for games: which run, and what is due.
    pub(super) fn tick_games(&mut self) -> bool {
        // While the screen is off, a game neither begins nor ends: the lights come back to what it left first.
        if *self.scenes.kept() != Kept::Ready || self.dark.is_on() {
            return false;
        }
        let Some(mut play) = self.games.play.take() else {
            return false;
        };
        let mut changed = self.look_for_games(&mut play);
        if !play.is_quiet() && !play.waits_for_disk() {
            let places = self.scene_places();
            let (resting, alone) = (self.resting(), self.left_alone());
            let now = self.clock.now();
            let library = self.scenes.library();
            let busy = |id| self.busy(id) || self.games.sent.contains_key(&id);
            let due = play.due(library, &places, now, (&resting, &alone), &busy);
            changed |= !due.is_empty();
            for act in due {
                match act {
                    Act::Read(id) => {
                        self.input_devices.read_aside(id, false);
                        self.games.reading.insert(id);
                    }
                    Act::Keep(held) => self.scenes.hold(held),
                    Act::Set(id, item) => self.send_for_game(&mut play, id, item),
                }
            }
        }
        self.games.play = Some(play);
        changed
    }

    fn send_for_game(&mut self, play: &mut Play, id: DeviceId, item: Item) {
        if self.send_item(id, &item, true) {
            self.sent_by_program(id, &item);
            self.games.sent.insert(id, item);
        } else {
            let gone = Err(dc_api::ApiError::NotConnected);
            // Nothing was confirmed, so there is nothing to keep.
            let _nothing = play.answered(id, &item, &gone, &[]);
        }
    }

    /// Asks the system for the games that are switched on, and for no others.
    fn look_for_games(&mut self, play: &mut Play) -> bool {
        let games = self.scenes.library().followed_games();
        let wanted: Vec<(String, Sign)> = games
            .filter_map(|g| Some((g.name.clone(), g.game.clone()?)))
            .collect();
        if wanted != self.games.looks_for || self.games.running.is_none() && !wanted.is_empty() {
            // Dropped first: the system is not asked twice.
            self.games.running = None;
            if !wanted.is_empty() {
                let signs = wanted.iter().map(|(_, sign)| sign.clone()).collect();
                self.games.running = self.games.start.as_ref().map(|start| start(signs));
            }
            self.games.looks_for = wanted;
        }
        let Some(running) = &self.games.running else {
            play.no_looks();
            return false;
        };
        match running.state() {
            RunningState::Sandbox | RunningState::Failed => {
                play.no_looks();
                return false;
            }
            RunningState::Starting | RunningState::Looking => {}
        }
        let Some(now) = running.take() else {
            return false;
        };
        let names = now.iter().filter_map(|at| self.games.looks_for.get(*at));
        let names: Vec<String> = names.map(|(name, _)| name.clone()).collect();
        play.looked(&names);
        true
    }

    /// When the games have something to do by themselves, from now.
    pub(super) fn games_due_in(&self) -> Option<Duration> {
        let due = self.games.play.as_ref()?.due_at()?.as_millis();
        let left = due.saturating_sub(self.clock.now().as_millis());
        Some(Duration::from_millis(u64::try_from(left).unwrap_or(0)))
    }

    /// The app is about to close: the values from before a game go back first. Whether it has to wait for that.
    pub(super) fn close_games(&mut self) -> bool {
        let places = self.scene_places();
        let Some(play) = &mut self.games.play else {
            return false;
        };
        let until = *self.games.closing.get_or_insert_with(|| {
            play.close(&places);
            let now = Instant::now();
            now.checked_add(CLOSE_WITHIN).unwrap_or(now)
        });
        !play.is_done() && Instant::now() < until
    }

    /// The page was left on which the person starts a game: the names are forgotten.
    pub(super) fn leave_started(&mut self) {
        self.games.started = None;
        self.games.search.clear();
    }

    /// Does what a page of the games asked for; the page to go to.
    pub(super) fn apply_game(&mut self, intent: GameIntent) -> Option<Route> {
        let page = |page| Some(Route::Scenes(page));
        match intent {
            GameIntent::Pick => {
                if let Some(waiting) = self.scenes.waiting.take() {
                    self.scenes.draft = Some(waiting);
                    self.read_for_draft(Group::Games);
                    return page(ScenesPage::New);
                }
                self.games.search.clear();
                self.scenes.find_games();
                return page(ScenesPage::PickGame);
            }
            GameIntent::Search(text) => self.games.search = text,
            GameIntent::Start => {
                self.games.started = self.games.since.as_ref().map(|since| since());
                return page(ScenesPage::StartGame);
            }
            GameIntent::Add(name, sign) => {
                let mut new = draft(Group::Games, None);
                new.name = self.scenes.library().name_for_game(&name);
                new.game = Some(sign);
                self.scenes.draft = Some(new);
                self.read_for_draft(Group::Games);
                return page(ScenesPage::New);
            }
            GameIntent::Open(name) => {
                self.scenes.open = Some((Group::Games, name));
                self.read_for_draft(Group::Games);
                return page(ScenesPage::Game);
            }
            GameIntent::Switch(on) => {
                let (group, name) = self.scenes.open.clone()?;
                self.scenes.change(|l| {
                    if let Some(game) = l.get_mut(group, &name) {
                        game.by_program = on;
                    }
                });
            }
            GameIntent::PutBack => {
                self.put_on_by_hand();
                let places = self.scene_places();
                if let Some(play) = &mut self.games.play {
                    play.put_back(&places);
                }
            }
        }
        None
    }
}
