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

#[test]
#[should_panic(expected = "shows no spinner")]
fn settle_spinning_refuses_an_endless_repaint_when_no_write_is_pending() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    assert!(!rig.core().write_pending(rig.device().id));
    rig.repaint_forever_spinning();
}

#[test]
fn settle_spinning_accepts_an_endless_repaint_while_a_write_is_pending() {
    // The positive case of the two tests above: a mode write is waiting, its segment draws the
    // spinner, which asks for a frame after every frame, and that is not a failure.
    let mut rig = Rig::state("headphones.dark.pending");
    let id = rig.device().id;
    assert!(
        matches!(
            rig.device().listening,
            dc_core::Reading::Value {
                value: dc_core::WriteState::Pending { .. },
                ..
            }
        ) || rig.core().write_pending(id)
    );
    rig.repaint_forever_spinning();
}

#[test]
#[should_panic(expected = "shows no spinner")]
fn a_spinner_that_is_gone_is_no_excuse() {
    // A spinner was on screen before; the page that goes on without one is still refused.
    let mut rig = Rig::state("headphones.dark.pending");
    rig.repaint_forever_spinning();
    rig.at("14:28:20");
    assert!(!rig.core().write_pending(rig.device().id));
    rig.repaint_forever_spinning();
}
