//! A Momentum 4 and an HD 450BT through the app. The Momentum 4: its settings page (design/mock/brands/sennheiser.js, scene
//! `senn-adaptive`, approved 2026-12-21 by the coordinator, under the owner's delegation; gap
//! G137). `fixtures/momentum_4_init_derived.txt` is a copy of the dc-api fixture; its frames are
//! those of a real Momentum 4.

mod rig;

use dc_api::testing::ReplayOptions;
use egui::accesskit::Role;
use rig::{Rig, Screen, ThemeMode};

fn momentum() -> Rig {
    page("momentum_4_init_derived.txt", ThemeMode::Dark)
}

fn page(fixture: &str, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), theme);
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

// `senn-hd450`: what the maker's own file has for it (docs/sennheiser-id-audit.md, "The older headphones").
#[test]
fn an_hd_450bt_has_its_battery_and_two_settings() {
    let rig = page("hd_450bt_derived.txt", ThemeMode::Dark);
    assert!(rig.has("HD 450BT") && rig.has("85"));
    assert_eq!(rig.selected("Sound mode: Equalizer"), Some(true));
    assert_eq!(rig.selected("Sidetone: 1"), Some(true));
    assert!(!rig.has("Noise control") && rig.sliders().is_empty());
    assert!(rig.has(
        "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: \
         sound mode, sidetone. A change counts only when the headphones confirm it."
    ));
}

// `senn-m3`: the maker's own file (docs/sennheiser-id-audit.md, "Packets of their own").
#[test]
fn a_momentum_3_has_what_its_file_has() {
    let rig = page("momentum_3_derived.txt", ThemeMode::Dark);
    assert!(rig.has("Momentum 3 Wireless") && rig.has("85"));
    for chosen in [
        "Noise cancelling: Outdoors",
        "Voice prompts: Voice and tones",
        "Language of the voice: English",
    ] {
        assert_eq!(rig.selected(chosen), Some(true), "{chosen}");
    }
    assert!(rig.switch_on("Smart pause"));
    assert!(rig.has("AAC") && !rig.has("Transparency") && rig.sliders().is_empty());
    assert!(rig.has(
        "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: \
         noise cancelling, smart pause, voice prompts, language of the voice. A change counts only when the headphones confirm it."
    ));
}

// `senn-pxc`: the settings of the director's sound are there and wait for that sound.
#[test]
fn a_pxc_550_ii_keeps_the_directors_settings_for_the_director() {
    let rig = page("pxc_550_ii_derived.txt", ThemeMode::Dark);
    assert!(rig.has("PXC 550-II") && rig.has("60"));
    for chosen in [
        "Noise cancelling: Adaptive",
        "Sound preset: Movie",
        "Virtual speakers: Medium",
        "Voice prompts: Tones",
        "Language of the voice: German",
    ] {
        assert_eq!(rig.selected(chosen), Some(true), "{chosen}");
    }
    assert_eq!(
        rig.sub_of("Boost").as_deref(),
        Some("Choose the sound preset Director to change this.")
    );
    assert!(rig.switch_on("Call enhancement") && !rig.switch_on("Smart pause"));
}

/// The pages against `tests/snapshots/sennheiser_<name>_<theme>.png`.
#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_the_headphones_known_by_name_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for name in ["hd_450bt", "momentum_3", "pxc_550_ii"] {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = page(&format!("{name}_derived.txt"), mode);
            rig.advance_ms(0);
            rig.snapshot(&format!("sennheiser_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
