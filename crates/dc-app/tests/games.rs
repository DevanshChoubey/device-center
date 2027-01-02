//! Games: off until they are turned on, only what a device does not store, and the values from before go back.
//!
//! derived-doc: the texts are the mock's (design/mock/games.js, approved 2026-12-27 by the coordinator, under the owner's
//! delegation). Which games run comes from `FakeRunning`, the mouse is the fake one of `rig::inputs`.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::sync::{Arc, Mutex};

use dc_api::desktop::games::InstalledGame;
use dc_api::desktop::programs::NoList;
use dc_api::desktop::running::{FakeRunning, RunningState, Sign as Seen, Started};
use dc_api::input_devices::{Dpi, InputField, InputSetting, InputState, Unstored};
use dc_api::scenes::{Group, Item, Library, Part, Reach, Scene, Sign, Stands};
use dc_app::route::Route;
use dc_app::scenes::{SceneHub, ScenesPage};
use dc_app::screens::games as g;
use dc_app::screens::scenes as s;
use rig::inputs::{Fake, MOUSE, mouse_on, page_in};
use rig::{Rig, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/games.js");

const fn dpi(value: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: value, y: value })
}

/// "Hades" of Steam sets the resolution, "Kart" the second stored profile.
fn library(on: bool) -> Library {
    let one = |name: &str, item: InputSetting, sign: Sign| Scene {
        parts: vec![Part {
            reach: Reach::Input,
            model: Some(MOUSE.to_owned()),
            id: None,
            items: vec![Item::Input(item)],
        }],
        game: Some(sign),
        by_program: on,
        ..Scene::new(name.to_owned())
    };
    let hades = Sign::Steam {
        number: 1_145_360,
        folder: "Hades".to_owned(),
    };
    let mut library = Library::default();
    let kart = Sign::Program("supertuxkart".to_owned());
    library
        .keep(Group::Games, one("Hades", dpi(800), hades))
        .unwrap();
    library
        .keep(Group::Games, one("Kart", InputSetting::Profile(1), kart))
        .unwrap();
    library
}

/// Every watch that was started, with what it looks for.
type Watches = Arc<Mutex<Vec<(Vec<Sign>, FakeRunning)>>>;

fn with_mouse(library: Library) -> (Rig, Fake, Watches) {
    with_mouse_in(library, ThemeMode::Dark)
}

fn with_mouse_in(library: Library, theme: ThemeMode) -> (Rig, Fake, Watches) {
    let mut mouse = mouse_on(1);
    // Its resolution is known not to be stored.
    let settings = mouse.settings.as_mut().unwrap();
    settings.unstored.push((InputField::Dpi, Unstored::Any));
    let fake = Fake::with(vec![mouse]);
    let mut rig = page_in(&fake, theme);
    {
        let mut state = fake.0.lock().unwrap();
        state.read_ends = Some(Ok(()));
        state.set_ends = Some(Ok(dc_api::WriteOutcome::Confirmed));
        state.applies = true;
    }
    let watches = Watches::default();
    let started = Arc::clone(&watches);
    rig.core_mut().scenes = SceneHub::with(library);
    rig.core_mut().watch_games_with(
        Box::new(move |signs| {
            let fake = FakeRunning::default();
            let watch = fake.watch();
            started.lock().unwrap().push((signs, fake));
            watch
        }),
        Box::new(|| Started::since_now(Arc::new(|| {}))),
    );
    rig.go(Route::Scenes(ScenesPage::Games));
    (rig, fake, watches)
}

/// Whether the page has this text, alone or among others.
fn shown(rig: &Rig, text: &str) -> bool {
    rig::inputs::painted(rig).iter().any(|t| t.contains(text))
}

/// These games run in this look.
fn look(rig: &mut Rig, watches: &Watches, places: &[usize]) {
    watches.lock().unwrap().last().unwrap().1.runs(places);
    for _ in 0..6 {
        rig.advance_ms(100);
    }
}

#[test]
fn every_text_is_the_mocks() {
    for text in [
        g::HEAD,
        g::ROW_SUB,
        g::LEAD,
        g::EMPTY,
        g::ADD,
        g::RULES,
        g::LOOKS,
        g::AGAIN,
        g::SANDBOX,
        g::SANDBOX_HEAD,
        g::SWITCH,
        g::SWITCH_OFF,
        g::NOISE,
        g::CHOOSE,
        g::NO_GAMES,
        g::SEARCH,
        g::STEAM,
        g::OTHERS,
        g::LOCAL,
        g::ADDED,
        g::ADDED_SUB,
        g::NOT_LISTED,
        g::START,
        g::START_LEAD,
        g::STARTED,
        g::STARTED_NOTE,
        g::START_LOOKS,
        g::REMOVE_SUB,
        g::PUT_BACK,
        g::make::LEAD,
        g::make::NOTHING,
        g::make::NOTHING_SUB,
        g::make::PROFILE,
        s::UNTRIED,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
    for text in [g::LOOKING, g::WAITING, g::REMOVE_ASK] {
        assert!(MOCK.contains(text), "{text}");
    }
}

#[test]
fn the_system_is_not_asked_until_a_game_is_on_and_no_more_after_it_is_off() {
    let (mut rig, fake, watches) = with_mouse(library(false));
    rig.advance_ms(10_000);
    assert_eq!(watches.lock().unwrap().len(), 0);
    rig.click_first("Hades");
    assert!(shown(&rig, g::SWITCH_OFF));
    rig.click(g::SWITCH);
    rig.advance_ms(100);
    let asked: Vec<Sign> = watches.lock().unwrap()[0].0.clone();
    assert_eq!(asked.len(), 1, "only the game that is on is looked for");
    assert!(matches!(
        &asked[0],
        Sign::Steam {
            number: 1_145_360,
            ..
        }
    ));
    look(&mut rig, &watches, &[0]);
    assert_eq!(fake.sets(), [dpi(800)]);
    // Turned off while it runs: the value goes back, and nobody looks any more.
    rig.click(g::SWITCH);
    for _ in 0..6 {
        rig.advance_ms(100);
    }
    assert_eq!(fake.sets(), [dpi(800), dpi(1600)]);
    assert!(!matches!(rig.core().game_stands(), Stands::On(..)));
}

#[test]
fn a_game_changes_the_mouse_while_it_runs_and_the_page_says_so() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    look(&mut rig, &watches, &[]);
    assert_eq!(fake.sets(), []);
    look(&mut rig, &watches, &[0]);
    assert_eq!(fake.sets(), [dpi(800)]);
    assert!(shown(&rig, "Hades is running."));
    assert!(shown(&rig, "1 of 1 set. It goes back when the game ends."));
    rig.go(Route::Home);
    assert!(shown(&rig, "Hades is running"));
    rig.go(Route::Scenes(ScenesPage::Games));
    // Missing once is no end.
    look(&mut rig, &watches, &[]);
    assert_eq!(fake.sets().len(), 1);
    look(&mut rig, &watches, &[]);
    assert_eq!(fake.sets(), [dpi(800), dpi(1600)]);
    assert!(shown(&rig, "Hades has ended."));
    assert!(shown(
        &rig,
        "Everything is back as it was. Each device confirmed it."
    ));
}

/// Real programs, called as a game is, and the real watch of the system.
#[cfg(target_os = "linux")]
mod real {
    use std::process::{Child, Command};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use dc_api::desktop::running::Running;

    use super::*;

    /// The time between two looks. Long enough to start a program again before the next one.
    const EVERY: Duration = Duration::from_secs(1);
    const LONG: Duration = Duration::from_secs(30);

    struct Kart(Child);

    impl Drop for Kart {
        fn drop(&mut self) {
            self.0.kill().unwrap();
            self.0.wait().unwrap();
        }
    }

    fn until(rig: &mut Rig, what: &str, mut is: impl FnMut() -> bool) {
        let began = Instant::now();
        while !is() {
            assert!(began.elapsed() < LONG, "{what}");
            rig.advance_ms(100);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // Seen in the built app, 2026-12-27: the watch told only what changed, the games wait for a second look without the game, and
    // so nothing went back before the app was closed. Each of the two was tested with a made-up other one.
    #[test]
    fn the_values_go_back_when_a_real_program_ends_and_not_after_a_gap() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("dc-test-kart");
        std::fs::copy("/bin/sleep", &program).unwrap();
        let start = || Kart(Command::new(&program).arg("300").spawn().unwrap());
        let mut games = Library::default();
        let mut kart = library(true).games.remove(0);
        kart.game = Some(Sign::Program("dc-test-kart".to_owned()));
        games.keep(Group::Games, kart).unwrap();
        let (mut rig, fake, _) = with_mouse(Library::default());
        let told = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&told);
        rig.core_mut().watch_games_with(
            Box::new(move |signs| {
                let counts = Arc::clone(&counts);
                let changed = move || {
                    let _before = counts.fetch_add(1, Ordering::SeqCst);
                };
                let signs = signs.iter().map(Seen::from).collect();
                Running::start_quick(EVERY, signs, Arc::new(changed))
            }),
            Box::new(|| Started::since_now(Arc::new(|| {}))),
        );
        rig.core_mut().scenes = SceneHub::with(games);
        let game = start();
        until(&mut rig, "the values of the game are on", || {
            fake.sets() == [dpi(800)]
        });
        // Nothing is left to tell of the start, so that the next thing told is the gap.
        let began = Instant::now();
        until(&mut rig, "two looks", || began.elapsed() > EVERY * 2);
        // Gone for one look, as a game that starts itself anew.
        let before = told.load(Ordering::SeqCst);
        drop(game);
        until(&mut rig, "the look without it", || {
            told.load(Ordering::SeqCst) > before
        });
        let game = start();
        let began = Instant::now();
        until(&mut rig, "some looks later", || began.elapsed() > EVERY * 4);
        assert_eq!(fake.sets(), [dpi(800)], "one look without it is no end");
        drop(game);
        until(&mut rig, "the values from before are back", || {
            fake.sets() == [dpi(800), dpi(1600)]
        });
        assert!(!matches!(rig.core().game_stands(), Stands::On(..)));
    }
}

#[test]
fn a_mouse_that_is_away_is_named_on_home_and_goes_back_by_a_click() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    look(&mut rig, &watches, &[0]);
    fake.0.lock().unwrap().list[0].state = InputState::Off;
    rig.go(Route::Home);
    rig.advance_ms(5000);
    assert!(
        !shown(&rig, "1 of 1 set") && shown(&rig, "0 of 1 set."),
        "it is away"
    );
    look(&mut rig, &watches, &[]);
    look(&mut rig, &watches, &[]);
    assert_eq!(fake.sets(), [dpi(800)]);
    rig.go(Route::Home);
    let left = format!("Not put back: DPI now on {MOUSE}.");
    assert!(shown(&rig, &left));
    fake.0.lock().unwrap().list[0].state = InputState::On;
    rig.advance_ms(5000);
    assert_eq!(fake.sets(), [dpi(800)], "nothing is sent by itself");
    rig.click(g::PUT_BACK);
    for _ in 0..6 {
        rig.advance_ms(100);
    }
    assert_eq!(fake.sets(), [dpi(800), dpi(1600)]);
    assert!(!shown(&rig, &left));
}

#[test]
fn closing_the_app_puts_the_values_back_first() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    look(&mut rig, &watches, &[0]);
    let mut waited = 0;
    while rig.core_mut().begin_close() == dc_app::core::CloseStep::Wait && waited < 50 {
        rig.core_mut().tick();
        waited += 1;
    }
    assert_eq!(fake.sets(), [dpi(800), dpi(1600)]);
}

#[test]
fn a_game_is_chosen_from_the_list_and_takes_only_what_is_not_stored() {
    let (mut rig, _fake, _watches) = with_mouse(library(false));
    rig.click(g::ADD);
    let game = |name: &str, sign: Seen| InstalledGame {
        name: name.to_owned(),
        sign,
    };
    let of_steam = |number, folder: &str| Seen::Steam {
        number,
        folder: folder.to_owned(),
    };
    let all = vec![
        game("Hades", of_steam(1_145_360, "Hades")),
        game("Portal 2", of_steam(620, "Portal 2")),
        game("0 A.D.", Seen::Program("0ad".to_owned())),
    ];
    rig.core_mut().scenes.show_games(None);
    rig.advance_ms(100);
    assert!(shown(&rig, g::LOOKING));
    rig.core_mut().scenes.show_games(Some(Ok(all)));
    rig.advance_ms(100);
    assert!(shown(&rig, g::STEAM) && shown(&rig, g::OTHERS) && shown(&rig, g::ADDED));
    rig.click("Portal 2");
    rig.advance_ms(200);
    assert_eq!(rig.sub_of("Polling rate").as_deref(), Some(s::BY_HAND));
    assert!(
        !rig.has(&format!("{MOUSE}: Polling rate")),
        "it has no switch"
    );
    assert!(!shown(&rig, "DPI stages"), "the resolution is enough");
    rig.click(&format!("{MOUSE}: DPI now"));
    rig.click(g::make::SAVE);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::Game));
    let library = rig.core().scenes.library().clone();
    let new = library.get(Group::Games, "Portal 2").unwrap();
    assert_eq!(
        new.game,
        Some(Sign::Steam {
            number: 620,
            folder: "Portal 2".to_owned()
        })
    );
    assert_eq!(new.parts[0].items, [Item::Input(dpi(1600))]);
    assert!(!new.by_program, "off until it is turned on");
    rig.click(g::REMOVE_ASK);
    rig.click(g::REMOVE);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::Games));
    assert!(
        rig.core()
            .scenes
            .library()
            .get(Group::Games, "Portal 2")
            .is_none()
    );
}

// The page itself says: "Set your devices now the way you want them". Seen in the built app, 2026-12-27: after that the game had to be
// chosen again.
#[test]
fn a_new_game_waits_while_the_mouse_is_set() {
    let (mut rig, fake, _watches) = with_mouse(library(false));
    let ad = InstalledGame {
        name: "0 A.D.".to_owned(),
        sign: Seen::Program("0ad".to_owned()),
    };
    rig.click(g::ADD);
    rig.core_mut().scenes.show_games(Some(Ok(vec![ad])));
    rig.advance_ms(100);
    assert!(!shown(&rig, g::OTHERS), "others than which");
    rig.click("0 A.D.");
    rig.advance_ms(200);
    rig.click(&format!("{MOUSE}: DPI now"));
    let mouse = fake.0.lock().unwrap().list[0].peripheral.id;
    rig.go(Route::Device(mouse));
    rig.go(Route::Settings);
    rig.go(Route::Scenes(ScenesPage::Games));
    rig.click(g::ADD);
    rig.advance_ms(200);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::New));
    let draft = rig.core().scenes.draft().unwrap();
    assert_eq!((draft.name.as_str(), draft.chosen.len()), ("0 A.D.", 1));
    // Given up, it does not come back.
    rig.click("Cancel");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::Games));
    rig.go(Route::Home);
    rig.go(Route::Scenes(ScenesPage::Games));
    rig.click(g::ADD);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::PickGame));
}

#[test]
fn a_profile_of_the_mouse_is_chosen_alone() {
    let (mut rig, _fake, _watches) = with_mouse(Library::default());
    rig.core_mut().scenes.show_games(None);
    rig.click(g::ADD);
    let kart = InstalledGame {
        name: "Kart".to_owned(),
        sign: Seen::Program("kart".to_owned()),
    };
    rig.core_mut().scenes.show_games(Some(Ok(vec![kart])));
    rig.advance_ms(100);
    rig.click("Kart");
    rig.advance_ms(200);
    rig.click(&format!("{MOUSE}: DPI now"));
    rig.click(&format!("{MOUSE}: Profile in use"));
    let chosen = |rig: &Rig| rig.core().scenes.draft().unwrap().chosen.len();
    assert_eq!(chosen(&rig), 1);
    assert!(shown(&rig, g::make::PROFILE));
    rig.click(&format!("{MOUSE}: DPI now"));
    assert_eq!(chosen(&rig), 1);
}

#[test]
fn without_a_list_the_game_is_started_once() {
    let (mut rig, _fake, _watches) = with_mouse(Library::default());
    assert!(shown(&rig, g::EMPTY));
    rig.click(g::ADD);
    rig.core_mut().scenes.show_games(Some(Err(NoList::Nothing)));
    rig.advance_ms(100);
    assert!(shown(&rig, g::NO_GAMES));
    rig.click(g::START);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::StartGame));
    assert!(shown(&rig, g::WAITING) && shown(&rig, g::START_LOOKS));
    rig.click("Back to Games");
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::Games));
}

#[test]
fn what_a_game_changes_is_sent_so_that_the_mouse_does_not_store_it() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    look(&mut rig, &watches, &[0]);
    look(&mut rig, &watches, &[]);
    look(&mut rig, &watches, &[]);
    let state = fake.0.lock().unwrap();
    assert_eq!(state.sets.len(), 2, "{:?}", state.sets);
    assert_eq!(state.for_now, state.sets);
}

#[test]
fn a_game_whose_change_was_stored_all_the_same_is_switched_off() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    {
        let mut state = fake.0.lock().unwrap();
        state.applies = false;
        let reason = dc_api::input_devices::STORED_ALL_THE_SAME;
        state.set_ends = Some(Err(dc_api::ApiError::Refused { reason }));
    }
    look(&mut rig, &watches, &[0]);
    let library = rig.core().scenes.library();
    let on = |name: &str| library.get(Group::Games, name).unwrap().by_program;
    assert!(!on("Hades"));
    assert!(on("Kart"));
}

#[test]
fn a_sandbox_and_a_system_that_does_not_tell_are_said_so() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    let fake_watch = watches.lock().unwrap()[0].1.clone();
    fake_watch.state(RunningState::Failed);
    rig.advance_ms(100);
    assert!(shown(&rig, g::FAILED));
    fake_watch.state(RunningState::Sandbox);
    rig.advance_ms(100);
    assert!(shown(&rig, g::SANDBOX));
    assert!(!rig.has(g::ADD));
    rig.click_first("Hades");
    assert!(shown(&rig, g::SANDBOX));
    assert_eq!(fake.sets(), []);
}

#[test]
fn a_game_can_choose_a_profile_that_the_mouse_stores() {
    let (mut rig, _fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    look(&mut rig, &watches, &[1]);
    assert!(matches!(rig.core().game_stands(), Stands::On("Kart", run, false) if run.all_set()));
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let name = |page: &str| format!("games_{page}_{word}");
        let (mut rig, _fake, _watches) = with_mouse_in(library(false), theme);
        rig.resize(1140.0, 1000.0, 1.0);
        rig.snapshot(&name("list"));
        rig.click_first("Hades");
        rig.snapshot(&name("one"));
        rig.click(s::AGAIN);
        rig.advance_ms(300);
        rig.snapshot(&name("new"));
        results.extend(rig.take_snapshot_results());

        let (mut rig, fake, watches) = with_mouse_in(library(true), theme);
        rig.resize(1140.0, 1000.0, 1.0);
        rig.advance_ms(100);
        look(&mut rig, &watches, &[0]);
        rig.snapshot(&name("run"));
        fake.0.lock().unwrap().list[0].state = InputState::Off;
        look(&mut rig, &watches, &[]);
        look(&mut rig, &watches, &[]);
        rig.snapshot(&name("away"));
        rig.go(Route::Home);
        rig.snapshot(&name("home_away"));
        results.extend(rig.take_snapshot_results());
    }
}

// From the tray with no window: nothing ticks the app then.
#[test]
fn quitting_with_no_window_puts_the_values_back() {
    let (mut rig, fake, watches) = with_mouse(library(true));
    rig.advance_ms(100);
    look(&mut rig, &watches, &[0]);
    let (_waker, wakes) = dc_app::run_loop::Waker::new();
    dc_app::run_loop::shut_down(rig.core_mut(), &wakes);
    assert_eq!(fake.sets(), [dpi(800), dpi(1600)]);
}
