//! A Google Fast Pair device through the app's pages. dc-api reads it and the `dcx` CLI sets its
//! noise control, but the approved mock has no Fast Pair screens, so the app lists the device,
//! draws what the session read and no control (mock first, screen later, rule F6). The page says
//! to use the `dcx` CLI.
//!
//! The session is `fixtures/gfps_buds_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/gfps_buds_init_derived.txt` (derived-upstream, gfpsSocket.js,
//! c7d169b; its values are synthetic). The notice is the Galaxy Buds Pro's sentence; every other
//! expectation is those rules, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

/// What a CLI-only device page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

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

fn buds() -> Rig {
    let mut rig = Rig::new(
        "gfps_buds_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A1 and the mock-first rule: the mock has no Fast Pair screens, so no control is drawn
// and the page says where the settings are
#[test]
fn a_fast_pair_device_page_shows_the_notice_and_no_controls() {
    let mut rig = buds();
    rig.show(Screen::Device);
    assert!(rig.has("Trail Buds"), "the device is listed by its name");
    assert!(rig.has("Fast Pair device"), "the model label");
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    for text in SETTINGS_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

// our rule A1: a device that never reports noise control has nothing to set in `dcx` either, so the page
// does not send the user there (fixtures/gfps_headphones_init_derived.txt, the same copy rule)
#[test]
fn a_device_without_noise_control_does_not_point_at_the_cli() {
    let mut rig = Rig::new(
        "gfps_headphones_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    assert!(rig.has("Desk Cans") && rig.has("82%"));
    assert!(!rig.has(NOTICE));
    assert!(rig.has(dc_app::view::device::NO_SETTINGS_YET));
}

// our rule A1: what the session read is shown: the batteries the init exchange delivered, and the
// case whose level the device does not know is not 0%
#[test]
fn a_fast_pair_device_page_shows_what_the_session_read() {
    let mut rig = buds();
    rig.show(Screen::Device);
    assert!(rig.has("87%"), "the left battery");
    assert!(rig.has("65%"), "the right battery");
    assert!(!rig.has("0%"), "an unknown level is not 0%");
}
