//! Actions in the app's state: a press of their key does them, a button is given one, and what the pages ask for. What is
//! kept is [`crate::actions`]; the rules are `dc_api::actions`.
//!
//! **Giving one to a button.** The devices that are here are read first, so that the key is one no button sends. The system is
//! asked for it then; only when it is this app's, and written to the disk, does the device get it, with the usual change that
//! the device confirms. So a button never sends a key that nobody hears because the person said no. Each step waits for its
//! turn: the system and a device take one change at a time ([`GiveStage`]).
//!
//! Which button has which action is what the devices say they do. For one that is away it is what it said last, with the time.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use dc_api::WriteOutcome;
use dc_api::actions::{Action, ActionKey, Button, Does, Ended, Seen};
use dc_api::desktop::notify::Notice;
use dc_api::desktop::shortcuts::ShortcutError;
use dc_api::input_devices::{
    InputSnapshot, InputState, KeyAction, KeyChange, KeyPosition, KeyRequest, MacroPress,
};
use dc_api::scenes::{By, Group};
use dc_core::{DeviceId, Freshness, Reading, Timestamp};

use super::AppCore;
use crate::actions::{
    ActionIntent, ActionsPage, Deleting, Draft, FileIntent, GiveStage, Giving, Kept, Kind, Moved,
    Programs, Saved, Tried,
};
use crate::desktop::shortcuts::NoActionKeys;
use crate::route::{InputSub, Route};
use crate::view::input::Ask;

/// How long the devices are read before a key is taken all the same: what they did last is known then.
const LOOKS: Duration = Duration::from_secs(15);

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
    /// When it was read, for a device that is away or was not read since: it can do something else now.
    pub as_of: Option<Timestamp>,
    /// It is not the device of this name that is here now, but another one of the same model.
    pub another: bool,
}

/// What became of an action whose key a button still sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Was {
    /// It was deleted.
    Deleted,
    /// Another program took its key, and this action has another one.
    Replaced(String),
}

/// What a press of the button of an action does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// The action: its key is this app's.
    Works,
    /// Nothing: the system does not give its key to this app now.
    Lost,
    /// Nothing: this system gives apps no keys.
    NoKeys,
    /// The system has not said it yet.
    NotSaid,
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

/// The buttons of a device that send keys of actions, and since when that is not current any more. `None` while they were not
/// read.
fn buttons_of(s: &InputSnapshot) -> Option<(Vec<Button>, Freshness)> {
    let keys = s.keys.as_ref()?;
    let (map, freshness) = match &keys.map {
        Reading::Value { value, freshness } => (value, *freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => return None,
    };
    let button = |binding: &dc_api::input_devices::KeyBinding| {
        let offer = keys.offers.iter().find(|o| o.position == binding.position);
        Some(Button {
            position: binding.position,
            name: offer.map_or_else(String::new, |o| o.name.clone()),
            key: key_of(binding.action)?,
        })
    };
    Some((map.keys.iter().filter_map(button).collect(), freshness))
}

/// When a reading was made that is current; `None` for one that is not.
fn read_at(freshness: Freshness) -> Option<Timestamp> {
    match freshness {
        Freshness::Live { received_at: at } | Freshness::Snapshot { read_at: at } => Some(at),
        Freshness::Stale { .. } => None,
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
            self.tick_mouse_buttons();
            return changed;
        }
        self.see_places();
        self.send_keys();
        changed |= self.tick_lost();
        for key in self.desktop.shortcuts.take_action_presses() {
            changed |= self.pressed(key);
        }
        changed |= self.tick_playing();
        changed |= self.tick_giving();
        changed |= self.tick_deleting();
        changed |= self.tick_mouse_buttons();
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
    pub(super) fn start(&mut self, name: &str, does: &Does, by_key: bool) -> bool {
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
            if !ended.worked() {
                // The other actions of the same button wait no longer.
                self.buttons.queue.clear();
            }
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
        action.key.is_some() && self.key_state(action) == KeyState::Lost
    }

    /// What the system says about the key of an action.
    #[must_use]
    pub fn key_state(&self, action: &Action) -> KeyState {
        let shortcuts = &self.desktop.shortcuts;
        let has = action.key.is_some_and(|k| shortcuts.has_action_key(k));
        match self.no_action_keys() {
            Some(_) => KeyState::NoKeys,
            // It keeps what it has while it is asked for more.
            None if has => KeyState::Works,
            None if self.desktop.action_keys_are_known() => KeyState::Lost,
            None => KeyState::NotSaid,
        }
    }

    /// Whose key it was, when it is one that an action had and none has now.
    #[must_use]
    pub fn was_of(&self, action: KeyAction) -> Option<Was> {
        let library = self.actions.library();
        let key = key_of(action).filter(|k| library.with_key(*k).is_none())?;
        let replaced = library.replaced.get(&key).cloned().map(Was::Replaced);
        replaced.or_else(|| library.deleted.contains(&key).then_some(Was::Deleted))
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
        if !self.actions.back_sent {
            // A device takes one change at a time.
            if self.input_devices.busy(place.device) {
                return false;
            }
            self.input_devices.request_keys(place.device, wanted);
            self.actions.back_sent = true;
            return true;
        }
        match self.input_devices.ask_keys(place.device).change {
            Ask::Waiting(_) | Ask::Busy => return false,
            Ask::Ended(requested, Ok(WriteOutcome::Confirmed)) if *requested == wanted => {
                let left = places.iter().skip(1).cloned().collect();
                self.actions.deleting = Deleting::PutsBack(left);
            }
            Ask::Ended(requested, Ok(WriteOutcome::NotStored)) if *requested == wanted => {
                self.actions.deleting = Deleting::NotStored(place);
            }
            Ask::Ended(..) | Ask::Nothing => self.actions.deleting = Deleting::NotBack(place),
        }
        self.actions.back_sent = false;
        true
    }

    /// Deletes the action whose page is open.
    fn delete_open(&mut self) {
        self.actions.deleting = Deleting::No;
        if let Some(name) = self.actions.open.take() {
            if self.actions.giving.as_ref().is_some_and(|g| g.name == name) {
                self.drop_giving();
            }
            self.actions.change(|l| l.remove(&name));
            self.buttons_follow_action(&name, None);
            self.actions.keys_due = true;
            self.send_keys();
        }
    }

    /// Gives the action to a button.
    fn give(&mut self, device: DeviceId, position: KeyPosition, name: &str) {
        let Some(action) = self.actions.library().get(name) else {
            return;
        };
        let key = action.key;
        self.actions.moved = None;
        self.actions.looks_at = None;
        let stage = match key {
            Some(key) if self.desktop.shortcuts.has_action_key(key) => {
                if self.actions.is_saved() == Saved::No {
                    self.actions.save();
                }
                GiveStage::Saving(key)
            }
            Some(key) => {
                self.actions.keys_due = true;
                GiveStage::System(key)
            }
            None => GiveStage::Looking,
        };
        if !self.asks_in_a_window() {
            // Another program may have let go of one since. Each is tried once for a click.
            self.actions.taken.clear();
        }
        let does = (!self.input_devices.busy(device)).then(|| self.does_now(device, position));
        let changes = self.input_devices.changes_of(device, position);
        self.actions.given_from = Some((does.flatten(), changes));
        self.actions.giving = Some(Giving {
            device,
            position,
            name: name.to_owned(),
            stage,
        });
        self.tick_giving();
    }

    /// What a button does, as last read.
    fn does_now(&self, device: DeviceId, position: KeyPosition) -> Option<KeyAction> {
        let list = self.input_devices.list().iter();
        let device = list
            .filter(|s| s.peripheral.id == device)
            .find_map(|s| s.keys.as_ref());
        let keys = &device?.map.value()?.keys;
        keys.iter()
            .find(|k| k.position == position)
            .map(|k| k.action)
    }

    /// Whether what waits is still wanted: the action is there, and nothing else was chosen for its button since, here or on the
    /// device itself.
    fn is_still_wanted(&self, giving: &Giving) -> bool {
        let (device, position) = (giving.device, giving.position);
        let Some((does, changes)) = self.actions.given_from else {
            return self.actions.library().get(&giving.name).is_some();
        };
        let now = self.does_now(device, position);
        let same = does.zip(now).is_none_or(|(before, now)| before == now);
        same && changes == self.input_devices.changes_of(device, position)
            && self.actions.library().get(&giving.name).is_some()
    }

    /// Forgets what is being given to a button. A key that was asked for only for that is given back.
    fn drop_giving(&mut self) {
        let giving = self.actions.giving.take();
        self.actions.given_from = None;
        self.actions.looks_at = None;
        let asked = giving.is_some_and(|g| matches!(g.stage, GiveStage::System(_)));
        self.actions.keys_due |= asked;
    }

    /// Asks the system for the keys as they are to be, when it can take it: it takes one change at a time, and nothing that
    /// is wanted is forgotten meanwhile.
    fn send_keys(&mut self) {
        if !self.actions.keys_due {
            return;
        }
        let giving = self.actions.giving.as_ref().and_then(|g| match g.stage {
            GiveStage::System(key) => Some((g.name.as_str(), key)),
            GiveStage::Looking
            | GiveStage::Saving(_)
            | GiveStage::Device(_)
            | GiveStage::NotSaved
            | GiveStage::Refused
            | GiveStage::NoneLeft => None,
        });
        if self.no_action_keys().is_some() {
            self.actions.keys_due = false;
            self.actions.asks_key = false;
            if giving.is_some() {
                self.stage(GiveStage::Refused);
            }
            return;
        }
        if !self.desktop.action_keys_are_known() {
            return;
        }
        let asked_for = giving.map(|(_, key)| key);
        let keys = wanted(&self.actions.library().actions, giving);
        if self.desktop.ask_action_keys(keys) {
            self.actions.keys_due = false;
            self.actions.asked_for = asked_for;
        }
    }

    fn stage(&mut self, stage: GiveStage) {
        if let Some(giving) = &mut self.actions.giving {
            giving.stage = stage;
        }
    }

    /// Notes which buttons send the keys of actions, for when their device is away.
    fn see_places(&mut self) {
        let here = dc_api::input_devices::once_each(self.input_devices.list());
        let on = |s: &&InputSnapshot| s.state == InputState::On;
        let names: Vec<String> = here
            .iter()
            .filter(on)
            .map(crate::view::input::name)
            .collect();
        for s in &here {
            if let Some((buttons, freshness)) = buttons_of(s)
                && let Some(at) = read_at(freshness)
            {
                let name = crate::view::input::name(s);
                self.actions.see(Seen {
                    device: s.peripheral.id,
                    at,
                    buttons,
                    alike: names.iter().filter(|n| **n == name).count(),
                    name,
                });
            }
        }
    }

    /// Has every device read whose buttons are not known, and looks for the keys in the copies. Whether that is done.
    fn look_for_keys(&mut self) -> bool {
        if self.actions.looks_at.is_none() {
            let unread = |s: &&InputSnapshot| {
                let read = buttons_of(s).and_then(|(_, f)| read_at(f));
                s.state == InputState::On && read.is_none()
            };
            let list = self.input_devices.list().iter();
            let devices: Vec<DeviceId> = list.filter(unread).map(|s| s.peripheral.id).collect();
            for id in &devices {
                self.input_devices.read_aside(*id, true);
            }
            let now = Instant::now();
            self.actions.looks_at = Some((devices, now.checked_add(LOOKS).unwrap_or(now)));
            self.actions.look_at_copies();
        }
        let Some((devices, until)) = self.actions.looks_at.clone() else {
            return true;
        };
        if Instant::now() >= until {
            tracing::warn!("a device was not read in time: what it did last counts");
            return true;
        }
        // Each is looked at: one that made room for a change is read again.
        let unread = devices.into_iter();
        let unread = unread.filter(|id| !self.input_devices.keys_are_read(*id));
        unread.count() == 0 && self.actions.copies.is_some()
    }

    /// A key that no action has, no button sends as last read, no copy of what one did has, and the system has not refused.
    fn free_key(&self) -> Option<ActionKey> {
        let mut used: BTreeSet<ActionKey> = self.actions.places.keys().collect();
        used.extend(self.actions.copies.iter().flatten());
        used.extend(self.actions.library().keys());
        used.extend(&self.actions.taken);
        // Else a button with that macro would do the action too.
        let macros = self
            .input_devices
            .list()
            .iter()
            .filter_map(|s| s.macros.as_ref()?.value());
        let steps = macros
            .flat_map(|m| &m.stored)
            .flat_map(|m| m.made_of.steps());
        used.extend(steps.filter_map(|step| match step.press {
            MacroPress::Key(key) => ActionKey::of_stroke(key),
            MacroPress::Mouse(_) | MacroPress::Media(_) => None,
        }));
        // A device that was never read since can still have the key of a deleted action on a button: the last choice.
        let library = self.actions.library();
        let old = |k: &ActionKey| library.deleted.contains(k) || library.replaced.contains_key(k);
        let free: Vec<ActionKey> = ActionKey::here()
            .into_iter()
            .filter(|k| !used.contains(k))
            .collect();
        let new = free.iter().find(|k| !old(k));
        new.or(free.first()).copied()
    }

    /// Goes on with giving an action to a button, as far as it comes without waiting.
    fn tick_giving(&mut self) -> bool {
        let ended = self.desktop.shortcuts.take_actions_ended();
        let mut changed = ended.is_some();
        if ended.is_some() && !self.actions.keys_due {
            self.actions.asks_key = false;
        }
        if let Some(ended) = &ended {
            self.system_answered(ended);
        }
        while let Some(giving) = self.actions.giving.clone() {
            // Looked at before every step, so also right before the device gets its key.
            if !self.is_still_wanted(&giving) {
                self.drop_giving();
                self.send_keys();
                return true;
            }
            if !self.give_step(&giving) {
                break;
            }
            changed = true;
        }
        changed
    }

    /// One step of it. Whether it came further.
    fn give_step(&mut self, giving: &Giving) -> bool {
        match giving.stage {
            GiveStage::Looking => {
                if !self.look_for_keys() {
                    return false;
                }
                let next = self.free_key().or_else(|| {
                    // Each was refused once since the start, which can be long ago.
                    let again = self.asks_in_a_window() && !self.actions.taken.is_empty();
                    self.actions.taken.retain(|_| !again);
                    self.free_key()
                });
                self.actions.keys_due |= next.is_some();
                self.stage(next.map_or(GiveStage::NoneLeft, GiveStage::System));
                self.send_keys();
            }
            GiveStage::Saving(key) => match self.actions.is_saved() {
                Saved::Waits => return false,
                Saved::Yes => self.stage(GiveStage::Device(key)),
                Saved::No => self.stage(GiveStage::NotSaved),
            },
            GiveStage::Device(key) => {
                if self.input_devices.busy(giving.device) {
                    return false;
                }
                let action = self.actions.library().get(&giving.name);
                let has_it = action.is_some_and(|a| a.key == Some(key));
                self.actions.giving = None;
                self.actions.given_from = None;
                if has_it {
                    self.send_key(giving.device, giving.position, key);
                }
            }
            GiveStage::System(_) => {
                let due = self.actions.keys_due;
                self.send_keys();
                return due && !self.actions.keys_due;
            }
            GiveStage::NotSaved | GiveStage::Refused | GiveStage::NoneLeft => return false,
        }
        true
    }

    /// The system answered a request for the keys of actions.
    fn system_answered(&mut self, ended: &Result<(), ShortcutError>) {
        let asked_for = self.actions.asked_for.take();
        let giving = self.actions.giving.clone();
        let Some(Giving { name, stage, .. }) = giving.filter(|g| self.is_still_wanted(g)) else {
            // What it was asked for is not wanted any more.
            self.actions.keys_due |= asked_for.is_some();
            return;
        };
        let GiveStage::System(key) = stage else {
            return;
        };
        if asked_for != Some(key) {
            // That was a request from before this one. What it was for goes with the next.
            return;
        }
        if ended.is_ok() && self.desktop.shortcuts.has_action_key(key) {
            let before = self.actions.library().get(&name).and_then(|a| a.key);
            if self.actions.change(|l| l.give_key(&name, key)) == Some(true) {
                self.actions.moved = before.filter(|b| *b != key).map(|from| Moved {
                    name,
                    from,
                    to: key,
                });
                self.stage(GiveStage::Saving(key));
            } else {
                // The action was deleted meanwhile.
                self.actions.giving = None;
                self.actions.keys_due = true;
            }
            return;
        }
        if ended.is_ok() {
            // Another program has it, or the person left it without a key: the next one.
            self.actions.taken.insert(key);
            if !self.asks_in_a_window() {
                self.stage(GiveStage::Looking);
                return;
            }
        } else if *ended == Err(ShortcutError::Dismissed) {
            tracing::debug!("the person closed the window for the key of an action");
        }
        self.stage(GiveStage::Refused);
    }

    /// The device gets the key, with the change every key gets.
    fn send_key(&mut self, device: DeviceId, position: KeyPosition, key: ActionKey) {
        if let Some(stroke) = key.stroke() {
            let request = KeyRequest::One(position, KeyChange::Key(stroke));
            self.input_devices.request_keys(device, request);
        }
    }

    /// Whether the system asks the person for each key.
    #[must_use]
    pub fn asks_in_a_window(&self) -> bool {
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

    /// Another change of a button, as its page asks for it (tests).
    #[cfg(feature = "test-seams")]
    pub fn change_button(&mut self, device: DeviceId, request: KeyRequest) {
        self.input_devices.request_keys(device, request);
    }

    /// The same for a macro that the mouse stores (tests).
    #[cfg(feature = "test-seams")]
    pub fn change_macro(&mut self, device: DeviceId, intent: crate::input_macros::MacroIntent) {
        self.input_devices.apply_macro(device, intent);
    }

    /// The same for a setting of a device (tests).
    #[cfg(feature = "test-seams")]
    pub fn change_setting(
        &mut self,
        device: DeviceId,
        setting: dc_api::input_devices::InputSetting,
    ) {
        self.input_devices.request(device, setting);
    }

    /// Why no button can have an action here.
    #[must_use]
    pub fn no_action_keys(&self) -> Option<NoActionKeys> {
        self.desktop.no_action_keys()
    }

    /// The buttons that have this action, as their devices said it last: those that are here first.
    #[must_use]
    pub fn places_of(&self, action: &Action) -> Vec<Place> {
        let Some(key) = action.key else {
            return Vec::new();
        };
        let place = |device, name: &str, button: &Button, as_of| Place {
            device,
            device_name: name.to_owned(),
            position: button.position,
            button: button.name.clone(),
            as_of,
            another: false,
        };
        let mut places = Vec::new();
        // What was read of these is current. The same device by its other way, cable or receiver, is there once.
        let mut read = Vec::new();
        for s in &dc_api::input_devices::once_each(self.input_devices.list()) {
            let Some((buttons, freshness)) = buttons_of(s) else {
                continue;
            };
            if read_at(freshness).is_none() {
                continue;
            }
            let name = crate::view::input::name(s);
            let ours = buttons.iter().filter(|b| b.key == key);
            places.extend(ours.map(|b| place(s.peripheral.id, &name, b, None)));
            read.push((s.peripheral.id, name));
        }
        for seen in self.actions.places.all() {
            if read.iter().any(|(id, _)| *id == seen.device) {
                continue;
            }
            // An older reading of the same device, at another USB port, is not among them any more.
            let another = read.iter().any(|(_, name)| *name == seen.name);
            for button in seen.buttons.iter().filter(|b| b.key == key) {
                places.push(Place {
                    another,
                    ..place(seen.device, &seen.name, button, Some(seen.at))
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
                if let Some(action) = self.actions.opened() {
                    self.actions.look_at_files(std::iter::once(&action.does));
                }
                return page(ActionsPage::One);
            }
            ActionIntent::Switch(name, on) => return self.switch(name, on),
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
                self.look_for_programs();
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
                self.actions.back_sent = false;
            }
            ActionIntent::AskKeyAgain => {
                self.actions.asks_key = true;
                self.actions.keys_due = true;
                self.send_keys();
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
            ActionIntent::Leave(of) => self.actions.ask_leave(of),
            ActionIntent::TakeLeaveBack => self.actions.take_leave_back(),
            ActionIntent::ChooseFile => self.actions.choose_file(),
            ActionIntent::File(intent) => return self.apply_file(intent),
            ActionIntent::Give(device, position, name) => {
                self.actions.offered = None;
                self.give(device, position, &name);
            }
            ActionIntent::CancelGive => {
                self.drop_giving();
                self.send_keys();
            }
            ActionIntent::NewFor(device, position) => {
                self.actions.made_for = Some((device, position));
                self.edit(Draft::default());
                return page(ActionsPage::Edit);
            }
        }
        None
    }

    /// Turns an action on or off. One from a file is turned on where all of it is shown; the page to go to for that.
    fn switch(&mut self, name: String, on: bool) -> Option<Route> {
        let action = self.actions.library().get(&name)?;
        // The last one that was open is still noted in the list.
        let on_its_page = *self.route() == Route::Actions(ActionsPage::One)
            && self.actions.open.as_ref() == Some(&name);
        if on && action.unread && !on_its_page {
            return self.apply_action(ActionIntent::Open(name));
        }
        self.actions.change(|l| {
            if let Some(action) = l.get_mut(&name) {
                action.switch(on);
            }
        });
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
        self.look_for_programs();
    }

    /// What the page needs to know about programs: the list, unless it is there, and whether the one that is written is.
    fn look_for_programs(&mut self) {
        let kind = self.actions.draft().map(|d| d.kind);
        let opens = matches!(kind, Some(Kind::Installed | Kind::Program));
        if opens && self.actions.programs == Programs::Unknown {
            self.actions.look_for_programs();
        }
        self.actions.seek_program();
        if kind == Some(Kind::File)
            && let Some(draft) = self.actions.draft()
        {
            self.actions.look_at_files(std::iter::once(&draft.does()));
        }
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
        if let Some(old) = old.as_ref().filter(|o| **o != name) {
            self.buttons_follow_action(old, Some(&name));
        }
        if let Some(giving) = &mut self.actions.giving
            && Some(&giving.name) == old.as_ref()
        {
            giving.name.clone_from(&name);
        }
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

/// The keys the actions have, each with what the desktop's window calls it. The action that is being given one has that.
fn wanted(actions: &[Action], given: Option<(&str, ActionKey)>) -> Vec<(ActionKey, String)> {
    let key = |a: &Action| match given {
        Some((name, key)) if name == a.name => Some(key),
        Some(_) | None => a.key,
    };
    let all = actions.iter();
    all.filter_map(|a| Some((key(a)?, format!("Action: {}", a.name))))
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
