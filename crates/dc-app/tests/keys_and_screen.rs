//! "Keyboards and lights" in Settings: both off at first, only what the system says by itself, and lights that come back.
//!
//! derived-doc: the texts are the mock's (design/mock/key-notes.js, approved 2026-12-29 by the coordinator, under the owner's delegation). The
//! screen, Caps Lock and the keyboard are fakes. Not tried on a real device.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::cell::RefCell;
use std::rc::Rc;

use dc_api::WriteOutcome;
use dc_api::desktop::polled::{Polled, Said};
use dc_api::input_devices::{InputField, InputSetting, LightZone, Unstored};
use dc_app::core::dark::{Ask, Stand};
use dc_app::route::Route;
use dc_app::screens::settings as s;
use rig::inputs::{Fake, home, keyboard, painted};
use rig::{Rig, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/key-notes.js");
const ZONE: LightZone = LightZone::Keys;

type Say = Box<dyn Fn(Said<bool>)>;
/// Every time the system was asked, with what changes its answer.
type Asked = Rc<RefCell<Vec<Say>>>;

fn system(first: Said<bool>) -> (Ask, Asked) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let theirs = Rc::clone(&asked);
    let ask = Box::new(move || {
        let (polled, say) = Polled::fake(first);
        let say: Say = Box::new(say);
        theirs.borrow_mut().push(say);
        polled
    });
    (ask, asked)
}

fn say(asked: &Asked, said: Said<bool>) {
    asked.borrow().last().unwrap()(said);
}

struct Scene {
    rig: Rig,
    fake: Fake,
    screen: Asked,
    caps: Asked,
}

/// A keyboard whose brightness is known not to be stored.
fn scene(theme: ThemeMode) -> Scene {
    let mut keys = keyboard();
    let settings = keys.settings.as_mut().unwrap();
    let light = InputField::Brightness(ZONE);
    settings.unstored.push((light, Unstored::Any));
    let fake = Fake::with(vec![keys]);
    let mut rig = home(&fake, theme);
    {
        let mut state = fake.0.lock().unwrap();
        state.read_ends = Some(Ok(()));
        state.set_ends = Some(Ok(WriteOutcome::Confirmed));
        state.applies = true;
    }
    let (ask_screen, screen) = system(Said::Is(false));
    let (ask_caps, caps) = system(Said::Is(false));
    rig.core_mut()
        .watch_keys_and_screen_with(ask_screen, Some(ask_caps));
    // The group is near the end of the page.
    rig.resize(1140.0, 1500.0, 1.0);
    rig.advance_ms(100);
    Scene {
        rig,
        fake,
        screen,
        caps,
    }
}

impl Scene {
    fn lights(&mut self) -> Vec<InputSetting> {
        for _ in 0..8 {
            self.rig.advance_ms(100);
        }
        self.fake.sets()
    }
}

fn shown(rig: &Rig, text: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(text))
}

#[test]
fn every_text_is_the_mocks() {
    let sub = s::dark_sub((2, 3));
    for text in [
        s::KEYS,
        s::CAPS,
        s::CAPS_SUB,
        s::CAPS_SUB_LINUX,
        s::CAPS_NOT_SAID,
        s::CAPS_NOT_HERE,
        s::DARK,
        &sub,
        s::DARK_NOT_HERE,
        s::NOT_HERE,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
}

#[test]
fn the_system_is_asked_only_while_somebody_wants_to_know() {
    let mut scene = scene(ThemeMode::Dark);
    scene.rig.advance_ms(5_000);
    assert_eq!(scene.screen.borrow().len(), 0);
    assert_eq!(scene.caps.borrow().len(), 0);
    // Both off, and with them off the screen changes nothing.
    scene.rig.go(Route::Settings);
    let core = scene.rig.core();
    assert_eq!(core.caps_note(), Stand::Switch(false));
    assert_eq!(core.dark_lights(), Stand::Switch(false));
    say(&scene.screen, Said::Is(true));
    say(&scene.caps, Said::Is(true));
    assert_eq!(scene.lights(), []);
    assert_eq!(scene.rig.core().caps_says(), None);
}

#[test]
fn the_lights_go_off_with_the_screen_and_come_back() {
    let mut scene = scene(ThemeMode::Dark);
    scene.rig.go(Route::Settings);
    assert!(shown(&scene.rig, "1 of 1 now"));
    scene.rig.click_switch(s::DARK);
    scene.rig.go(Route::Home);
    let before = scene.lights();
    assert_eq!(before, []);
    say(&scene.screen, Said::Is(true));
    assert_eq!(scene.lights(), [InputSetting::Brightness(ZONE, 0)]);
    say(&scene.screen, Said::Is(false));
    let all = scene.lights();
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(matches!(all[1], InputSetting::Brightness(ZONE, percent) if percent > 0));
    // Turned off while the screen is off, as from another place: they come back, too.
    say(&scene.screen, Said::Is(true));
    assert_eq!(scene.lights().len(), 3);
    scene.rig.go(Route::Settings);
    scene.rig.click_switch(s::DARK);
    assert_eq!(scene.lights().len(), 4);
}

#[test]
fn a_light_that_may_be_stored_stays_on() {
    let fake = Fake::with(vec![keyboard()]);
    let mut rig = home(&fake, ThemeMode::Dark);
    let (ask, screen) = system(Said::Is(false));
    rig.core_mut().watch_keys_and_screen_with(ask, None);
    rig.resize(1140.0, 1500.0, 1.0);
    rig.go(Route::Settings);
    assert!(shown(&rig, "0 of 1 now"));
    rig.click_switch(s::DARK);
    say(&screen, Said::Is(true));
    for _ in 0..8 {
        rig.advance_ms(100);
    }
    assert_eq!(fake.sets(), []);
}

#[test]
fn the_note_comes_when_caps_lock_changes_and_goes_again() {
    let mut scene = scene(ThemeMode::Dark);
    scene.rig.go(Route::Settings);
    scene.rig.click_switch(s::CAPS);
    scene.rig.advance_ms(100);
    let says = |scene: &Scene| scene.rig.core().caps_says();
    assert_eq!(says(&scene), None, "how it is now is no news");
    say(&scene.caps, Said::Is(true));
    scene.rig.advance_ms(100);
    assert_eq!(says(&scene), Some(true));
    say(&scene.caps, Said::Is(false));
    scene.rig.advance_ms(100);
    assert_eq!(says(&scene), Some(false));
    std::thread::sleep(std::time::Duration::from_millis(1_700));
    scene.rig.advance_ms(100);
    assert_eq!(says(&scene), None);
}

#[test]
fn what_a_desktop_does_not_say_has_no_switch() {
    let mut scene = scene(ThemeMode::Dark);
    scene.rig.go(Route::Settings);
    say(&scene.screen, Said::NotHere);
    scene.rig.advance_ms(100);
    assert!(shown(&scene.rig, s::DARK_NOT_HERE) && shown(&scene.rig, s::NOT_HERE));
    assert_eq!(scene.rig.core().dark_lights(), Stand::NotHere);
    // A desktop on which the note cannot be shown is not asked for Caps Lock at all.
    let fake = Fake::with(vec![keyboard()]);
    let mut rig = home(&fake, ThemeMode::Dark);
    let (ask, _screen) = system(Said::Is(false));
    rig.core_mut().watch_keys_and_screen_with(ask, None);
    rig.go(Route::Settings);
    assert_eq!(rig.core().caps_note(), Stand::NotHere);
    assert!(!rig.core().wants_caps_note());
}

// design/mock/review/kn-*.png.
#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let mut scene = scene(theme);
        scene.rig.go(Route::Settings);
        scene.rig.click_switch(s::CAPS);
        scene.rig.click_switch(s::DARK);
        scene.rig.advance_ms(300);
        scene.rig.snapshot(&format!("keys_and_lights_on_{word}"));
        say(&scene.screen, Said::NotHere);
        say(&scene.caps, Said::NotHere);
        scene.rig.advance_ms(300);
        scene.rig.snapshot(&format!("keys_and_lights_not_{word}"));
        results.extend(scene.rig.take_snapshot_results());
        for on in [true, false] {
            let mut note = egui_kittest::Harness::builder()
                .with_size(egui::vec2(220.0, 56.0))
                .build_ui(move |ui| {
                    let mode = theme;
                    let pal = dc_app::theme::tokens::palette(
                        mode,
                        dc_app::theme::tokens::Material::Solid,
                    );
                    // A desktop behind it, which its window lets through.
                    let desk = ui.ctx().content_rect();
                    let grey = egui::Color32::from_gray(128);
                    ui.set_clip_rect(desk);
                    ui.painter().rect_filled(desk, 0.0, grey);
                    dc_app::caps_note::draw(ui, on, &pal);
                });
            dc_app::theme::fonts::install(&note.ctx);
            note.run();
            let state = if on { "on" } else { "off" };
            note.snapshot(format!("caps_note_{state}_{word}"));
            results.extend(note.take_snapshot_results());
        }
    }
}

// From the tray with no window: nothing ticks the app then.
#[test]
fn quitting_with_no_window_brings_the_lights_back() {
    let mut scene = scene(ThemeMode::Dark);
    scene.rig.go(Route::Settings);
    scene.rig.click_switch(s::DARK);
    scene.rig.go(Route::Home);
    say(&scene.screen, Said::Is(true));
    assert_eq!(scene.lights(), [InputSetting::Brightness(ZONE, 0)]);
    let (_waker, wakes) = dc_app::run_loop::Waker::new();
    dc_app::run_loop::shut_down(scene.rig.core_mut(), &wakes);
    let all = scene.fake.sets();
    assert!(
        matches!(all.last(), Some(InputSetting::Brightness(ZONE, percent)) if *percent > 0),
        "{all:?}"
    );
}
