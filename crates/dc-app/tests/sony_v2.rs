//! A Sony protocol v2 device (a WH-1000XM5) through the app's pages. dc-api reads, writes and
//! confirms a v2 device's settings and the `dcx` CLI shows the confirmation, but the approved mock
//! has no v2 screens or listening-mode list, so the app draws what the session read and no
//! control (mock first, screen later). Every page says to use the `dcx` CLI.
//!
//! The session is `fixtures/sony_v2_xm5_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/xm5_init_derived.txt` (derived-upstream, sonySocketV2.js,
//! c7d169b; its values are synthetic, not observed). The notice is the Galaxy Buds Pro's sentence;
//! every other expectation is those rules, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a v2 page says in place of the settings.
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

fn xm5() -> Rig {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A1 and the mock-first rule: the mock has no v2 screens, so no control is drawn, and the
// page says where the settings are (the CLI confirms v2 writes, rule A5) instead of an empty group.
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

// our rules A1 and the wire-safety rule: the XM5 single-battery read (C1 22/08) is turned off by the
// wire guard, so the page shows no battery value, not 0%, and says why (docs/sony-id-audit.md).
#[test]
fn a_v2_device_page_says_the_battery_read_is_turned_off() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(!rig.has("80%"), "the battery was never asked for");
    assert!(!rig.has("0%"), "an unknown battery is not 0%");
    assert!(
        rig.has("turned off until it is verified on hardware: Gadgetbridge uses a different id"),
        "the reason"
    );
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
