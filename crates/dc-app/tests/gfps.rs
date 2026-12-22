//! A Google Fast Pair device through the app's pages: its settings page (design/mock/brands/fastpair.js,
//! approved 2026-12-21 by the coordinator, under the owner's delegation; gap G140).
//!
//! The sessions are `fixtures/gfps_buds_init_derived.txt` and `gfps_headphones_init_derived.txt`, copies of
//! the ones in `crates/dc-api/tests/fixtures` (derived-upstream, gfpsSocket.js, c7d169b; their values
//! are synthetic). Every expected text is the mock's; every other expectation is our rules A1, A5 and
//! A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::brands::fastpair::{NOTHING_TO_CHANGE, SCOPE_NOTE};
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

/// What a CLI-only device page says in place of the settings; this page has them.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

/// Groups and controls of a Sony v1 page that a Fast Pair device has no reading for.
const NOT_HERE: [&str; 7] = [
    "Ambient Sound",
    "Focus on voice",
    "Controls & Gestures",
    "Equalizer",
    "DSEE",
    "Speak-to-Chat",
    "In-ear detection",
];

fn buds() -> Rig {
    let mut rig = Rig::new(
        "gfps_buds_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// the fixture's report: all four modes offered and accepted, noise cancelling on, model ID aabbcc
#[test]
fn a_fast_pair_device_page_has_its_noise_control() {
    let mut rig = buds();
    rig.show(Screen::Device);
    assert!(rig.has("Trail Buds"), "the device is listed by its name");
    assert!(rig.has("Fast Pair device"), "the model label");
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Line {
            text: "Noise cancelling \u{b7} confirmed by the device".to_owned(),
            failed: false
        })
    );
    for mode in ["Off", "Transparency", "Adaptive"] {
        assert_eq!(rig.selected(mode), Some(false), "{mode}");
    }
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(rig.has("0xAABBCC") && rig.has(SCOPE_NOTE));
    for text in NOT_HERE {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
}

// our rule A1: a device that never answers about noise control (as three of docs/gfps-id-audit.md)
// says so, has no control and is not sent to `dcx`, which has nothing to set either
#[test]
fn a_device_without_noise_control_shows_what_it_reports() {
    let mut rig = Rig::new(
        "gfps_headphones_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    // past the session's 5 s wait for the answer
    rig.at("14:28:07");
    rig.show(Screen::Device);
    assert!(rig.has("Desk Cans") && rig.has("82%"));
    assert!(!rig.has(NOTICE));
    assert_eq!(rig.subs_of("Noise control"), ["Desk Cans did not answer."]);
    assert!(!rig.has("Transparency"), "no mode strip");
    assert!(rig.has(NOTHING_TO_CHANGE));
}

// our rule A1: what the session read is shown: the batteries the init exchange delivered, and the
// case whose level the device does not know is not 0%
#[test]
fn a_fast_pair_device_page_shows_what_the_session_read() {
    let mut rig = buds();
    rig.show(Screen::Device);
    assert!(rig.has("87%"), "the left battery");
    assert!(rig.has("65%"), "the right battery");
    assert!(!rig.has("0%"), "an unknown level is not 0%");
}
