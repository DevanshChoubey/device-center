//! JBL headphones through the app's pages (gap G143): the battery, noise control and the sound
//! settings. `fixtures/jbl_live_770nc_derived.txt` is a copy of the dc-api fixture with one change after
//! it. Every expected text is the mock's (design/mock/brands/jbl.js).

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with `drawn_mode_status`, which is an `Option`"
)]
fn line(text: &str) -> Option<ModeStatus> {
    Some(ModeStatus::Line {
        text: text.to_owned(),
        failed: false,
    })
}

fn page() -> Rig {
    let mut rig = Rig::new(
        "jbl_live_770nc_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.advance_ms(3000);
    rig.show(Screen::Device);
    rig
}

#[test]
fn the_page_has_the_battery_and_every_setting() {
    let rig = page();
    for text in [
        "JBL Live 770NC",
        "90",
        "Noise control",
        "Equalizer",
        "Extreme bass",
        "Spatial sound",
        "Low-volume equalizer",
        "Every setting shows what the headphones last confirmed.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    assert!(!rig.has("Listening mode") && !rig.has("JBL controls"));
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert_eq!(rig.selected("TalkThru"), Some(false));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling \u{b7} confirmed by the device")
    );
}

#[test]
fn a_change_moves_the_strip_only_when_the_headphones_report_it() {
    let mut rig = page();
    rig.click("TalkThru");
    rig.advance_ms(100);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for JBL Live 770NC to confirm TalkThru\u{2026}")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    rig.advance_ms(1000);
    assert_eq!(
        rig.drawn_mode_status(),
        line("TalkThru \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("TalkThru"), Some(true));
}
