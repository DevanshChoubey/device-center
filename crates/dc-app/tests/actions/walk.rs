//! A walk over what can happen to the keys of actions, seen from the pages: whatever happened, no two actions share a key, no
//! button was given a key that the system had not given, and what a page says of a button is true.
//!
//! What the desktops do to the other shortcuts is walked over beside the part that talks to them (`keeper_tests.rs`).

use std::collections::{BTreeMap, BTreeSet};

use dc_api::WriteOutcome;
use dc_api::actions::Places;
use dc_api::input_devices::{InputSnapshot, KeyAction};
use dc_app::actions::ActionsPage;

use super::*;

const NAMES: [&str; 3] = ["Sign-off", "Greeting", "Address"];
const BUTTONS: [(KeyPosition, &str); 3] = [
    (KeyPosition(4), "Back button"),
    (KeyPosition(5), "Forward button"),
    (KeyPosition(0x0F), "Thumb button"),
];

/// Numbers that look random and are the same at every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let n = u64::try_from(n).unwrap();
        usize::try_from(self.0.checked_rem(n).unwrap()).unwrap()
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        *all.get(self.below(all.len())).unwrap()
    }

    fn yes(&mut self) -> bool {
        self.below(2) == 0
    }
}

/// What the person wants of a button.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wanted {
    /// The action of this name.
    Action(String),
    /// Middle click.
    Middle,
    /// Nothing that waits: it was cancelled, or the action deleted.
    Nothing,
}

/// The system and the mouse as they are, whatever the app thinks.
struct World {
    scene: Scene,
    /// The keys of actions that are the app's.
    ours: BTreeSet<ActionKey>,
    /// Keys another program holds, or that the person switched off on the desktop's page.
    away: BTreeSet<ActionKey>,
    /// The keys the person agreed to: the desktop asks nobody about them.
    known: BTreeSet<ActionKey>,
    /// The person closes the window of the desktop.
    closes: bool,
    mouse: InputSnapshot,
    here: bool,
    /// Another mouse of the same model, whose back button sends a key of an action.
    twin: Option<InputSnapshot>,
    /// How many times the mouse was put into another USB port.
    ports: u8,
    /// The last thing that was asked of each button: nothing older may be written after it.
    last: BTreeMap<KeyPosition, Wanted>,
    story: Vec<String>,
}

fn some_actions() -> Library {
    let mut library = Library::default();
    for name in NAMES {
        library.keep(None, name, does()).unwrap();
    }
    library
}

fn does() -> Does {
    Does::Scene("Office".to_owned())
}

impl World {
    fn new(style: Style) -> Self {
        let scene = if style == Style::Own {
            Scene::own(some_actions())
        } else {
            Scene::with(some_actions())
        };
        scene.fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
        Self {
            scene,
            ours: BTreeSet::new(),
            away: BTreeSet::new(),
            known: BTreeSet::new(),
            closes: false,
            mouse: mouse_with_keys(),
            here: true,
            twin: None,
            ports: 0,
            last: BTreeMap::new(),
            story: vec![format!("{style:?}")],
        }
    }

    /// Answers whatever the app asks, and does what it asks of the mouse.
    fn settle(&mut self) {
        for round in 0.. {
            assert!(round < 100, "it asks without end: {:#?}", self.story);
            self.scene.rig.advance_ms(50);
            let asked = self.scene.asked();
            for (request, keys) in &asked {
                let keys: BTreeSet<ActionKey> = keys.iter().map(|k| key(k)).collect();
                let refused = self.scene.style == Style::Desktop
                    && self.closes
                    && !keys.is_subset(&self.known);
                if !refused {
                    self.known.clone_from(&keys);
                    self.ours = keys.difference(&self.away).copied().collect();
                }
                let ours: Vec<String> = self.ours.iter().map(|k| k.to_text()).collect();
                let ours: Vec<&str> = ours.iter().map(String::as_str).collect();
                let result = if refused {
                    Err(ShortcutError::Dismissed)
                } else {
                    Ok(&ours[..])
                };
                self.scene.answer(*request, result);
            }
            if !self.take_written() && asked.is_empty() {
                return;
            }
        }
    }

    /// Does what the mouse was asked for since. Whether there was anything.
    fn take_written(&mut self) -> bool {
        let written = std::mem::take(&mut self.scene.fake.0.lock().unwrap().key_sets);
        for request in &written {
            self.write(*request);
        }
        !written.is_empty()
    }

    fn write(&mut self, request: KeyRequest) {
        let KeyRequest::One(position, change) = request else {
            panic!("only buttons are changed here: {request:?}")
        };
        let wanted = self.last.get(&position).cloned();
        let action = match change {
            KeyChange::Key(stroke) => {
                let given = ActionKey::of_stroke(stroke).unwrap();
                let story = &self.story;
                assert!(self.ours.contains(&given), "not ours: {story:#?}");
                let library = self.scene.rig.core().actions.library();
                let of = library
                    .with_key(given)
                    .map(|a| Wanted::Action(a.name.clone()));
                assert_eq!(of, wanted, "something else was chosen since: {story:#?}");
                KeyAction::Key(stroke)
            }
            KeyChange::Mouse(button) => {
                assert_eq!(wanted, Some(Wanted::Middle), "{:#?}", self.story);
                KeyAction::Mouse(button)
            }
            KeyChange::Media(_) | KeyChange::Function(_) | KeyChange::Off | KeyChange::Original => {
                panic!("nobody asked for it: {change:?}")
            }
        };
        let map = &mut self.mouse.keys.as_mut().unwrap().map;
        let dc_core::Reading::Value { value, .. } = map else {
            panic!("a map")
        };
        let binding = value.keys.iter_mut().find(|k| k.position == position);
        binding.unwrap().action = action;
        self.connect();
    }

    /// The devices that are connected now.
    fn connect(&mut self) {
        let mouse = self.here.then(|| self.mouse.clone());
        let list = mouse.into_iter().chain(self.twin.clone()).collect();
        self.scene.fake.0.lock().unwrap().list = list;
    }

    /// Which key each button sends.
    fn sent(&self) -> BTreeMap<&'static str, ActionKey> {
        let map = self.mouse.keys.as_ref().unwrap().map.value().unwrap();
        let of = |(position, name): (KeyPosition, &'static str)| {
            let binding = map.keys.iter().find(|k| k.position == position)?;
            let KeyAction::Key(stroke) = binding.action else {
                return None;
            };
            Some((name, ActionKey::of_stroke(stroke)?))
        };
        BUTTONS.into_iter().filter_map(of).collect()
    }

    fn step(&mut self, dice: &mut Dice) {
        self.closes = dice.below(3) == 0;
        let name = dice.one_of(&NAMES);
        let button = dice.one_of(&BUTTONS);
        match dice.below(9) {
            0..=3 if self.here => {
                self.give(name, button);
                // Before the system or the mouse has answered.
                if dice.yes() {
                    self.meanwhile(dice, button);
                }
            }
            4 => self.delete(name),
            5 => self.system_changes(dice),
            6 => self.restart(),
            7 => self.plug(dice),
            _ => {
                self.here = !self.here;
                self.story.push(format!("the mouse is here: {}", self.here));
                self.connect();
            }
        }
        self.settle();
        self.scene.rig.advance_ms(300);
        self.settle();
    }

    fn give(&mut self, name: &str, (button, words): (KeyPosition, &str)) {
        let closes = self.closes;
        self.story
            .push(format!("{name} to the {words}, window closed: {closes}"));
        self.last.insert(button, Wanted::Action(name.to_owned()));
        let mouse = self.mouse.peripheral.id;
        self.scene.rig.core_mut().give_action(mouse, button, name);
        self.scene.rig.advance_ms(50);
        self.take_written();
    }

    /// Something else is done while giving an action waits.
    fn meanwhile(&mut self, dice: &mut Dice, (button, words): (KeyPosition, &str)) {
        match dice.below(3) {
            0 => {
                self.story
                    .push(format!("meanwhile the {words} is Middle click"));
                self.last.insert(button, Wanted::Middle);
                let middle = dc_api::input_devices::MouseButton::Middle;
                let request = KeyRequest::One(button, KeyChange::Mouse(middle));
                let mouse = self.mouse.peripheral.id;
                self.scene.rig.core_mut().change_button(mouse, request);
            }
            1 => {
                let name = dice.one_of(&NAMES);
                self.delete(name);
            }
            _ => {
                let (from, to) = (dice.one_of(&NAMES), dice.one_of(&NAMES));
                self.rename_and_back(from, to);
            }
        }
    }

    fn delete(&mut self, name: &str) {
        self.story.push(format!("{name} is deleted and made again"));
        self.scene.rig.go(Route::Actions(ActionsPage::List));
        self.scene.rig.click_first(name);
        self.scene.rig.click("Delete\u{2026}");
        let only = self.scene.rig.has("Delete only");
        self.scene
            .rig
            .click(if only { "Delete only" } else { "Delete" });
        for wanted in self.last.values_mut() {
            if *wanted == Wanted::Action(name.to_owned()) {
                *wanted = Wanted::Nothing;
            }
        }
        self.scene.rig.core_mut().actions.show(|hub| {
            hub.library.keep(None, name, does()).unwrap();
        });
    }

    /// Two actions change their names, through the page: what waits goes with the action.
    fn rename_and_back(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        self.story
            .push(format!("{from} and {to} change their names"));
        for (old, new) in [(from, "Between"), (to, from), ("Between", to)] {
            self.scene.rig.go(Route::Actions(ActionsPage::List));
            self.scene.rig.click_first(old);
            self.scene.rig.click("Edit");
            self.scene.rig.core_mut().actions.show(|hub| {
                new.clone_into(&mut hub.draft.as_mut().unwrap().name);
            });
            self.scene.rig.advance_ms(20);
            self.scene.rig.click("Save");
            for wanted in self.last.values_mut() {
                if *wanted == Wanted::Action(old.to_owned()) {
                    *wanted = Wanted::Action(new.to_owned());
                }
            }
        }
    }

    /// The mouse goes to another USB port, where it has another id; or a mouse of the same model comes or goes.
    fn plug(&mut self, dice: &mut Dice) {
        if dice.yes() {
            self.ports = self.ports.saturating_add(1);
            self.story
                .push(format!("the mouse is at port {}", self.ports));
            self.mouse.peripheral.id = DeviceId::from_bytes([self.ports.saturating_add(100); 16]);
        } else if self.twin.take().is_none() {
            self.story
                .push("another one of this model comes".to_owned());
            let mut twin = mouse_with_keys();
            twin.peripheral.id = DeviceId::from_bytes([50; 16]);
            self.twin = Some(twin);
        } else {
            self.story.push("the other one goes".to_owned());
        }
        self.connect();
    }

    /// Another program takes a key or lets go of it; or the person does so on the page of the desktop.
    fn system_changes(&mut self, dice: &mut Dice) {
        let all: Vec<ActionKey> = ActionKey::here().into_iter().take(5).collect();
        let one = dice.one_of(&all);
        let away = dice.yes();
        let own = self.scene.style == Style::Own;
        if own && self.ours.contains(&one) {
            // Nobody gets a key that is registered already.
            return;
        }
        self.story
            .push(format!("{} is away: {away}", one.to_text()));
        if away {
            self.away.insert(one);
        } else {
            self.away.remove(&one);
        }
        if own {
            return;
        }
        self.ours = self.known.difference(&self.away).copied().collect();
        let bound = Bound {
            action_keys: self.ours.clone(),
            ..Bound::none(Style::Desktop)
        };
        let event = Event::Shortcuts(ShortcutEvent::Changed(bound));
        self.scene.rig.desktop_says(&self.scene.remote, event);
    }

    fn restart(&mut self) {
        self.story.push("restart".to_owned());
        let library = self.scene.rig.core().actions.library().clone();
        let mut places = Places::default();
        let hub = &mut self.scene.rig.core_mut().actions;
        hub.show(|hub| places.clone_from(hub.places));
        *hub = ActionHub::with(library);
        hub.show(|hub| *hub.places = places);
        let ready = ShortcutEvent::Ready(Ok(Bound::none(self.scene.style)));
        self.ours.clear();
        self.scene.remote = self
            .scene
            .rig
            .use_desktop(vec![Event::Shortcuts(ready)], true);
    }

    fn check(&mut self) {
        let library = self.scene.rig.core().actions.library().clone();
        assert_eq!(library.check(), Ok(()), "{:#?}", self.story);
        let sent = self.sent();
        for action in &library.actions {
            self.scene.rig.go(Route::Actions(ActionsPage::List));
            self.scene.rig.click_first(&action.name);
            let on = self.scene.rig.sub_of_row("On").unwrap_or_default();
            let on_a_button = action.key.is_some_and(|k| sent.values().any(|s| *s == k));
            let ours = action.key.is_some_and(|k| self.ours.contains(&k));
            let expected = match (on_a_button, ours, self.here) {
                (false, ..) => "No button has it yet.",
                (true, false, _) => "Its button does nothing now.",
                (true, true, true) => "Its button works.",
                (true, true, false) => {
                    "Its button works, if the device still does what it did when it was last read."
                }
            };
            assert_eq!(on, expected, "{}: {:#?}", action.name, self.story);
        }
    }
}

fn walk(style: Style) {
    for seed in 1..=6 {
        let mut dice = Dice(0x9E37_79B9_u64.saturating_mul(seed));
        let mut world = World::new(style);
        world.settle();
        for _ in 0..25 {
            world.step(&mut dice);
            world.check();
        }
    }
}

#[test]
fn after_whatever_happens_the_pages_say_what_is_true_where_the_desktop_gives_the_keys() {
    walk(Style::Desktop);
}

#[test]
fn after_whatever_happens_the_pages_say_what_is_true_where_the_app_registers_them() {
    walk(Style::Own);
}
