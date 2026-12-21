//! A Soundcore device (a Liberty 4 NC) through the app's pages. Its settings are on its device page
//! (G131, `view::brands::soundcore`, whose unit tests have the rows of each model): a control says
//! what the session read, and what it changes is confirmed by the device first.
//!
//! The session is `fixtures/soundcore_liberty_4_nc_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/liberty_4_nc_init_derived.txt` (derived-upstream,
//! soundcoreSocket.js, c7d169b; its values are synthetic, not observed). The battery values are the ones the dc-api session tests read from the
//! same state (left 80%, right 60% and charging, case 100%); every other expectation is the rule,
//! not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What the page said before it had the settings (G101).
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn liberty() -> Rig {
    let mut rig = Rig::new(
        "soundcore_liberty_4_nc_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// design/mock/brands/soundcore.js, scene `soundcore`: the settings are on the device page, which no
// longer sends its reader to `dcx`; the pages of other brands' settings lead back to it. The values are
// those of the fixture as the dc-api session tests read them.
#[test]
fn soundcore_page_has_the_settings() {
    let mut rig = liberty();
    rig.resize(1240.0, 3600.0, 1.0);
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Earbuds"), "the device is listed");
    assert!(!rig.has(NOTICE), "the settings are here");
    for text in [
        "Noise cancelling type",
        "Soundcore Signature",
        "Single press, left",
        "Noise control cycle",
        "Touch tone",
        "Auto power off",
        "Dual connection",
    ] {
        assert!(rig.has(text), "{text} is not on the page");
    }
    assert!(!rig.drawn_switches().is_empty(), "the on/off settings");
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = liberty();
        rig.show(Screen::Sub(page));
        assert!(!rig.has(NOTICE), "{page:?}");
        assert!(rig.has("Noise cancelling type"), "{page:?}");
    }
}

// derived-doc: docs/superpowers/plans/2026-11-30-brand-soundcore.md "Owner rulings" 3: the label
// is "Soundcore", then the model (design/mock/index.html:445, brand then model).
#[test]
fn soundcore_model_label() {
    let mut rig = liberty();
    rig.show(Screen::Device);
    assert!(rig.has("Soundcore Liberty 4 NC"), "the hero's model line");
    assert!(!rig.has("Anker"), "the brand is Soundcore");
}

// our rule A1: what the session read is shown, part by part: the battery the init exchange
// delivered, each earbud and the case.
#[test]
fn soundcore_card_shows_battery_parts() {
    let mut rig = liberty();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Earbuds"), "the card");
    assert!(rig.has("80%"), "left");
    assert!(rig.has("60%"), "right");
    assert!(rig.has("100%"), "case");
}

// our rule A1: the Liberty 5 Pro is sent nothing (docs/soundcore-id-audit.md), so its page has no
// value and no control, and says it is not supported.
#[test]
fn a_model_that_is_turned_off_shows_no_value() {
    let mut rig = Rig::new(
        "soundcore_liberty_5_pro_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    assert!(rig.has("Soundcore Liberty 5 Pro"), "the hero's model line");
    assert!(rig.has(dc_app::view::device::NOT_SUPPORTED_YET));
    assert!(!rig.has(NOTICE), "the CLI cannot change it either");
    let painted = rig.painted_texts();
    assert!(painted.iter().all(|(text, ..)| !text.contains('%')));
    assert!(rig.drawn_switches().is_empty(), "no switch");
}
