//! A Sony protocol v2 device (a WH-1000XM5) through the app's pages. dc-api reads a v2 device but
//! has no v2 write path yet, so the app draws what the session read and no control it cannot get
//! the device to confirm (rule B1: a write is applied only when the device confirms it). Every
//! page says the settings are not available for this model yet.
//!
//! The session is `fixtures/sony_v2_xm5_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/xm5_init_derived.txt` (derived-upstream, sonySocketV2.js,
//! c7d169b; its values are synthetic, not observed). The notice is our rule A1 and B1 wording;
//! every other expectation is those rules, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a v2 page says in place of the settings.
const NOTICE: &str = "These settings aren't available for this model yet";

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

fn xm5() -> Rig {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule B1 and A1: with no v2 write path, no control that writes is drawn, and the page says
// why instead of drawing an empty group.
#[test]
fn a_v2_device_page_shows_no_writable_controls_and_the_notice() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"), "the device is listed");
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    for text in SETTINGS_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

// our rule A1: what the session read is shown: the battery the init exchange delivered.
#[test]
fn a_v2_device_page_still_shows_what_the_session_read() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("80%"), "the battery the session read");
}

#[test]
fn a_v2_sub_page_shows_the_notice_and_no_controls() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = xm5();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert_eq!(rig.sliders().len(), 0, "{page:?}");
        assert!(!rig.has("Equalizer"), "{page:?}");
    }
}
