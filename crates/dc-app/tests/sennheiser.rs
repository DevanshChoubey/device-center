//! A Momentum 4 through the app's pages: its battery, and no control (the approved mock has none
//! for it). `fixtures/momentum_4_init_derived.txt` is a copy of the dc-api fixture; its frames are
//! those of a real Momentum 4.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn battery_and_the_cli_notice() {
    let mut rig = Rig::new(
        "momentum_4_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "Momentum 4 Wireless",
        "Settings for this model aren't in the app yet; use the `dcx` CLI",
        "90",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
