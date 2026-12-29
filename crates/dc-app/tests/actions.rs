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

use dc_api::actions::{ActionKey, ClickButton, Does, Library, PointerWork, Private};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::shortcuts::{Bound, ShortcutError, ShortcutEvent, ShortcutRequest, Style};
use dc_api::input_devices::{KeyChange, KeyPosition, KeyRequest};
use dc_app::actions::{ActionHub, GiveStage};
use dc_app::route::Route;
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
    style: Style,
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
            style: Style::Desktop,
        }
    }

    /// On Windows and macOS: the app registers the keys itself.
    fn own(library: Library) -> Self {
        let mut scene = Self::with(library);
        scene.style = Style::Own;
        let ready = ShortcutEvent::Ready(Ok(Bound::none(Style::Own)));
        scene.remote = scene.rig.use_desktop(vec![Event::Shortcuts(ready)], true);
        scene.rig.advance_ms(100);
        scene
    }

    fn give(&mut self, name: &str) {
        self.give_to(BACK, name);
    }

    fn give_to(&mut self, button: KeyPosition, name: &str) {
        let mouse = self.mouse;
        self.rig.core_mut().give_action(mouse, button, name);
        self.rig.advance_ms(50);
    }

    fn stage(&self) -> Option<GiveStage> {
        let giving = self.rig.core().actions.giving();
        giving.map(|g| g.stage.clone())
    }

    /// The person opens the window for the other shortcuts; the number of that request.
    fn choose_shortcuts(&mut self) -> u64 {
        self.rig.go(Route::Settings);
        self.rig.click("Choose keys\u{2026}");
        let commands = self.remote.commands().into_iter();
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only the request to choose counts"
        )]
        let mut chosen = commands.filter_map(|c| match c {
            Command::Shortcuts(ShortcutRequest::Choose { request }) => Some(request),
            _ => None,
        });
        chosen.next().unwrap()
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
            ..Bound::none(self.style)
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

/// Another program holds the key since the last start. The next free one is taken, each is tried once, and the page says it.
#[test]
fn a_key_that_another_program_holds_is_replaced_by_the_next() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let mut scene = Scene::own(library);
    let restored = scene.asked()[0].0;
    scene.answer(restored, Ok(&[]));
    scene.give("Sign-off");
    let mut tried = Vec::new();
    for _ in 0..100 {
        let Some((request, keys)) = scene.asked().pop() else {
            break;
        };
        // F18 is the first that is free.
        let given: Vec<&str> = keys.iter().map(String::as_str).collect();
        let given: Vec<&str> = given.into_iter().filter(|k| *k == "f18").collect();
        tried.push(keys.join(" "));
        scene.answer(request, Ok(&given));
    }
    assert_eq!(tried, ["f16", "f17", "f18"]);
    assert_eq!(scene.written(), [press_of("f18")]);
    assert_eq!(scene.key_of("Sign-off"), Some(key("f18")));
}

#[test]
fn when_every_key_is_held_by_others_it_says_so_after_one_round() {
    let mut scene = Scene::own(library());
    scene.give("Sign-off");
    let mut asked = 0;
    while let Some((request, _)) = scene.asked().pop() {
        asked += 1;
        assert!(asked < 100, "it asks without end");
        scene.answer(request, Ok(&[]));
    }
    assert_eq!(asked, ActionKey::here().len());
    assert_eq!(scene.stage(), Some(GiveStage::NoneLeft));
    assert_eq!(scene.written(), []);
}

#[test]
fn a_key_is_asked_for_after_the_window_that_is_open() {
    let mut scene = Scene::with(library());
    let open = scene.choose_shortcuts();
    scene.give("Sign-off");
    // Nothing was refused: it was not asked yet.
    assert_ne!(scene.stage(), Some(GiveStage::Refused));
    assert_eq!(scene.asked(), []);
    scene.answer(open, Ok(&[]));
    let [(request, keys)] = &scene.asked()[..] else {
        panic!("one request")
    };
    assert_eq!(keys, &["f16"]);
    scene.answer(*request, Ok(&["f16"]));
    assert_eq!(scene.written(), [press_of("f16")]);
}

#[test]
fn a_button_that_waits_for_another_change_gets_its_action_after_it() {
    let mut scene = Scene::with(library());
    scene.give("Sign-off");
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16"]));
    // The mouse has not answered yet when another button gets it, too.
    let forward = KeyPosition(5);
    scene.give_to(forward, "Sign-off");
    assert_eq!(scene.written().len(), 1);
    scene.fake.0.lock().unwrap().set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
    scene.rig.advance_ms(300);
    let second = KeyRequest::One(forward, KeyChange::Key(key("f16").stroke().unwrap()));
    assert_eq!(scene.written(), [press_of("f16"), second]);
}

/// A button must never send a key that this computer forgets.
#[test]
fn nothing_is_written_to_the_mouse_when_the_action_cannot_be_saved() {
    let dir = tempfile::tempdir().unwrap();
    dc_api::actions::save(dir.path(), &library()).unwrap();
    let mut scene = Scene::with(library());
    let repaint: dc_api::Repaint = std::sync::Arc::new(|| {});
    scene.rig.core_mut().actions = ActionHub::start(dir.path().into(), || None, repaint);
    // The disk has a thread of its own. Only a hang takes minutes.
    let until = |scene: &mut Scene, done: &dyn Fn(&Scene) -> bool| {
        let began = std::time::Instant::now();
        while !done(scene) {
            assert!(
                began.elapsed() < std::time::Duration::from_mins(2),
                "it hangs"
            );
            scene.rig.advance_ms(20);
        }
    };
    let ready = dc_app::actions::Kept::Ready;
    until(&mut scene, &|s| *s.rig.core().actions.kept() == ready);
    // A folder is in the place of the file, so it cannot be written.
    let file = dir.path().join(dc_api::actions::FILE);
    let aside = dir.path().join("aside");
    std::fs::rename(&file, &aside).unwrap();
    std::fs::create_dir_all(file.join("x")).unwrap();
    scene.give("Sign-off");
    let asked = GiveStage::System(key("f16"));
    until(&mut scene, &|s| s.stage() == Some(asked.clone()));
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16"]));
    until(&mut scene, &|s| s.stage() == Some(GiveStage::NotSaved));
    assert_eq!(scene.written(), []);
    // The disk works again: "Try again" does all of it.
    std::fs::remove_dir_all(&file).unwrap();
    scene.give("Sign-off");
    until(&mut scene, &|s| !s.written().is_empty());
    assert_eq!(scene.written(), [press_of("f16")]);
    // It was on the disk before the mouse got it.
    let kept = dc_api::actions::load(dir.path()).unwrap();
    assert_eq!(kept.get("Sign-off").unwrap().key, Some(key("f16")));
}

#[test]
fn a_key_that_came_back_and_goes_again_is_told_again() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let mut scene = Scene::with(library);
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16"]));
    let goes = |scene: &mut Scene| {
        let gone = ShortcutEvent::Changed(Bound::none(Style::Desktop));
        scene
            .rig
            .desktop_says(&scene.remote, Event::Shortcuts(gone));
        scene.rig.advance_ms(50);
        let commands = scene.remote.commands();
        let told = commands.iter().filter(|c| matches!(c, Command::Notify(_)));
        told.count()
    };
    assert_eq!(goes(&mut scene), 1);
    // The desktop gives it back in its answer to a request, here to one for the other action.
    scene.give("Greeting");
    let request = scene.asked()[0].0;
    scene.answer(request, Ok(&["f16", "f17"]));
    let signed = |scene: &mut Scene| goes(scene);
    assert_eq!(signed(&mut scene), 2);
}

/// A mouse whose buttons were not read yet, or that is away, can send a key already.
#[test]
fn a_new_key_is_one_that_no_button_can_send_yet() {
    let mut scene = Scene::with(library());
    let unread = {
        let mut other = mouse_with_keys();
        other.peripheral.id = DeviceId::from_bytes([9; 16]);
        other.keys = None;
        other
    };
    {
        let mut state = scene.fake.0.lock().unwrap();
        state.list.push(unread);
        state.key_read_ends = None;
    }
    scene.rig.advance_ms(2_000);
    scene.give("Sign-off");
    assert_eq!(scene.asked(), [], "the other mouse is read first");
    {
        let mut state = scene.fake.0.lock().unwrap();
        let mut keys = mouse_with_keys().keys;
        let map = &mut keys.as_mut().unwrap().map;
        let dc_core::Reading::Value { value, .. } = map else {
            panic!("a map")
        };
        let stroke = key("f16").stroke().unwrap();
        value.keys[3].action = dc_api::input_devices::KeyAction::Key(stroke);
        state.list[1].keys = keys;
        state.key_read_ends = Some(Ok(()));
    }
    scene.rig.advance_ms(100);
    assert_eq!(scene.asked()[0].1, ["f17"]);
}

/// The stages in which giving waits: the devices are read, the desktop's window is open, or the mouse takes another change.
fn waits_at(at: usize) -> Scene {
    let mut scene = Scene::with(library());
    if at == 0 {
        let mut other = mouse_with_keys();
        other.peripheral.id = DeviceId::from_bytes([9; 16]);
        other.keys = None;
        let mut state = scene.fake.0.lock().unwrap();
        state.list.push(other);
        state.key_read_ends = None;
        drop(state);
        scene.rig.advance_ms(2_000);
        scene.give("Sign-off");
        assert_eq!(scene.stage(), Some(GiveStage::Looking));
    } else if at == 1 {
        scene.give("Sign-off");
        assert_eq!(scene.stage(), Some(GiveStage::System(key("f16"))));
    } else {
        // Another button is being changed.
        let forward = KeyRequest::One(KeyPosition(5), KeyChange::Off);
        let mouse = scene.mouse;
        scene.rig.core_mut().change_button(mouse, forward);
        scene.give("Sign-off");
        let request = scene.asked().pop().unwrap().0;
        scene.answer(request, Ok(&["f16"]));
        assert_eq!(scene.stage(), Some(GiveStage::Device(key("f16"))));
        scene.fake.0.lock().unwrap().key_sets.clear();
    }
    scene
}

/// Lets everything that waits go on.
fn go_on(scene: &mut Scene) {
    let mut state = scene.fake.0.lock().unwrap();
    state.key_read_ends = Some(Ok(()));
    state.set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
    drop(state);
    let mut rounds = 0_usize;
    for _ in 0..4 {
        scene.rig.advance_ms(300);
        while let Some((request, keys)) = scene.asked().pop() {
            rounds = rounds.saturating_add(1);
            assert!(rounds < 6, "it asks again and again");
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            scene.answer(request, Ok(&keys));
        }
    }
}

/// While giving an action waits, the person chooses something else for that button: the last choice counts.
#[test]
fn another_change_of_the_button_is_never_written_over() {
    for stage in 0..3 {
        let mut scene = waits_at(stage);
        let middle = KeyRequest::One(
            BACK,
            KeyChange::Mouse(dc_api::input_devices::MouseButton::Middle),
        );
        let mouse = scene.mouse;
        if stage == 2 {
            // The mouse is busy: its first change has to end before it takes the next.
            scene.fake.0.lock().unwrap().set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
        }
        scene.rig.core_mut().change_button(mouse, middle);
        go_on(&mut scene);
        let to_back = |r: &KeyRequest| matches!(r, KeyRequest::One(p, _) if *p == BACK);
        let written: Vec<_> = scene.written().into_iter().filter(to_back).collect();
        // A mouse that is busy takes no other change, but the person has shown that they want something else.
        let wanted: &[KeyRequest] = if stage < 2 { &[middle] } else { &[] };
        assert_eq!(written, wanted, "stage {stage}");
        assert_eq!(scene.stage(), None);
    }
}

/// The same with a macro that the mouse stores: one that is there, and a new one.
#[test]
fn a_macro_for_the_button_is_never_written_over() {
    use dc_api::input_devices::{KeyStroke, MacroEnd, MacroId, MacroPress};
    use dc_app::input_macros::MacroIntent;
    let which = MacroId::try_from(format!("{:016x}", 7)).unwrap();
    let a = MacroPress::Key(KeyStroke::new(0, 4).unwrap());
    let new = [
        MacroIntent::New(BACK),
        MacroIntent::Record(true),
        MacroIntent::Heard(vec![a]),
        MacroIntent::Record(false),
        MacroIntent::Store,
    ];
    for intents in [&[MacroIntent::Give(BACK, which)][..], &new] {
        for stage in 0..3 {
            let mut scene = waits_at(stage);
            let mouse = scene.mouse;
            for intent in intents {
                scene.rig.core_mut().change_macro(mouse, intent.clone());
            }
            // One that the mouse is too busy for is not sent, but the person has shown that they want something else.
            let sent = usize::from(stage < 2);
            assert_eq!(scene.fake.0.lock().unwrap().macro_asks.len(), sent);
            scene.fake.0.lock().unwrap().macro_ends = Some(Ok(MacroEnd::Done));
            go_on(&mut scene);
            let to_back = |r: &KeyRequest| matches!(r, KeyRequest::One(p, _) if *p == BACK);
            let written: Vec<_> = scene.written().into_iter().filter(to_back).collect();
            assert_eq!(written, [], "stage {stage}");
            assert_eq!(scene.stage(), None);
        }
    }
}

/// Else a button with that macro would do the action too.
#[test]
fn an_action_gets_no_key_that_a_macro_presses() {
    use dc_api::input_devices::{
        InputMacros, Macro, MacroId, MacroPlay, MacroPress, MacroStep, MacroThere, StoredMacro,
    };
    let mut scene = Scene::with(library());
    let press = MacroPress::Key(key("f16").stroke().unwrap());
    let made_of = Macro::new(vec![MacroStep { press, wait_ms: 50 }], MacroPlay::Times(1));
    let one = StoredMacro {
        id: MacroId::try_from(format!("{:016x}", 7)).unwrap(),
        name: "Rapid fire".to_owned(),
        made_of: made_of.unwrap(),
        there: MacroThere::Whole,
        on: Vec::new(),
        can_delete: true,
        can_hide: false,
        stays: None,
    };
    let macros = InputMacros::made_up((99, 100), 0, vec![one]);
    scene.fake.0.lock().unwrap().list[0].macros = Some(rig::inputs::read(macros));
    scene.rig.advance_ms(2_000);
    scene.give("Sign-off");
    let stage = scene.stage();
    assert!(
        matches!(stage, Some(GiveStage::System(k)) if k != key("f16")),
        "{stage:?}"
    );
}

/// Every original is put back, or another profile is chosen, while giving waits.
#[test]
fn a_change_of_all_buttons_ends_it_too() {
    let mut scene = waits_at(1);
    let mouse = scene.mouse;
    let profile = dc_api::input_devices::InputSetting::Profile(1);
    scene.rig.core_mut().change_setting(mouse, profile);
    go_on(&mut scene);
    assert_eq!(scene.written(), []);
    assert_eq!(scene.stage(), None);
}

#[test]
fn a_deleted_action_is_given_to_no_button_and_nothing_is_asked_for_it() {
    for stage in 0..3 {
        let mut scene = waits_at(stage);
        scene
            .rig
            .go(Route::Actions(dc_app::actions::ActionsPage::List));
        scene.rig.click_first("Sign-off");
        scene.rig.click("Delete\u{2026}");
        scene.rig.click("Delete");
        go_on(&mut scene);
        assert_eq!(scene.written(), [], "stage {stage}");
        assert_eq!(scene.stage(), None, "stage {stage}");
    }
}

#[test]
fn a_renamed_action_still_goes_to_its_button() {
    for stage in 0..3 {
        let mut scene = waits_at(stage);
        scene
            .rig
            .go(Route::Actions(dc_app::actions::ActionsPage::List));
        scene.rig.click_first("Sign-off");
        scene.rig.click("Edit");
        scene.rig.core_mut().actions.show(|hub| {
            "Bye".clone_into(&mut hub.draft.as_mut().unwrap().name);
        });
        scene.rig.advance_ms(50);
        scene.rig.click("Save");
        go_on(&mut scene);
        assert_eq!(scene.written(), [press_of("f16")], "stage {stage}");
        assert_eq!(scene.key_of("Bye"), Some(key("f16")));
    }
}

#[test]
fn the_person_can_cancel_while_it_waits() {
    for stage in 0..3 {
        let mut scene = waits_at(stage);
        scene.rig.resize(1140.0, 1400.0, 1.0);
        let mouse = scene.mouse;
        scene
            .rig
            .go(Route::Input(mouse, dc_app::route::InputSub::Keys));
        let button = scene.rig.button_starting("Back button");
        scene.rig.click_first(&button);
        if !scene.rig.has("Cancel") {
            scene.rig.click("Actions");
        }
        scene.rig.click("Cancel");
        assert_eq!(scene.stage(), None);
        go_on(&mut scene);
        assert_eq!(scene.written(), [], "stage {stage}");
    }
}

/// Two mice of one model. What the one that is away did is not what the other does.
#[test]
fn of_two_mice_that_are_alike_the_one_that_is_away_is_called_another_one() {
    let mut library = library();
    library.get_mut("Sign-off").unwrap().key = Some(key("f16"));
    let mut scene = Scene::with(library);
    let mut other = mouse_with_keys();
    other.peripheral.id = DeviceId::from_bytes([9; 16]);
    let map = &mut other.keys.as_mut().unwrap().map;
    let dc_core::Reading::Value { value, .. } = map else {
        panic!("a map")
    };
    let stroke = key("f16").stroke().unwrap();
    value.keys[3].action = dc_api::input_devices::KeyAction::Key(stroke);
    scene.fake.0.lock().unwrap().list.push(other);
    scene.rig.advance_ms(2_000);
    scene.fake.0.lock().unwrap().list.pop();
    scene.rig.advance_ms(2_000);
    let core = scene.rig.core();
    let action = core.actions.library().get("Sign-off").unwrap();
    let [place] = &core.places_of(action)[..] else {
        panic!("one place")
    };
    assert!(place.as_of.is_some() && place.another);
}

#[path = "actions/walk.rs"]
mod walk;

/// The gate is one for every kind of action, so this one does what a test can see and no computer notices: it tells that its scene is gone.
#[test]
fn a_press_does_nothing_for_an_action_that_is_off_as_every_one_from_a_file_is() {
    let mut incoming = Library::default();
    let twice = PointerWork::Click(ClickButton::Left, 2);
    for (name, does) in [
        ("Mouse", Does::Mouse(twice)),
        ("Scene", Does::Scene("No such scene".to_owned())),
    ] {
        incoming.keep(None, name, does).unwrap();
    }
    let mut library = Library::default();
    library.take_in(&incoming, &|_| true).unwrap();
    for (name, on) in [("Mouse", "f16"), ("Scene", "f17")] {
        assert!(library.give_key(name, key(on)));
        let action = library.get(name).unwrap();
        assert!(!action.on && action.unread, "{name}");
    }
    let mut scene = Scene::with(library);
    let press = |scene: &mut Scene, on: &str| {
        let event = Event::Shortcuts(ShortcutEvent::ActionPressed(key(on)));
        scene.rig.desktop_says(&scene.remote, event);
        scene.rig.advance_ms(100);
        let commands = scene.remote.commands();
        let told = commands.iter().any(|c| matches!(c, Command::Notify(_)));
        told || scene.rig.core().actions.done().is_some()
    };
    assert!(!press(&mut scene, "f16") && !press(&mut scene, "f17"));
    // Once the person has turned it on, the same press is heard.
    let mut library = scene.rig.core().actions.library().clone();
    library.get_mut("Scene").unwrap().switch(true);
    let mut scene = Scene::with(library);
    assert!(press(&mut scene, "f17"));
}
