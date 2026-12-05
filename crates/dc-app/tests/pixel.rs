//! Pixel Buds through the app's pages. dc-api reads, writes and confirms a Pixel's settings and
//! the `dcx` CLI shows the confirmation, but the approved mock has no Pixel screens, so the app
//! draws what the session read (the battery) and no control (mock first, screen later). Every
//! page says to use the `dcx` CLI.
//!
//! The session is `fixtures/pixel_buds_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/pixel_buds_init_derived.txt` (derived-upstream,
//! googleBudsSocket.js and googleBudsProtocol.js, c7d169b; its values are synthetic, not observed:
//! left 72%, right 65%, case 40%). The notice is the Galaxy Buds Pro's sentence; every other
//! expectation is our rules A1 and the mock-first rule, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a page says in place of the settings.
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

fn pixel() -> Rig {
    let mut rig = Rig::new(
        "pixel_buds_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A1: a card shows what the session read. The fixture's last runtime push (at 1100 ms,
// googleBudsSocket.js:_processPacket runtime info, c7d169b) reports left 71% and right 65% and no
// case, so the case is "not reported", not 0% and not the 40% of the earlier push (rule A2); the
// attention list says so, and nothing is a Sony reason written for another place.
#[test]
fn a_pixel_card_shows_battery_and_link() {
    let mut rig = pixel();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert!(rig.has("Connected"), "the link");
    for text in ["71%", "65%"] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("40%"), "a part no longer reported is not shown");
    assert!(rig.has("Pocket Buds case: battery not reported"));
    assert!(!rig.has("not available on"), "no Sony reason on the card");
}

// our rule A1 and the mock-first rule: the mock has no Pixel screens, so no control is drawn, and
// the page says where the settings are instead of an empty group.
#[test]
fn a_pixel_device_page_shows_no_controls_and_the_notice() {
    let mut rig = pixel();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    for text in SETTINGS_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

#[test]
fn a_pixel_sub_page_shows_the_notice_and_no_controls() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = pixel();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert_eq!(rig.sliders().len(), 0, "{page:?}");
        assert!(!rig.has("Equalizer"), "{page:?}");
    }
}
