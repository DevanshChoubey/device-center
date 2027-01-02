//! What the buttons do. The places and the four bytes of each are those of `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 3.3,
//! and `matheus-wallace/rapoo-vt7max-linux` `ab911c24`, "Button slots"; `derived-upstream`. The mouse is a VT7 MAX of which the memory
//! is made up from them.

use dc_core::Timestamp;
use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton, MouseFunction,
};

use super::super::WRITE;
use super::*;
use crate::input::Family;
use crate::input::guard::Frame;
use crate::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

/// The cable of a VT7 MAX, which has eight of the buttons.
const VT7_MAX: u16 = 0x4616;

/// Places 0 to 13 of profile 1, four bytes each.
fn mouse() -> Mouse {
    let parts = [
        (0x010C, "00"),
        (0x0600, "03 00 01 00"),
        (0x0604, "03 00 04 00"),
        (0x0608, "03 00 02 00"),
        (0x060C, "08 00 05 00"),
        (0x0610, "08 00 06 00"),
        (0x0614, "03 00 10 00"),
        (0x0618, "03 00 08 00"),
        (0x0634, "0a 00 00 00"),
    ];
    Mouse::new(VT7_MAX, &parts)
}

fn run(mouse: &mut Mouse, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
    let model = model(VT7_MAX);
    for _ in 0..1000 {
        let Some(next) = dialog.next() else {
            return dialog.outcome();
        };
        if let Some(said) = mouse.exchange(model, &next) {
            dialog.answer(&said);
        }
    }
    panic!("it never ends");
}

fn read_keys(mouse: &mut Mouse) -> KeyReading {
    let ids = (0x24AE, VT7_MAX);
    let dialog = keys::read(model(VT7_MAX), 0, ids).unwrap();
    let KeyOutcome::Read(reading) = run(mouse, dialog) else {
        panic!("not read");
    };
    reading
}

fn change(mouse: &mut Mouse, backup: &mut KeyBackup, place: u16, to: KeyChange) -> KeyOutcome {
    // Far enough apart for the memory to rest.
    let mut now = Timestamp::from_millis(0);
    while backup.must_rest(now) {
        now = Timestamp::from_millis(now.as_millis() + 2_000);
    }
    let dialog = keys::change(model(VT7_MAX), 0, backup, KeyPosition(place), to, now).unwrap();
    run(mouse, dialog)
}

#[test]
fn the_buttons_of_the_makers_list_are_shown_and_the_main_ones_are_fixed() {
    let mut mouse = mouse();
    let reading = read_keys(&mut mouse);
    let shown: Vec<_> = reading
        .offers
        .iter()
        .map(|o| (o.position.0, o.read_only.is_some()))
        .collect();
    assert_eq!(
        shown,
        [
            (0, true),
            (2, true),
            (1, false),
            (6, false),
            (5, false),
            (3, false),
            (4, false),
            (13, false)
        ]
    );
    assert_eq!(mouse.changes, []);
    // Somebody changed a button on a VT7 MAX.
    assert!(!reading.not_tried);
}

#[test]
fn one_button_is_changed_and_read_back() {
    let mut mouse = mouse();
    let mut backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    let to = KeyChange::Key(KeyStroke::new(0, 0x04).unwrap());
    let KeyOutcome::Confirmed(after) = change(&mut mouse, &mut backup, 5, to) else {
        panic!("not confirmed");
    };
    assert_eq!(
        after.map.action(KeyPosition(5)),
        Some(KeyAction::Key(KeyStroke::new(0, 4).unwrap()))
    );
    assert_eq!(mouse.changes, [(0x0614, bytes("00 00 04 00"))]);
}

#[test]
fn a_change_that_was_not_taken_is_said_and_putting_back_writes_the_copy() {
    let mut mouse = mouse();
    let mut backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    mouse.fault = Fault::Forgetful;
    let outcome = change(&mut mouse, &mut backup, 6, KeyChange::Off);
    assert!(matches!(outcome, KeyOutcome::Differs(..)), "{outcome:?}");
    mouse.fault = Fault::None;
    assert!(matches!(
        change(&mut mouse, &mut backup, 6, KeyChange::Off),
        KeyOutcome::Confirmed(_)
    ));
    mouse.changes.clear();
    let now = Timestamp::from_millis(100_000);
    let dialog = keys::restore(model(VT7_MAX), 0, &mut backup, now).unwrap();
    assert!(matches!(run(&mut mouse, dialog), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.changes, [(0x0618, bytes("03 00 08 00"))]);
}

#[test]
fn the_left_and_the_right_button_cannot_be_asked_for() {
    let mut mouse = mouse();
    let backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    for place in [0, 2] {
        let now = Timestamp::from_millis(0);
        let to = KeyChange::Mouse(MouseButton::Middle);
        let refused = keys::change(
            model(VT7_MAX),
            0,
            &mut backup.clone(),
            KeyPosition(place),
            to,
            now,
        );
        assert!(matches!(refused, Err(NotChanged::ReadOnly(_))), "{place}");
    }
}

#[test]
fn media_keys_and_the_wheel_are_not_written() {
    let mut mouse = mouse();
    let backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    for to in [
        KeyChange::Media(MediaKey::Mute),
        KeyChange::Mouse(MouseButton::WheelUp),
        KeyChange::Function(MouseFunction::ScrollLeft),
    ] {
        let now = Timestamp::from_millis(0);
        let refused = keys::change(
            model(VT7_MAX),
            0,
            &mut backup.clone(),
            KeyPosition(5),
            to,
            now,
        );
        assert!(matches!(refused, Err(NotChanged::NotPossible)), "{to:?}");
    }
    // A place that holds a macro is never written.
    let report = super::super::report::report(
        crate::input::rapoo::models::Line::Nordic,
        crate::input::Plug::Receiver,
        WRITE | 0x14,
        0,
        &[5, 0, 1, 0],
    );
    assert!(Frame::new(Family::Rapoo, report).is_err());
}

#[test]
fn every_mouse_with_buttons_has_a_source() {
    let all = super::super::buttons::listed();
    assert_eq!(all.len(), 61);
    assert!(all.iter().all(|(_, fine)| *fine));
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // Another program gave the right click to the forward button only.
    let mut mouse = mouse();
    for (place, text) in [(0x0608, "03 00 04 00"), (0x0614, "03 00 02 00")] {
        mouse.memory.extend((place..).zip(bytes(text)));
    }
    let mut backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 5, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = read_keys(&mut mouse());
    crate::input::clicks::tests::clicks_at_every_cut(&reading, [0, 2, 1, 5, 6], |block, _| block);
}

/// The mice with Realtek's chip (their cables begin with 44): no source says whether their buttons are kept per profile, and which
/// profile is in use is not asked, so a change could land in another one. `SR-G-ai/rapoo-control`, `docs/PROTOCOL.md`, has a question
/// for the profile (`B7`) and gives the memory without one.
#[test]
fn the_buttons_of_the_realtek_mice_are_not_read() {
    let realtek = crate::input::models().filter(|m| (0x4400..0x4500).contains(&m.product));
    let mut count = 0;
    for model in realtek {
        let ids = (model.vendor, model.product);
        assert!(keys::read(model, 0, ids).is_none(), "{}", model.name);
        count += 1;
    }
    assert_eq!(count, 15);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = read_keys(&mut mouse());
    let refused = crate::input::clicks::refused::of(model(VT7_MAX), &reading, 5);
    assert_eq!(
        refused,
        [
            "Mouse(WheelUp)",
            "Mouse(WheelDown)",
            "Media(VolumeUp)",
            "Media(VolumeDown)",
            "Media(Mute)",
            "Media(PlayPause)",
            "Media(Next)",
            "Media(Previous)",
            "Media(Stop)",
            "modifiers alone"
        ]
    );
}

#[test]
fn a_right_click_on_a_dpi_button_does_not_count() {
    let mut mouse = mouse();
    for (place, text) in [
        (0x0608, "03 00 04 00"),
        (0x0614, "03 00 02 00"),
        (0x060C, "03 00 02 00"),
    ] {
        mouse.memory.extend((place..).zip(bytes(text)));
    }
    let mut backup = keys::back_up(&read_keys(&mut mouse)).unwrap();
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 5, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, []);
}
