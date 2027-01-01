//! The buttons of a Logitech mouse that do actions while the app runs (design/mock/mouse-buttons.js, proposed
//! 2027-01-01). The service is a fake one; nothing is tried on hardware. Texts are the mock's.

mod rig;

use dc_api::actions::{Does, Library};
use dc_api::desktop::polled::{Polled, Said};
use dc_api::input_devices::buttons::{ButtonInfo, ButtonPressed, ButtonsState};
use dc_api::input_devices::{InputField, InputSetting, InputSnapshot, Limits, Offer};
use dc_api::peripherals::Kind;
use dc_app::actions::ActionHub;
use dc_app::route::{InputSub, Route};
use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;
use rig::Rig;
use rig::inputs::*;

// The labels are those of the mock as approved on 2027-01-01 (design/mock/NOTES.md, "Mouse buttons").
const ROW: &str = "Buttons";
const ROW_SUB: &str = "What a button does while Device Center runs";

/// A Logitech mouse that is on.
fn master() -> InputSnapshot {
    let mut s = charged(device(7, "Logitech MX Master 3S", Kind::Mouse, false), 60);
    s.ids = (0x046D, 0xB034);
    let speed = Offer {
        field: InputField::PointerSpeed,
        limits: Limits::Range {
            min: 20,
            max: 195,
            step: 1,
        },
        read_only: None,
        kept: false,
    };
    s.settings = Some(settings(&[(speed, InputSetting::PointerSpeed(100))]));
    s
}

fn the_id() -> DeviceId {
    DeviceId::from_bytes([7; 16])
}

fn buttons() -> ButtonsState {
    let button = |button, name: &str, movement| ButtonInfo {
        button,
        name: name.to_owned(),
        movement,
    };
    ButtonsState {
        buttons: vec![
            button(0x52, "Middle button", false),
            button(0xC3, "Thumb button", true),
        ],
        ..ButtonsState::default()
    }
}

#[expect(clippy::unwrap_used, reason = "a test that cannot be set up must stop")]
fn opened() -> (Rig, Fake) {
    let (mut rig, fake) = page(master());
    fake.0
        .lock()
        .unwrap()
        .button_states
        .insert(the_id(), buttons());
    let mut library = Library::default();
    library
        .keep(None, "Open the office", Does::Scene("Office".to_owned()))
        .unwrap();
    rig.core_mut().actions = ActionHub::with(library);
    (rig, fake)
}

#[test]
fn only_a_logitech_mouse_has_the_row() {
    let (rig, _) = page(master());
    assert!(painted(&rig).iter().any(|t| t == ROW_SUB));
    let mut other = master();
    other.ids = (0x1532, 0x00AB);
    let (rig, _) = page(other);
    assert!(!painted(&rig).iter().any(|t| t == ROW_SUB));
    let mut keys = master();
    keys.peripheral.kind = Kind::Keyboard;
    let (rig, _) = page(keys);
    assert!(!painted(&rig).iter().any(|t| t == ROW_SUB));
}

#[test]
fn an_action_chosen_for_a_button_is_asked_of_the_mouse_and_done_when_it_is_used() {
    let (mut rig, fake) = opened();
    rig.click(ROW);
    rig.advance_ms(100);
    let texts = ["Middle button", "Thumb button", "Does what it always does"];
    shows("the buttons", &rig, &texts);
    assert_eq!(fake.0.lock().unwrap().wanted_buttons.len(), 0);

    rig.click("Thumb button");
    rig.advance_ms(100);
    shows(
        "one button",
        &rig,
        &[
            "Press",
            "Hold and move left",
            "As always",
            "No action",
            "Copy",
        ],
    );
    rig.click("Thumb button Hold and move left: Open the office");
    rig.advance_ms(100);
    let wanted = fake.0.lock().unwrap().wanted_buttons.clone();
    assert_eq!(
        wanted[&the_id()],
        std::collections::BTreeMap::from([(0xC3, true)])
    );

    // It is used: the action is done.
    fake.0.lock().unwrap().button_presses.push(ButtonPressed {
        device: the_id(),
        button: 0xC3,
        way: ButtonMove::Press,
    });
    rig.advance_ms(100);
    assert!(
        rig.core_mut().actions.done().is_none(),
        "nothing is chosen for a press"
    );
}

#[test]
fn a_button_that_cannot_be_moved_only_presses() {
    let (mut rig, _) = opened();
    rig.go(Route::Input(the_id(), InputSub::AppButton(0x52)));
    rig.advance_ms(100);
    shows("middle", &rig, &["Press", "As always"]);
    assert!(!painted(&rig).iter().any(|t| t == "Hold and move up"));
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let (mut rig, fake) = opened();
    rig.snapshot("mouse_buttons_row_on_dark");
    rig.click(ROW);
    rig.advance_ms(100);
    rig.snapshot("mouse_buttons_page_on_dark");
    rig.click("Thumb button");
    rig.advance_ms(100);
    rig.click("Thumb button Press: Open the office");
    rig.advance_ms(100);
    rig.snapshot("mouse_buttons_one_on_dark");
    // The chips wrap in a narrow window.
    rig.resize(900.0, 1800.0, 1.0);
    rig.advance_ms(100);
    rig.snapshot("mouse_buttons_one_narrow_on_dark");
    drop(fake);
}

#[test]
fn several_actions_are_chosen_in_their_order_and_nothing_takes_them_away() {
    let (mut rig, _) = opened();
    rig.go(Route::Input(the_id(), InputSub::AppButton(0x52)));
    rig.advance_ms(100);
    let first = "Middle button Press: Open the office";
    rig.click(first);
    assert_eq!(
        rig.core_mut()
            .button_choice(the_id(), 0x52, ButtonMove::Press),
        ["Open the office"]
    );
    rig.click("Middle button Press: As always");
    assert_eq!(
        rig.core_mut()
            .button_choice(the_id(), 0x52, ButtonMove::Press)
            .len(),
        0
    );
}

#[test]
fn a_held_and_moved_button_keeps_doing_its_own_job_when_pressed() {
    let (mut rig, fake) = opened();
    let back = {
        let mut state = buttons();
        state.buttons[1] = ButtonInfo {
            button: 0x53,
            name: "Back".to_owned(),
            movement: true,
        };
        state
    };
    fake.0.lock().unwrap().button_states.insert(the_id(), back);
    rig.go(Route::Input(the_id(), InputSub::AppButton(0x53)));
    rig.advance_ms(100);
    rig.click("Back Hold and move left: Copy");
    rig.advance_ms(100);
    assert!(
        !painted(&rig)
            .iter()
            .any(|t| t.starts_with("While holding and moving")),
        "Back is done by the app itself"
    );
    // The thumb button has no job of its own that the app could do: that is said.
    let (mut rig, _) = opened();
    rig.go(Route::Input(the_id(), InputSub::AppButton(0xC3)));
    rig.advance_ms(100);
    rig.click("Thumb button Hold and move left: Copy");
    rig.advance_ms(100);
    assert!(
        painted(&rig)
            .iter()
            .any(|t| t.starts_with("While holding and moving"))
    );
}

// Two people logged in at once each have their own data folder, so no lock of ours keeps them apart.
#[test]
fn no_button_is_taken_while_another_persons_session_is_in_front() {
    let (mut rig, fake) = opened();
    let (front, set) = Polled::fake(Said::Is(true));
    rig.core_mut().watch_session_with(front);
    rig.go(Route::Input(the_id(), InputSub::AppButton(0x52)));
    rig.advance_ms(100);
    rig.click("Middle button Press: Open the office");
    rig.advance_ms(100);
    assert!(!fake.0.lock().unwrap().wanted_buttons.is_empty());
    set(Said::Is(false));
    rig.advance_ms(100);
    assert!(fake.0.lock().unwrap().wanted_buttons.is_empty());
    set(Said::Is(true));
    rig.advance_ms(100);
    assert!(!fake.0.lock().unwrap().wanted_buttons.is_empty());
}
