//! A Momentum 4 through the app: its settings page (design/mock/brands/sennheiser.js, scene
//! `senn-adaptive`, approved 2026-12-21 by the coordinator, under the owner's delegation; gap
//! G137). `fixtures/momentum_4_init_derived.txt` is a copy of the dc-api fixture; its frames are
//! those of a real Momentum 4.

mod rig;

use dc_api::testing::ReplayOptions;
use egui::accesskit::Role;
use rig::{Rig, Screen, ThemeMode};

fn momentum() -> Rig {
    let mut rig = Rig::new(
        "momentum_4_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig
}

// The settings take the place of the notice that they are in `dcx`.
#[test]
fn battery_and_the_settings() {
    let rig = momentum();
    for text in [
        "Momentum 4 Wireless",
        "90",
        "Noise control",
        "Transparency level",
        "Anti-wind",
        "Sound",
        "Equalizer band 1 (lowest)",
        "Controls",
        "Auto power off",
        "Connected devices",
        "Every setting shows what the headphones last confirmed.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    assert!(!rig.has("Listening mode") && !rig.has("Speak-to-Chat"));
}

// observed: the fixture's frames (`1B05` 01, `1B01` 01 02 02 00 03 01, `1905` 01, `1901` 00,
// `0501` 01, `090D` 00, `090B` 00, `0915` 01, `1109` 01, `0701` 900 s, `1707` 00, `0902` 02, `0904` 1); the layouts are those of
// docs/sennheiser-id-audit.md, "Read".
#[test]
fn every_control_shows_what_the_headphones_said() {
    let rig = momentum();
    for (title, on) in [
        ("Noise cancelling", true),
        ("Adaptive noise cancelling", true),
        ("Transparency", true),
        ("Pause in transparency", false),
        ("Bass boost", true),
        ("On-head detection", true),
        ("Smart pause", false),
        ("Auto answer", false),
        ("Comfort call", true),
        ("Touch controls", true),
    ] {
        assert_eq!(rig.switch_on(title), on, "{title}");
    }
    assert_eq!(rig.selected("Anti-wind: Auto"), Some(true));
    assert_eq!(rig.selected("Auto power off: 15 minutes"), Some(true));
    assert_eq!(rig.selected("Voice prompts: Voice and tones"), Some(true));
    assert_eq!(rig.selected("Sound mode: Equalizer"), Some(true));
    assert_eq!(rig.sliders().len(), 6, "the level and five bands");
    // The headphones ignore the level while adaptive is on.
    assert_eq!(
        rig.sub_of("Transparency level").as_deref(),
        Some("Turn off Adaptive noise cancelling to change this.")
    );
    assert_eq!(rig.count_with_role(Role::CheckBox, "Noise mode"), 0);
}
