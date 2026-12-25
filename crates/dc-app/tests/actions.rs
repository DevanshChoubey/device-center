//! Actions behind the pages: a button gets one, a press does it, and what the desktop refuses changes nothing.
//!
//! derived-doc: the order (the system's key first, then the device's confirmed change) is the mock's
//! (design/mock/NOTES.md, "Actions"). The desktop and the mouse are fakes that keep what they were asked.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::actions::{ActionKey, Does, Library, Private};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::shortcuts::{Bound, ShortcutError, ShortcutEvent, ShortcutRequest, Style};
use dc_api::input_devices::{KeyChange, KeyPosition, KeyRequest};
use dc_app::actions::{ActionHub, GiveStage};
use dc_core::DeviceId;
use rig::inputs::{Fake, home, mouse_with_keys};
use rig::{Rig, ThemeMode};

/// The back button of the mouse.
const BACK: KeyPosition = KeyPosition(4);

fn key(text: &str) -> ActionKey {
    ActionKey::from_text(text).unwrap()
}

fn library() -> Library {
    let mut library = Library::default();
    for name in ["Sign-off", "Greeting"] {
        let does = Does::Text(Private::new("Hello".to_owned()));
        library.keep(None, name, does).unwrap();
    }
    library
}

struct Scene {
    rig: Rig,
    fake: Fake,
    remote: Remote,
    mouse: DeviceId,
}

impl Scene {
    fn with(library: Library) -> Self {
        let mouse = mouse_with_keys();
        let fake = Fake::with(vec![mouse.clone()]);
        let mut rig = home(&fake, ThemeMode::Dark);
        rig.core_mut().actions = ActionHub::with(library);
        let remote = rig.mock_desktop();
        rig.advance_ms(100);
        Self {
            rig,
            fake,
            remote,
            mouse: mouse.peripheral.id,
        }
    }

    fn give(&mut self, name: &str) {
        let mouse = self.mouse;
        self.rig.core_mut().give_action(mouse, BACK, name);
        self.rig.advance_ms(50);
    }

    /// What the desktop was asked for actions: the request, and the keys.
    fn asked(&self) -> Vec<(u64, Vec<String>)> {
        let texts =
            |keys: Vec<(ActionKey, String)>| keys.iter().map(|(k, _)| k.to_text()).collect();
        let commands = self.remote.commands().into_iter();
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only the requests for actions count"
        )]
        let asked = commands
            .filter_map(|c| match c {
                Command::Shortcuts(
                    ShortcutRequest::Actions { request, keys }
                    | ShortcutRequest::Restore { request, keys, .. },
                ) => Some((request, texts(keys))),
                _ => None,
            })
            .collect();
        asked
    }

    fn answer(&mut self, request: u64, result: Result<&[&str], ShortcutError>) {
        let result = result.map(|keys| Bound {
            action_keys: keys.iter().map(|k| key(k)).collect(),
            ..Bound::none(Style::Desktop)
        });
        let event = ShortcutEvent::Answer { request, result };
        self.rig.desktop_says(&self.remote, Event::Shortcuts(event));
        self.rig.advance_ms(50);
    }

    /// What the mouse was asked to change.
    fn written(&self) -> Vec<KeyRequest> {
        self.fake.0.lock().unwrap().key_sets.clone()
    }

    fn key_of(&self, name: &str) -> Option<ActionKey> {
        self.rig.core().actions.library().get(name).unwrap().key
    }
}

fn press_of(text: &str) -> KeyRequest {
    KeyRequest::One(BACK, KeyChange::Key(key(text).stroke().unwrap()))
}

#[test]
fn the_mouse_is_changed_only_after_the_desktop_gave_the_key() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let [(request, keys)] = &scene.asked()[..] else {
        panic!("one request")
    };
    assert_eq!(keys, &["f16"]);
    assert_eq!(scene.written(), []);
    assert_eq!(scene.key_of("Sign-off"), None);
    scene.answer(*request, Ok(&["f16"]));
    assert_eq!(scene.written(), [press_of("f16")]);
    assert_eq!(scene.key_of("Sign-off"), Some(key("f16")));
}

#[test]
fn a_window_that_is_closed_changes_nothing() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let request = scene.asked()[0].0;
    scene.answer(request, Err(ShortcutError::Dismissed));
    assert_eq!(scene.written(), []);
    assert_eq!(scene.key_of("Sign-off"), None);
    let giving = scene.rig.core().actions.giving().unwrap();
    assert_eq!(giving.stage, GiveStage::Refused);
}

#[test]
fn a_key_the_desktop_left_out_is_not_given_to_the_mouse() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let request = scene.asked()[0].0;
    // It answers without an error, and without the key: the person left it "Disabled".
    scene.answer(request, Ok(&[]));
    assert_eq!(scene.written(), []);
    // The next try asks for another one.
    scene.give("Sign-off");
    assert_eq!(scene.asked()[0].1, ["f17"]);
}

#[test]
fn a_key_that_a_button_sends_already_is_not_taken() {
    let mut mouse = mouse_with_keys();
    let map = mouse.keys.as_mut().unwrap();
    let dc_core::Reading::Value { value, .. } = &mut map.map else {
        panic!("a map")
    };
    let stroke = key("f16").stroke().unwrap();
    value.keys.last_mut().unwrap().action = dc_api::input_devices::KeyAction::Key(stroke);
    let mut scene = Scene::with(library());
    scene.fake.0.lock().unwrap().list = vec![mouse];
    scene.rig.advance_ms(2_000);
    scene.give("Sign-off");
    assert_eq!(scene.asked()[0].1, ["f17"]);
}

#[test]
fn an_action_that_has_its_key_goes_to_another_button_without_a_question() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16"]));
    scene.give("Sign-off");
    assert_eq!(scene.asked(), []);
    // The other action gets a key of its own, beside the first.
    scene.give("Greeting");
    assert_eq!(scene.asked()[0].1, ["f16", "f17"]);
}

#[test]
fn what_was_given_before_is_asked_for_at_the_start() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let scene = Scene::with(library);
    assert_eq!(scene.asked()[0].1, ["f16"]);
}

#[test]
fn a_key_the_desktop_takes_back_is_told_once_and_the_action_is_known_to_lack_it() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let mut scene = Scene::with(library);
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16"]));
    let lacks = |scene: &Scene| {
        let core = scene.rig.core();
        core.has_lost_key(core.actions.library().get("Sign-off").unwrap())
    };
    assert!(!lacks(&scene));
    let mut told = 0;
    // The desktop says it again with every other change on its page.
    for _ in 0..2 {
        let gone = ShortcutEvent::Changed(Bound::none(Style::Desktop));
        scene
            .rig
            .desktop_says(&scene.remote, Event::Shortcuts(gone));
        scene.rig.advance_ms(50);
        let commands = scene.remote.commands().into_iter();
        let ours = commands.filter(
            |c| matches!(c, Command::Notify(n) if n.summary == "Sign-off has no key any more"),
        );
        told += ours.count();
    }
    assert_eq!(told, 1);
    // Its button still sends the key, so the action keeps it: the page can say so, and the desktop can be asked again.
    assert_eq!(scene.key_of("Sign-off"), Some(key("f16")));
    assert!(lacks(&scene));
}

#[test]
fn the_key_of_a_deleted_action_is_taken_only_when_no_other_is_left() {
    let mut library = library();
    library.deleted.insert(key("f16"));
    let mut scene = Scene::with(library.clone());
    scene.give("Sign-off");
    assert_eq!(scene.asked()[0].1, ["f17"]);
    // After years of deleting, every key was one.
    library.deleted.extend(ActionKey::here());
    let mut scene = Scene::with(library);
    scene.give("Sign-off");
    assert_eq!(scene.asked()[0].1, ["f16"]);
}

#[test]
fn an_action_that_is_deleted_or_edited_while_the_desktop_asks_leaves_the_mouse_alone() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let request = scene.asked()[0].0;
    let mut other = library();
    other.remove("Sign-off");
    scene
        .rig
        .core_mut()
        .actions
        .show(|hub| *hub.library = other);
    scene.answer(request, Ok(&["f16"]));
    assert_eq!(scene.written(), []);
}

#[test]
fn a_key_that_was_gone_before_the_start_is_not_told_again() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let mut scene = Scene::with(library);
    let request = scene.asked()[0].0;
    // GNOME says what changed before it answers, also at the start.
    let none = ShortcutEvent::Changed(Bound::none(Style::Desktop));
    scene
        .rig
        .desktop_says(&scene.remote, Event::Shortcuts(none));
    scene.answer(request, Ok(&[]));
    let commands = scene.remote.commands();
    let told = commands.iter().any(|c| matches!(c, Command::Notify(_)));
    assert!(!told, "it was told when it went");
    let core = scene.rig.core();
    let action = core.actions.library().get("Sign-off").unwrap();
    assert!(core.has_lost_key(action));
}

#[test]
fn nothing_of_a_text_is_in_what_the_desktop_is_told() {
    let mut library = Library::default();
    let does = Does::Text(Private::new("hunter2".to_owned()));
    library.keep(None, "Sign-off", does).unwrap();
    let mut scene = Scene::with(library);
    scene.give("Sign-off");
    let said = format!("{:?}", scene.remote.commands());
    assert!(
        said.contains("Action: Sign-off") && !said.contains("hunter2"),
        "{said}"
    );
}
