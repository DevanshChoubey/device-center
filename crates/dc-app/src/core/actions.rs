//! Actions in the app's state: a press of their key does them, a button is given one, and what the pages ask for. What is
//! kept is [`crate::actions`]; the rules are `dc_api::actions`.
//!
//! **Giving one to a button.** The system is asked for the key first; only when it is this app's does the device get it, with
//! the usual change that the device confirms. So a button never sends a key that nobody hears because the person said no.
//! Which button has which action is not kept anywhere: it is what the devices say they do.

use std::collections::BTreeSet;

use dc_api::WriteOutcome;
use dc_api::actions::{Action, ActionKey, Does, Ended};
use dc_api::desktop::notify::Notice;
use dc_api::desktop::shortcuts::ShortcutError;
use dc_api::input_devices::{KeyAction, KeyChange, KeyPosition, KeyRequest};
use dc_api::scenes::{By, Group};
use dc_core::DeviceId;

use super::AppCore;
use crate::actions::{
    ActionIntent, ActionsPage, Deleting, Draft, FileIntent, GiveStage, Giving, Kept, Kind, Tried,
};
use crate::desktop::shortcuts::NoActionKeys;
use crate::route::{InputSub, Route};
use crate::view::input::Ask;

/// A button or key that has an action, as its device says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The device.
    pub device: DeviceId,
    /// What the pages call it.
    pub device_name: String,
    /// The button.
    pub position: KeyPosition,
    /// What it is called.
    pub button: String,
}

/// The key of an action that this does, if it is one.
#[must_use]
pub fn key_of(action: KeyAction) -> Option<ActionKey> {
    match action {
        KeyAction::Key(stroke) => ActionKey::of_stroke(stroke),
        KeyAction::Mouse(_)
        | KeyAction::Media(_)
        | KeyAction::Function(_)
        | KeyAction::Off
        | KeyAction::Other(_) => None,
    }
}

impl AppCore {
    /// The actions' part of a tick. Whether there is anything new to draw.
    pub(super) fn tick_actions(&mut self) -> bool {
        let mut changed = self.actions.poll();
        if let Some(chosen) = self.desktop.shortcuts.take_chosen() {
            self.settings.update(|p| p.chosen = chosen);
        }
        if *self.actions.kept() != Kept::Reading {
            let chosen = self.settings.prefs().chosen;
            let library = self.actions.library();
            self.desktop
                .restore_action_keys(chosen, || wanted(&library.actions, None));
        }
        if self.closing.is_some() {
            // Dropping it lets every key go.
            self.actions.done = None;
            return changed;
        }
        changed |= self.tick_lost();
        for key in self.desktop.shortcuts.take_action_presses() {
            changed |= self.pressed(key);
        }
        changed |= self.tick_playing();
        changed |= self.tick_giving();
        changed |= self.tick_deleting();
        changed
    }

    /// The key of an action was pressed. One that is off, or that no action has, does nothing.
    fn pressed(&mut self, key: ActionKey) -> bool {
        let action = self.actions.library().with_key(key).filter(|a| a.on);
        let Some((name, does)) = action.map(|a| (a.name.clone(), a.does.clone())) else {
            return false;
        };
        self.start(&name, &does, true)
    }

    /// Does an action. While another is being done, nothing.
    fn start(&mut self, name: &str, does: &Does, by_key: bool) -> bool {
        if self.actions.done.is_some() {
            return false;
        }
        if let Does::Scene(scene) = does {
            if !self.put_on(Group::Scenes, scene, By::Hand, true) {
                self.desktop.notify(no_scene(name));
            }
            return true;
        }
        self.actions.play(name, by_key)
    }

    fn tick_playing(&mut self) -> bool {
        let Some(done) = &mut self.actions.done else {
            return false;
        };
        let before = done.playing.now();
        let Some(ended) = done.playing.poll() else {
            return done.playing.now() != before;
        };
        if let Some(done) = self.actions.done.take() {
            if !done.by_key {
                self.actions.tried = Some(Tried {
                    name: done.name,
                    does: done.does,
                    ended,
                });
            } else if !ended.worked() && !matches!(ended, Ended::Stopped(_)) {
                self.desktop.notify(failed(&done.name, &ended, &done.does));
            }
        }
        true
    }

    /// The desktop took keys back, in its own settings: each is told once. The action keeps its key, which its buttons still
    /// send, so its page can say that they do nothing now, and the desktop can be asked for it again.
    fn tick_lost(&mut self) -> bool {
        if !self.desktop.action_keys_are_known() {
            return false;
        }
        let changed = self.desktop.shortcuts.take_lost();
        if self.actions.lost.is_some() && !changed {
            return false;
        }
        let shortcuts = &self.desktop.shortcuts;
        let before = self.actions.lost.take();
        let mut told = Vec::new();
        let mut gone = BTreeSet::new();
        for action in &self.actions.library().actions {
            if let Some(key) = action.key.filter(|k| !shortcuts.has_action_key(*k)) {
                gone.insert(key);
                if before.as_ref().is_some_and(|b| !b.contains(&key)) {
                    told.push(lost(&action.name));
                }
            }
        }
        self.actions.lost = Some(gone);
        for notice in told {
            self.desktop.notify(notice);
        }
        true
    }

    /// Whether the buttons of this action do nothing because the desktop does not give its key to this app.
    #[must_use]
    pub fn has_lost_key(&self, action: &Action) -> bool {
        let shortcuts = &self.desktop.shortcuts;
        let settled = self.no_action_keys().is_none() && self.desktop.action_keys_are_known();
        settled && action.key.is_some_and(|k| !shortcuts.has_action_key(k))
    }

    /// Whether this is a key of an action that was deleted.
    #[must_use]
    pub fn is_of_deleted(&self, action: KeyAction) -> bool {
        let library = self.actions.library();
        key_of(action)
            .is_some_and(|k| library.deleted.contains(&k) && library.with_key(k).is_none())
    }

    /// Puts the originals of the buttons back, one after the other; then the action is deleted. One that its device does
    /// not confirm ends it, and the action stays.
    fn tick_deleting(&mut self) -> bool {
        let Deleting::PutsBack(places) = &self.actions.deleting else {
            return false;
        };
        let Some(place) = places.first().cloned() else {
            self.delete_open();
            return true;
        };
        let wanted = KeyRequest::One(place.position, KeyChange::Original);
        match self.input_devices.ask_keys(place.device).change {
            Ask::Waiting(_) | Ask::Busy => false,
            Ask::Ended(requested, Ok(WriteOutcome::Confirmed)) if *requested == wanted => {
                let left = places.iter().skip(1).cloned().collect();
                self.actions.deleting = Deleting::PutsBack(left);
                self.put_next_back();
                true
            }
            Ask::Ended(..) | Ask::Nothing => {
                self.actions.deleting = Deleting::NotBack(place);
                true
            }
        }
    }

    fn put_next_back(&mut self) {
        if let Deleting::PutsBack(places) = &self.actions.deleting
            && let Some(place) = places.first().cloned()
        {
            let request = KeyRequest::One(place.position, KeyChange::Original);
            self.input_devices.request_keys(place.device, request);
        }
    }

    /// Deletes the action whose page is open.
    fn delete_open(&mut self) {
        self.actions.deleting = Deleting::No;
        if let Some(name) = self.actions.open.take() {
            self.actions.change(|l| l.remove(&name));
            self.give_back_keys();
        }
    }

    /// Gives the action to a button: the system is asked for its key first, unless this app has it already.
    fn give(&mut self, device: DeviceId, position: KeyPosition, name: &str) {
        let Some(action) = self.actions.library().get(name) else {
            return;
        };
        let giving = |stage| Giving {
            device,
            position,
            name: name.to_owned(),
            stage,
        };
        if let Some(key) = action.key
            && self.desktop.shortcuts.has_action_key(key)
        {
            self.actions.giving = None;
            self.send_key(device, position, key);
            return;
        }
        let Some(key) = action.key.or_else(|| self.free_key()) else {
            self.actions.giving = Some(giving(GiveStage::NoneLeft));
            return;
        };
        let keys = wanted(&self.actions.library().actions, Some((name, key)));
        let stage = if self.desktop.ask_action_keys(keys) {
            GiveStage::System(key)
        } else {
            GiveStage::Refused
        };
        self.actions.giving = Some(giving(stage));
    }

    /// The device gets the key, with the change every key gets.
    fn send_key(&mut self, device: DeviceId, position: KeyPosition, key: ActionKey) {
        if let Some(stroke) = key.stroke() {
            let request = KeyRequest::One(position, KeyChange::Key(stroke));
            self.input_devices.request_keys(device, request);
        }
    }

    /// A key that no action has, no button of a device here does, and the system has not refused.
    fn free_key(&self) -> Option<ActionKey> {
        let inputs = self.input_devices.list().iter();
        let maps = inputs.filter_map(|s| s.keys.as_ref()?.map.value());
        let on_buttons = maps.flat_map(|m| m.keys.iter().filter_map(|b| key_of(b.action)));
        let mut used: BTreeSet<ActionKey> = on_buttons.collect();
        used.extend(self.actions.library().keys());
        used.extend(&self.actions.taken);
        // A device that is away can still have the key of a deleted action on a button, so such a key is the last choice.
        let deleted = &self.actions.library().deleted;
        let free: Vec<ActionKey> = ActionKey::here()
            .into_iter()
            .filter(|k| !used.contains(k))
            .collect();
        let new = free.iter().find(|k| !deleted.contains(k));
        new.or(free.first()).copied()
    }

    fn tick_giving(&mut self) -> bool {
        let Some(ended) = self.desktop.shortcuts.take_actions_ended() else {
            return false;
        };
        if std::mem::take(&mut self.actions.asks_key) {
            return true;
        }
        let Some(Giving {
            device,
            position,
            name,
            stage: GiveStage::System(key),
        }) = self.actions.giving.take()
        else {
            return false;
        };
        if ended.is_ok() && self.desktop.shortcuts.has_action_key(key) {
            let kept = self.actions.change(|l| l.give_key(&name, key));
            // The action can have been deleted meanwhile.
            if kept == Some(true) {
                self.send_key(device, position, key);
            }
            return true;
        }
        if ended.is_ok() {
            // Another program has it, or the person left it without a key: the next one.
            self.actions.taken.insert(key);
            if !self.asks_in_a_window() {
                self.give(device, position, &name);
                return true;
            }
        } else if ended == Err(ShortcutError::Dismissed) {
            tracing::debug!("the person closed the window for the key of an action");
        }
        self.actions.giving = Some(Giving {
            device,
            position,
            name,
            stage: GiveStage::Refused,
        });
        true
    }

    /// Whether the system asks the person for each key.
    fn asks_in_a_window(&self) -> bool {
        use crate::desktop::shortcuts::KeysView;
        match self.keys_view() {
            KeysView::Desktop { .. } => true,
            KeysView::Own { .. } | KeysView::NotOffered => false,
        }
    }

    /// Gives the action to a button, as a click on its page does (tests).
    #[cfg(feature = "test-seams")]
    pub fn give_action(&mut self, device: DeviceId, position: KeyPosition, name: &str) {
        self.apply_action(ActionIntent::Give(device, position, name.to_owned()));
    }

    /// Has the keys of the actions there are, after one was deleted.
    fn give_back_keys(&mut self) {
        let keys = wanted(&self.actions.library().actions, None);
        self.desktop.ask_action_keys(keys);
    }

    /// Why no button can have an action here.
    #[must_use]
    pub fn no_action_keys(&self) -> Option<NoActionKeys> {
        self.desktop.no_action_keys()
    }

    /// The buttons that have this action, as their devices said it last.
    #[must_use]
    pub fn places_of(&self, action: &Action) -> Vec<Place> {
        let Some(key) = action.key else {
            return Vec::new();
        };
        let mut places = Vec::new();
        for s in self.input_devices.list() {
            let Some(keys) = &s.keys else { continue };
            let bindings = keys.map.value().into_iter().flat_map(|m| &m.keys);
            for binding in bindings.filter(|b| key_of(b.action) == Some(key)) {
                let offer = keys.offers.iter().find(|o| o.position == binding.position);
                places.push(Place {
                    device: s.peripheral.id,
                    device_name: crate::view::input::name(s),
                    position: binding.position,
                    button: offer.map_or_else(String::new, |o| o.name.clone()),
                });
            }
        }
        places
    }

    /// Whether the page of the actions fits what is open; the shell goes to the list when it does not.
    #[must_use]
    pub fn actions_page_fits(&self, page: ActionsPage) -> bool {
        match page {
            ActionsPage::List => true,
            ActionsPage::One => self.actions.opened().is_some(),
            ActionsPage::Edit => self.actions.draft.is_some(),
            ActionsPage::Import => self.actions.import.is_some(),
        }
    }

    /// Does what a page asked for; the page to go to.
    pub(crate) fn apply_action(&mut self, intent: ActionIntent) -> Option<Route> {
        let page = |page| Some(Route::Actions(page));
        match intent {
            ActionIntent::Open(name) => {
                self.actions.leave_pages();
                self.actions.open = Some(name);
                self.actions.look_at_leave();
                return page(ActionsPage::One);
            }
            ActionIntent::Switch(name, on) => {
                self.actions.change(|l| {
                    if let Some(action) = l.get_mut(&name) {
                        action.on = on;
                    }
                });
            }
            ActionIntent::New => {
                self.actions.made_for = None;
                self.edit(Draft::default());
                return page(ActionsPage::Edit);
            }
            ActionIntent::Edit => {
                let draft = Draft::of(self.actions.opened()?);
                self.actions.made_for = None;
                self.edit(draft);
                return page(ActionsPage::Edit);
            }
            ActionIntent::Draft(change) => {
                change.apply(self.actions.draft.as_mut()?);
                self.actions.seek_program();
            }
            ActionIntent::Save => return self.save_action(),
            ActionIntent::AskDelete(true) => self.actions.deleting = Deleting::Asked,
            ActionIntent::AskDelete(false) => self.actions.deleting = Deleting::No,
            ActionIntent::Delete => {
                self.delete_open();
                return page(ActionsPage::List);
            }
            ActionIntent::PutBackAndDelete => {
                let places = self.places_of(self.actions.opened()?);
                self.actions.deleting = Deleting::PutsBack(places);
                self.put_next_back();
            }
            ActionIntent::AskKeyAgain => {
                let keys = wanted(&self.actions.library().actions, None);
                self.actions.asks_key = self.desktop.ask_action_keys(keys);
            }
            ActionIntent::ShowText(shown) => self.actions.text_shown = shown,
            ActionIntent::Try(name) => {
                // One that is off does nothing, also not here: it can come from a file nobody has read yet.
                let action = self.actions.library().get(&name).filter(|a| a.on)?;
                let does = action.does.clone();
                self.start(&name, &does, false);
            }
            ActionIntent::TryHere(name) => {
                let page = self.apply_action(ActionIntent::Open(name.clone()));
                self.apply_action(ActionIntent::Try(name));
                return page;
            }
            ActionIntent::Stop => self.stop_action(),
            ActionIntent::Leave => self.actions.ask_leave(),
            ActionIntent::TakeLeaveBack => self.actions.take_leave_back(),
            ActionIntent::ChooseFile => self.actions.choose_file(),
            ActionIntent::File(intent) => return self.apply_file(intent),
            ActionIntent::Give(device, position, name) => {
                self.actions.offered = None;
                self.give(device, position, &name);
            }
            ActionIntent::NewFor(device, position) => {
                self.actions.made_for = Some((device, position));
                self.edit(Draft::default());
                return page(ActionsPage::Edit);
            }
        }
        None
    }

    /// The part of [`Self::apply_action`] about files.
    fn apply_file(&mut self, intent: FileIntent) -> Option<Route> {
        let page = |page| Some(Route::Actions(page));
        match intent {
            FileIntent::Export => {
                let day = crate::view::time::day(self.clock.now(), &self.tz);
                self.actions.export(day);
            }
            FileIntent::Import => {
                self.actions.look();
                return page(ActionsPage::Import);
            }
            FileIntent::Take(name) => self.actions.take(name),
            FileIntent::TakePath(path) => self.actions.take_path(path),
            FileIntent::Toggle(at) => self.actions.toggle(at),
            FileIntent::TakeShown if self.actions.take_shown() => return page(ActionsPage::List),
            FileIntent::TakeShown => {}
        }
        None
    }

    /// Opens the page that makes or changes an action.
    fn edit(&mut self, draft: Draft) {
        if draft.kind == Kind::Installed || draft.kind == Kind::Program {
            self.actions.look_for_programs();
        }
        self.actions.draft = Some(draft);
        self.actions.seek_program();
    }

    /// Ends the action that is being done; every key is let go.
    pub(crate) fn stop_action(&mut self) {
        if let Some(done) = &self.actions.done {
            done.playing.stop();
        }
    }

    fn save_action(&mut self) -> Option<Route> {
        let draft = self.actions.draft.as_ref()?;
        let (old, name, does) = (
            draft.old.clone(),
            draft.name.trim().to_owned(),
            draft.does(),
        );
        let kept = self
            .actions
            .change(|l| l.keep(old.as_deref(), &name, does))?;
        // The page says why before it can be clicked.
        kept.ok()?;
        let made_for = self.actions.made_for;
        self.actions.leave_pages();
        if let Some((device, position)) = made_for {
            self.actions.offered = Some((device, position, name));
            return Some(Route::Input(device, InputSub::Keys));
        }
        self.actions.open = Some(name);
        self.actions.look_at_leave();
        Some(Route::Actions(ActionsPage::One))
    }
}

/// The keys the actions have, each with what the desktop's window calls it, and one more that is being given.
fn wanted(actions: &[Action], more: Option<(&str, ActionKey)>) -> Vec<(ActionKey, String)> {
    let title = |name: &str| format!("Action: {name}");
    let has = |(_, key): &(&str, ActionKey)| actions.iter().any(|a| a.key == Some(*key));
    let all = actions
        .iter()
        .filter_map(|a| Some((a.key?, title(&a.name))));
    let more = more.filter(|m| !has(m));
    all.chain(more.map(|(name, key)| (key, title(name))))
        .collect()
}

/// The notification for an action its button started and that did not work (mock `ac-toast`).
fn failed(name: &str, ended: &Ended, does: &Does) -> Notice {
    let (what, more) = ended.words(does);
    let what = what.trim_end_matches('.');
    let mut letters = what.chars();
    let what: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_lowercase)
        .chain(letters)
        .collect();
    Notice {
        summary: format!("{name}: {what}"),
        body: more,
    }
}

/// The notification for an action whose key the desktop took back (mock `ac-toast-key`).
fn lost(name: &str) -> Notice {
    Notice {
        summary: format!("{name} has no key any more"),
        body: "Your desktop took it back, so its button does nothing now. You can ask for it again on the page of the action."
            .to_owned(),
    }
}

/// The notification for an action whose scene is gone.
fn no_scene(name: &str) -> Notice {
    Notice {
        summary: format!("{name}: no scene was put on"),
        body: "Its scene is gone, or scenes cannot be read. Nothing was changed.".to_owned(),
    }
}
