//! What the buttons do. The numbers of the buttons and the five bytes of each action are those of `andrewandneil/glorious-model-o3-tools`
//! `518282c7`, `o3.py` 64-150 (recordings of Glorious CORE); `derived-upstream`. The mouse is made up from them.

use dc_core::Timestamp;
use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton, MouseFunction,
};

use super::*;
use crate::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

const AS_NEW: [(u8, &str); 6] = [
    (0x00, "01 00 00 00 00"),
    (0x01, "01 00 01 00 00"),
    (0x02, "01 00 02 00 00"),
    (0x08, "01 00 03 00 00"),
    (0x07, "01 00 04 00 00"),
    (0x13, "08 00 09 00 00"),
];

fn mouse() -> Mouse {
    let mut mouse = Mouse::o3();
    mouse.buttons = AS_NEW.iter().map(|(b, text)| (*b, bytes(text))).collect();
    mouse
}

fn run(mouse: &mut Mouse, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
    for _ in 0..500 {
        let Some(next) = dialog.next() else {
            return dialog.outcome();
        };
        if let Some(said) = mouse.exchange(&next) {
            dialog.answer(&said);
        }
    }
    panic!("it never ends");
}

fn read_keys(mouse: &mut Mouse, product: u16) -> KeyReading {
    let dialog = keys::read(model(product), 0, (0x3794, product)).unwrap();
    let KeyOutcome::Read(reading) = run(mouse, dialog) else {
        panic!("not read");
    };
    reading
}

fn change(mouse: &mut Mouse, backup: &mut KeyBackup, place: u16, to: KeyChange) -> KeyOutcome {
    let mut now = Timestamp::from_millis(0);
    while backup.must_rest(now) {
        now = Timestamp::from_millis(now.as_millis() + 2_000);
    }
    let dialog = keys::change(model(O3), 0, backup, KeyPosition(place), to, now).unwrap();
    run(mouse, dialog)
}

#[test]
fn the_buttons_are_read_behind_the_receiver_too() {
    let mut mouse = mouse();
    let reading = read_keys(&mut mouse, AIR);
    let shown: Vec<_> = reading
        .offers
        .iter()
        .map(|o| (o.position.0, o.read_only.is_some()))
        .collect();
    assert_eq!(
        shown,
        [
            (0, true),
            (1, true),
            (2, false),
            (8, false),
            (7, false),
            (19, false)
        ]
    );
    assert_eq!(
        reading.map.action(KeyPosition(19)),
        Some(KeyAction::Function(MouseFunction::DpiUp))
    );
    assert!(!reading.not_tried);
}

#[test]
fn a_button_gets_a_key_with_modifiers_and_is_read_back() {
    let mut mouse = mouse();
    let mut backup = keys::back_up(&read_keys(&mut mouse, O3)).unwrap();
    let to = KeyChange::Key(KeyStroke::new(1, 0x17).unwrap());
    let KeyOutcome::Confirmed(after) = change(&mut mouse, &mut backup, 8, to) else {
        panic!("not confirmed");
    };
    assert_eq!(
        after.map.action(KeyPosition(8)),
        Some(KeyAction::Key(KeyStroke::new(1, 0x17).unwrap()))
    );
    // `BB 18`, six bytes: the button and the five of the action.
    assert_eq!(mouse.changes, [bytes("bb 18 06 08 06 00 01 00 17")]);
}

#[test]
fn a_change_that_was_not_taken_is_said_and_putting_back_writes_the_copy() {
    let mut mouse = mouse();
    let mut backup = keys::back_up(&read_keys(&mut mouse, O3)).unwrap();
    mouse.fault = Fault::Forgetful;
    let to = KeyChange::Media(MediaKey::Mute);
    let outcome = change(&mut mouse, &mut backup, 7, to);
    assert!(matches!(outcome, KeyOutcome::Differs(..)), "{outcome:?}");
    mouse.fault = Fault::None;
    assert!(matches!(
        change(&mut mouse, &mut backup, 7, to),
        KeyOutcome::Confirmed(_)
    ));
    mouse.changes.clear();
    let now = Timestamp::from_millis(100_000);
    let dialog = keys::restore(model(O3), 0, &mut backup, now).unwrap();
    assert!(matches!(run(&mut mouse, dialog), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.changes, [bytes("bb 18 06 07 01 00 04 00 00")]);
}

#[test]
fn the_left_and_the_right_button_cannot_be_asked_for() {
    let mut mouse = mouse();
    let backup = keys::back_up(&read_keys(&mut mouse, O3)).unwrap();
    for place in [0, 1] {
        let to = KeyChange::Mouse(MouseButton::Middle);
        let now = Timestamp::from_millis(0);
        let refused = keys::change(
            model(O3),
            0,
            &mut backup.clone(),
            KeyPosition(place),
            to,
            now,
        );
        assert!(matches!(refused, Err(NotChanged::ReadOnly(_))), "{place}");
    }
    for button in ["00", "01", "15"] {
        let mut report = bytes(&format!("03 bb 18 06 {button} 01 00 02 00 00"));
        report.resize(64, 0);
        assert!(Frame::new(Family::Glorious, report).is_err(), "{button}");
    }
}

#[test]
fn a_d3_is_read_too_and_nobody_tried_its_buttons() {
    let mut mouse = mouse();
    mouse.says.insert(NAME, {
        let mut name = b"MOUSE_D3_WIRELESS".to_vec();
        name.resize(30, 0);
        name
    });
    let reading = read_keys(&mut mouse, D3);
    assert!(reading.not_tried);
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // Another program gave the right click to one of the side buttons only.
    let mut mouse = mouse();
    mouse.buttons.insert(0x01, bytes("01 00 02 00 00"));
    mouse.buttons.insert(0x07, bytes("01 00 01 00 00"));
    let mut backup = keys::back_up(&read_keys(&mut mouse, O3)).unwrap();
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 7, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = read_keys(&mut mouse(), O3);
    crate::input::clicks::tests::clicks_at_every_cut(&reading, [0, 1, 2, 7, 8], |block, _| block);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = read_keys(&mut mouse(), O3);
    let refused = crate::input::clicks::refused::of(model(O3), &reading, 8);
    assert_eq!(refused, ["modifiers alone"]);
}

#[test]
fn a_right_click_on_the_dpi_button_does_not_count() {
    let mut mouse = mouse();
    mouse.buttons.insert(0x01, bytes("01 00 02 00 00"));
    mouse.buttons.insert(0x07, bytes("01 00 01 00 00"));
    mouse.buttons.insert(0x13, bytes("01 00 01 00 00"));
    let mut backup = keys::back_up(&read_keys(&mut mouse, O3)).unwrap();
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 7, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, Vec::<Vec<u8>>::new());
}
