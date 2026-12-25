//! Switching scenes by the program in front: off until it is turned on, nothing written that a device may store, and
//! what the person sets stays.
//!
//! derived-doc: the texts are the mock's (design/mock/profiles.js, approved 2026-12-24 by the coordinator, under the
//! owner's delegation). The programs come from `FakeFront` and the mouse is the fake one of `rig::inputs`. The real
//! desktops were tried by hand: docs/research/program-in-front.md.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::sync::{Arc, Mutex};

use dc_api::desktop::front::{FakeFront, FrontState, NotPossible};
use dc_api::input_devices::{Dpi, InputSetting};
use dc_api::scenes::{Group, Item, Library, Part, Reach, Scene};
use dc_api::testing::ReplayOptions;
use dc_api::{ListeningMode, NcAsmSetting, Setting};
use dc_app::route::Route;
use dc_app::scenes::{SceneHub, ScenesPage};
use dc_app::screens::scenes::programs as p;
use rig::inputs::{Fake, MOUSE, mouse_on, page};
use rig::{Rig, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/profiles.js");

fn scene(name: &str, items: Vec<InputSetting>, programs: &[&str]) -> Scene {
    Scene {
        parts: vec![Part {
            reach: Reach::Input,
            model: Some(MOUSE.to_owned()),
            id: None,
            items: items.into_iter().map(Item::Input).collect(),
        }],
        programs: programs.iter().map(|p| (*p).to_owned()).collect(),
        ..Scene::new(name.to_owned())
    }
}

const DPI: InputSetting = InputSetting::Dpi(Dpi { x: 1000, y: 1000 });

/// "Game" for quake: the mouse's second stored profile, and a DPI, which the mouse stores. "Desk": its third profile.
fn library(on: bool) -> Library {
    let mut library = Library::default();
    let mut game = scene("Game", vec![InputSetting::Profile(1), DPI], &["quake"]);
    game.by_program = on;
    let desk = scene("Desk", vec![InputSetting::Profile(2)], &[]);
    library.keep(Group::Scenes, game).unwrap();
    library.keep(Group::Scenes, desk).unwrap();
    library
}

type Fronts = Arc<Mutex<Vec<FakeFront>>>;

fn watch(rig: &mut Rig, library: Library) -> Fronts {
    let fronts = Fronts::default();
    let started = Arc::clone(&fronts);
    rig.core_mut().scenes = SceneHub::with(library);
    rig.core_mut().watch_programs_with(Box::new(move || {
        let (fake, front) = FakeFront::new();
        started.lock().unwrap().push(fake);
        front
    }));
    rig.go(Route::Scenes(ScenesPage::List));
    fronts
}

fn with_mouse(library: Library) -> (Rig, Fake, Fronts) {
    let (mut rig, fake) = page(mouse_on(1));
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    fake.0.lock().unwrap().set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
    let fronts = watch(&mut rig, library);
    (rig, fake, fronts)
}

/// `name` comes to the front and stays there.
fn stays_in_front(rig: &mut Rig, fronts: &Fronts, name: &str) {
    fronts.lock().unwrap().last().unwrap().program(name);
    rig.advance_ms(100);
    rig.advance_ms(3000);
    rig.advance_ms(100);
}

#[test]
fn every_text_is_the_mocks() {
    for text in [
        p::TITLE,
        p::SWITCH,
        p::OFF,
        p::ON,
        p::FAILED,
        p::OTHERWISE,
        p::NOTHING,
        p::NOTE,
        p::GNOME,
        p::DESKTOP,
        p::SANDBOX,
        p::PROGRAMS,
        p::NONE,
        p::NONE_SUB,
        p::ADD,
        p::ADD_SUB,
        p::PICK,
        p::PICK_SUB,
        p::FOLLOWS,
        p::FOLLOWS_SUB,
        p::NOISE,
        p::NOTHING_TO_SWITCH,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
}

#[test]
fn the_system_is_not_asked_until_the_switch_is_on_and_no_more_after_it_is_off() {
    let (mut rig, _fake, fronts) = with_mouse(library(false));
    rig.advance_ms(5000);
    assert_eq!(fronts.lock().unwrap().len(), 0);
    assert_eq!(rig.core().front_state(), None);
    rig.click_first("Game");
    assert!(!rig.switch_on(p::FOLLOWS));
    rig.click(p::FOLLOWS);
    rig.advance_ms(100);
    assert_eq!(fronts.lock().unwrap().len(), 1);
    assert_eq!(rig.core().front_state(), Some(FrontState::Watching));
    rig.click(p::FOLLOWS);
    rig.advance_ms(100);
    assert_eq!(rig.core().front_state(), None);
}

// The rule of memory: only what a device does not store, or a choice of what it has stored already.
#[test]
fn a_program_never_changes_what_the_device_may_store() {
    let (mut rig, fake, fronts) = with_mouse(library(true));
    stays_in_front(&mut rig, &fronts, "Quake");
    assert_eq!(fake.sets(), [InputSetting::Profile(1)], "and no DPI");
    let ended = rig.core().scenes.ended().unwrap();
    assert_eq!(ended.run.line(), "1 of 1 set");
}

#[test]
fn what_passes_quickly_and_the_app_itself_change_nothing() {
    let (mut rig, fake, fronts) = with_mouse(library(true));
    let front = fronts.lock().unwrap()[0].clone();
    front.program("quake");
    rig.advance_ms(400);
    front.program("firefox");
    rig.advance_ms(3000);
    assert_eq!(fake.sets(), []);
    // Looking at Device Center while quake runs is no switch away from it.
    let mut other = library(true);
    other.otherwise = Some("Desk".to_owned());
    let (mut rig, fake, fronts) = with_mouse(other);
    stays_in_front(&mut rig, &fronts, "quake");
    stays_in_front(&mut rig, &fronts, "device-center");
    assert_eq!(fake.sets(), [InputSetting::Profile(1)]);
    stays_in_front(&mut rig, &fronts, "firefox");
    assert_eq!(
        fake.sets(),
        [InputSetting::Profile(1), InputSetting::Profile(2)]
    );
}

#[test]
fn a_scene_put_on_by_hand_stays_while_the_program_does() {
    let (mut rig, fake, fronts) = with_mouse(library(true));
    stays_in_front(&mut rig, &fronts, "quake");
    rig.click("Put on Desk");
    rig.advance_ms(3000);
    stays_in_front(&mut rig, &fronts, "quake");
    assert_eq!(
        fake.sets(),
        [InputSetting::Profile(1), InputSetting::Profile(2)]
    );
}

#[test]
fn a_program_is_added_by_bringing_it_to_the_front() {
    let (mut rig, fake, fronts) = with_mouse(library(false));
    rig.click("Desk");
    assert!(rig.has(p::NONE));
    rig.click("Add\u{2026}");
    assert!(rig.has(p::PICK));
    let front = fronts.lock().unwrap()[0].clone();
    // This app first, on the way; and a name that is a path is no name.
    front.program("Device Center");
    rig.advance_ms(100);
    front.program("/home/somebody/quake");
    rig.advance_ms(100);
    assert!(rig.has(p::PICK));
    front.program("Quake");
    rig.advance_ms(100);
    let library = rig.core().scenes.library().clone();
    assert_eq!(library.scenes[1].programs, ["Quake"]);
    assert_eq!(
        library.scenes[0].programs, [""; 0],
        "one program, one scene"
    );
    assert_eq!(
        rig.core().front_state(),
        None,
        "not looked at any more: it is off"
    );
    assert_eq!(fake.sets(), []);
    rig.click("Remove Quake");
    assert_eq!(rig.core().scenes.library().scenes[1].programs, [""; 0]);
}

#[test]
fn leaving_the_page_ends_the_wait_for_a_program() {
    let (mut rig, _fake, _fronts) = with_mouse(library(false));
    rig.click("Desk");
    rig.click("Add\u{2026}");
    rig.click("Back to Scenes");
    rig.advance_ms(100);
    assert_eq!(rig.core().front_state(), None);
}

#[test]
fn a_desktop_that_does_not_tell_is_said_so() {
    let (mut rig, _fake, fronts) = with_mouse(library(true));
    let front = fronts.lock().unwrap()[0].clone();
    for (state, says) in [
        (FrontState::NotPossible(NotPossible::Gnome), p::GNOME),
        (FrontState::NotPossible(NotPossible::Desktop), p::DESKTOP),
        (FrontState::NotPossible(NotPossible::Sandbox), p::SANDBOX),
        (FrontState::Failed, p::FAILED),
        (FrontState::Watching, "On for Game."),
    ] {
        front.state(state);
        rig.advance_ms(100);
        assert_eq!(rig.sub_of(p::SWITCH).as_deref(), Some(says));
    }
}

#[test]
fn a_scene_that_no_program_can_change_says_so() {
    let mut only_dpi = Library::default();
    let dpi = scene("Fast", vec![DPI], &["quake"]);
    only_dpi.keep(Group::Scenes, dpi).unwrap();
    only_dpi.scenes[0].by_program = true;
    let (mut rig, fake, fronts) = with_mouse(only_dpi);
    stays_in_front(&mut rig, &fronts, "quake");
    assert_eq!(fake.sets(), []);
    assert!(rig.core().scenes.ended().is_none(), "no \"0 of 0 set\"");
    rig.click_first("Fast");
    let shown = |text: &str| rig.painted_texts().iter().any(|t| t.0 == text);
    assert!(shown(p::NOTHING_TO_SWITCH));
}

/// `seconds` pass, with a tick of the app ten times in each.
fn pass(rig: &mut Rig, seconds: i64) {
    for _ in 0..seconds.saturating_mul(10) {
        rig.drive_ms(100);
    }
}

/// The headphones of the replayed session (its header has their values: Noise Cancelling), with "Talk" for zoom:
/// Ambient, and "Quiet" for quake: Noise Cancelling. The session confirms the first change.
#[test]
fn a_program_switches_the_noise_control_and_not_again_at_once() {
    let listening = |mode| {
        Item::Bluetooth(Setting::Listening(NcAsmSetting {
            mode,
            focus_on_voice: true,
            ambient_level: 12,
        }))
    };
    let of = |name: &str, mode, program: &str| Scene {
        parts: vec![Part {
            reach: Reach::Bluetooth,
            model: Some("WH-1000XM4".to_owned()),
            id: None,
            items: vec![listening(mode)],
        }],
        programs: vec![program.to_owned()],
        by_program: true,
        ..Scene::new(name.to_owned())
    };
    let mut library = Library::default();
    let talk = of("Talk", ListeningMode::Ambient, "zoom");
    let quiet = of("Quiet", ListeningMode::NoiseCancelling, "quake");
    library.keep(Group::Scenes, talk).unwrap();
    library.keep(Group::Scenes, quiet).unwrap();
    let fixture = "xm4_mock_write_confirms_derived.txt";
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    let fronts = watch(&mut rig, library);
    pass(&mut rig, 1);
    let front = fronts.lock().unwrap()[0].clone();
    // So already: nothing is sent.
    let before = rig.written_chunks().len();
    front.program("quake");
    pass(&mut rig, 4);
    assert_eq!(rig.written_chunks().len(), before);
    assert!(rig.core().scenes.ended().unwrap().run.all_set());
    front.program("zoom");
    pass(&mut rig, 6);
    let ended = rig.core().scenes.ended().unwrap();
    assert_eq!(
        (ended.run.name(), ended.run.line()),
        ("Talk", "1 of 1 set".to_owned())
    );
    // Back again: it waits for 30 seconds after the last change.
    let before = rig.written_chunks().len();
    front.program("quake");
    pass(&mut rig, 10);
    assert_eq!(rig.core().scenes.running().unwrap().line(), "0 of 1 set");
    assert_eq!(rig.written_chunks().len(), before);
    // Its program went before its turn came: nothing queues up.
    front.program("firefox");
    pass(&mut rig, 1);
    assert_eq!(rig.core().scenes.running(), None);
    pass(&mut rig, 25);
    assert_eq!(rig.core().scenes.ended(), None);
    // And back: now it is sent.
    let before = rig.written_chunks().len();
    front.program("quake");
    pass(&mut rig, 4);
    assert!(rig.written_chunks().len() > before);
}

/// A mouse that does not confirm is left alone, until the person puts a scene on.
#[test]
fn a_device_that_does_not_take_a_change_is_left_alone() {
    let mut all = library(true);
    all.scenes[1].programs.push("blender".to_owned());
    all.scenes[1].by_program = true;
    let (mut rig, fake, fronts) = with_mouse(all);
    fake.0.lock().unwrap().set_ends = Some(Ok(dc_api::WriteOutcome::NotConfirmed));
    stays_in_front(&mut rig, &fronts, "quake");
    assert_eq!(fake.sets(), [InputSetting::Profile(1)]);
    stays_in_front(&mut rig, &fronts, "blender");
    assert_eq!(fake.sets().len(), 1);
    let ended = rig.core().scenes.ended().unwrap();
    assert!(ended.run.failures()[0].contains("programs leave it alone"));
    fake.0.lock().unwrap().set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
    rig.click("Put on Desk");
    assert_eq!(fake.sets().len(), 2);
    stays_in_front(&mut rig, &fronts, "quake");
    assert_eq!(fake.sets().len(), 3);
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let fixture = "xm4_mock_base_derived.txt";
        let mut rig = Rig::new(fixture, ReplayOptions::default(), theme);
        rig.resize(1140.0, 1000.0, 1.0);
        rig.drive_ms(999);
        let fronts = watch(&mut rig, library(true));
        rig.advance_ms(100);
        rig.snapshot(&format!("scenes_program_{word}"));
        let front = fronts.lock().unwrap()[0].clone();
        rig.click_first("Game");
        rig.click("Add\u{2026}");
        rig.snapshot(&format!("scenes_program_add_{word}"));
        rig.click("Back to Scenes");
        rig.advance_ms(100);
        front.state(FrontState::NotPossible(NotPossible::Gnome));
        rig.advance_ms(100);
        rig.snapshot(&format!("scenes_program_gnome_{word}"));
        results.extend(rig.take_snapshot_results());
    }
}
