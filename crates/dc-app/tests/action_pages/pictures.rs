//! Pictures of the pages of the actions, in both themes.

use std::time::{Duration, Instant};

use dc_api::actions::{Ended, Now, OpenError, Played, TypeError};
use dc_app::actions::{Done, GiveStage, Giving, Kept, Note, Recording, Tried};

use super::*;

/// Draws in both themes; every picture of a test is checked at once.
fn both(
    results: &mut egui_kittest::SnapshotResults,
    library: &dyn Fn() -> Library,
    mouse: &dyn Fn() -> InputSnapshot,
    draw: &dyn Fn(&mut Scene, &str),
) {
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let mut scene = Scene::with(library(), mouse(), theme);
        draw(&mut scene, word);
        results.extend(scene.rig.take_snapshot_results());
    }
}

fn drawn(scene: &mut Scene, name: &str, word: &str) {
    scene.rig.snapshot(&format!("actions_{name}_{word}"));
}

#[test]
fn the_list() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.rig.go(LIST);
        drawn(scene, "list", word);
        for (name, leave, denied) in [
            ("type_ask", Leave::ToAsk, false),
            ("type_no", Leave::ToAsk, true),
            ("type_os", Leave::NotOffered, false),
        ] {
            scene.show(|hub| (*hub.leave, *hub.denied) = (Some(leave), denied));
            drawn(scene, name, word);
        }
        scene.show(|hub| {
            *hub.leave = Some(Leave::Given);
            let name = "device-center-actions-2026-12-25.json".to_owned();
            *hub.note = Some(Note::Exported(name));
        });
        drawn(scene, "exported", word);
        scene.show(|hub| {
            *hub.note = None;
            *hub.kept = Kept::Failed;
        });
        drawn(scene, "failed", word);
    });
    let with_mouse = || {
        let mut library = library();
        let twice = Does::Mouse(PointerWork::Click(ClickButton::Left, 2));
        library.keep(None, "Double click", twice).unwrap();
        library
    };
    both(&mut results, &with_mouse, &mouse, &|scene, word| {
        scene.rig.go(LIST);
        scene.show(|hub| *hub.mouse_leave = Some(Leave::ToAsk));
        drawn(scene, "type_mouse", word);
    });
    both(
        &mut results,
        &Library::default,
        &mouse_with_keys,
        &|scene, word| {
            scene.rig.go(LIST);
            drawn(scene, "empty", word);
        },
    );
}

#[test]
fn one_action() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        for (name, picture) in [
            ("Open Files", "one"),
            ("Sign-off", "one_text"),
            ("Copy and paste", "one_keys"),
            ("Office", "one_scene"),
        ] {
            scene.open(name);
            drawn(scene, picture, word);
        }
        scene.open("Sign-off");
        scene.rig.click("Show");
        drawn(scene, "one_shown", word);
        scene.open("Open Files");
        scene.rig.click("Delete\u{2026}");
        drawn(scene, "delete", word);
        scene.rig.click_and_step("Put the original back and delete");
        drawn(scene, "delete_back", word);
        scene.mouse_answers(WriteOutcome::NotConfirmed);
        let deleting = scene.rig.core().actions.deleting();
        assert!(matches!(deleting, Deleting::NotBack(_)));
        drawn(scene, "delete_no", word);
        let gone = ShortcutEvent::Changed(bound(&["f17"]));
        scene
            .rig
            .desktop_says(&scene.remote, Event::Shortcuts(gone));
        scene.open("Open Files");
        drawn(scene, "nokey", word);
    });
}

#[test]
fn one_whose_button_is_not_known_to_work() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.fake.0.lock().unwrap().list.clear();
        scene.rig.advance_ms(2_000);
        scene.open("Open Files");
        drawn(scene, "away", word);
        scene.remote = scene.rig.use_desktop(Vec::new(), true);
        scene.rig.advance_ms(50);
        drawn(scene, "not_said", word);
        let none = ShortcutEvent::Ready(Err(ShortcutError::NotOffered));
        scene
            .rig
            .desktop_says(&scene.remote, Event::Shortcuts(none));
        drawn(scene, "no_keys", word);
    });
}

#[test]
fn another_one_of_the_model_and_the_old_key() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        // The mouse without an action takes the place of the one that has it.
        let mut twin = mouse_with_keys();
        twin.peripheral.id = dc_core::DeviceId::from_bytes([9; 16]);
        scene.fake.0.lock().unwrap().list.push(twin);
        scene.rig.advance_ms(2_000);
        scene.fake.0.lock().unwrap().list.remove(0);
        scene.rig.advance_ms(2_000);
        scene.open("Open Files");
        drawn(scene, "another", word);
    });
    let replaced = || {
        let mut library = library();
        library.give_key("Open Files", key("f18"));
        library
    };
    both(&mut results, &replaced, &mouse, &|scene, word| {
        scene.on_button();
        drawn(scene, "button_old", word);
    });
}

#[test]
fn keys_with_enter() {
    let mut results = egui_kittest::SnapshotResults::new();
    let typed = |last: KeyStroke| {
        let mut library = Library::default();
        let letters = [0x0F, 0x16].map(|u| KeyStroke::new(0, u).unwrap());
        let keys = letters.into_iter().chain([last]);
        let steps = keys.map(|key| Step { key, wait_ms: 50 }).collect();
        let does = Does::Keys(Sequence { steps, times: 1 });
        library.keep(None, "List", does).unwrap();
        library
    };
    let like_enter = || typed(KeyStroke::new(1, 0x10).unwrap());
    both(
        &mut results,
        &like_enter,
        &mouse_with_keys,
        &|scene, word| {
            scene.open("List");
            drawn(scene, "one_keys_enter", word);
        },
    );
    let enter = || typed(KeyStroke::new(0, 0x28).unwrap());
    both(&mut results, &enter, &mouse_with_keys, &|scene, word| {
        scene.open("List");
        scene.rig.click("Edit");
        drawn(scene, "new_enter", word);
    });
}

#[test]
fn one_from_a_file() {
    let mut results = egui_kittest::SnapshotResults::new();
    let program = Does::Open(Open::Program {
        program: private(
            "C:\\Program Files\\Example Company\\Command Line Tools\\Version 12\\bin\\fetch-and-run.exe",
        ),
        args: vec![
            private(&format!(
                "--from=https://example.org/{}/a.ps1",
                "a-very-long-path/".repeat(12)
            )),
            private("--quiet"),
        ],
    });
    let text = Does::Text(private("cd /srv\u{a0}files\n\tls -l\n"));
    let file = Does::Open(Open::File(private(
        "C:\\Users\\priya\\Downloads\\photo.jpg.vbs",
    )));
    for (does, picture) in [
        (program, "file_program"),
        (text, "file_text"),
        (file, "file_runs"),
    ] {
        let library = || imported(does.clone());
        both(&mut results, &library, &mouse_with_keys, &|scene, word| {
            scene.open("From a file");
            drawn(scene, picture, word);
        });
    }
}

fn tried(scene: &mut Scene, name: &str, ended: Ended) {
    let does = library().get(name).unwrap().does.clone();
    scene.show(|hub| {
        *hub.done = None;
        *hub.tried = Some(Tried {
            name: name.to_owned(),
            does,
            ended,
        });
    });
}

#[test]
fn trying_one() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.open("Sign-off");
        let action = library().get("Sign-off").unwrap().clone();
        for (name, now) in [("try_held", Now::LetGo), ("try_play", Now::Typing)] {
            scene.show(|hub| *hub.done = Some(Done::held_at(&action, now)));
            drawn(scene, name, word);
        }
        // Its number changes with the clock, so there is no picture of it.
        let soon = Instant::now().checked_add(Duration::from_millis(2_900));
        let soon = Now::Soon(soon.unwrap());
        scene.show(|hub| *hub.done = Some(Done::held_at(&action, soon)));
        scene.sees(&["Stop"]);
        for (name, ended) in [
            ("try_done", Ended::Typed(Played { done: 44, of: 44 })),
            ("try_stopped", Ended::Stopped(Played { done: 17, of: 44 })),
            ("try_layout", Ended::NotTyped(TypeError::Layout)),
        ] {
            tried(scene, "Sign-off", ended);
            drawn(scene, name, word);
        }
        scene.show(|hub| {
            *hub.tried = None;
            *hub.leave = Some(Leave::ToAsk);
        });
        drawn(scene, "try_no", word);
        scene.open("Open Files");
        tried(scene, "Open Files", Ended::NotOpened(OpenError::NotFound));
        drawn(scene, "try_gone", word);
    });
}

type Set<'a> = &'a dyn Fn(&mut Draft);

fn draft(scene: &mut Scene, name: &str, word: &str, set: Set<'_>) {
    scene.show(|hub| {
        let mut draft = Draft::default();
        set(&mut draft);
        *hub.draft = Some(draft);
    });
    drawn(scene, name, word);
}

fn of(name: &str, kind: Kind) -> Draft {
    let mut draft = Draft::default();
    name.clone_into(&mut draft.name);
    draft.named = true;
    draft.kind = kind;
    draft
}

#[test]
fn making_one_that_opens() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.rig.go(LIST);
        scene.rig.click("New action");
        scene.show(|hub| *hub.programs = programs());
        scene.rig.click("Firefox");
        drawn(scene, "new", word);
        draft(scene, "new_none", word, &|d| {
            d.search = "photoshop".to_owned();
        });
        draft(scene, "new_other", word, &|d| {
            *d = of("Open my files", Kind::Program);
            d.program = "nautilus".to_owned();
            d.args = vec!["--new-window".to_owned()];
        });
        draft(scene, "new_file", word, &|d| {
            *d = of("Shopping list", Kind::File);
            d.file = "/home/priya/Documents/shopping.ods".to_owned();
        });
        draft(scene, "new_web", word, &|d| {
            *d = of("Weather", Kind::Web);
            d.web = "https://example.org/weather".to_owned();
        });
        draft(scene, "new_taken", word, &|d| {
            *d = of("Open Files", Kind::Web);
            d.web = "https://example.org".to_owned();
        });
        scene.show(|hub| *hub.programs = Programs::None(NoList::Nothing));
        draft(scene, "new_nolist", word, &|_| {});
    });
}

#[test]
fn making_one_that_types() {
    let mut results = egui_kittest::SnapshotResults::new();
    let Does::Keys(keys) = copy_and_paste() else {
        panic!("keys")
    };
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.rig.go(LIST);
        scene.rig.click("New action");
        draft(scene, "new_text", word, &|d| {
            *d = of("Goodbye", Kind::Text);
            d.text = SECRET.to_owned();
        });
        draft(scene, "new_long", word, &|d| {
            *d = of("Goodbye", Kind::Text);
            d.text = "and longer ".repeat(210);
        });
        draft(scene, "new_nokeys", word, &|d| *d = of("Copy", Kind::Keys));
        draft(scene, "new_keys", word, &|d| {
            *d = of("Copy", Kind::Keys);
            d.keys = keys.clone();
        });
        draft(scene, "new_toolong", word, &|d| {
            *d = of("Copy", Kind::Keys);
            d.keys = keys.clone();
            d.keys.steps[0].wait_ms = 5_000;
            d.keys.times = 8;
        });
        draft(scene, "record", word, &|d| {
            *d = of("Copy", Kind::Keys);
            d.keys = keys.clone();
            d.recording = Some(Recording::default());
        });
        draft(scene, "new_noscene", word, &|d| {
            *d = of("Office 2", Kind::Scene);
        });
        draft(scene, "new_click", word, &|d| {
            *d = of("Double click", Kind::Click);
            d.click = (ClickButton::Left, 2);
        });
        draft(scene, "new_wheel", word, &|d| {
            *d = of("Scroll down", Kind::Wheel);
            d.wheel = (WheelWay::Down, 5);
        });
        draft(scene, "new_move", word, &|d| {
            *d = of("Nudge", Kind::Move);
            d.way = (120, 0);
        });
    });
}

#[test]
fn a_file() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        let name = "device-center-actions-2026-12-25.json".to_owned();
        let taken = BTreeSet::from([0, 1]);
        for (picture, import) in [
            ("import", Import::Shown(Box::new(incoming()), taken)),
            ("import_choose", Import::Choose(vec![name])),
            ("import_none", Import::Choose(Vec::new())),
        ] {
            scene.show(|hub| *hub.import = Some(import));
            scene.rig.go(Route::Actions(ActionsPage::Import));
            drawn(scene, picture, word);
        }
    });
}

/// Here the app runs on by itself, so the devices are what holds it up.
#[test]
fn on_a_button_that_has_to_wait() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        // The mouse has not confirmed a change of another button yet.
        let device = scene.mouse;
        scene.on_button();
        let give = |scene: &mut Scene, position, name| {
            scene.rig.core_mut().give_action(device, position, name);
            scene.rig.advance_ms(50);
        };
        give(scene, dc_api::input_devices::KeyPosition(4), "Open Files");
        give(scene, THUMB, "Sign-off");
        drawn(scene, "button_next", word);
    });
    both(&mut results, &library, &mouse, &|scene, word| {
        let mut other = mouse_with_keys();
        other.peripheral.id = dc_core::DeviceId::from_bytes([9; 16]);
        other.keys = None;
        scene.fake.0.lock().unwrap().list.push(other);
        scene.rig.advance_ms(2_000);
        scene.on_button();
        let device = scene.mouse;
        scene
            .rig
            .core_mut()
            .give_action(device, THUMB, "Copy and paste");
        drawn(scene, "button_looks", word);
    });
}

#[test]
fn on_a_button() {
    let mut results = egui_kittest::SnapshotResults::new();
    both(&mut results, &library, &mouse, &|scene, word| {
        scene.on_button();
        drawn(scene, "button_has", word);
        let device = scene.mouse;
        for (name, stage) in [
            ("button_desktop", GiveStage::System(key("f18"))),
            ("button_not_saved", GiveStage::NotSaved),
            ("button_refused", GiveStage::Refused),
            ("button_full", GiveStage::NoneLeft),
        ] {
            let giving = Giving {
                device,
                position: THUMB,
                name: "Copy and paste".to_owned(),
                stage,
            };
            scene.show(|hub| *hub.giving = Some(giving));
            drawn(scene, name, word);
        }
        scene.show(|hub| *hub.giving = None);
        let moved = dc_app::actions::Moved {
            name: "Open Files".to_owned(),
            from: key("f18"),
            to: key("f16"),
        };
        scene.show(|hub| *hub.moved = Some(moved));
        drawn(scene, "button_moved", word);
        scene.open("Open Files");
        scene.rig.click("Delete\u{2026}");
        scene.rig.click("Delete only");
        scene.on_button();
        drawn(scene, "button_gone", word);
    });
    both(&mut results, &library, &mouse_with_keys, &|scene, word| {
        scene.on_button();
        scene.rig.click("Actions");
        drawn(scene, "button", word);
        let offered = (scene.mouse, THUMB, "Copy and paste".to_owned());
        scene.show(|hub| *hub.offered = Some(offered));
        drawn(scene, "button_made", word);
    });
}
