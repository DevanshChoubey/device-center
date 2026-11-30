//! A Galaxy Buds Pro through the app's pages. The app has no screens for a Galaxy device's
//! settings yet (they wait for an approved mock), so every page of one says so, shows nothing
//! that belongs to a Sony model, and shows no value it was not given.
//!
//! The session is `fixtures/galaxy_buds_pro_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt` (derived-upstream, galaxyBudsSocket.js,
//! c7d169b). Expected copy is the owner's wording for the notice (task brief, 2026-11-30); the
//! other expectations are our rules A1 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use dc_app::view::device::NOT_IN_APP_YET;
use rig::{Rig, Screen, ThemeMode};

const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dc` CLI";

fn galaxy() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_pro_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

#[test]
fn the_notice_is_the_owners_sentence() {
    assert_eq!(NOT_IN_APP_YET, NOTICE);
}

// our rule A10 and A1: the model's table decides which controls exist, and a reason written for
// another place is not shown as a fact about the device.
#[test]
fn home_lists_the_device_and_says_nothing_of_a_mode() {
    let mut rig = galaxy();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert!(!rig.has("not available on"), "no Sony reason on the card");
    assert!(!rig.has("Noise Cancelling"));
    assert!(!rig.has("Ambient Sound"));
}

#[test]
fn the_device_page_says_settings_are_not_in_the_app_yet() {
    let mut rig = galaxy();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"));
    assert!(rig.has(NOTICE));
    for sony_only in [
        "Listening mode",
        "Noise Cancelling",
        "Equalizer",
        "DSEE",
        "Speak-to-Chat",
        "Controls & Gestures",
        "not available on",
    ] {
        assert!(!rig.has(sony_only), "{sony_only} is on the page");
    }
}

#[test]
fn a_sub_page_of_it_says_the_same_and_draws_no_controls() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = galaxy();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert!(!rig.has("Equalizer"), "{page:?}");
    }
}
