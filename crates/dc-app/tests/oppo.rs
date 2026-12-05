//! An OPPO-family device (a Realme Buds Air 7) through the app's pages. dc-api reads, writes and
//! confirms its settings and the `dcx` CLI shows the confirmation, but the approved mock has no
//! OPPO screens, so the app lists the device with what the session read and no control (mock
//! first, screen later). The device page says to use the `dcx` CLI.
//!
//! The session is `fixtures/oppo_air7_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/oppo_air7_init_derived.txt` (derived-upstream, opoBudsSocket.js,
//! c7d169b; levels 72, 65 and 40 are synthetic inputs named in its header). The notice is the
//! Galaxy Buds Pro's sentence; every other expectation is our rules A1 and A10, not output of the
//! app.

mod rig;

use dc_api::testing::ReplayOptions;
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
