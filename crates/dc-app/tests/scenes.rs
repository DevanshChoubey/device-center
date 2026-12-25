//! Scenes in the app: made from what devices say, put on through the app's usual requests, kept, and carried in a file.
//!
//! derived-doc: the texts are the mock's (design/mock/profiles.js, approved 2026-12-24 by the coordinator, under the
//! owner's delegation). The headphones are a replayed session (its header has its provenance), the mouse is the fake
//! one of `rig::inputs`. Not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use dc_api::input_devices::{Dpi, InputSetting};
use dc_api::scenes::{Group, Item, Library, Part, Reach, Scene};
use dc_api::testing::ReplayOptions;
use dc_api::{ListeningMode, NcAsmSetting, Setting, WriteOutcome};
use dc_app::route::Route;
use dc_app::scenes::{SceneHub, ScenesPage};
use egui::accesskit::Role;
use rig::inputs::{MOUSE, mouse, page};
use rig::{Rig, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/profiles.js");
/// Its header: the app writes Ambient (level 12, voice on) at 1000 ms, and the device confirms it 450 ms later.
const CONFIRMS: &str = "xm4_mock_write_confirms_derived.txt";
/// The same, and the device never confirms.
const NEVER: &str = "xm4_mock_write_never_derived.txt";

fn ambient() -> Item {
    Item::Bluetooth(Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: true,
        ambient_level: 12,
    }))
}

fn dpi(value: u16) -> Item {
    Item::Input(InputSetting::Dpi(Dpi { x: value, y: value }))
}

fn part(reach: Reach, model: &str, items: Vec<Item>) -> Part {
    Part {
        reach,
        model: Some(model.to_owned()),
        id: None,
        items,
    }
}

fn library(parts: Vec<Part>) -> Library {
    let mut library = Library::default();
    let office = Scene {
        parts,
        ..Scene::new("Office".to_owned())
    };
    library.keep(Group::Scenes, office).unwrap();
    library
}

/// The headphones of `fixture`, a second after they connected, with one scene for them.
fn headphones(fixture: &str, items: Vec<Item>) -> Rig {
    let rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    with_scene(rig, items)
}

fn with_scene(mut rig: Rig, items: Vec<Item>) -> Rig {
    rig.resize(1140.0, 1500.0, 1.0);
    rig.drive_ms(999);
    let part = part(Reach::Bluetooth, "WH-1000XM4", items);
    rig.core_mut().scenes = SceneHub::with(library(vec![part]));
    rig.go(Route::Scenes(ScenesPage::List));
    rig
}

/// Whether a text that is painted has this in it: a row's second line is no label of its own.
fn shows(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|t| t.0.contains(text))
}

/// Types the name of a new scene.
fn name(rig: &mut Rig, text: &str) {
    rig.click("Name of the scene");
    rig.type_text(text);
    rig.advance_ms(50);
}

#[test]
fn every_text_is_the_mocks() {
    use dc_app::screens::scenes::{self as s, import, make, shortcut};
    for text in [
        s::HEAD,
        s::ROW_SUB,
        s::LEAD,
        s::NEW,
        s::PUT_ON,
        s::KEYS_AND_EQUALIZERS,
        s::BY_HAND_NOTE,
        s::FILE,
        s::EXPORT_SUB,
        s::IMPORT_SUB,
        s::CHOOSE_FILE,
        s::AGAIN,
        s::DELETE_ASK,
        s::DELETE_SUB,
        s::BY_HAND,
        s::KEYS_NOTE,
        make::LEAD,
        make::NOTHING,
        make::SAVE,
        make::REPLACE,
        make::READING,
        make::KIND,
        import::WHICH,
        import::NO_FILES,
        import::LEAD,
        import::DETAIL,
        import::NAMES,
        import::REFUSED,
        import::REFUSED_LEAD,
        shortcut::NOTE,
        shortcut::NOT_OFFERED,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
    assert!(MOCK.contains(&s::EMPTY.replace('"', "\\\"")) || MOCK.contains(s::EMPTY));
}

#[test]
fn a_scene_counts_as_set_only_when_the_headphones_confirmed_it() {
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    rig.click_and_step("Put on Office");
    assert!(rig.has("Putting on Office: 0 of 1 set\u{2026}"));
    rig.drive_ms(300);
    assert!(
        rig.has("Putting on Office: 0 of 1 set\u{2026}"),
        "not before its answer"
    );
    rig.drive_ms(2000);
    rig.advance_ms(100);
    assert!(
        rig.has("Office: 1 of 1 set."),
        "{:?}",
        rig.core().scenes.ended()
    );
}

#[test]
fn a_change_that_is_not_confirmed_is_named_and_sent_once() {
    let mut rig = headphones(NEVER, vec![ambient()]);
    let before = rig.written_chunks().len();
    rig.click_and_step("Put on Office");
    rig.drive_ms(20_000);
    rig.advance_ms(100);
    assert!(rig.has("Office: 0 of 1 set."));
    assert!(
        rig.has("Studio Cans did not confirm: Noise control. Nothing is tried again by itself.")
    );
    let sent = rig.written_chunks().len();
    assert!(sent > before);
    rig.drive_ms(20_000);
    let ended = rig.core().scenes.ended().unwrap();
    assert!(ended.run.done());
}

#[test]
fn what_is_so_already_is_not_sent() {
    // The fixture's header: Noise Cancelling with level 12 and focus on voice on.
    let now = Item::Bluetooth(Setting::Listening(NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: true,
        ambient_level: 12,
    }));
    let mut rig = headphones(CONFIRMS, vec![now]);
    let before = rig.written_chunks().len();
    rig.click("Put on Office");
    assert!(rig.has("Office: 1 of 1 set."));
    assert_eq!(rig.written_chunks().len(), before);
}

#[test]
fn a_device_that_is_away_is_named() {
    let gone = ReplayOptions {
        disconnect_at_ms: Some(2_000),
        ..ReplayOptions::default()
    };
    // It is not looked for again before the test is over.
    let rig = Rig::new_probed(CONFIRMS, gone, Some(vec![600_000]), ThemeMode::Dark);
    let mut rig = with_scene(rig, vec![ambient()]);
    rig.drive_ms(3_000);
    rig.click("Put on Office");
    assert!(rig.has("Office: 0 of 1 set."));
    assert!(rig.has(
        "Studio Cans is not connected, so Noise control was not changed. Nothing is tried again by itself."
    ));
}

#[test]
fn a_mouse_is_asked_first_and_gets_each_change_once() {
    let (mut rig, fake) = page(mouse());
    let reads = fake.0.lock().unwrap().reads.len();
    let office = library(vec![part(Reach::Input, MOUSE, vec![dpi(1000)])]);
    rig.core_mut().scenes = SceneHub::with(office);
    rig.go(Route::Scenes(ScenesPage::List));
    rig.click_and_step("Put on Office");
    assert!(
        fake.0.lock().unwrap().reads.len() > reads,
        "read before the change"
    );
    assert_eq!(fake.sets(), [], "nothing before the mouse has answered");
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    rig.step();
    rig.step();
    assert!(rig.has("Putting on Office: 0 of 1 set\u{2026}"));
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.advance_ms(100);
    assert!(rig.has("Office: 1 of 1 set."));
    assert_eq!(fake.sets(), [InputSetting::Dpi(Dpi { x: 1000, y: 1000 })]);
}

#[test]
fn a_scene_is_made_from_what_the_devices_say_and_only_of_what_was_chosen() {
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    rig.click("New scene");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::New));
    assert!(shows(&rig, "Noise cancelling"));
    rig.click("Studio Cans: Noise control");
    name(&mut rig, "Evening");
    rig.click("Save scene");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::One));
    let library = rig.core().scenes.library();
    let evening = library.get(Group::Scenes, "Evening").unwrap();
    assert_eq!(evening.len(), 1);
    assert_eq!(evening.parts[0].id, Some(rig.device().id));
    // It is what the headphones said: the fixture's header has it.
    assert_eq!(
        dc_api::scenes::value(&evening.parts[0].items[0]),
        "Noise cancelling"
    );
}

#[test]
fn a_name_that_is_taken_says_what_saving_does() {
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    rig.click("New scene");
    name(&mut rig, "Office");
    assert!(rig.has("There is one called Office already. Saving replaces it."));
    assert_eq!(rig.count_with_role(Role::Button, "Replace"), 1);
}

#[test]
fn deleting_asks_first() {
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    rig.click("Office");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::One));
    rig.click("Delete\u{2026}");
    rig.click("Keep");
    assert_eq!(rig.core().scenes.library().scenes.len(), 1);
    rig.click("Delete\u{2026}");
    rig.click("Delete");
    assert_eq!(rig.core().scenes.library().scenes.len(), 0);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::List));
}

#[test]
fn home_shows_the_scenes_only_when_there_are_some() {
    let mut rig = Rig::state("home.dark");
    assert_eq!(rig.count_with_role(Role::CheckBox, "Office"), 0);
    let cans = part(Reach::Bluetooth, "WH-1000XM4", vec![ambient()]);
    rig.core_mut().scenes = SceneHub::with(library(vec![cans]));
    rig.advance_ms(100);
    assert_eq!(rig.count_with_role(Role::CheckBox, "Office"), 1);
}

#[test]
fn the_way_there_and_back() {
    let mut rig = Rig::state("settings.dark");
    rig.click_first("Scenes");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::List));
    rig.click("New scene");
    let (home, up) = (rig.rect_of("Back to Home"), rig.rect_of("Back to Scenes"));
    assert!(home.right() < up.left(), "Home stands first");
    rig.click("Back to Scenes");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::List));
    rig.click("Back to Home");
    assert_eq!(rig.route(), Route::Home);
}

fn downloads() -> Option<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("dc-scenes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn wait_for(rig: &mut Rig, shown: &str) {
    for _ in 0..200 {
        rig.step();
        if rig.has(shown) || shows(rig, shown) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{shown} is not shown");
}

#[test]
fn scenes_are_kept_exported_and_taken_in_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    let office = rig.core().scenes.library().clone();
    dc_api::scenes::save(dir.path(), &office).unwrap();
    rig.core_mut().scenes =
        SceneHub::start(dir.path().to_owned(), downloads, std::sync::Arc::new(|| {}));
    wait_for(&mut rig, "1 setting on Studio Cans");
    rig.click("Export");
    let name = "device-center-scenes-2026-11-25.json";
    wait_for(&mut rig, &format!("as {name}."));
    let file = downloads().unwrap().join(name);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        !text.contains("Studio Cans") && !text.contains("\"id\""),
        "{text}"
    );
    // Deleted here, and back from the file, without a word to the headphones.
    let sent = rig.written_chunks().len();
    rig.click("Office");
    rig.click("Delete\u{2026}");
    rig.click("Delete");
    rig.click("Choose file\u{2026}");
    wait_for(&mut rig, name);
    rig.click(name);
    wait_for(&mut rig, "New \u{b7} 1 setting on Studio Cans");
    rig.click("Import 1");
    assert!(rig.has("1 imported."));
    assert_eq!(rig.written_chunks().len(), sent);
    std::fs::write(&file, text.replace("12", "200")).unwrap();
    rig.click("Choose file\u{2026}");
    wait_for(&mut rig, name);
    rig.click(name);
    wait_for(&mut rig, "This file was not imported.");
    std::fs::remove_dir_all(downloads().unwrap()).unwrap();
    // What was imported is on the disk once the app has ended.
    rig.core_mut().scenes = SceneHub::default();
    assert_eq!(dc_api::scenes::load(dir.path()).unwrap().scenes.len(), 1);
}

#[test]
fn scenes_that_cannot_be_read_are_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(dc_api::scenes::FILE);
    std::fs::write(&file, "damaged").unwrap();
    let mut rig = headphones(CONFIRMS, vec![ambient()]);
    rig.core_mut().scenes =
        SceneHub::start(dir.path().to_owned(), downloads, std::sync::Arc::new(|| {}));
    wait_for(&mut rig, "Your scenes could not be read.");
    assert_eq!(rig.count("New scene"), 0);
    rig.core_mut().scenes = SceneHub::default();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "damaged");
}

/// What the page of a device lets a person set, as its controls have it.
fn page_offers(rig: &Rig) -> Option<Vec<(String, Option<Setting>)>> {
    use dc_app::view::kit::{Page, Row};
    use dc_app::view::time::Now;
    let (at, tz) = rig.core().now();
    let writes = dc_app::writes::Writes::new();
    let page = dc_app::view::brands::page(rig.core().devices().first()?, &writes, &Now { at, tz })?;
    let Page::Groups { groups, .. } = page else {
        return Some(Vec::new());
    };
    let titled = |s: Setting| (dc_api::scenes::title(&Item::Bluetooth(s)), Some(s));
    let mut all = Vec::new();
    for row in groups.into_iter().flat_map(|g| g.rows) {
        match row {
            Row::ModeStrip(m) if m.block.buttons.iter().any(|b| b.enabled) => {
                all.extend(m.targets.into_iter().map(titled));
            }
            Row::Choice(c) if c.enabled => {
                all.extend(c.options.into_iter().map(|o| titled(o.target)));
            }
            Row::Slider(s) if s.enabled => all.extend(s.targets.into_iter().map(titled)),
            // It has only the other value.
            Row::Switch(s) if s.enabled => all.push((titled(s.target).0, None)),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Slider(_)
            | Row::Switch(_)
            | Row::Value(_)
            | Row::Reason(_) => {}
        }
    }
    Some(all)
}

// Rule A10 and C5: a scene never offers what the device's own page does not let a person set.
#[test]
fn a_scene_offers_only_what_the_page_of_the_device_offers() {
    let mut devices = 0;
    for fixture in [
        "airpods_pro_2_init_derived.txt",
        "bose_nc700_init_derived.txt",
        "bose_qc_headphones_2_init_derived.txt",
        "bose_qc_ultra_earbuds_init_derived.txt",
        "bose_qc_ultra_headphones_init_derived.txt",
        "cambridge_a100_init_derived.txt",
        "edifier_x5_pro_observed.txt",
        "elite_8_active_init_derived.txt",
        "elite_active_75t_read_derived.txt",
    ] {
        let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
        rig.drive_ms(3_000);
        let Some(offered) = page_offers(&rig) else {
            continue;
        };
        devices += 1;
        for found in rig.core().scene_places().iter().flat_map(|p| &p.found) {
            let Ok(Item::Bluetooth(setting)) = &found.now else {
                continue;
            };
            let there = offered.iter().any(|(title, s)| {
                *title == found.title
                    && s.is_none_or(|s| s == *setting || title.contains("Equalizer"))
            });
            assert!(there, "{fixture}: {found:?}\nof {offered:?}");
        }
    }
    assert!(devices > 5, "{devices}");
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let word = if theme == ThemeMode::Dark {
            "dark"
        } else {
            "light"
        };
        let mut rig = Rig::new(NEVER, ReplayOptions::default(), theme);
        rig.resize(1140.0, 1000.0, 1.0);
        rig.drive_ms(999);
        rig.at("14:32:00");
        let mut all = library(vec![
            part(
                Reach::Bluetooth,
                "WH-1000XM4",
                vec![ambient(), Item::Bluetooth(Setting::Dsee(true))],
            ),
            part(Reach::Input, "Razer Basilisk V3 Pro", vec![dpi(1000)]),
        ]);
        let speech = Item::Bluetooth(Setting::EqPreset(dc_api::EqPreset::Speech));
        let podcasts = Scene {
            parts: vec![part(Reach::Bluetooth, "WH-1000XM4", vec![speech])],
            ..Scene::new("Podcasts".to_owned())
        };
        all.keep(Group::Equalizers, podcasts).unwrap();
        rig.core_mut().scenes = SceneHub::with(all.clone());
        rig.go(Route::Scenes(ScenesPage::List));
        rig.snapshot(&format!("scenes_list_{word}"));
        rig.click("Office");
        rig.snapshot(&format!("scenes_one_{word}"));
        rig.click("Back to Scenes");
        rig.click("New scene");
        name(&mut rig, "Evening");
        rig.click("Studio Cans: Noise control");
        rig.snapshot(&format!("scenes_new_{word}"));
        rig.click("Back to Scenes");
        rig.core_mut()
            .scenes
            .show_import(dc_app::scenes::Import::Shown(
                Box::new(all),
                std::collections::BTreeSet::new(),
            ));
        rig.go(Route::Scenes(ScenesPage::Import));
        rig.snapshot(&format!("scenes_import_{word}"));
        rig.click("Back to Scenes");
        rig.click_and_step("Put on Office");
        rig.drive_ms(20_000);
        rig.advance_ms(100);
        rig.snapshot(&format!("scenes_part_{word}"));
        rig.go(Route::Home);
        rig.snapshot(&format!("scenes_home_{word}"));
        results.extend(rig.take_snapshot_results());
    }
}
