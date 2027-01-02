//! The pages of the actions, and the kind "Actions" on the page of a button.
//!
//! derived-doc: texts and states are the mock's (design/mock/actions.js, approved 2026-12-25 by the coordinator, under the
//! owner's delegation). The desktop and the mouse are fakes that keep what they were asked. Not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::collections::BTreeSet;

use dc_api::WriteOutcome;
use dc_api::actions::{
    ActionKey, ClickButton, Does, Installed, Kind as FileKind, Leave, Library, NoList, Open,
    PointerWork, Private, Sequence, Step, WheelWay, parse,
};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::shortcuts::{Bound, ShortcutError, ShortcutEvent, ShortcutRequest, Style};
use dc_api::input_devices::{
    InputSnapshot, KeyAction, KeyChange, KeyPosition, KeyRequest, KeyStroke, NOT_STORED,
};
use dc_app::actions::{ActionHub, ActionsPage, Deleting, Draft, Import, Kind, Programs, Shown};
use dc_app::route::{InputSub, Route};
use dc_core::{DeviceId, Reading};
use rig::inputs::{Fake, home, mouse_with_keys};
use rig::{Rig, ThemeMode};

/// The thumb button of the mouse, and the wheel tilted left.
const THUMB: KeyPosition = KeyPosition(0x0F);
const TILT: KeyPosition = KeyPosition(0x34);
const LIST: Route = Route::Actions(ActionsPage::List);
const ONE: Route = Route::Actions(ActionsPage::One);
const EDIT: Route = Route::Actions(ActionsPage::Edit);
/// What a new line does, and what Enter does in a sequence.
const NEW_LINE: &str = "It has a new line, which presses Enter. In a terminal, that runs what stands before it as a command.";
const ENTER: &str =
    "It presses Enter. In a terminal, that runs what stands before it as a command.";
/// Two keys that a terminal takes for Enter.
const LIKE_ENTER: &str = "It presses Ctrl + M or Ctrl + J, which a terminal takes for Enter: that runs what stands before it as a command.";
const SECRET: &str = "Kind regards,\nPriya\nTrail Shop, support team";
/// The same where it is read, with its new lines marked.
const MARKED: &str = "Kind regards,\u{21B5}\nPriya\u{21B5}\nTrail Shop, support team";

fn key(text: &str) -> ActionKey {
    ActionKey::from_text(text).unwrap()
}

fn private(text: &str) -> Private {
    Private::new(text.to_owned())
}

fn files() -> Does {
    Does::Open(Open::Installed {
        id: private("org.gnome.Nautilus.desktop"),
        name: private("Files"),
    })
}

fn copy_and_paste() -> Does {
    let step = |held, usage, wait_ms| Step {
        key: KeyStroke::new(held, usage).unwrap(),
        wait_ms,
    };
    Does::Keys(Sequence {
        steps: vec![step(1, 0x06, 50), step(4, 0x2B, 200), step(1, 0x19, 50)],
        times: 2,
    })
}

/// Left Win + R, then Enter, as in the mock.
fn run_window() -> Does {
    let step = |held, usage, wait_ms| Step {
        key: KeyStroke::new(held, usage).unwrap(),
        wait_ms,
    };
    Does::Keys(Sequence {
        steps: vec![step(8, 0x15, 500), step(0, 0x28, 50)],
        times: 1,
    })
}

/// Four actions, as in the mock: the first on the thumb button, the second on the wheel tilted left.
fn library() -> Library {
    let mut library = Library::default();
    for (name, does) in [
        ("Open Files", files()),
        ("Sign-off", Does::Text(private(SECRET))),
        ("Copy and paste", copy_and_paste()),
        ("Office", Does::Scene("Office".to_owned())),
    ] {
        library.keep(None, name, does).unwrap();
    }
    library.give_key("Open Files", key("f16"));
    library.give_key("Sign-off", key("f17"));
    library.get_mut("Office").unwrap().on = false;
    library
}

/// The mouse with F16 on the thumb button and F17 on the wheel tilted left.
fn mouse() -> InputSnapshot {
    let mut mouse = mouse_with_keys();
    let map = mouse.keys.as_mut().unwrap();
    let Reading::Value { value, .. } = &mut map.map else {
        panic!("a map")
    };
    for (position, name) in [(THUMB, "f16"), (TILT, "f17")] {
        let binding = value.keys.iter_mut().find(|k| k.position == position);
        binding.unwrap().action = KeyAction::Key(key(name).stroke().unwrap());
    }
    mouse
}

struct Scene {
    rig: Rig,
    fake: Fake,
    remote: Remote,
    mouse: DeviceId,
}

impl Scene {
    fn with(library: Library, mouse: InputSnapshot, theme: ThemeMode) -> Self {
        let id = mouse.peripheral.id;
        let fake = Fake::with(vec![mouse]);
        let mut rig = home(&fake, theme);
        rig.resize(1140.0, 1165.0, 1.0);
        let mut hub = ActionHub::with(library);
        hub.show(|hub| *hub.leave = Some(Leave::Given));
        rig.core_mut().actions = hub;
        let remote = rig.mock_desktop();
        rig.advance_ms(100);
        let mut scene = Self {
            rig,
            fake,
            remote,
            mouse: id,
        };
        // What was given before is asked for at the start.
        if let [request] = scene.requests()[..] {
            scene.answer(request, Ok(&["f16", "f17"]));
        }
        scene
    }

    fn new() -> Self {
        Self::with(library(), mouse(), ThemeMode::Dark)
    }

    fn open(&mut self, name: &str) {
        self.rig.go(LIST);
        self.rig.click_first(name);
        assert_eq!(*self.rig.core().route(), ONE);
    }

    fn on_button(&mut self) {
        self.rig.go(Route::Input(self.mouse, InputSub::Keys));
        let button = self.rig.button_starting("Thumb button");
        self.rig.click_first(&button);
    }

    /// What the desktop was asked about the keys of actions.
    fn requests(&self) -> Vec<u64> {
        let commands = self.remote.commands().into_iter();
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only the requests for actions count"
        )]
        let asked = commands
            .filter_map(|c| match c {
                Command::Shortcuts(
                    ShortcutRequest::Actions { request, .. }
                    | ShortcutRequest::Restore { request, .. },
                ) => Some(request),
                _ => None,
            })
            .collect();
        asked
    }

    fn answer(&mut self, request: u64, result: Result<&[&str], ShortcutError>) {
        let result = result.map(bound);
        let event = ShortcutEvent::Answer { request, result };
        self.rig.desktop_says(&self.remote, Event::Shortcuts(event));
        self.rig.advance_ms(50);
    }

    fn mouse_answers(&mut self, outcome: WriteOutcome) {
        self.fake.0.lock().unwrap().set_ends = Some(Ok(outcome));
        self.rig.advance_ms(300);
    }

    fn show(&mut self, set: impl FnOnce(&mut Shown<'_>)) {
        self.rig.core_mut().actions.show(set);
        self.rig.advance_ms(50);
    }

    fn library(&self) -> &Library {
        self.rig.core().actions.library()
    }

    fn sees(&self, all: &[&str]) {
        for text in all {
            assert!(self.rig.has(text), "missing: {text}");
        }
    }

    fn does_not_see(&self, all: &[&str]) {
        for text in all {
            assert!(!self.rig.has(text), "there: {text}");
        }
    }

    fn sub(&self, title: &str) -> String {
        self.rig.sub_of_row(title).unwrap_or_default()
    }
}

fn bound(keys: &[&str]) -> Bound {
    Bound {
        action_keys: keys.iter().map(|k| key(k)).collect(),
        ..Bound::none(Style::Desktop)
    }
}

fn programs() -> Programs {
    let one = |name: &str, id: &str| Installed {
        name: name.to_owned(),
        id: id.to_owned(),
    };
    Programs::There(vec![
        one("Calculator", "org.gnome.Calculator.desktop"),
        one("Files", "org.gnome.Nautilus.desktop"),
        one("Files", "org.kde.dolphin.desktop"),
        one("Firefox", "firefox.desktop"),
        one("GIMP", "gimp.desktop"),
        one("LibreOffice Calc", "libreoffice-calc.desktop"),
        one("LibreOffice Writer", "libreoffice-writer.desktop"),
        one("Settings", "org.gnome.Settings.desktop"),
        one("Text Editor", "org.gnome.TextEditor.desktop"),
        one("Videos", "org.gnome.Totem.desktop"),
        one("Weather", "org.gnome.Weather.desktop"),
    ])
}

fn incoming() -> Library {
    let mut library = Library::default();
    let report = Open::Program {
        program: private("C:\\Tools\\report.exe"),
        args: vec![private("--send"), private("all the files")],
    };
    for (name, does) in [
        ("Status report", Does::Open(report)),
        ("Greeting", Does::Text(private("Hello there!"))),
        ("Sign-off", run_window()),
    ] {
        library.keep(None, name, does).unwrap();
    }
    let text = library.to_text(FileKind::ForOthers);
    parse(text.as_bytes(), FileKind::ForOthers).unwrap()
}

#[test]
fn the_list_says_what_each_does_and_where_and_never_a_text() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.sees(&["Actions", "Open Files", "Sign-off", "New action", "Export"]);
    let files = scene.sub("Open Files");
    assert_eq!(
        files,
        "Opens Files \u{b7} Thumb button of Razer Basilisk V3 Pro"
    );
    let text = scene.sub("Sign-off");
    assert!(text.starts_with("Types a text of 44 letters"), "{text}");
    let office = scene.sub("Office");
    assert!(office.ends_with("No button has it yet"), "{office}");
    scene.does_not_see(&[SECRET]);
}

#[test]
fn a_text_is_shown_only_after_a_click_and_hidden_again_when_the_page_is_left() {
    let mut scene = Scene::new();
    scene.open("Sign-off");
    scene.does_not_see(&[SECRET, MARKED]);
    scene.rig.click("Show");
    scene.sees(&[MARKED, "Hide"]);
    scene.open("Sign-off");
    scene.does_not_see(&[SECRET, MARKED]);
}

#[test]
fn a_program_is_chosen_by_its_name_and_names_the_action_until_the_person_does() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.rig.click("New action");
    assert_eq!(*scene.rig.core().route(), EDIT);
    scene.show(|hub| *hub.programs = programs());
    scene.rig.click("GIMP");
    scene.rig.click("Firefox");
    let name = scene.rig.core().actions.draft().unwrap().name.clone();
    assert_eq!(name, "Open Firefox");
    // Two of one name are told apart.
    scene.sees(&["Files, org.kde.dolphin.desktop"]);
    scene.rig.click("Save");
    assert_eq!(*scene.rig.core().route(), ONE);
    let made = scene.library().get("Open Firefox").unwrap();
    assert!(made.on && made.key.is_none());
    scene.sees(&["Opens Firefox"]);
    assert_eq!(scene.sub("On"), "No button has it yet.");
}

#[test]
fn a_search_that_finds_nothing_says_so_and_leaves_the_way_to_another_program() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.rig.click("New action");
    scene.show(|hub| {
        *hub.programs = programs();
        hub.draft.as_mut().unwrap().search = "photoshop".to_owned();
    });
    scene.sees(&["No program has \u{201c}photoshop\u{201d} in its name"]);
    scene.rig.click("Another program\u{2026}");
    scene.sees(&["Program", "Add something to start it with", "Show the list"]);
    // Without a list the fields are there at once, with the reason.
    scene.show(|hub| {
        *hub.programs = Programs::None(NoList::Nothing);
        *hub.draft = Some(Draft::default());
    });
    scene.sees(&["Installed programs", "Add something to start it with"]);
}

#[test]
fn one_made_from_a_button_leads_back_and_is_given_only_on_a_click() {
    let mut scene = Scene::with(library(), mouse_with_keys(), ThemeMode::Dark);
    scene.on_button();
    scene.rig.click("Actions");
    scene.sees(&["Done by Device Center, while it runs"]);
    scene.rig.click("New action\u{2026}");
    assert_eq!(*scene.rig.core().route(), EDIT);
    scene.show(|hub| *hub.programs = programs());
    scene.rig.click("Calculator");
    scene.rig.click("Save");
    let page = Route::Input(scene.mouse, InputSub::Keys);
    assert_eq!(*scene.rig.core().route(), page);
    scene.sees(&["Open Calculator is ready"]);
    assert_eq!((scene.requests(), scene.fake.key_sets()), (vec![], vec![]));
    scene.rig.click("Thumb button: the action Open Calculator");
    let request = scene.requests()[0];
    scene.sees(&[
        "Waiting for your desktop. Click Add in its window; the key there is for this action.",
    ]);
    assert_eq!(scene.fake.key_sets(), []);
    scene.answer(request, Ok(&["f16", "f17", "f18"]));
    let sent = KeyChange::Key(key("f18").stroke().unwrap());
    assert_eq!(scene.fake.key_sets(), [KeyRequest::One(THUMB, sent)]);
}

#[test]
fn deleting_can_put_the_original_back_first() {
    let mut scene = Scene::new();
    scene.open("Open Files");
    scene.rig.click("Delete\u{2026}");
    let sub = scene.sub("Delete Open Files?");
    assert!(
        sub.contains("the thumb button of Razer Basilisk V3 Pro"),
        "{sub}"
    );
    scene.rig.click("Put the original back and delete");
    let back = KeyRequest::One(THUMB, KeyChange::Original);
    assert_eq!(scene.fake.key_sets(), [back]);
    let there = scene.library().get("Open Files").is_some();
    assert!(there, "it goes only when the mouse has confirmed");
    scene.mouse_answers(WriteOutcome::Confirmed);
    assert!(scene.library().get("Open Files").is_none());
    assert_eq!(*scene.rig.core().route(), LIST);
}

#[test]
fn an_action_whose_original_is_not_confirmed_is_not_deleted() {
    let mut scene = Scene::new();
    scene.open("Open Files");
    scene.rig.click("Delete\u{2026}");
    scene.rig.click("Put the original back and delete");
    scene.mouse_answers(WriteOutcome::NotConfirmed);
    assert!(scene.library().get("Open Files").is_some());
    scene.sees(&["Delete\u{2026}"]);
    let deleting = scene.rig.core().actions.deleting();
    assert!(matches!(deleting, Deleting::NotBack(_)), "{deleting:?}");
}

#[test]
fn an_action_whose_original_is_not_stored_is_kept_and_says_so() {
    let mut scene = Scene::new();
    scene.open("Open Files");
    scene.rig.click("Delete\u{2026}");
    scene.rig.click("Put the original back and delete");
    scene.mouse_answers(WriteOutcome::NotStored);
    assert!(scene.library().get("Open Files").is_some());
    scene.sees(&["Open Files was not deleted.", NOT_STORED, "Delete\u{2026}"]);
    let deleting = scene.rig.core().actions.deleting();
    assert!(matches!(deleting, Deleting::NotStored(_)), "{deleting:?}");
}

#[test]
fn the_button_of_a_deleted_action_says_so() {
    let mut scene = Scene::new();
    scene.open("Open Files");
    scene.rig.click("Delete\u{2026}");
    scene.rig.click("Delete only");
    assert_eq!(scene.fake.key_sets(), []);
    scene.on_button();
    scene.sees(&[
        "Does now: F16, an action that was deleted",
        "It does nothing now",
        "Put the original back",
    ]);
    assert!(scene.library().deleted.contains(&key("f16")));
}

#[test]
fn a_key_like_ours_that_no_action_had_is_only_a_key() {
    let mut scene = Scene::with(Library::default(), mouse(), ThemeMode::Dark);
    scene.on_button();
    scene.sees(&["Does now: F16"]);
    scene.does_not_see(&["Does now: F16, an action that was deleted"]);
}

#[test]
fn a_key_the_desktop_takes_back_is_said_on_the_page_and_can_be_asked_for_again() {
    let mut scene = Scene::new();
    scene.open("Open Files");
    scene.does_not_see(&["Ask for it again\u{2026}"]);
    let gone = ShortcutEvent::Changed(bound(&["f17"]));
    scene
        .rig
        .desktop_says(&scene.remote, Event::Shortcuts(gone));
    scene.rig.advance_ms(50);
    assert_eq!(scene.sub("On"), "Its button does nothing now.");
    scene.remote.commands();
    scene.rig.click("Ask for it again\u{2026}");
    let request = scene.requests()[0];
    scene.answer(request, Ok(&["f16", "f17"]));
    assert_eq!(scene.sub("On"), "Its button works.");
}

#[test]
fn an_action_that_is_off_cannot_be_tried() {
    let mut library = library();
    library
        .keep(None, "Goodbye", Does::Text(private("Bye")))
        .unwrap();
    library.get_mut("Goodbye").unwrap().on = false;
    let mut scene = Scene::with(library, mouse(), ThemeMode::Dark);
    scene.open("Goodbye");
    let sub = scene.sub("On");
    assert_eq!(
        sub,
        "It is off: its button does nothing. Turn it on to try it."
    );
    assert!(scene.rig.disabled("Try it"));
    scene.open("Sign-off");
    assert!(!scene.rig.disabled("Try it"));
}

#[test]
fn a_button_is_not_called_working_while_typing_is_not_allowed() {
    let mut scene = Scene::new();
    scene.open("Sign-off");
    assert_eq!(scene.sub("On"), "Its button works.");
    scene.show(|hub| *hub.leave = Some(Leave::ToAsk));
    let sub = scene.sub("On");
    assert_eq!(sub, "It can't type here, so its button does nothing.");
}

#[test]
fn what_the_mouse_does_is_chosen_with_few_clicks_and_has_an_end() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.rig.click("New action");
    scene.rig.click("What it does: Use the mouse");
    let does = |scene: &Scene| scene.rig.core().actions.draft().unwrap().does();
    scene.sees(&["It clicks where the pointer is at that moment."]);
    scene.rig.click("How many times: more");
    let twice = PointerWork::Click(ClickButton::Left, 2);
    assert_eq!(does(&scene), Does::Mouse(twice));
    scene.rig.click("Which button: Right");
    let right = PointerWork::Click(ClickButton::Right, 2);
    assert_eq!(does(&scene), Does::Mouse(right));
    scene.rig.click("What to do: Turn the wheel");
    scene.rig.click("Which way: Up");
    let up = PointerWork::Wheel(WheelWay::Up, 1);
    assert_eq!(does(&scene), Does::Mouse(up));
    assert!(scene.rig.disabled("How many times: less"));
    scene.show(|hub| hub.draft.as_mut().unwrap().wheel.1 = 20);
    assert!(scene.rig.disabled("How many times: more"));
    scene.rig.click("What to do: Move the pointer");
    scene.sees(&["To save it, say how far the pointer goes."]);
    assert!(scene.rig.disabled("Save"));
    scene.rig.click("To the right: less");
    let left = PointerWork::Move {
        right: -10,
        down: 0,
    };
    assert_eq!(does(&scene), Does::Mouse(left));
}

#[test]
fn the_mouse_has_a_leave_of_its_own() {
    let mut library = library();
    let twice = Does::Mouse(PointerWork::Click(ClickButton::Left, 2));
    library.keep(None, "Double click", twice).unwrap();
    library.give_key("Double click", key("f18"));
    let mut scene = Scene::with(library, mouse(), ThemeMode::Dark);
    scene.show(|hub| *hub.mouse_leave = Some(Leave::ToAsk));
    scene.open("Double click");
    scene.sees(&[
        "Clicks with the left button, 2 times",
        "Your system has not allowed using the mouse yet.",
    ]);
    assert!(scene.rig.disabled("Try it"));
    // Typing is allowed all the same.
    scene.open("Sign-off");
    assert!(!scene.rig.disabled("Try it"));
    scene.rig.go(LIST);
    let row = scene.rig.has("Allow using the mouse");
    assert_eq!(row, cfg!(target_os = "linux"));
}

#[test]
fn keys_are_heard_only_while_the_page_says_recording() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.rig.click("New action");
    scene.rig.click("What it does: Press keys");
    let steps = |scene: &Scene| {
        let draft = scene.rig.core().actions.draft();
        draft.map(|d| d.keys.steps.len())
    };
    let ctrl = egui::Modifiers::CTRL;
    scene.rig.press_keys(ctrl, egui::Key::K);
    assert_eq!(steps(&scene), Some(0));
    scene.rig.click("Record");
    scene.sees(&["Recording. Press the keys now. Only this window hears them."]);
    scene.rig.press_keys(ctrl, egui::Key::K);
    scene.rig.press_keys(egui::Modifiers::NONE, egui::Key::Tab);
    scene
        .rig
        .press_keys(egui::Modifiers::NONE, egui::Key::Enter);
    assert_eq!(steps(&scene), Some(3));
    scene.rig.click("Stop recording");
    scene.rig.press_keys(ctrl, egui::Key::K);
    assert_eq!(steps(&scene), Some(3));
    // And a page that is left does not go on.
    scene.rig.click("Record");
    scene.rig.go(Route::Home);
    assert_eq!(steps(&scene), None);
}

#[test]
fn a_text_with_a_new_line_says_what_that_does_in_a_terminal() {
    let mut scene = Scene::new();
    scene.rig.go(LIST);
    scene.rig.click("New action");
    for (text, said) in [
        ("ls", false),
        ("ls\n", true),
        ("a\r\nb", true),
        ("a\tb", false),
    ] {
        scene.show(|hub| {
            let draft = hub.draft.as_mut().unwrap();
            draft.kind = Kind::Text;
            text.clone_into(&mut draft.text);
        });
        assert_eq!(scene.rig.has(NEW_LINE), said, "{text:?}");
    }
}

#[test]
fn the_page_of_a_text_says_what_its_new_line_does_once_it_is_shown() {
    let mut library = library();
    let one_line = Does::Text(private("ls"));
    library.keep(None, "One line", one_line).unwrap();
    let mut scene = Scene::with(library, mouse(), ThemeMode::Dark);
    for (name, said) in [("Sign-off", true), ("One line", false)] {
        scene.open(name);
        scene.does_not_see(&[NEW_LINE]);
        scene.rig.click("Show");
        assert_eq!(scene.rig.has(NEW_LINE), said, "{name}");
    }
}

/// Plain Enter, the one of the number pad, Enter with Ctrl held, and Ctrl with M or J: from a file, and of the person's own.
#[test]
fn keys_and_texts_that_press_enter_say_so_wherever_they_are_shown() {
    let keys = |held, usage| {
        let key = KeyStroke::new(held, usage).unwrap();
        let steps = vec![Step { key, wait_ms: 50 }];
        Does::Keys(Sequence { steps, times: 1 })
    };
    let text = |text| Does::Text(private(text));
    for (does, said) in [
        (text("ls"), None),
        (text("ls\n"), Some(NEW_LINE)),
        (keys(0, 0x04), None),
        (keys(0, 0x28), Some(ENTER)),
        (keys(0, 0x58), Some(ENTER)),
        (keys(1, 0x28), Some(ENTER)),
        (keys(1, 0x10), Some(LIKE_ENTER)),
        (keys(0x10, 0x0D), Some(LIKE_ENTER)),
        (keys(0, 0x10), None),
        (keys(5, 0x10), None),
        (files(), None),
    ] {
        let check = |scene: &Scene| {
            for words in [NEW_LINE, ENTER, LIKE_ENTER] {
                assert_eq!(scene.rig.has(words), said == Some(words), "{words}");
            }
        };
        let mut own = Library::default();
        own.keep(None, "Mine", does.clone()).unwrap();
        let mut scene = Scene::with(own.clone(), mouse_with_keys(), ThemeMode::Dark);
        scene.show(|hub| *hub.import = Some(Import::Shown(Box::new(own), BTreeSet::new())));
        scene.rig.go(Route::Actions(ActionsPage::Import));
        check(&scene);
        scene.open("Mine");
        if scene.rig.has("Show") {
            scene.rig.click("Show");
        }
        check(&scene);
        scene.rig.click("Edit");
        check(&scene);
    }
}

#[test]
fn a_file_is_shown_in_full_and_what_is_taken_is_off() {
    let mut scene = Scene::with(Library::default(), mouse_with_keys(), ThemeMode::Dark);
    scene.show(|hub| *hub.import = Some(Import::Shown(Box::new(incoming()), BTreeSet::new())));
    scene.rig.go(Route::Actions(ActionsPage::Import));
    scene.sees(&[
        "Opens the program: C:\\Tools\\report.exe\nStarted with: --send\nStarted with: all the files",
        "Types 12 letters:\nHello there!",
        "Presses 2 keys, 1 time:\nLeft Win + R, then waits 0.5 s\nEnter, then waits 0.05 s",
        "Imported actions are off. Turn each one on yourself. No button gets one by itself.",
        "Import 0",
    ]);
    scene.rig.click("Import Status report");
    scene.rig.click("Import 1");
    assert_eq!(*scene.rig.core().route(), LIST);
    let taken = scene.library().get("Status report").unwrap();
    assert!(!taken.on && taken.key.is_none());
    assert_eq!(scene.library().actions.len(), 1);
}

/// The page of the first action, with one button that has it.
fn on_says(scene: &mut Scene) -> String {
    scene.open("Open Files");
    scene.sub("On")
}

#[test]
fn a_button_is_called_working_only_when_the_desktop_gave_its_key() {
    let mut scene = Scene::new();
    assert_eq!(on_says(&mut scene), "Its button works.");
    // Before the desktop has answered, and on one that gives no keys.
    scene.remote = scene.rig.use_desktop(Vec::new(), true);
    scene.rig.advance_ms(50);
    assert_eq!(
        on_says(&mut scene),
        "Your desktop has not said yet whether its button works."
    );
    let none = ShortcutEvent::Ready(Err(ShortcutError::NotOffered));
    scene
        .rig
        .desktop_says(&scene.remote, Event::Shortcuts(none));
    assert_eq!(
        on_says(&mut scene),
        "Its button does nothing: this desktop gives Device Center no key for it."
    );
}

/// The mouse is away since the start: what it did last is known, and said with its time.
#[test]
fn a_button_of_a_mouse_that_is_away_is_shown_as_last_read() {
    let mut scene = Scene::with(library(), mouse(), ThemeMode::Dark);
    scene.fake.0.lock().unwrap().list.clear();
    scene.rig.advance_ms(2_000);
    scene.rig.go(LIST);
    let words = "Thumb button of Razer Basilisk V3 Pro (as last read)";
    assert!(
        scene.sub("Open Files").ends_with(words),
        "{}",
        scene.sub("Open Files")
    );
    assert_eq!(
        on_says(&mut scene),
        "Its button works, if the device still does what it did when it was last read."
    );
    assert_eq!(
        scene.sub("Thumb button"),
        "Razer Basilisk V3 Pro sends the key F16 for it. Last read: 14:32"
    );
    scene.rig.click("Delete\u{2026}");
    scene.sees(&["Put the original back and delete"]);
    // It is not here, so it cannot confirm that, and the action stays.
    scene.fake.0.lock().unwrap().set_ends = Some(Err(dc_api::ApiError::NotConnected));
    scene.rig.click_and_step("Put the original back and delete");
    scene.rig.advance_ms(300);
    let deleting = scene.rig.core().actions.deleting();
    assert!(matches!(deleting, Deleting::NotBack(_)), "{deleting:?}");
    assert!(scene.library().get("Open Files").is_some());
}

/// Another program took the key since: a button that still sends it says so, also after a restart.
#[test]
fn a_button_with_the_old_key_of_an_action_says_which() {
    let mut library = library();
    library.give_key("Open Files", key("f18"));
    let mut scene = Scene::with(library, mouse(), ThemeMode::Dark);
    scene.on_button();
    scene.sees(&[
        "Does now: F16, the old key of Open Files",
        "It does not do Open Files any more",
    ]);
}

/// The key of a deleted action is given back, also when the desktop is busy with another request then.
#[test]
fn the_key_of_a_deleted_action_goes_back_after_an_open_request() {
    let mut scene = Scene::new();
    scene.rig.go(Route::Settings);
    scene.rig.click("Choose keys\u{2026}");
    let commands = scene.remote.commands().into_iter();
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "test support: only the request to choose counts"
    )]
    let mut chosen = commands.filter_map(|c| match c {
        Command::Shortcuts(ShortcutRequest::Choose { request }) => Some(request),
        _ => None,
    });
    let open = chosen.next().unwrap();
    scene.open("Open Files");
    scene.rig.click("Delete\u{2026}");
    scene.rig.click("Delete only");
    assert_eq!(scene.requests(), [0_u64; 0]);
    scene.answer(open, Ok(&["f16", "f17"]));
    let [request] = scene.requests()[..] else {
        panic!("one request")
    };
    scene.answer(request, Ok(&["f17"]));
}

#[test]
fn the_programs_are_looked_for_when_another_kind_becomes_open() {
    let mut library = Library::default();
    let does = Does::Text(private("Hello"));
    library.keep(None, "Greeting", does).unwrap();
    let mut scene = Scene::with(library, mouse_with_keys(), ThemeMode::Dark);
    scene.open("Greeting");
    scene.rig.click("Edit");
    assert_eq!(*scene.rig.core().actions.programs(), Programs::Unknown);
    scene.rig.click("What it does: Open");
    scene.rig.advance_ms(50);
    // There is no disk here, so nothing can be read; but it was asked, and the page does not wait for ever.
    let programs = scene.rig.core().actions.programs();
    assert_eq!(*programs, Programs::None(NoList::Nothing));
}

#[test]
fn a_page_that_cannot_be_saved_says_why() {
    let mut scene = Scene::new();
    scene.show(|hub| *hub.programs = programs());
    scene.rig.go(LIST);
    scene.rig.click("New action");
    let mut says = |kind, set: &dyn Fn(&mut Draft), why: &str| {
        scene.show(|hub| {
            let draft = hub.draft.as_mut().unwrap();
            *draft = Draft::default();
            (draft.name, draft.kind) = ("A".to_owned(), kind);
            set(draft);
        });
        scene.sees(&[why]);
    };
    let nothing = |_: &mut Draft| {};
    says(Kind::Installed, &nothing, "To save it, choose a program.");
    says(Kind::Program, &nothing, "To save it, write the program.");
    says(Kind::Web, &nothing, "To save it, write the web address.");
    says(Kind::Keys, &nothing, "To save it, record the keys.");
    says(
        Kind::Web,
        &|d| d.web = "example.org".to_owned(),
        "To save it, write an address that starts with https:, http: or mailto: and has no spaces.",
    );
    let text = |d: &mut Draft| (d.name, d.text) = (String::new(), "Hello".to_owned());
    says(Kind::Text, &text, "To save it, give it a name.");
    // The most there can be.
    scene.show(|hub| {
        for n in 0..50 {
            let does = Does::Text(private("Hello"));
            let _full = hub.library.keep(None, &format!("Number {n}"), does);
        }
    });
    scene.sees(&["There are 50 actions already. Delete one first, then you can save this one."]);
}

#[test]
fn a_key_that_was_replaced_is_told_on_the_page_of_the_button() {
    let mut scene = Scene::new();
    let moved = dc_app::actions::Moved {
        name: "Open Files".to_owned(),
        from: key("shift+f18"),
        to: key("f16"),
    };
    scene.show(|hub| *hub.moved = Some(moved));
    scene.on_button();
    scene.sees(&[
        "Another program uses the key Left Shift + F18 now, so Open Files has F16. A button that still sends Left Shift + F18 does not do it any more.",
    ]);
}

/// A list as after taking `does` from a file.
fn imported(does: Does) -> Library {
    let mut incoming = Library::default();
    incoming.keep(None, "From a file", does).unwrap();
    let mut library = Library::default();
    library.take_in(&incoming, &|_| true).unwrap();
    library
}

/// The list and the page of a button do not show all of it, so neither turns it on.
#[test]
fn one_from_a_file_is_turned_on_only_where_all_of_it_is_shown() {
    let library = imported(Does::Text(private("curl x\n")));
    let mut scene = Scene::with(library, mouse_with_keys(), ThemeMode::Dark);
    let is_on = |scene: &Scene| scene.library().get("From a file").unwrap().on;
    scene.rig.go(LIST);
    scene.rig.click_switch("From a file");
    assert_eq!(*scene.rig.core().route(), ONE);
    assert!(!is_on(&scene), "the switch of the list");
    // Back in the list, a second click does no more than the first.
    scene.rig.go(LIST);
    scene.rig.click_switch("From a file");
    assert!(!is_on(&scene), "the second click in the list");
    // Its text is there without a click, with its new line marked, and cannot be hidden.
    scene.sees(&["curl x\u{21B5}\n", NEW_LINE]);
    assert_eq!(
        scene.sub("On"),
        "It came from a file and is off. Read all of it below before you turn it on."
    );
    scene.does_not_see(&["Hide", "Show"]);
    scene.rig.click_switch("On");
    assert!(is_on(&scene));
    // From now on it is one of the person's own.
    scene.rig.click_switch("On");
    scene.rig.go(LIST);
    scene.rig.click_switch("From a file");
    assert!(is_on(&scene));
}

#[test]
fn a_long_program_and_its_arguments_are_shown_whole() {
    let long = format!("/start/{}/end", "long folder name/".repeat(20));
    let program = Does::Open(Open::Program {
        program: private(&long),
        args: vec![private(&"argument ".repeat(60)), private("--last")],
    });
    let mut scene = Scene::with(imported(program), mouse_with_keys(), ThemeMode::Dark);
    scene.rig.go(LIST);
    assert!(scene.sub("From a file").contains("with 2 arguments"));
    scene.open("From a file");
    // The line under a title wraps; a value at the right end does not.
    assert_eq!(scene.sub("Opens the program"), long);
    let window = scene.rig.core().route();
    assert_eq!(*window, ONE);
}

#[test]
fn a_file_that_is_a_program_is_said_to_be_one_wherever_it_is_shown() {
    const RUNS: &str = "This file is a program: opening it runs it.";
    let open = || Does::Open(Open::File(private("C:\\Users\\a\\photo.jpg.vbs")));
    let mut scene = Scene::with(imported(open()), mouse_with_keys(), ThemeMode::Dark);
    scene.open("From a file");
    scene.sees(&[RUNS]);
    scene.rig.click("Edit");
    scene.sees(&[RUNS]);
    let mut incoming = Library::default();
    incoming.keep(None, "A", open()).unwrap();
    scene.show(|hub| *hub.import = Some(Import::Shown(Box::new(incoming), BTreeSet::new())));
    scene.rig.go(Route::Actions(ActionsPage::Import));
    assert_eq!(scene.rig.count(RUNS), 1);
}

#[cfg(feature = "snapshots")]
#[path = "action_pages/pictures.rs"]
mod pictures;

// ---- A button with an action and a macro that the mouse stores (`mc-button-action`, `ac-button-macro`).

/// The mouse with two macros: `on` the thumb button, which then plays it, and one that presses `usage`.
fn with_macros(mut mouse: InputSnapshot, on: bool, usage: u8) -> InputSnapshot {
    use dc_api::input_devices::{
        InputMacros, Macro, MacroId, MacroPlay, MacroPress, MacroStep, MacroThere, MacroUse,
        OtherAction, StoredMacro,
    };
    let press = MacroPress::Key(KeyStroke::new(0, usage).unwrap());
    let steps = vec![MacroStep { press, wait_ms: 50 }];
    let made_of = Macro::new(steps, MacroPlay::Times(1)).unwrap();
    let used = MacroUse {
        profile: 1,
        position: THUMB,
    };
    let stored = StoredMacro {
        id: MacroId::try_from(format!("{:016x}", 1)).unwrap(),
        name: "Rapid fire".to_owned(),
        made_of,
        there: MacroThere::Whole,
        on: on.then_some(used).into_iter().collect(),
        can_delete: !on,
        can_hide: false,
        stays: None,
    };
    mouse.stores_macros = true;
    mouse.macros = Some(rig::inputs::read(InputMacros::made_up(
        (99, 100),
        0,
        vec![stored],
    )));
    let map = &mut mouse.keys.as_mut().unwrap().map;
    let Reading::Value { value, .. } = map else {
        panic!("a map")
    };
    if on {
        let thumb = value.keys.iter_mut().find(|k| k.position == THUMB);
        thumb.unwrap().action = KeyAction::Other(OtherAction::Macro);
    }
    mouse
}

const NO_MACRO_NOW: &str = "It does the action Open Files now. A macro takes its place; the action stays in Device Center.";
const NO_ACTION_NOW: &str =
    "It plays the macro Rapid fire now. An action takes its place; the macro stays in the mouse.";

fn kinds(theme: ThemeMode, on: bool, usage: u8) -> Scene {
    let mut scene = Scene::with(library(), with_macros(mouse(), on, usage), theme);
    scene.fake.0.lock().unwrap().macro_read_ends = Some(Ok(()));
    scene.rig.resize(1140.0, 1400.0, 1.0);
    scene.on_button();
    scene
}

#[test]
fn a_macro_in_place_of_an_action_is_told_before_it_is_given() {
    let mut scene = kinds(ThemeMode::Dark, false, 4);
    assert!(scene.rig.has("Does now: the action Open Files"));
    assert!(scene.rig.has("Done by Device Center, while it runs"));
    assert!(!scene.rig.has(NO_ACTION_NOW));
    scene.rig.click("Macros");
    let stored = "Stored in the mouse, works without Device Center";
    assert!(scene.rig.has(stored) && scene.rig.has(NO_MACRO_NOW));
    assert_eq!(scene.fake.0.lock().unwrap().macro_asks, []);
    scene.rig.click("Thumb button: the macro Rapid fire");
    assert_eq!(scene.fake.0.lock().unwrap().macro_asks.len(), 1);
    // The page of a new one says the same.
    let mut scene = kinds(ThemeMode::Dark, false, 4);
    scene.rig.click("Macros");
    scene.rig.click("Thumb button: New macro\u{2026}");
    let says = |t: &str| scene.rig.painted_texts().iter().any(|p| p.0.contains(t));
    assert!(says(
        "Does now: the action Open Files. The macro takes its place"
    ));
}

#[test]
fn an_action_in_place_of_a_macro_is_told_before_it_is_given() {
    let mut scene = kinds(ThemeMode::Dark, true, 4);
    assert!(scene.rig.has("Does now: the macro Rapid fire"));
    assert!(!scene.rig.has(NO_MACRO_NOW));
    scene.rig.click("Actions");
    assert!(scene.rig.has("Done by Device Center, while it runs"));
    assert!(scene.rig.has(NO_ACTION_NOW));
    assert_eq!(scene.fake.0.lock().unwrap().key_sets, []);
    scene.rig.click("Thumb button: the action Open Files");
    scene.rig.advance_ms(300);
    let sets = scene.fake.0.lock().unwrap().key_sets.clone();
    assert_eq!(sets.len(), 1);
}

/// F16 (6B) is the key of "Open Files": only then does one press do two things.
#[test]
fn a_macro_that_presses_the_key_of_an_action_says_that_both_happen() {
    let both = "It also does the action Open Files";
    assert!(kinds(ThemeMode::Dark, true, 0x6B).rig.has(both));
    assert!(!kinds(ThemeMode::Dark, true, 4).rig.has(both));
}

#[test]
fn neither_main_button_has_actions_or_macros() {
    let mut scene = kinds(ThemeMode::Dark, false, 4);
    for button in ["Left button", "Right button"] {
        let button = scene.rig.button_starting(button);
        scene.rig.click_first(&button);
        assert!(!scene.rig.has("Actions") && !scene.rig.has("Macros"));
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures_of_a_button_with_both() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, on, usage, kind) in [
            ("action_macros", false, 4, "Macros"),
            ("macro_actions", true, 4, "Actions"),
            ("macro_and_action", true, 0x6B, "Macros"),
        ] {
            let mut scene = kinds(mode, on, usage);
            scene.rig.click(kind);
            scene.rig.resize(1140.0, 1180.0, 1.0);
            scene.rig.snapshot(&format!("button_both_{name}_{theme}"));
            results.extend(scene.rig.take_snapshot_results());
        }
    }
}
