//! What the buttons do. The map is the one a ROG Keris II Origin answered with, `observed` in `phifogg/squire-gear` `b1062ce2`,
//! `protocol.json` 235 (firmware 01.00.10, by the Omni receiver, 2026-12-15): f0, f1, f2, e4, e5, e6, e8 and e9, each of kind 1.
//! The bytes of a change are those of G-Helper `ddece35f`, `GetSetButtonBindingPacket`, and of libratbag `f77322f9`,
//! `asus_set_button_action`.

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MouseButton, MouseFunction,
};

use super::super::buttons::{is_offered, offered_products};
use super::*;
use crate::input::Family;
use crate::input::guard::{Frame, allowed};
use crate::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};

const MAP: &str = "12 05 00 00 f0 01 f1 01 f2 01 e4 01 e5 01 e6 01 e8 01 e9 01";

/// A Keris II Origin behind the Omni receiver.
fn mouse() -> Mouse {
    let mut mouse = Mouse::new(3, &[PAIRED, PROFILE, MAP]);
    mouse.asked.clear();
    mouse
}

const RECEIVER: u16 = 0x1ACE;

fn run(mouse: &mut Mouse, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
    let mut last = Vec::new();
    for _ in 0..500 {
        let Some(next) = dialog.next() else {
            return dialog.outcome();
        };
        if let Some(frame) = &next.frame {
            last = mouse.respond(frame.bytes());
        }
        if next.read {
            dialog.answer(&std::mem::take(&mut last));
        }
    }
    panic!("it never ends");
}

fn read_keys(mouse: &mut Mouse) -> KeyReading {
    let dialog = keys::read(model(RECEIVER), 0, (0x0B05, RECEIVER)).unwrap();
    let KeyOutcome::Read(reading) = run(mouse, dialog) else {
        panic!("not read");
    };
    reading
}

fn copy(mouse: &mut Mouse) -> KeyBackup {
    keys::back_up(&read_keys(mouse)).unwrap()
}

fn change(mouse: &mut Mouse, backup: &mut KeyBackup, place: u16, to: KeyChange) -> KeyOutcome {
    let dialog = keys::change(
        model(RECEIVER),
        0,
        backup,
        KeyPosition(place),
        to,
        dc_core::Timestamp::from_millis(0),
    )
    .unwrap();
    run(mouse, dialog)
}

fn action(reading: &KeyReading, place: u16) -> KeyAction {
    reading.map.action(KeyPosition(place)).unwrap()
}

#[test]
fn the_buttons_are_read_and_the_main_ones_are_not_offered() {
    let mut mouse = mouse();
    let reading = read_keys(&mut mouse);
    assert_eq!(mouse.changes, NOTHING);
    assert_eq!(action(&reading, 0), KeyAction::Mouse(MouseButton::Left));
    assert_eq!(action(&reading, 1), KeyAction::Mouse(MouseButton::Right));
    assert_eq!(
        action(&reading, 5),
        KeyAction::Function(MouseFunction::DpiNext)
    );
    // The profile in use, as `12 00` says it at byte 10.
    assert_eq!(reading.map.profile, 0);
    let names: Vec<_> = reading.offers.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Left button",
            "Right button",
            "Wheel click",
            "Back button",
            "Forward button",
            "DPI button",
            "Wheel up",
            "Wheel down"
        ]
    );
    let fixed: Vec<_> = reading
        .offers
        .iter()
        .map(|o| o.read_only.is_some())
        .collect();
    assert_eq!(
        fixed,
        [true, true, false, false, false, false, false, false]
    );
    // Nobody is known to have changed a button on a Keris II Origin.
    assert!(reading.not_tried);
}

#[test]
fn one_button_is_changed_read_back_and_only_then_stored() {
    let mut mouse = mouse();
    let mut backup = copy(&mut mouse);
    let key = KeyChange::Key(KeyStroke::new(0, 0x04).unwrap());
    let KeyOutcome::Confirmed(after) = change(&mut mouse, &mut backup, 3, key) else {
        panic!("not confirmed");
    };
    assert_eq!(
        action(&after, 3),
        KeyAction::Key(KeyStroke::new(0, 4).unwrap())
    );
    assert_eq!(
        mouse.changes,
        [bytes("51 21 00 00 e4 01 04"), bytes("50 03")]
    );
}

#[test]
fn a_change_the_mouse_does_not_keep_is_said_and_not_stored() {
    let mut mouse = mouse();
    let mut backup = copy(&mut mouse);
    mouse.forgetful = true;
    let to = KeyChange::Mouse(MouseButton::Middle);
    let KeyOutcome::Differs(_, wrong) = change(&mut mouse, &mut backup, 4, to) else {
        panic!("not Differs");
    };
    assert_eq!(wrong, [KeyPosition(4)]);
    assert_eq!(mouse.changes, [bytes("51 21 00 00 e5 01 f2 01")]);
}

/// The buttons hold what was asked, but the mouse did not say that it stored it: it may be gone after unplugging.
#[test]
fn a_change_whose_storing_is_not_answered_is_told_as_not_stored() {
    for said in ["ff aa", ""] {
        let mut mouse = mouse();
        let mut backup = copy(&mut mouse);
        mouse.save = Some(said);
        let to = KeyChange::Mouse(MouseButton::Middle);
        let outcome = change(&mut mouse, &mut backup, 4, to);
        assert!(
            matches!(outcome, KeyOutcome::NotStored(_)),
            "{said:?}: {outcome:?}"
        );
    }
}

#[test]
fn nothing_is_stored_after_the_profile_was_switched() {
    let mut mouse = mouse();
    let mut backup = copy(&mut mouse);
    mouse.switches = Some(1);
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 4, to);
    assert!(
        matches!(outcome, KeyOutcome::NotConfirmed(_)),
        "{outcome:?}"
    );
    assert!(!mouse.changes.contains(&bytes("50 03")));
}

#[test]
fn a_helper_that_says_nothing_to_a_change_still_reads_what_is_there() {
    let mut mouse = mouse();
    let mut backup = copy(&mut mouse);
    mouse.listener = Listener::QuestionsOnly;
    let to = KeyChange::Function(MouseFunction::DpiNext);
    // Whether it was stored is then not known.
    assert!(matches!(
        change(&mut mouse, &mut backup, 2, to),
        KeyOutcome::NotStored(_)
    ));
    assert_eq!(mouse.changes.last(), Some(&bytes("50 03")));
}

#[test]
fn putting_back_writes_what_the_copy_had() {
    let mut mouse = mouse();
    let mut backup = copy(&mut mouse);
    let to = KeyChange::Mouse(MouseButton::Left);
    assert!(matches!(
        change(&mut mouse, &mut backup, 5, to),
        KeyOutcome::Confirmed(_)
    ));
    mouse.changes.clear();
    let dialog = keys::restore(
        model(RECEIVER),
        0,
        &mut backup,
        dc_core::Timestamp::from_millis(0),
    )
    .unwrap();
    let KeyOutcome::Confirmed(after) = run(&mut mouse, dialog) else {
        panic!("not confirmed");
    };
    assert_eq!(
        action(&after, 5),
        KeyAction::Function(MouseFunction::DpiNext)
    );
    assert_eq!(
        mouse.changes,
        [bytes("51 21 00 00 e6 01 e6 01"), bytes("50 03")]
    );
}

#[test]
fn the_left_and_the_right_button_cannot_be_asked_for() {
    let mut mouse = mouse();
    let backup = copy(&mut mouse);
    for place in [0, 1] {
        for to in [KeyChange::Mouse(MouseButton::Middle), KeyChange::Original] {
            let refused = keys::change(
                model(RECEIVER),
                0,
                &mut backup.clone(),
                KeyPosition(place),
                to,
                dc_core::Timestamp::from_millis(0),
            );
            assert!(matches!(refused, Err(NotChanged::ReadOnly(_))), "{place}");
        }
    }
    for source in ["f0", "f1"] {
        let mut report = bytes(&format!("03 51 21 00 00 {source} 01 f2 01"));
        report.resize(64, 0);
        assert!(
            Frame::new(Family::Asus, report.clone()).is_err(),
            "{source}"
        );
        assert!(!allowed(Family::Asus, &report), "{source}");
    }
}

#[test]
fn what_no_source_has_for_every_mouse_is_not_possible() {
    let mut mouse = mouse();
    let backup = copy(&mut mouse);
    // Media keys, Off, a key with Ctrl and a DPI stage up: no two sources have them alike for a Keris II Origin.
    let not = [
        KeyChange::Media(dc_core::input_keys::MediaKey::Mute),
        KeyChange::Off,
        KeyChange::Key(KeyStroke::new(1, 0x04).unwrap()),
        KeyChange::Function(MouseFunction::DpiUp),
    ];
    for to in not {
        let refused = keys::change(
            model(RECEIVER),
            0,
            &mut backup.clone(),
            KeyPosition(2),
            to,
            dc_core::Timestamp::from_millis(0),
        );
        assert!(matches!(refused, Err(NotChanged::NotPossible)), "{to:?}");
    }
}

#[test]
fn an_answer_that_is_not_the_buttons_shows_none_and_writes_nothing() {
    for map in [
        // All zeros: no left click anywhere.
        "12 05 00 00",
        // A kind that is not one.
        "12 05 00 00 f0 07 f1 01 f2 01 e4 01 e5 01 e6 01 e8 01 e9 01",
    ] {
        let mut mouse = Mouse::new(3, &[PAIRED, PROFILE, map]);
        let dialog = keys::read(model(RECEIVER), 0, (0x0B05, RECEIVER)).unwrap();
        let outcome = run(&mut mouse, dialog);
        let no_copy = match &outcome {
            KeyOutcome::Read(reading) => keys::back_up(reading).is_none(),
            KeyOutcome::NotRead(why) => *why == ReadError::NotReported,
            KeyOutcome::Refused(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::NotStored(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..)
            | KeyOutcome::NotConfirmed(_) => false,
        };
        assert!(no_copy, "{map}: {outcome:?}");
        assert_eq!(mouse.changes, NOTHING, "{map}");
    }
}

#[test]
fn every_mouse_with_buttons_has_two_sources_or_an_official_one() {
    let all = offered_products();
    assert_eq!(all.len(), 17);
    for (product, sources, fine) in all {
        assert!(fine, "{product:04x}: {sources:?}");
        assert_ne!(sources[0], sources[1], "{product:04x}");
        // Its profiles are known, so that a copy is of the right one.
        assert!(is_offered(product), "{product:04x}");
    }
    // The ones whose sources disagree or that only one source has.
    for closed in [0x1845, 0x1846, 0x1906, 0x1B16, 0x1C69, 0x1A18, 0x1977] {
        assert!(!is_offered(closed), "{closed:04x}");
    }
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // Another program gave the right click to the back button only.
    const MOVED: &str = "12 05 00 00 f0 01 f2 01 f2 01 f1 01 e5 01 e6 01 e8 01 e9 01";
    let mut mouse = Mouse::new(3, &[PAIRED, PROFILE, MOVED]);
    let mut backup = copy(&mut mouse);
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change(&mut mouse, &mut backup, 3, to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.changes, NOTHING);
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = read_keys(&mut mouse());
    crate::input::clicks::tests::clicks_at_every_cut(&reading, [0, 1, 2, 3, 4], |block, _| block);
}

/// A reply that was filled with zeros only in part ends in zeros. No button is ever turned off on the last place, wheel down, so that
/// such a reply is not read as buttons that are off.
#[test]
fn an_answer_that_ends_in_zeros_is_not_buttons_that_are_off() {
    const PART: &str = "12 05 00 00 f0 01 f1 01 f2 01 e4 01 e5 01 e6 01 00 00 00 00";
    let mut mouse = Mouse::new(3, &[PAIRED, PROFILE, PART]);
    let dialog = keys::read(model(RECEIVER), 0, (0x0B05, RECEIVER)).unwrap();
    let outcome = run(&mut mouse, dialog);
    assert!(matches!(outcome, KeyOutcome::NotRead(_)), "{outcome:?}");
}

#[test]
fn a_mouse_for_which_the_source_lists_six_buttons_is_offered_six() {
    for product in [0x1A66, 0x1A03] {
        let mut mouse = Mouse::new(0, &[PROFILE, MAP]);
        let dialog = keys::read(model(product), 0, (0x0B05, product)).unwrap();
        let KeyOutcome::Read(reading) = run(&mut mouse, dialog) else {
            panic!("not read");
        };
        let places: Vec<u16> = reading.offers.iter().map(|o| o.position.0).collect();
        assert_eq!(places, [0, 1, 2, 3, 4, 5], "{product:04x}");
        let mut backup = keys::back_up(&reading).unwrap();
        let refused = keys::change(
            model(product),
            0,
            &mut backup,
            KeyPosition(6),
            KeyChange::Mouse(MouseButton::Middle),
            dc_core::Timestamp::from_millis(0),
        );
        assert!(refused.is_err(), "{product:04x}");
    }
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = read_keys(&mut mouse());
    let refused = crate::input::clicks::refused::of(model(RECEIVER), &reading, 3);
    assert_eq!(
        refused,
        [
            "Media(VolumeUp)",
            "Media(VolumeDown)",
            "Media(Mute)",
            "Media(PlayPause)",
            "Media(Next)",
            "Media(Previous)",
            "Media(Stop)",
            "key 0x39",
            "modifiers alone",
            "key 0x4d",
            "F13 to F24",
            "Off"
        ]
    );
}

/// Neither a step of the wheel nor the DPI button is a click that a hand can make.
#[test]
fn a_click_on_the_wheel_or_the_dpi_button_does_not_count() {
    for (map, why) in [
        (
            "12 05 00 00 f0 01 f2 01 f2 01 f1 01 e5 01 f1 01 f1 01 e9 01",
            NotChanged::RightClick,
        ),
        (
            "12 05 00 00 f2 01 f1 01 f2 01 f0 01 e5 01 f0 01 f0 01 e9 01",
            NotChanged::LeftClick,
        ),
    ] {
        let mut mouse = Mouse::new(3, &[PAIRED, PROFILE, map]);
        let mut backup = copy(&mut mouse);
        let to = KeyChange::Mouse(MouseButton::Middle);
        let outcome = change(&mut mouse, &mut backup, 3, to);
        assert_eq!(outcome, KeyOutcome::Refused(why));
        assert_eq!(mouse.changes, NOTHING);
    }
}
