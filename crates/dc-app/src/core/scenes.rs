//! Scenes in the app's state: putting one on through the same requests as the pages make, and what the pages ask for.
//! What is kept is [`crate::scenes`]; the rules are `dc_api::scenes`.

use std::collections::BTreeMap;

use dc_api::desktop::notify::Notice;
use dc_api::input_devices::{InputSetting, KeyRequest, STORED_ALL_THE_SAME, once_each};
use dc_api::scenes::{By, Do, Group, Item, Place, Reach, Run, Scene, places, read_first};
use dc_api::{ApiError, Setting, WriteOutcome};
use dc_core::DeviceId;

use super::AppCore;
use crate::desktop::shortcuts::KeysView;
use crate::route::Route;
use crate::scenes::{Draft, Ended, ScenesPage, is_profile};
use crate::screens::scenes::SceneIntent;
use crate::view::headset;

/// A device's answer to a write of a Bluetooth setting, as [`crate::writes::Writes::poll`] gives it.
pub(super) type Written = (DeviceId, Result<WriteOutcome, ApiError>);

/// What a run sent and has no answer to, and whether a notification tells how it ends.
#[derive(Debug, Default)]
pub(super) struct Putting {
    sent: BTreeMap<DeviceId, Item>,
    told: bool,
}

/// Whether one colour sets this too.
const fn is_light(item: &Item) -> bool {
    matches!(
        item,
        Item::Input(
            InputSetting::Light(..) | InputSetting::Brightness(..) | InputSetting::KeyLight(_)
        )
    )
}

/// How a change that was asked of a hub stands.
pub(super) fn stands<S: PartialEq>(
    ask: &crate::view::input::Ask<'_, S>,
    sent: &S,
) -> Option<Result<WriteOutcome, ApiError>> {
    use crate::view::input::Ask;
    match ask {
        Ask::Choosing(_) | Ask::Waiting(_) | Ask::Busy => None,
        Ask::Ended(what, answer) if *what == sent => Some((*answer).clone()),
        // Its device went while it waited, and the answer with it.
        Ask::Ended(..) | Ask::Nothing => Some(Ok(WriteOutcome::NotConfirmed)),
    }
}

impl AppCore {
    /// The devices as scenes see them.
    #[must_use]
    pub fn scene_places(&self) -> Vec<Place> {
        let inputs = once_each(self.input_devices.list());
        places(&self.devices, self.headsets.list(), &inputs)
    }

    /// Puts a set on. One that runs ends where it is: what it sent is still answered, and nothing more goes out for
    /// it. `told`: a notification says how it ended, because nobody may look at the window.
    pub(crate) fn put_on(&mut self, group: Group, name: &str, by: By, told: bool) -> bool {
        if self.closing.is_some() {
            return false;
        }
        let Some(scene) = self.scenes.library().get(group, name).cloned() else {
            return false;
        };
        if by == By::Hand {
            self.put_on_by_hand();
            self.cut_lights();
        }
        self.scenes.run = Some(Run::new(&scene, &self.scene_places(), by));
        self.scenes.ended = None;
        self.putting = Putting {
            sent: BTreeMap::new(),
            told,
        };
        true
    }

    /// The person changed something of a device: a scene that is being put on leaves it as it is now.
    pub(crate) fn changed_by_hand(&mut self, id: DeviceId, item: &Item) {
        if let Some(run) = &mut self.scenes.run {
            run.changed_by_hand(id, item);
        }
        self.games.changed_by_hand(id, item);
        self.dark.changed_by_hand(id, item);
        if is_light(item) {
            self.leave_lights_of(id);
        }
    }

    /// The scenes' part of a tick: the answers, the next changes, and the end of the one that runs.
    pub(super) fn tick_scenes(&mut self, writes: &[Written]) -> bool {
        let mut changed = self.scenes.poll();
        for number in self.desktop.take_scene_keys() {
            let scene = self.scenes.library().with_shortcut(number);
            match scene.map(|s| s.name.clone()) {
                Some(name) => changed |= self.put_on(Group::Scenes, &name, By::Hand, true),
                None => self.desktop.notify(no_scene()),
            }
        }
        let Some(mut run) = self.scenes.run.take() else {
            return changed;
        };
        changed |= self.take_answers(&mut run, writes);
        run.rest(self.resting());
        run.leave_alone(self.left_alone());
        let due = run.due(&self.scene_places(), &|id| self.busy(id));
        changed |= !due.is_empty();
        for step in due {
            match step {
                Do::Read(id) => self.input_devices.read_aside(id, false),
                Do::Set(id, item) => {
                    if run.by() == By::Program {
                        self.sent_by_program(id, &item);
                    } else {
                        self.games.changed_by_hand(id, &item);
                        self.dark.changed_by_hand(id, &item);
                    }
                    // The scene is the newer wish: a run that waits for it does not go on with this device.
                    if is_light(&item) {
                        self.leave_lights_of(id);
                    }
                    self.send(&mut run, id, item);
                }
            }
        }
        if !run.done() {
            self.scenes.run = Some(run);
            return changed;
        }
        if self.putting.told {
            self.desktop.notify(ended(&run));
        }
        self.putting = Putting::default();
        if run.nothing_to_do() {
            return true;
        }
        self.scenes.ended = Some(Ended {
            run,
            at: self.clock.now(),
        });
        true
    }

    /// Whether another change of the device waits for its answer.
    pub(super) fn busy(&self, id: DeviceId) -> bool {
        self.writes.pending(id)
            || self.input_devices.busy(id)
            || matches!(self.headsets.ask(id), headset::Ask::Waiting(_))
    }

    fn take_answers(&mut self, run: &mut Run, writes: &[Written]) -> bool {
        let mut changed = false;
        let reading: Vec<DeviceId> = run.steps().iter().filter_map(|s| s.id).collect();
        for id in reading {
            if let Some(result) = self.input_devices.take_aside(id, false) {
                run.was_read(id, &result);
                changed = true;
            }
        }
        let sent = std::mem::take(&mut self.putting.sent);
        for (id, item) in sent {
            match self.answer_to(id, &item, writes) {
                Some(answer) => {
                    if run.by() == By::Program {
                        self.answered_program(id, &answer);
                        self.by_hand_from_now(Group::Scenes, run.name(), &answer);
                    }
                    run.answered(id, &answer);
                    changed = true;
                }
                None => {
                    self.putting.sent.insert(id, item);
                }
            }
        }
        changed
    }

    /// The device stored what `name` changed by itself, though it was not to: that one does nothing by itself any more, also after a
    /// restart, until the person switches it on again.
    pub(super) fn by_hand_from_now(
        &mut self,
        group: Group,
        name: &str,
        answer: &Result<WriteOutcome, ApiError>,
    ) {
        let stored = |e: &ApiError| matches!(e, ApiError::Refused { reason } if *reason == STORED_ALL_THE_SAME);
        if answer.as_ref().is_err_and(stored) {
            self.scenes.change(|library| {
                if let Some(scene) = library.get_mut(group, name) {
                    scene.by_program = false;
                }
            });
        }
    }

    /// How the device answered the change to `item`; `None` while it has not.
    pub(super) fn answer_to(
        &self,
        id: DeviceId,
        item: &Item,
        writes: &[Written],
    ) -> Option<Result<WriteOutcome, ApiError>> {
        match item {
            Item::Bluetooth(_) => writes
                .iter()
                .find(|(of, _)| *of == id)
                .map(|(_, answer)| answer.clone()),
            Item::Headset(setting) => match self.headsets.ask(id) {
                headset::Ask::Waiting(_) | headset::Ask::Choosing(_) => None,
                headset::Ask::Ended(what, answer) if what == *setting => Some(answer.clone()),
                headset::Ask::Ended(..) | headset::Ask::Nothing => {
                    Some(Ok(WriteOutcome::NotConfirmed))
                }
            },
            Item::Input(setting) => stands(&self.input_devices.ask(id), setting),
            Item::Key { position, does } => {
                let asked = KeyRequest::One(*position, *does);
                stands(&self.input_devices.ask_keys(id).change, &asked)
            }
        }
    }

    /// Sends one change by the way every page sends it.
    fn send(&mut self, run: &mut Run, id: DeviceId, item: Item) {
        if self.send_item(id, &item, run.by().itself()) {
            self.putting.sent.insert(id, item);
        } else {
            run.answered(id, &Err(ApiError::NotConnected));
        }
    }

    /// The same for a scene and a game. Whether it is on its way.
    /// `itself`: no person asked for it now, so the device must not store it; to choose a profile it has stores nothing.
    pub(super) fn send_item(&mut self, id: DeviceId, item: &Item, itself: bool) -> bool {
        match item {
            Item::Bluetooth(setting) => return self.send_write(id, *setting),
            Item::Headset(setting) => self.headsets.request(id, *setting),
            Item::Input(setting) if itself && !matches!(setting, InputSetting::Profile(_)) => {
                self.input_devices.request_for_now(id, setting.clone());
            }
            Item::Input(setting) => self.input_devices.request(id, setting.clone()),
            Item::Key { position, does } => {
                self.input_devices
                    .request_keys(id, KeyRequest::One(*position, *does));
            }
        }
        true
    }

    /// Asks the manager for a change of a Bluetooth setting, whoever wants it.
    pub(super) fn send_write(&mut self, id: DeviceId, setting: Setting) -> bool {
        let Some(manager) = &self.manager else {
            // The manager is not there (still starting, or closing): nothing can be changed.
            self.writes.refuse(id, setting, ApiError::NotConnected);
            return false;
        };
        self.writes.request(manager, id, setting)
    }

    /// The scenes for the tray's menu, each with its number; whether they can be clicked now.
    pub(super) fn tray_scenes(&mut self) -> (Vec<(u32, String)>, bool) {
        let scenes = self.scenes.library().scenes.iter();
        let names: Vec<String> = scenes.map(|s| s.name.clone()).collect();
        let lines = names
            .into_iter()
            .map(|n| (self.scenes.number(&n), n))
            .collect();
        (lines, !self.scenes.put_on_by_hand())
    }

    /// Has what a new scene can be made of read again: only a mouse or keyboard has to be asked.
    pub(super) fn read_for_draft(&mut self, group: Group) {
        for place in self.scene_places() {
            if place.away.is_none() && read_first(place.reach) {
                self.input_devices
                    .read_aside(place.id, group == Group::Keys);
            }
        }
    }

    /// Whether the device is still being read for the draft.
    #[must_use]
    pub fn reads_for_scene(&self, place: &Place) -> bool {
        place.reach == Reach::Input && self.input_devices.reads_aside(place.id)
    }

    /// Does what a page of the scenes asked for; the page to go to.
    pub(crate) fn apply_scene(&mut self, intent: SceneIntent) -> Option<Route> {
        let page = |page| Some(Route::Scenes(page));
        match intent {
            SceneIntent::PutOn(group, name) => {
                self.scenes.note = None;
                self.put_on(group, &name, By::Hand, false);
            }
            SceneIntent::Open(group, name) => {
                self.scenes.open = Some((group, name));
                // What a mouse says of its memory is only known once its settings are read.
                self.read_for_draft(group);
                return page(ScenesPage::One);
            }
            SceneIntent::AskDelete(asks) => self.scenes.deleting = asks,
            SceneIntent::Delete => {
                if let Some((group, name)) = self.scenes.open.take() {
                    self.drop_shortcut(group, &name);
                    self.scenes.change(|l| l.remove(group, &name));
                    if group == Group::Games {
                        return page(ScenesPage::Games);
                    }
                }
                return page(ScenesPage::List);
            }
            SceneIntent::New => {
                self.scenes.draft = Some(draft(Group::Scenes, None));
                self.read_for_draft(Group::Scenes);
                return page(ScenesPage::New);
            }
            SceneIntent::Again => {
                let (group, scene) = self.scenes.opened()?;
                let draft = draft(group, Some((scene, &self.scene_places())));
                self.scenes.draft = Some(draft);
                self.read_for_draft(group);
                return page(ScenesPage::New);
            }
            SceneIntent::Kind(group) => {
                let old = self.scenes.draft.take()?;
                self.scenes.draft = Some(Draft {
                    group,
                    chosen: std::collections::BTreeSet::new(),
                    refused: None,
                    ..old
                });
                self.read_for_draft(group);
            }
            SceneIntent::Name(name) => {
                let draft = self.scenes.draft.as_mut()?;
                draft.name = name;
                draft.refused = None;
            }
            SceneIntent::Choose(id, title) => {
                self.choose(id, title);
            }
            SceneIntent::Save => return self.save_draft(),
            SceneIntent::Export => {
                let day = crate::view::time::day(self.clock.now(), &self.tz);
                self.scenes.export(day);
            }
            SceneIntent::Import => {
                self.scenes.look();
                return page(ScenesPage::Import);
            }
            SceneIntent::Take(name) => self.scenes.take(name),
            SceneIntent::TakePath(path) => self.scenes.take_path(path),
            SceneIntent::Leave(group, name) => self.scenes.toggle(group, &name),
            SceneIntent::TakeShown => {
                if self.scenes.take_shown() {
                    return page(ScenesPage::List);
                }
            }
            SceneIntent::Shortcut(on) => self.set_shortcut(on),
            SceneIntent::Programs(intent) => self.apply_program(intent),
            SceneIntent::Game(intent) => return self.apply_game(intent),
        }
        None
    }

    /// Takes a setting into the draft, or leaves it out. With a profile of the device, a game takes nothing else of it: the
    /// profile brings its own values.
    fn choose(&mut self, id: DeviceId, title: String) {
        let places = self.scene_places();
        let Some(draft) = self.scenes.draft.as_mut() else {
            return;
        };
        let key = (id, title);
        if draft.chosen.remove(&key) {
            return;
        }
        if draft.group == Group::Games {
            let found = places.iter().find(|p| p.id == id).map(|p| &p.found);
            let profile = |title: &str| {
                let mut all = found.into_iter().flatten();
                let one = all.find(|f| f.title == title);
                one.is_some_and(|f| f.now.as_ref().is_ok_and(is_profile))
            };
            let new = profile(&key.1);
            draft
                .chosen
                .retain(|(of, title)| *of != id || !new && !profile(title));
        }
        draft.chosen.insert(key);
    }

    /// Opens the page of a new scene with these settings chosen, each as its device says it then.
    pub(super) fn new_scene_of(&mut self, chosen: &[(DeviceId, Item)]) -> Route {
        let mut new = draft(Group::Scenes, None);
        let titles = chosen
            .iter()
            .map(|(id, item)| (*id, dc_api::scenes::title(item)));
        new.chosen.extend(titles);
        self.scenes.draft = Some(new);
        self.read_for_draft(Group::Scenes);
        Route::Scenes(ScenesPage::New)
    }

    fn save_draft(&mut self) -> Option<Route> {
        let places = self.scene_places();
        let draft = self.scenes.draft.as_ref()?;
        let (group, scene) = (draft.group, draft.scene(&places));
        let name = scene.name.clone();
        match self.scenes.change(|l| l.keep(group, scene))? {
            Ok(()) => {
                self.scenes.draft = None;
                self.scenes.open = Some((group, name));
                Some(Route::Scenes(if group == Group::Games {
                    ScenesPage::Game
                } else {
                    ScenesPage::One
                }))
            }
            Err(error) => {
                self.scenes.draft.as_mut()?.refused = Some(error);
                None
            }
        }
    }

    /// Gives the open scene a shortcut and starts choosing its keys, or takes it away.
    fn set_shortcut(&mut self, on: bool) {
        use dc_api::desktop::shortcuts::Action;
        let Some((Group::Scenes, name)) = self.scenes.open.clone() else {
            return;
        };
        if !on {
            self.drop_shortcut(Group::Scenes, &name);
            return;
        }
        let Some(slot) = self.scenes.library().free_shortcut() else {
            return;
        };
        let given = self.scenes.change(|l| {
            let scene = l.get_mut(Group::Scenes, &name)?;
            scene.shortcut = Some(slot);
            Some(())
        });
        let (Some(Some(())), Some(action)) = (given, Action::of_scene(slot)) else {
            return;
        };
        match self.keys_view() {
            KeysView::Own { .. } => self.record_keys(action),
            // The desktop may have keys for it from before.
            KeysView::Desktop { triggers, .. } => {
                if triggers
                    .iter()
                    .any(|(a, keys)| *a == action && keys.is_none())
                {
                    self.choose_keys();
                }
            }
            KeysView::NotOffered => {}
        }
    }

    /// Takes a scene's shortcut away, and its keys where the app has them.
    fn drop_shortcut(&mut self, group: Group, name: &str) {
        use dc_api::desktop::shortcuts::Action;
        let scene = self.scenes.library().get(group, name);
        let Some(slot) = scene.and_then(|s| s.shortcut) else {
            return;
        };
        if let (Some(action), KeysView::Own { .. }) = (Action::of_scene(slot), self.keys_view()) {
            self.set_keys(action, None);
        }
        self.scenes.change(|l| {
            if let Some(scene) = l.get_mut(group, name) {
                scene.shortcut = None;
            }
        });
    }

    /// What the pages call the devices of a set: the devices here, the models of the others.
    #[must_use]
    pub fn scene_devices(&self, scene: &Scene, places: &[Place]) -> Vec<String> {
        use dc_api::scenes::{Meant, meant};
        let name = |part| match meant(part, places) {
            Meant::One(place) => place.name.clone(),
            Meant::None | Meant::Several => {
                part.model.clone().unwrap_or_else(|| "A device".to_owned())
            }
        };
        scene.parts.iter().map(name).collect()
    }

    /// Whether the page of the scenes fits what is open; the shell goes to the list when it does not.
    #[must_use]
    pub fn scenes_page_fits(&self, page: ScenesPage) -> bool {
        match page {
            ScenesPage::List | ScenesPage::Games | ScenesPage::PickGame | ScenesPage::StartGame => {
                true
            }
            ScenesPage::Game => {
                let open = self.scenes.opened();
                open.is_some_and(|(group, _)| group == Group::Games)
            }
            ScenesPage::One => self.scenes.opened().is_some(),
            ScenesPage::New => self.scenes.draft().is_some(),
            ScenesPage::Import => self.scenes.importing().is_some(),
        }
    }
}

/// A draft of `group`: empty, or with the things a scene has now and the device can still give.
pub(super) fn draft(group: Group, again: Option<(&Scene, &Vec<Place>)>) -> Draft {
    let mut draft = Draft {
        group,
        name: String::new(),
        chosen: std::collections::BTreeSet::new(),
        again: None,
        game: None,
        refused: None,
    };
    if let Some((scene, places)) = again {
        draft.name.clone_from(&scene.name);
        draft.game.clone_from(&scene.game);
        draft.again = Some(scene.name.clone());
        for part in &scene.parts {
            if let dc_api::scenes::Meant::One(place) = dc_api::scenes::meant(part, places) {
                for item in &part.items {
                    let title = match item {
                        Item::Key { position, .. } => place.key_names.get(position).cloned(),
                        Item::Bluetooth(_) | Item::Headset(_) | Item::Input(_) => None,
                    };
                    let title = title.unwrap_or_else(|| dc_api::scenes::title(item));
                    draft.chosen.insert((place.id, title));
                }
            }
        }
    }
    draft
}

/// The notification for how a scene ended (mock `sc-toast`, `sc-toast-part`).
fn ended(run: &Run) -> Notice {
    let failures = run.failures();
    Notice {
        summary: format!("{}: {}", run.name(), run.line()),
        body: if failures.is_empty() {
            "Confirmed by the devices.".to_owned()
        } else {
            failures.join(" ")
        },
    }
}

/// The notification for a shortcut whose scene is gone.
fn no_scene() -> Notice {
    Notice {
        summary: "No scene has this shortcut".to_owned(),
        body: "Nothing was changed. A shortcut is set on the page of a scene.".to_owned(),
    }
}
