//! The rig's idea of "settled" (rule D9): a page that asks for a frame after every frame is a bug
//! unless a spinner is on screen, and the rig must say so instead of drawing what it has.

mod rig;

use rig::{Rig, Screen, ThemeMode};

use dc_api::testing::ReplayOptions;

#[test]
#[should_panic(expected = "never settled")]
fn an_endless_repaint_without_a_spinner_fails_to_settle() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.repaint_forever();
}
