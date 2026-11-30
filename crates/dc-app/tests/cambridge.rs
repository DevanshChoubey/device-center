//! A Cambridge Audio device (a Melomania A100) through the app's pages. dc-api reads, writes and
//! confirms its settings and the `dc` CLI shows them, but the approved mock has no Cambridge
//! screens, so the app draws what the session read and no control (mock first, screen later).
//! Every page says to use the `dc` CLI.
//!
//! The session is `fixtures/cambridge_a100_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/a100_init_derived.txt` without its 3000 ms status push
//! (derived-upstream, cambridgeBudsSocket.js, c7d169b; its values are synthetic, not observed).
//! The notice is the Galaxy Buds Pro's sentence; every other expectation is those rules, not output
//! of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dc` CLI";

/// Every control and group a Sony v1 device page draws.
const SETTINGS_UI: [&str; 9] = [
    "Listening mode",
    "Noise Cancelling",
    "Ambient Sound",
    "Focus on voice",
    "Controls & Gestures",
    "Equalizer",
    "DSEE",
    "Speak-to-Chat",
    "More",
];

fn a100() -> Rig {
    let mut rig = Rig::new(
        "cambridge_a100_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:03");
    rig
}

// our rule A1 and the mock-first rule: the mock has no Cambridge screens, so no control is drawn,
// and the page says where the settings are instead of an empty group.
#[test]
fn a_cambridge_device_page_shows_no_controls_and_the_notice() {
    let mut rig = a100();
    rig.show(Screen::Device);
    assert!(rig.has("Melomania A100 Desk"), "the device is listed");
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    for text in SETTINGS_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

// our rule A1: what the session read is shown: the battery the init exchange delivered
// (derived-upstream: the fixture's battery reply, left 72, right 65, case 40).
#[test]
fn a_cambridge_device_page_shows_the_battery() {
    let mut rig = a100();
    rig.show(Screen::Device);
    for level in ["72%", "65%", "40%"] {
        assert!(rig.has(level), "{level}");
    }
}

#[test]
fn the_hero_reads_cambridge_audio_melomania_a100() {
    let mut rig = a100();
    rig.show(Screen::Device);
    assert!(rig.has("Cambridge Audio Melomania A100"));
}

#[test]
fn a_cambridge_sub_page_shows_the_notice_and_no_controls() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = a100();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert_eq!(rig.sliders().len(), 0, "{page:?}");
        assert!(!rig.has("Equalizer"), "{page:?}");
    }
}
