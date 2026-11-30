//! A Galaxy Buds Pro through the app's pages. The app has no screens for a Galaxy device's
//! settings yet (they wait for an approved mock), so every page of one says so, shows nothing
//! that belongs to a Sony model, and shows no value it was not given.
//!
//! The session is `fixtures/galaxy_buds_pro_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt` (derived-upstream, galaxyBudsSocket.js,
//! c7d169b). A model with no session in dc-api is `fixtures/galaxy_buds_live_listed_derived.txt`.
//! The notice for a model dc-api can read is the owner's wording (task brief, 2026-11-30); the
//! sentence for a model it cannot is our rule A1 (never claim a CLI path that does not exist).
//! Every other expectation is our rules A1 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dc` CLI";
/// A Galaxy model with no session: nothing reads it, in the app or the CLI.
const NOT_SUPPORTED: &str = "This model is recognised, but not supported yet";
/// What a Sony model's pages draw; a positive control for the checks that these are absent.
///
/// A Galaxy snapshot has every Sony field `Unsupported`, so a Sony group would draw little for it;
/// "More" (device page) and "Firmware" (the About page's row) are what a page with the gate
/// removed does draw for it, so the negated checks on them can fail.
const SONY_ONLY: [&str; 5] = [
    "Listening mode",
    "Equalizer",
    "DSEE",
    "not available on",
    "Firmware",
];

fn galaxy() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_pro_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

fn galaxy_live() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_live_listed_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// The negated checks below are only worth something if the rig can see these texts at all: a
// Sony model's page draws them.
#[test]
fn the_rig_sees_what_a_sony_page_draws() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in ["Listening mode", "Controls & Gestures"] {
        assert!(rig.has(text), "{text}");
    }
    rig.show(Screen::Sub(SubPage::Sound));
    assert!(rig.has("Equalizer"));
    assert!(
        !rig.drawn_switches().is_empty(),
        "a Sony Sound page has switches"
    );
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
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    assert!(!rig.has(NOT_SUPPORTED));
    for sony_only in SONY_ONLY.into_iter().chain([
        "Noise Cancelling",
        "Speak-to-Chat",
        "Controls & Gestures",
        "More",
    ]) {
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
        for sony_only in SONY_ONLY {
            assert!(!rig.has(sony_only), "{page:?}: {sony_only}");
        }
    }
}

// our rule A1 (I2): `dc` reads a Galaxy model only if dc-api has a session for it. A Buds Live
// has none, so the page must not send the user to the CLI.
#[test]
fn a_galaxy_model_without_a_session_does_not_point_at_the_cli() {
    let mut rig = galaxy_live();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"));
    assert!(rig.has(NOT_SUPPORTED));
    assert!(!rig.has("`dc` CLI"), "no CLI path");
    assert!(!rig.has(NOTICE));
    for sony_only in SONY_ONLY {
        assert!(!rig.has(sony_only), "{sony_only} is on the page");
    }
}

#[test]
fn a_sub_page_of_a_galaxy_model_without_a_session_says_the_same() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = galaxy_live();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOT_SUPPORTED), "{page:?}");
        assert!(!rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
    }
}
