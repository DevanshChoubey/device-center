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
            let written = std::mem::take(&mut self.scene.fake.0.lock().unwrap().key_sets);
            for request in &written {
                self.write(*request);
            }
            if asked.is_empty() && written.is_empty() {
                return;
            }
        }
    }

    fn write(&mut self, request: KeyRequest) {
        let KeyRequest::One(position, KeyChange::Key(stroke)) = request else {
            panic!("only keys are given here: {request:?}")
        };
        let given = ActionKey::of_stroke(stroke).unwrap();
        assert!(self.ours.contains(&given), "not ours: {:#?}", self.story);
        let map = &mut self.mouse.keys.as_mut().unwrap().map;
        let dc_core::Reading::Value { value, .. } = map else {
            panic!("a map")
        };
        let binding = value.keys.iter_mut().find(|k| k.position == position);
        binding.unwrap().action = KeyAction::Key(stroke);
        self.scene.fake.0.lock().unwrap().list = vec![self.mouse.clone()];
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
        match dice.below(7) {
            0..=2 if self.here => {
                let (button, words) = dice.one_of(&BUTTONS);
                let closes = self.closes;
                self.story
                    .push(format!("{name} to the {words}, window closed: {closes}"));
                self.scene.give_to(button, name);
            }
            3 => {
                self.story.push(format!("{name} is deleted and made again"));
                self.scene.rig.go(Route::Actions(ActionsPage::List));
                self.scene.rig.click_first(name);
                self.scene.rig.click("Delete\u{2026}");
                let only = self.scene.rig.has("Delete only");
                self.scene
                    .rig
                    .click(if only { "Delete only" } else { "Delete" });
                self.scene.rig.core_mut().actions.show(|hub| {
                    hub.library.keep(None, name, does()).unwrap();
                });
            }
            4 => self.system_changes(dice),
            5 => self.restart(),
            _ => {
                self.here = !self.here;
                self.story.push(format!("the mouse is here: {}", self.here));
                let list = if self.here {
                    vec![self.mouse.clone()]
                } else {
                    Vec::new()
                };
                self.scene.fake.0.lock().unwrap().list = list;
            }
        }
        self.settle();
        self.scene.rig.advance_ms(300);
        self.settle();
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

#[test]
fn after_whatever_happens_the_pages_say_what_is_true() {
    for (seed, style) in (1..=5).flat_map(|s| [(s, Style::Desktop), (s, Style::Own)]) {
        let mut dice = Dice(seed * 0x9E37_79B9);
        let mut world = World::new(style);
        world.settle();
        for _ in 0..25 {
            world.step(&mut dice);
            world.check();
        }
    }
}
