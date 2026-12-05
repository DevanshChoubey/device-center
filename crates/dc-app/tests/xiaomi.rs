//! A Redmi Buds 6 Play through the app's pages: its batteries, and no control (the approved mock
//! has none for it). `fixtures/redmi_buds_6_play_init_derived.txt` is a copy of the dc-api
//! fixture; its handshake and target info are those of the official app with a real 6 Play.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn batteries_and_the_cli_notice() {
    let mut rig = Rig::new(
        "redmi_buds_6_play_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "Redmi Buds 6 Play",
        "Settings for this model aren't in the app yet; use the `dcx` CLI",
        "100",
        "70",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
