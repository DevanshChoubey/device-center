//! Edifier earbuds through the app's pages: their batteries, and no control (the approved mock has
//! none for them). `fixtures/edifier_x5_pro_observed.txt` is a copy of the dc-api fixture, an X5
//! Pro's frames (BudsLink pull request 76, 2026-08-17).

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn batteries_and_the_cli_notice() {
    let mut rig = Rig::new(
        "edifier_x5_pro_observed.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "Edifier headphones or earbuds",
        "Settings for this model aren't in the app yet; use the `dcx` CLI",
        "100",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
