//! Bose devices through the app's pages. dc-api reads, writes and confirms the settings of some
//! models and the `dcx` CLI shows them, but the approved mock has no Bose screens, so the app draws
//! what the session read and no control (mock first, screen later).
//!
//! The sessions are `fixtures/bose_*_init_derived.txt`, copies of the fixtures of the same name in
//! `crates/dc-api/tests/fixtures/` (derived-upstream, boseBudsSocket.js, c7d169b; their values are
//! synthetic, not observed). The battery values are the ones the dc-api session tests read from the
//! same state; every other expectation is the rule, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use dc_app::view::device::{NO_SETTINGS_YET, NOT_IN_APP_YET};
use rig::{Rig, Screen, ThemeMode};

/// Every control and group a Sony v1 device page draws.
const SETTINGS_UI: [&str; 6] = [
    "Listening mode",
    "Focus on voice",
    "Controls & Gestures",
    "DSEE",
    "Speak-to-Chat",
    "More",
];

fn bose(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig
}

fn earbuds() -> Rig {
    bose("bose_qc_ultra_earbuds_init_derived.txt")
}

fn headphones() -> Rig {
    bose("bose_qc_headphones_2_init_derived.txt")
}

// our rule A1 and the mock-first rule: the mock has no Bose screens, so no control is drawn, and
// the page says where the settings are. The QuietComfort Headphones (2nd Gen) have none in the CLI either, so their
// page does not point there.
#[test]
fn bose_pages_draw_no_control_and_say_where_the_settings_are() {
    for (make, notice, other) in [
        (earbuds as fn() -> Rig, NOT_IN_APP_YET, NO_SETTINGS_YET),
        (headphones, NO_SETTINGS_YET, NOT_IN_APP_YET),
    ] {
        let mut rig = make();
        rig.show(Screen::Device);
        assert_eq!(rig.count(notice), 1, "the notice, once");
        assert!(!rig.has(other));
        for text in SETTINGS_UI {
            assert!(!rig.has(text), "{text} is on the page");
        }
        for page in [
            SubPage::Sound,
            SubPage::Controls,
            SubPage::Battery,
            SubPage::About,
        ] {
            let mut rig = make();
            rig.show(Screen::Sub(page));
            assert!(rig.has(notice), "{page:?}");
            assert!(rig.drawn_switches().is_empty(), "{page:?}");
            assert_eq!(rig.sliders().len(), 0, "{page:?}");
        }
    }
}

// our rule A1: what the session read is shown, part by part. No part says it is charging: earbuds
// do not report that (docs/bose-id-audit.md).
#[test]
fn bose_cards_show_the_battery() {
    let mut rig = earbuds();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the card");
    for level in ["70%", "65%", "50%"] {
        assert!(rig.has(level), "{level}");
    }
    let mut rig = headphones();
    rig.show(Screen::Home);
    assert!(rig.has("60%"), "the one battery");
}

#[test]
fn bose_model_label() {
    let mut rig = earbuds();
    rig.show(Screen::Device);
    assert!(
        rig.has("Bose QuietComfort Ultra Earbuds"),
        "the hero's line"
    );
}
