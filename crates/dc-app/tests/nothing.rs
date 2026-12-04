//! A Nothing device (a Nothing Ear) through the app's pages. dc-api reads, writes and confirms a
//! Nothing device's settings and the `dcx` CLI shows them, but the approved mock has no Nothing
//! screens, so the app draws what the session read (battery, link) and no control (mock first,
//! screen later). The page says to use the `dcx` CLI (docs/m2-mock-gaps.md, G100).
//!
//! The session is `fixtures/nothing_ear_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/nothing_ear_init_derived.txt` (derived-upstream,
//! nothingBudsSocket.js, c7d169b; the device bytes are computed from the framing algorithm, not
//! observed). The notice is the Galaxy Buds Pro's and Sony v2's sentence; every other
//! expectation is those rules and the fixture's values (battery 72/65/40), not app output.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a Nothing page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

/// Every control and group a Sony v1 device page draws.
const SETTINGS_UI: [&str; 6] = [
    "Listening mode",
    "Noise Cancelling",
    "Focus on voice",
    "Equalizer",
    "DSEE",
    "Speak-to-Chat",
];

fn ear() -> Rig {
    let mut rig = Rig::new(
        "nothing_ear_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

#[test]
fn nothing_device_shows_battery_and_link() {
    let mut rig = ear();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    rig.show(Screen::Device);
    // The init exchange reads 72/65/40; the battery push 0.4 s later (fixture line `400 in`, 0xE001)
    // says left 71, right 65 and a case at 0, which a case never reports as a level: "not reported",
    // never 0% (rule A1).
    let texts: Vec<String> = rig.painted_texts().into_iter().map(|t| t.0).collect();
    for want in ["71", "65", "Case · not reported"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    assert!(!rig.has("0%"), "a 0% level in {texts:?}");
    assert!(rig.has("Connected"), "the link");
}

#[test]
fn nothing_device_says_settings_not_in_app() {
    let mut rig = ear();
    rig.show(Screen::Device);
    assert_eq!(rig.count(NOTICE), 1, "the notice, once");
    for text in SETTINGS_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

#[test]
fn nothing_sub_pages_show_the_notice_and_no_controls() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = ear();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert_eq!(rig.sliders().len(), 0, "{page:?}");
    }
}

#[test]
fn nothing_label_not_doubled() {
    let mut rig = ear();
    rig.show(Screen::Device);
    assert!(rig.has("Nothing Ear"), "the model label");
    assert!(!rig.has("Nothing Nothing Ear"), "doubled brand");
}
