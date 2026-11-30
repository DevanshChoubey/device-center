//! A Galaxy device through the app's pages. The approved mock draws the Galaxy device page and the
//! unported banner (design/mock/index.html:1001, :1040-1067, commit ad7aa27); the interim notices
//! of Task 3 are gone (G49). A Galaxy page shows nothing that belongs to a Sony model.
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

/// The interim notice of Task 3, no longer drawn.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";
/// The interim sentence for a model with no session, no longer drawn.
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

#[test]
fn galaxy_page_replaces_the_interim_notice() {
    // design/mock/index.html:1040-1067: the Listening mode group is the page's own. The More row
    // "About" carries the firmware in its sub line, which `Rig::has` does not match.
    let mut rig = galaxy();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"));
    assert!(rig.has("Listening mode"));
    assert!(!rig.has(NOTICE));
    assert!(!rig.has(NOT_SUPPORTED));
    for sony_only in SONY_ONLY
        .into_iter()
        .filter(|t| *t != "Listening mode")
        .chain(["Speak-to-Chat"])
    {
        assert!(!rig.has(sony_only), "{sony_only} is on the page");
    }
}

#[test]
fn sony_sub_pages_of_a_galaxy_device_open_its_page() {
    // A Sony sub page on a Galaxy device redirects to the device page; About keeps its capsule.
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = galaxy();
        rig.show(Screen::Sub(page));
        assert!(rig.has("Listening mode"), "{page:?}");
        assert!(!rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
    }
    let mut rig = galaxy();
    rig.show(Screen::Sub(SubPage::About));
    assert!(rig.has("Page title: About"), "the About capsule");
    // The Galaxy About page draws a Firmware row (design/mock/index.html:1042).
    for sony_only in SONY_ONLY.into_iter().filter(|t| *t != "Firmware") {
        assert!(!rig.has(sony_only), "About: {sony_only}");
    }
}

/// The unported model's name: the fixture's header (derived-upstream, deviceConfigs/GalaxyBudsLive.js,
/// c7d169b).
const UNPORTED_MODEL: &str = "Galaxy Buds Live";

#[test]
fn unported_galaxy_shows_the_mock_banner() {
    // design/mock/index.html:1001.
    let mut rig = galaxy_live();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"));
    assert!(rig.has(&format!("{UNPORTED_MODEL} support is not ported yet.")));
    assert!(!rig.has("`dcx` CLI"), "no CLI path");
    assert!(!rig.has(NOT_SUPPORTED));
    assert!(!rig.has(NOTICE));
    // The mock's About group (:1042) draws a Firmware row, so that text is the page's own here.
    for sony_only in SONY_ONLY.into_iter().filter(|t| *t != "Firmware") {
        assert!(!rig.has(sony_only), "{sony_only} is on the page");
    }
}

#[test]
fn unported_galaxy_sub_pages_open_its_page() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = galaxy_live();
        rig.show(Screen::Sub(page));
        assert!(
            rig.has(&format!("{UNPORTED_MODEL} support is not ported yet.")),
            "{page:?}"
        );
        assert!(!rig.has(NOTICE), "{page:?}");
        assert!(!rig.has(NOT_SUPPORTED), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
    }
    // About is the Galaxy About page (the mock's `gs` About group, :1042), not the device page.
    let mut rig = galaxy_live();
    rig.show(Screen::Sub(SubPage::About));
    assert!(rig.has("Page title: About"));
    assert!(rig.has("Model") && rig.has("Firmware"), "the About rows");
    assert!(!rig.has(NOTICE));
    assert!(!rig.has(NOT_SUPPORTED));
}
