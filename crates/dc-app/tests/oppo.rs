//! OPPO-family devices through the app's pages.
//!
//! A Realme Buds Air 7: dc-api reads, writes and confirms its settings and the `dcx` CLI shows the
//! confirmation, but the approved page draws only a model each of whose settings it has a row for,
//! so the app lists it with what the session read and no control, and the device page says to use
//! the `dcx` CLI. Its session is `fixtures/oppo_air7_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/oppo_air7_init_derived.txt` (derived-upstream, opoBudsSocket.js,
//! c7d169b; levels 72, 65 and 40 are synthetic inputs named in its header). The notice is the
//! Galaxy Buds Pro's sentence.
//!
//! A `OnePlus` Nord Buds 4: the settings page of the approved mock (design/mock/index.html
//! `pageOppo`, approved by the owner on 2026-12-16 as drawn in a8fd67f; gap G105). Its sessions
//! are `fixtures/oppo_nord4_*_derived.txt`, laid out by hand from the Nord Buds 4 script of
//! `crates/dc-api/src/session/oppo/tests/nord.rs` (derived-upstream, `spizganed/QuickBuds`
//! 3f8e25c; the values are the mock's Trail Buds, synthetic). Every expected text is the mock's;
//! every other expectation is our rules A1, A5 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::labels::ModeStatus;
use dc_core::LinkState;
use rig::{Rig, Screen, ThemeMode};

/// What a CLI-only page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn air7() -> Rig {
    let mut rig = Rig::new(
        "oppo_air7_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

#[test]
fn oppo_device_listed_with_cli_notice() {
    let mut rig = air7();
    rig.show(Screen::Home);
    assert!(rig.has("Studio Cans"), "the device is listed");
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"));
    assert!(rig.has(NOTICE), "the notice");
    assert!(rig.has("Realme Buds Air 7"), "the model, with its brand");
    // the battery the session read: the init levels 72, 65 and 40, then the fixture's push at
    // 900 ms (left 71); the app draws the number and the percent sign as two texts
    let shown: Vec<String> = rig.painted_texts().into_iter().map(|t| t.0).collect();
    for (value, part) in [("71", "Left"), ("65", "Right · charging"), ("40", "Case")] {
        let at = shown.iter().position(|t| t == value);
        assert!(at.is_some(), "{value} for {part}: {shown:?}");
        assert!(shown.iter().any(|t| t == part), "{part}: {shown:?}");
    }
    // no control of a Sony or Galaxy page is drawn for it
    for text in ["Listening mode", "Equalizer", "DSEE", "Speak-to-Chat"] {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

fn nord(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig
}

fn line(text: &str) -> Option<ModeStatus> {
    Some(ModeStatus::Line {
        text: text.to_owned(),
        failed: false,
    })
}

// `oppo`: the push at 900 ms put the earbuds on noise cancelling, auto.
#[test]
fn nord_buds_4_page_has_its_settings() {
    let rig = nord("oppo_nord4_init_derived.txt");
    assert!(rig.has("Trail Buds"));
    assert!(rig.has("OnePlus Nord Buds 4"));
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    for text in [
        "Noise control",
        "Noise cancelling level",
        "Sound",
        "EQ preset",
        "Spatial audio",
        "Dynamic bass",
        "Controls",
        "In-ear detection",
        "The earbuds pause music when one comes out",
        "Dual connection",
        "Read only on this model: only the maker's data lists it, and nothing shows it working. Change it in the OnePlus app.",
        "Read only: changing it can disconnect your other device. Change it in the OnePlus app.",
        "Every setting shows what the earbuds last confirmed.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling, auto \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert_eq!(rig.selected("Transparency"), Some(false));
    assert_eq!(rig.selected("Auto"), Some(true));
    assert_eq!(rig.selected("Balanced"), Some(true));
    assert_eq!(rig.selected("Vocal"), Some(false));
    assert!(!rig.switch_on("Spatial audio"));
    assert!(rig.switch_on("In-ear detection"));
    // no control of a Sony or Galaxy page is drawn for it
    for text in ["Listening mode", "Equalizer", "DSEE", "Speak-to-Chat"] {
        assert!(!rig.has(text), "{text} is on the page");
    }
}

// `oppo-nc-wait`, then the read-back confirms Transparency and the level row goes.
#[test]
fn nord_buds_4_transparency_waits_for_the_earbuds() {
    let mut rig = nord("oppo_nord4_transparency_derived.txt");
    let id = rig.device().id;
    rig.click("Transparency");
    rig.advance_ms(5);
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "the SET was not the one the fixture has"
    );
    assert!(rig.core().write_pending(id));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for Trail Buds to confirm Transparency\u{2026}")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true), "not before it confirms");
    assert!(rig.disabled("Vocal"), "one write at a time");
    rig.at("14:28:02");
    assert!(!rig.core().write_pending(id));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Transparency \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Transparency"), Some(true));
    assert!(!rig.has("Noise cancelling level"));
    assert!(!rig.disabled("Vocal"));
}
