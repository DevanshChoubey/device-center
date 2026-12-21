//! A Redmi Buds 6 Play through the app's pages: its settings page (gap G136, the mock
//! `design/mock/brands/xiaomi.js`). `fixtures/redmi_buds_6_play_init_derived.txt` is a copy of the
//! dc-api fixture; its handshake and target info are those of the official app with a real 6 Play,
//! and the settings' values are ours. `fixtures/redmi_buds_6_play_eq_derived.txt` is that file with
//! one preset change that the earbuds never answer. Every expected text is the mock's or read from that file.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

fn six_play(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig
}

#[test]
fn batteries_and_the_settings() {
    let mut rig = six_play("redmi_buds_6_play_init_derived.txt");
    rig.show(Screen::Device);
    for text in [
        "Redmi Buds 6 Play",
        "100",
        "70",
        "Sound",
        "EQ preset",
        "Low latency",
        "Left earbud",
        "Right earbud",
        "Every setting shows what the earbuds last confirmed.",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    // provenance: the fixture's reply to the settings read (EQ preset 0, low latency 0, gestures
    // `04 08 08`, `01 01 01`, `02 03 02`, `03 04 05`), named as docs/xiaomi-id-audit.md "Sent" does
    assert_eq!(rig.selected("EQ preset: Standard"), Some(true));
    assert_eq!(rig.selected("EQ preset: Bass"), Some(false));
    assert!(!rig.switch_on("Low latency"));
    for chip in [
        "Left single tap: Nothing",
        "Right single tap: Nothing",
        "Left double tap: Play or pause",
        "Left triple tap: Next track",
        "Right triple tap: Previous track",
        "Left touch and hold: Volume up",
        "Right touch and hold: Volume down",
    ] {
        assert_eq!(rig.selected(chip), Some(true), "{chip}");
    }
    // The model has no noise control, so no row and no strip.
    assert!(!rig.has("Noise control") && !rig.has("Listening mode"));
}

// Rule A5: a click sends one change and moves nothing until the earbuds confirm it.
#[test]
fn a_click_on_a_preset_sends_it_once_and_waits() {
    let mut rig = six_play("redmi_buds_6_play_eq_derived.txt");
    rig.show(Screen::Device);
    let before = rig.written_chunks().len();
    rig.click("EQ preset: Bass");
    rig.advance_ms(1_000);
    let sent = rig.written_chunks();
    // provenance: derived-doc docs/xiaomi-id-audit.md "Sent": `C4 F2` with one `len id value`
    // record (thetriu/OpenXia f2650cf docs/feature-capture-findings.md:84), Bass is `05`
    // (creeperkafasi/redmi-buds-linux e8a9b48 PROTOCOL.md:379), and request number 4 follows the
    // fixture's settings read, number 3
    assert_eq!(
        sent.get(before..),
        Some(
            &[vec![
                0xfe, 0xdc, 0xba, 0xc4, 0xf2, 0x00, 0x05, 0x04, 0x03, 0x00, 0x07, 0x05, 0xef
            ]][..]
        )
    );
    assert_eq!(rig.selected("EQ preset: Standard"), Some(true));
    assert_eq!(rig.selected("EQ preset: Bass"), Some(false));
    assert!(rig.has("Waiting for Redmi Buds 6 Play to confirm"));
    // The session gives a change 5 s (docs/xiaomi-id-audit.md "What confirms a write").
    rig.advance_ms(6_000);
    assert!(rig.has("Redmi Buds 6 Play did not confirm the change. Still Standard."));
    assert_eq!(rig.selected("EQ preset: Standard"), Some(true));
    assert_eq!(rig.written_chunks().len(), before + 1, "never sent again");
}
