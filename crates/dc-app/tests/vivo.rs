//! A vivo TWS 4 through the app's pages: its batteries and its settings page (gap G145).
//! `fixtures/vivo_tws_4_init_derived.txt` is a copy of the dc-api fixture; its payloads are those of a
//! real vivo TWS 4. An iQOO model that has answered nothing shows no value and no control.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn a_tws_4_has_its_settings_page() {
    let mut rig = Rig::new(
        "vivo_tws_4_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "vivo TWS 4",
        "Noise control",
        "Noise cancelling level",
        "EQ preset",
        "Game mode",
        "In-ear detection",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    assert_eq!(rig.drawn_switches().len(), 2);
}

#[test]
fn an_iqoo_model_that_answered_nothing_is_named_and_has_no_control() {
    let mut rig = Rig::new(
        "iqoo_tws_2_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Light,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    assert!(rig.has("iQOO TWS 2"));
    assert!(!rig.has("This model is recognised, but not supported yet"));
    assert!(!rig.has("confirmed by the device"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
