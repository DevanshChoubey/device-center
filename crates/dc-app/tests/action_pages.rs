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
    ActionKey, Does, Installed, Kind as FileKind, Leave, Library, NoList, Open, Private, Sequence,
    Step, parse,
};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::shortcuts::{Bound, ShortcutError, ShortcutEvent, ShortcutRequest, Style};
use dc_api::input_devices::{
    InputSnapshot, KeyAction, KeyChange, KeyPosition, KeyRequest, KeyStroke,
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
const SECRET: &str = "Kind regards,\nPriya\nTrail Shop, support team";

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
    scene.does_not_see(&[SECRET]);
    scene.rig.click("Show");
    scene.sees(&[SECRET, "Hide"]);
    scene.open("Sign-off");
    scene.does_not_see(&[SECRET]);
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

/// Plain Enter, the one of the number pad, and Enter with Ctrl held.
#[test]
fn a_file_says_what_enter_does_before_anything_is_taken() {
    let keys = |held, usage| {
        let key = KeyStroke::new(held, usage).unwrap();
        let steps = vec![Step { key, wait_ms: 50 }];
        Does::Keys(Sequence { steps, times: 1 })
    };
    let text = |text| Does::Text(private(text));
    for (does, new_line, enter) in [
        (text("ls"), false, false),
        (text("ls\n"), true, false),
        (keys(0, 0x04), false, false),
        (keys(0, 0x28), false, true),
        (keys(0, 0x58), false, true),
        (keys(1, 0x28), false, true),
        (files(), false, false),
    ] {
        let mut incoming = Library::default();
        incoming.keep(None, "From a file", does).unwrap();
        let mut scene = Scene::with(Library::default(), mouse_with_keys(), ThemeMode::Dark);
        scene.show(|hub| *hub.import = Some(Import::Shown(Box::new(incoming), BTreeSet::new())));
        scene.rig.go(Route::Actions(ActionsPage::Import));
        assert_eq!(scene.rig.has(NEW_LINE), new_line);
        assert_eq!(scene.rig.has(ENTER), enter);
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

#[cfg(feature = "snapshots")]
#[path = "action_pages/pictures.rs"]
mod pictures;
