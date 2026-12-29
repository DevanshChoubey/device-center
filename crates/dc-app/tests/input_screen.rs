//! The page "Picture on the screen" of an Apex keyboard (design/mock/ready.js, scenes `scr-*`).
//!
//! derived-doc: every expected text is the mock's; "PNG" in place of "PNG or JPEG", because the app reads no JPEG yet. The service is a fake one that
//! keeps what it was asked. `pictures/holiday.png` was drawn for this test. Not tested on hardware.

#![expect(
    clippy::panic,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::path::{Path, PathBuf};
use std::time::Duration;

use dc_api::ApiError;
use dc_api::input_devices::{InputScreen, InputSnapshot, InputState, ScreenStage};
use dc_api::peripherals::Kind;
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const NAME: &str = "SteelSeries Apex Pro Gen 3";
const NOTHING_STORED: &str = "Nothing is stored: the picture that is stored in the keyboard stays there, and as far as we know yours is gone after \
                              unplugging. Your file stays on this computer, and Device Center does not keep a copy. The screen is also given back when \
                              Device Center is closed.";

fn holiday() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/holiday.png")
}

fn apex(stage: ScreenStage) -> InputSnapshot {
    let mut s = device(1, NAME, Kind::Keyboard, true);
    s.peripheral.batteries.clear();
    s.settings = None;
    s.screen = Some(InputScreen {
        stage,
        confirms: true,
        shown_by_others: true,
        given_back_by_others: true,
    });
    s
}

fn sent() -> ScreenStage {
    ScreenStage::Sent {
        at: at("14:32"),
        until: at("14:42"),
    }
}

fn open_in(s: InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let id = s.peripheral.id;
    let fake = Fake::with(vec![s]);
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1000.0, 1.0);
    rig.go(Route::Input(id, InputSub::Screen));
    rig.advance_ms(100);
    (rig, fake)
}

fn open(s: InputSnapshot) -> (Rig, Fake) {
    open_in(s, ThemeMode::Dark)
}

/// Drops a file on the page, and waits until it was read.
fn choose(rig: &mut Rig, path: &Path) {
    let before = painted(rig);
    rig.drop_file(path);
    for _ in 0..200 {
        rig.advance_ms(20);
        if painted(rig) != before {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the file was never read");
}

fn says(rig: &Rig, part: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(part))
}

#[test]
fn a_row_on_the_page_of_the_keyboard_leads_to_it() {
    let mut with_keys = fun60();
    with_keys.screen = apex(ScreenStage::Own).screen;
    let id = with_keys.peripheral.id;
    let (mut rig, _) = page(with_keys);
    shows(
        "scr-row",
        &rig,
        &[
            "Screen",
            "Picture on the screen",
            "Shows one of your pictures for a while. Nothing is stored",
        ],
    );
    rig.click("Picture on the screen");
    assert_eq!(rig.route(), Route::Input(id, InputSub::Screen));
    // One without a screen has none.
    let (rig, _) = page(fun60());
    hides("none", &rig, &["Screen", "Picture on the screen"]);
}

#[test]
fn nothing_can_be_shown_before_a_picture_is_chosen() {
    let (rig, fake) = open(apex(ScreenStage::Own));
    shows(
        "scr-start",
        &rig,
        &[
            "Picture on the screen",
            "Shows a picture of yours on the small screen of the keyboard for a while.",
            "No picture chosen",
            "Choose a picture",
            "PNG. It is made to fit: black and white, 128 by 40 dots",
            "The keyboard's own screen comes back after",
            "A picture that stays for hours can leave a mark on such a screen",
        ],
    );
    assert!(rig.disabled("Show it"));
    assert!(rig.disabled("The keyboard's own screen comes back after: 1 hour"));
    hides("scr-start", &rig, &["Swap light and dark"]);
    let foot = format!("{NOTHING_STORED} Others have done this on this model; we have not.");
    shows("scr-start", &rig, &[&foot]);
    assert_eq!(fake.0.lock().unwrap().screens, []);
}

#[test]
fn a_chosen_picture_is_sent_once_for_the_chosen_time() {
    let (mut rig, fake) = open(apex(ScreenStage::Own));
    choose(&mut rig, &holiday());
    shows(
        "scr-ready",
        &rig,
        &[
            "holiday.png",
            "Made to fit: black and white, 128 by 40 dots",
            "Swap light and dark",
        ],
    );
    rig.click_switch("Swap light and dark");
    assert_eq!(
        fake.0.lock().unwrap().screens,
        [],
        "nothing is sent by choosing"
    );
    rig.click("The keyboard's own screen comes back after: 1 minute");
    rig.click("Show it");
    rig.advance_ms(50);
    assert_eq!(fake.0.lock().unwrap().screens, [Some(1)]);
    shows("scr-sending", &rig, &["Sending the picture\u{2026}"]);
    assert!(rig.disabled("Show it"));
    {
        let mut state = fake.0.lock().unwrap();
        state.screen_ends = Some(Ok(at("14:32")));
        state.list[0].screen.as_mut().unwrap().stage = sent();
    }
    rig.advance_ms(100);
    let line = "Sent at 14:32. The keyboard does not say whether it shows it. Its own screen comes back at 14:42.";
    shows("scr-sent", &rig, &[line]);
    assert!(rig.disabled("The keyboard's own screen comes back after: 1 hour"));
    rig.click("Give the screen back");
    assert_eq!(fake.0.lock().unwrap().screens, [Some(1), None]);
}

#[test]
fn a_file_that_is_no_picture_says_so_and_the_one_before_stays() {
    let (mut rig, fake) = open(apex(ScreenStage::Own));
    choose(&mut rig, &holiday());
    choose(
        &mut rig,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
    );
    assert!(
        says(&rig, "This picture could not be opened.")
            && says(&rig, "This is not a PNG. Save it as PNG first.")
    );
    shows("scr-unread", &rig, &["holiday.png"]);
    assert_eq!(fake.0.lock().unwrap().screens, []);
}

#[test]
fn the_page_says_how_it_went_back() {
    let back = |confirmed| ScreenStage::Back {
        at: at("14:42"),
        confirmed,
    };
    let not_back = ScreenStage::NotBack { again: at("14:43") };
    let failed = "SteelSeries Apex Pro Gen 3 did not confirm that it has its own screen back. Unplugging it brings it back, too.";
    for (scene, stage, text, action) in [
        (
            "scr-back",
            back(true),
            "The keyboard confirmed that it has its own screen back.",
            "Show it",
        ),
        (
            "scr-back-silent",
            back(false),
            "The screen was given back at 14:42. The keyboard does not say whether it took it.",
            "Show it",
        ),
        ("scr-back-failed", not_back, failed, "Give the screen back"),
    ] {
        let (rig, _) = open(apex(stage));
        shows(scene, &rig, &[text, action]);
    }
    let (mut rig, fake) = open(apex(not_back));
    rig.click("Try again");
    assert_eq!(fake.0.lock().unwrap().screens, [None]);
}

#[test]
fn a_picture_that_was_left_there_and_one_that_did_not_get_there_are_said() {
    let (mut rig, fake) = open(apex(ScreenStage::MayBeLeft));
    assert!(says(&rig, "A picture may still be on the screen."));
    assert!(says(&rig, "Give the screen back, or unplug the keyboard."));
    rig.click("Give the screen back");
    assert_eq!(fake.0.lock().unwrap().screens, [None]);

    let (mut rig, fake) = open(apex(ScreenStage::Own));
    choose(&mut rig, &holiday());
    fake.0.lock().unwrap().screen_ends = Some(Err(ApiError::NotConnected));
    rig.click("Show it");
    fake.0.lock().unwrap().list[0].state = InputState::Unplugged;
    rig.advance_ms(100);
    let line = "Could not be sent: the keyboard was unplugged. Its own screen is back once it is plugged in.";
    shows("scr-failed", &rig, &[line]);
    assert!(rig.disabled("Show it"));
}

#[test]
fn a_model_that_nobody_tried_says_so() {
    for (shown, back, text) in [
        (
            true,
            false,
            "Others have shown pictures on this model; we have not.",
        ),
        (
            false,
            false,
            "As far as we know, nobody has tried this on this model yet.",
        ),
    ] {
        let mut s = apex(ScreenStage::Own);
        let screen = s.screen.as_mut().unwrap();
        (screen.shown_by_others, screen.given_back_by_others) = (shown, back);
        let (rig, _) = open(s);
        shows("scr-untried", &rig, &[&format!("{NOTHING_STORED} {text}")]);
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn it_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = open_in(apex(ScreenStage::Own), mode);
        rig.snapshot(&format!("input_screen_start_{theme}"));
        choose(&mut rig, &holiday());
        rig.snapshot(&format!("input_screen_ready_{theme}"));
        results.extend(rig.take_snapshot_results());
        let (mut rig, _) = open_in(apex(sent()), mode);
        choose(&mut rig, &holiday());
        rig.snapshot(&format!("input_screen_sent_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

#[test]
fn while_another_program_shows_one_nothing_can_be_sent() {
    let (mut rig, _) = open(apex(ScreenStage::ShownByAnother));
    choose(&mut rig, &holiday());
    assert!(says(
        &rig,
        "Another program shows a picture on this screen now."
    ));
    hides("scr-another", &rig, &["Give the screen back"]);
    rig.click("Show it");
    assert!(!says(&rig, "Sending the picture"));
}
