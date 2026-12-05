//! An AirPods Pro 2 through the app's pages: its batteries, and no control (the approved mock has
//! none for it). `fixtures/airpods_pro_2_init_derived.txt` is a copy of the dc-api fixture; its
//! battery report is that of a real AirPods Pro 2.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn batteries_and_the_cli_notice() {
    let mut rig = Rig::new(
        "airpods_pro_2_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "AirPods Pro 2nd Gen",
        "Settings for this model aren't in the app yet; use the `dcx` CLI",
        "99",
        "17",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
