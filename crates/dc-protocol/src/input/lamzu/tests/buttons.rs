//! What the buttons do. The numbers of the buttons and the kinds are those of the makers' apps as read in `DenzoNL/lamzuctl`
//! `d16e85ae`, `PROTOCOL.md` 12.1 to 12.4, and in `ARTJ1/WLMouseHub` `3166992d`, `docs/PROTOCOL.md`, "Button ids" and "Button action
//! types"; `derived-upstream`. The mouse is made up from them.

use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton, MouseFunction,
};
use dc_core::{ReadError, Timestamp};

use super::*;
use crate::input::Family;
use crate::input::guard::Frame;
use crate::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

/// Left, right, wheel, back, forward, and the DPI button of a Thorn V2: kind, how many bytes, the bytes.
const AS_NEW: [(u8, &str); 6] = [
    (1, "01 01 01"),
    (2, "01 01 02"),
    (3, "01 01 03"),
    (4, "01 01 04"),
    (5, "01 01 05"),
    (0x14, "07 01 06"),
];
/// The receiver of 8000 Hz that a Thorn V2 of the 54H20, revision 2, comes with: the mouse that was tried.
const THORN: (u16, u16) = (0x37B0, 0x002E);

fn mouse(buttons: &[(u8, &str)]) -> Mouse {
    let mut mouse = Mouse::inca();
    mouse.paired = bytes("00 00 37 b0 00 40");
    mouse.keys = buttons.iter().map(|(b, text)| (*b, bytes(text))).collect();
    mouse
}

fn run(mouse: &mut Mouse, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
    for _ in 0..3000 {
        let Some(next) = dialog.next() else {
            return dialog.outcome();
        };
        if let Some(said) = mouse.exchange(&next) {
            dialog.answer(&said);
        }
    }
    panic!("it never ends");
}

fn read_keys(mouse: &mut Mouse, ids: (u16, u16)) -> KeyReading {
    let dialog = keys::read(model(ids.0, ids.1), 0, ids).unwrap();
    let KeyOutcome::Read(reading) = run(mouse, dialog) else {
        panic!("not read");
    };
    reading
}

fn copy(mouse: &mut Mouse) -> KeyBackup {
    keys::back_up(&read_keys(mouse, THORN)).unwrap()
}

fn change(mouse: &mut Mouse, backup: &mut KeyBackup, place: u16, to: KeyChange) -> KeyOutcome {
    let dialog = keys::change(
        model(THORN.0, THORN.1),
        0,
        backup,
        KeyPosition(place),
        to,
        Timestamp::from_millis(0),
    )
    .unwrap();
    run(mouse, dialog)
}

fn action(reading: &KeyReading, place: u16) -> KeyAction {
    reading.map.action(KeyPosition(place)).unwrap()
}

#[test]
fn every_button_of_a_thorn_v2_is_read_and_the_main_ones_are_fixed() {
    let mut mouse = mouse(&AS_NEW);
    let reading = read_keys(&mut mouse, THORN);
    assert_eq!(mouse.changes, []);
    assert_eq!(action(&reading, 1), KeyAction::Mouse(MouseButton::Left));
    assert_eq!(
        action(&reading, 0x14),
        KeyAction::Function(MouseFunction::DpiNext)
    );
    assert_eq!(reading.map.profile, 1);
    let fixed: Vec<_> = reading
        .offers
        .iter()
        .map(|o| (o.position.0, o.read_only.is_some()))
        .collect();
    assert_eq!(
        fixed,
        [
            (1, true),
            (2, true),
            (3, false),
            (4, false),
            (5, false),
            (20, false)
        ]
    );
    assert!(!reading.not_tried);
}

#[test]
fn another_mouse_has_five_and_nobody_tried_it() {
    let mut mouse = mouse(&AS_NEW);
    mouse.paired = bytes("00 00 37 b0 00 09");
    let reading = read_keys(&mut mouse, INCA);
    assert_eq!(reading.offers.len(), 5);
    assert!(reading.not_tried);
}

#[test]
fn one_button_is_changed_and_read_back() {
    let mut mouse = mouse(&AS_NEW);
    let mut backup = copy(&mut mouse);
    let to = KeyChange::Media(MediaKey::Mute);
    let KeyOutcome::Confirmed(after) = change(&mut mouse, &mut backup, 4, to) else {
        panic!("not confirmed");
    };
    assert_eq!(action(&after, 4), KeyAction::Media(MediaKey::Mute));
    // Profile 1, button 4, kind 5, two bytes, mute.
    assert_eq!(mouse.changes, [(0x0300, bytes("01 04 00 05 02 00 e2"))]);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_said() {
    let mut mouse = mouse(&AS_NEW);
    let mut backup = copy(&mut mouse);
    mouse.fault = Fault::Forgetful;
    let to = KeyChange::Key(KeyStroke::new(1, 0x06).unwrap());
    let KeyOutcome::Differs(_, wrong) = change(&mut mouse, &mut backup, 5, to) else {
        panic!("not Differs");
    };
    assert_eq!(wrong, [KeyPosition(5)]);
}

#[test]
fn putting_back_writes_what_the_copy_had() {
    let mut mouse = mouse(&AS_NEW);
    let mut backup = copy(&mut mouse);
    assert!(matches!(
        change(&mut mouse, &mut backup, 3, KeyChange::Off),
        KeyOutcome::Confirmed(_)
    ));
    mouse.changes.clear();
    let dialog = keys::restore(
        model(THORN.0, THORN.1),
        0,
        &mut backup,
        Timestamp::from_millis(0),
    )
    .unwrap();
    assert!(matches!(run(&mut mouse, dialog), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.changes, [(0x0300, bytes("01 03 00 01 01 03"))]);
}

#[test]
fn a_button_with_a_macro_is_shown_and_left() {
    let mut keys_of = AS_NEW;
    keys_of[3] = (4, "10 03 00 01 01");
    let mut mouse = mouse(&keys_of);
    let reading = read_keys(&mut mouse, THORN);
    let offer = reading.offers.iter().find(|o| o.position.0 == 4).unwrap();
    assert!(offer.read_only.is_some());
}

#[test]
fn the_left_and_the_right_button_cannot_be_asked_for() {
    let mut mouse = mouse(&AS_NEW);
    let backup = copy(&mut mouse);
    for place in [1, 2] {
        for to in [KeyChange::Mouse(MouseButton::Middle), KeyChange::Original] {
            let refused = keys::change(
                model(THORN.0, THORN.1),
                0,
                &mut backup.clone(),
                KeyPosition(place),
                to,
                Timestamp::from_millis(0),
            );
            assert!(matches!(refused, Err(NotChanged::ReadOnly(_))), "{place}");
        }
    }
    // The guard has no other way either.
    for button in [1, 2] {
        let report = super::super::report::report(0x0300, &[1, button, 0, 1, 1, 3]);
        assert!(Frame::new(Family::Lamzu, report).is_err(), "{button}");
    }
}

#[test]
fn a_mouse_that_does_not_say_its_buttons_shows_none() {
    let mut mouse = mouse(&[]);
    let dialog = keys::read(model(THORN.0, THORN.1), 0, THORN).unwrap();
    let outcome = run(&mut mouse, dialog);
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NoReply));
}

/// `ak4duy/lamzu-hub-linux` `f0755ac6`, `model.rs`: the mouse it changed every setting on says 0040. The older Thorn V2 (0021)
/// is another mouse, and neither its sixth button nor a try of it is in any source.
#[test]
fn the_older_thorn_v2_has_five_buttons_and_nobody_tried_it() {
    let mut mouse = mouse(&AS_NEW);
    mouse.paired = bytes("00 00 37 b0 00 21");
    let reading = read_keys(&mut mouse, (0x37B0, 0x0023));
    assert_eq!(reading.offers.len(), 5);
    assert!(reading.not_tried);
}

#[test]
fn the_receiver_of_the_thorn_v2_of_the_54h20_says_which_revision_it_has() {
    let mut mouse = mouse(&AS_NEW);
    let reading = read_keys(&mut mouse, (0x37B0, 0x0032));
    assert_eq!(reading.offers.len(), 6);
    assert!(!reading.not_tried);
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // Another program gave the right click to the back button only.
    let mut mouse = mouse(&AS_NEW);
    mouse.keys.insert(2, bytes("01 01 03"));
    mouse.keys.insert(4, bytes("01 01 02"));
    let mut backup = copy(&mut mouse);
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 4, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = read_keys(&mut mouse(&AS_NEW), THORN);
    crate::input::clicks::tests::clicks_at_every_cut(&reading, [1, 2, 3, 4, 5], |block, _| block);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = read_keys(&mut mouse(&AS_NEW), THORN);
    let refused = crate::input::clicks::refused::of(model(THORN.0, THORN.1), &reading, 4);
    assert_eq!(refused, ["modifiers alone"]);
}

#[test]
fn a_right_click_on_the_dpi_button_does_not_count() {
    let mut mouse = mouse(&AS_NEW);
    mouse.keys.insert(2, bytes("01 01 03"));
    mouse.keys.insert(4, bytes("01 01 02"));
    mouse.keys.insert(0x14, bytes("01 01 02"));
    let mut backup = copy(&mut mouse);
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 4, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, []);
}
