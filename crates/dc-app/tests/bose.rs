//! Bose devices through the app's pages: the settings page of design/mock/brands/bose.js (G132,
//! approved 2026-12-21 by the coordinator, under the owner's delegation). Its rows and states are
//! checked in `view::brands::bose`; here, that the window draws them.
//!
//! The sessions are `fixtures/bose_*_init_derived.txt`. The Ultra Earbuds' and the QC Headphones
//! (2nd Gen)'s are copies of the fixtures of the same name in `crates/dc-api/tests/fixtures/`; every
//! fixture says where its bytes come from (their values are synthetic, not observed). The battery values are the ones the dc-api session tests read from the
//! same state; every other expectation is the rule, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::device::{NO_SETTINGS_YET, NOT_IN_APP_YET};
use rig::{Rig, Screen, ThemeMode};

const ULTRA_HEADPHONES: &str = "bose_qc_ultra_headphones_init_derived.txt";
const NC700: &str = "bose_nc700_init_derived.txt";

fn bose(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig
}

fn earbuds() -> Rig {
    bose("bose_qc_ultra_earbuds_init_derived.txt")
}

fn headphones() -> Rig {
    bose("bose_qc_headphones_2_init_derived.txt")
}

// provenance: derived-doc: scene `bose`, with the fixture's values (mode 1 is Aware, one English
// (UK) and one English (US) prompt language).
#[test]
fn the_ultra_earbuds_page_draws_their_settings() {
    let mut rig = earbuds();
    rig.show(Screen::Device);
    for text in [
        "Noise control",
        "Mode",
        "Aware",
        "Immersion",
        "Noise cancelling level",
        "EQ preset",
        "Treble reducer",
        "Spatial audio",
        "Sidetone",
        "Auto transparency",
        "Prompt language",
        "Connect to two devices",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(rig.sliders().len(), 3, "bass, mid and treble");
    for notice in [NOT_IN_APP_YET, NO_SETTINGS_YET] {
        assert!(!rig.has(notice), "{notice}");
    }
}

// provenance: derived-doc: scene `bose-reads-headphones` (since 2026-12-25 with earbuds, the headphones have a setting): nothing to change, so no control, and the
// reason is the footnote.
#[test]
fn a_model_with_nothing_to_change_has_no_control() {
    let mut rig = bose("bose_sport_open_init_derived.txt");
    rig.show(Screen::Device);
    assert!(rig.has("Readings"));
    assert!(rig.has("Firmware"));
    assert!(rig.has(&format!("{NO_SETTINGS_YET}.")));
    assert!(!rig.has(NOT_IN_APP_YET));
    assert_eq!(rig.drawn_switches(), []);
    assert_eq!(rig.sliders().len(), 0);
}

// Since 2026-12-25 (dc-protocol `bose::models`, 4083): the mode alone, on the approved strip.
#[test]
fn the_second_quietcomfort_headphones_have_their_mode() {
    let mut rig = headphones();
    rig.show(Screen::Device);
    for text in ["Mode", "Quiet", "Aware", "Immersion"] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has(&format!("{NO_SETTINGS_YET}.")));
    assert_eq!(rig.drawn_switches(), []);
}

// our rule A1: what the session read is shown, part by part. No part says it is charging: earbuds
// do not report that (docs/bose-id-audit.md).
#[test]
fn bose_cards_show_the_battery() {
    let mut rig = earbuds();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the card");
    for level in ["70%", "65%", "50%"] {
        assert!(rig.has(level), "{level}");
    }
    let mut rig = headphones();
    rig.show(Screen::Home);
    assert!(rig.has("60%"), "the one battery");
}

#[test]
fn bose_model_label() {
    let mut rig = earbuds();
    rig.show(Screen::Device);
    assert!(
        rig.has("Bose QuietComfort Ultra Earbuds"),
        "the hero's line"
    );
}

// provenance: derived-doc: scene `bose-ultra-headphones`, with the fixture's values. No row speaks
// of earbuds, and only the three bands are sliders: the mode sets the noise cancelling level.
#[test]
fn the_ultra_headphones_page_draws_their_settings() {
    let mut rig = bose(ULTRA_HEADPHONES);
    rig.show(Screen::Device);
    for text in [
        "Mode",
        "Immersion",
        "Noise cancelling level",
        "EQ preset",
        "Spatial audio",
        "Auto answer",
        "Auto pause",
        "Prompt language",
        "Connect to two devices",
        "Auto power off",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(rig.sliders().len(), 3, "bass, mid and treble");
    assert!(!rig.has("Left earbud"));
    assert!(!rig.has(&format!("{NO_SETTINGS_YET}.")));
}

// provenance: derived-doc: scene `bose-nc700`: the level is a slider of its own, over the bands.
#[test]
fn the_nc700_page_has_a_noise_cancelling_switch_and_level() {
    let mut rig = bose(NC700);
    rig.show(Screen::Device);
    for text in ["Noise cancelling", "Noise cancelling level", "EQ preset"] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(rig.sliders().len(), 4, "the level, bass, mid and treble");
    // The last one and the shortcut are there because the headphones answered for them (scene `bose-nc700`).
    let titles: Vec<String> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(
        titles,
        ["Noise cancelling", "Remember the noise cancelling level"]
    );
    assert_eq!(rig.selected("Shortcut: Battery level"), Some(true));
    assert_eq!(rig.selected("Shortcut: Spotify"), Some(false));
    assert!(!rig.has("Mode"));
}

/// The device pages against `tests/snapshots/bose_<name>_<theme>.png`.
#[cfg(feature = "snapshots")]
#[test]
fn device_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, fixture) in [("ultra_headphones", ULTRA_HEADPHONES), ("nc700", NC700)] {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = Rig::new(fixture, ReplayOptions::default(), mode);
            rig.at("14:28:02");
            rig.show(Screen::Device);
            rig.snapshot(&format!("bose_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// Rule A4, the coordinator's ruling of 2026-12-25: turning two devices at once off disconnects the other one, which can
// be this computer, so the person is asked first. provenance of the bytes: derived-doc, xinutec/volume f4b8631
// `docs/bose-settings.md` L62-L73 (`01 0A 02 01`, then 01 or 00).
#[test]
fn turning_two_devices_off_asks_before_anything_is_sent() {
    const SWITCH: &str = "Connect to two devices";
    const TITLE: &str = "Turn off two devices at once on Harbour Cans?";
    const OFF: [u8; 5] = [0x01, 0x0a, 0x02, 0x01, 0x00];
    let mut rig = bose(ULTRA_HEADPHONES);
    rig.show(Screen::Device);
    // The switch is below the window's edge.
    rig.scroll(1200.0);
    let before = rig.written_chunks();
    for no in ["Cancel", "Escape"] {
        rig.click(SWITCH);
        for text in [
            TITLE,
            "Device Harbour Cans",
            "Model Bose QuietComfort Ultra Headphones",
            "Part Connect to two devices",
            "Effect Disconnects the other device",
        ] {
            assert!(rig.has(text), "{text}");
        }
        if no == "Cancel" {
            rig.click("Cancel");
        } else {
            rig.press_escape();
        }
        assert!(!rig.has(TITLE), "{no}");
        rig.at("14:28:05");
        assert_eq!(rig.written_chunks(), before, "{no}");
    }
    rig.click(SWITCH);
    rig.click("Turn Off");
    assert!(!rig.has(TITLE));
    rig.at("14:28:06");
    let sent = rig.written_chunks().split_off(before.len());
    assert_eq!(sent.iter().filter(|c| **c == OFF).count(), 1, "{sent:x?}");
}
