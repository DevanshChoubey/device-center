//! Bose devices through the app's pages: the settings page of design/mock/brands/bose.js (G132,
//! approved 2026-12-21 by the coordinator, under the owner's delegation). Its rows and states are
//! checked in `view::brands::bose`; here, that the window draws them.
//!
//! The sessions are `fixtures/bose_*_init_derived.txt`, copies of the fixtures of the same name in
//! `crates/dc-api/tests/fixtures/` (derived-upstream, boseBudsSocket.js, c7d169b; their values are
//! synthetic, not observed). The battery values are the ones the dc-api session tests read from the
//! same state; every other expectation is the rule, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::device::{NO_SETTINGS_YET, NOT_IN_APP_YET};
use rig::{Rig, Screen, ThemeMode};

fn bose(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig
}

fn earbuds() -> Rig {
    bose("bose_qc_ultra_earbuds_init_derived.txt")
}

fn headphones() -> Rig {
    bose("bose_qc_ultra_headphones_init_derived.txt")
}

// provenance: derived-doc: scene `bose`, with the fixture's values (mode 1 is Aware, one English
// (UK) and one English (US) prompt language).
#[test]
fn the_ultra_earbuds_page_draws_their_settings() {
    let mut rig = earbuds();
    rig.show(Screen::Device);
    for text in [
        "Noise control",
        "Mode",
        "Aware",
        "Immersion",
        "Noise cancelling level",
        "EQ preset",
        "Treble reducer",
        "Spatial audio",
        "Sidetone",
        "Auto transparency",
        "Prompt language",
        "Connect to two devices",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(rig.sliders().len(), 3, "bass, mid and treble");
    for notice in [NOT_IN_APP_YET, NO_SETTINGS_YET] {
        assert!(!rig.has(notice), "{notice}");
    }
}

// provenance: derived-doc: scene `bose-reads-headphones`: nothing to change, so no control, and the
// reason is the footnote.
#[test]
fn a_model_with_nothing_to_change_has_no_control() {
    let mut rig = headphones();
    rig.show(Screen::Device);
    assert!(rig.has("Readings"));
    assert!(rig.has("Firmware"));
    assert!(rig.has(&format!("{NO_SETTINGS_YET}.")));
    assert!(!rig.has(NOT_IN_APP_YET));
    assert!(rig.drawn_switches().is_empty());
    assert_eq!(rig.sliders().len(), 0);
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
