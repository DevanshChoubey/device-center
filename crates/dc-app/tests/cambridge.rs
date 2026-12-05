//! A Melomania A100 through the app's pages: its batteries, and no control (the approved mock has
//! none for it). `fixtures/cambridge_a100_init_derived.txt` is a copy of the dc-api fixture; the
//! battery message in it is a real one (98, 100 and 78).

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn batteries_and_the_cli_notice() {
    let mut rig = Rig::new(
        "cambridge_a100_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    for text in [
        "Cambridge Audio Melomania A100",
        "Settings for this model aren't in the app yet; use the `dcx` CLI",
        "98",
        "100",
        "78",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}
