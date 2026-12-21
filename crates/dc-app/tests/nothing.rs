//! A Nothing device (a Nothing Ear) through the app's pages: its settings page (gap G133,
//! `design/mock/brands/nothing.js`, approved 2026-12-21 by the coordinator, under the owner's
//! delegation; it replaced the notice that the settings are in `dcx`, G100).
//!
//! The session is `fixtures/nothing_ear_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/nothing_ear_init_derived.txt` (derived-upstream,
//! nothingBudsSocket.js, c7d169b; the device bytes are computed from the framing algorithm, not
//! observed). The expected values are read from its bytes: battery 72/65/40, equalizer number 3,
//! enhanced bass on at 6 (twice the level), low latency 2 (off), in-ear detection and multipoint 1
//! (on), and a push of noise control 3 (low).

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

/// What a page without settings says.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

/// Controls and groups only a Sony v1 device page draws.
const SONY_UI: [&str; 5] = [
    "Listening mode",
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
fn nothing_device_has_its_settings() {
    let mut rig = ear();
    rig.show(Screen::Device);
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    for text in SONY_UI {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Line {
            text: "Noise cancelling, low \u{b7} confirmed by the device".to_owned(),
            failed: false,
        })
    );
    assert_eq!(rig.selected("Noise cancelling level: Low"), Some(true));
    // Number 3 is one of the two presets whose numbers the sources swap.
    assert!(rig.has("EQ preset: unrecognised value (0x03). No option is selected."));
    assert!(rig.disabled("EQ preset: Balanced"));
    assert!(rig.switch_on("Enhanced bass"));
    assert_eq!(rig.sliders().len(), 1, "the bass level");
    assert!(!rig.switch_on("Low latency"));
    assert!(rig.switch_on("In-ear detection"));
    assert!(rig.switch_on("Multipoint"));
    assert_eq!(
        rig.sub_of("Multipoint").as_deref(),
        Some("Turning it off disconnects the other device.")
    );
}

// The settings are all on the device page: the Sony sub pages lead back to it, and About has none.
#[test]
fn nothing_sub_pages_have_no_notice_and_about_has_no_control() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut rig = ear();
        rig.show(Screen::Sub(page));
        assert!(!rig.has(NOTICE), "{page:?}");
    }
    let mut rig = ear();
    rig.show(Screen::Sub(SubPage::About));
    assert!(rig.drawn_switches().is_empty());
    assert_eq!(rig.sliders().len(), 0);
}

#[test]
fn nothing_label_not_doubled() {
    let mut rig = ear();
    rig.show(Screen::Device);
    assert!(rig.has("Nothing Ear"), "the model label");
    assert!(!rig.has("Nothing Nothing Ear"), "doubled brand");
}
