//! Tests with mice that answer in the way that the sources describe (`aula/mod.rs`). The values are made up.

use super::super::{ask, find, keys, sends_keys_too, settings, through_helper};
use super::*;
use dc_core::Timestamp;
use dc_core::input_keys::{KeyChange, KeyPosition, KeyStroke, MouseButton};

use crate::input::keys::NotChanged;

const CABLE: (u16, u16) = (0x320F, 0x22B7);
const AIR: (u16, u16) = (0x320F, 0x22A0);

fn found(ids: (u16, u16), mut reply: impl FnMut(&[u8]) -> Vec<Vec<u8>>) -> Found {
    let mut talk = ask(find(ids.0, ids.1).unwrap());
    let mut waiting: Vec<Vec<u8>> = Vec::new();
    for _ in 0..200 {
        let Some(next) = talk.next() else {
            return talk.found().remove(0);
        };
        if let Some(frame) = &next.frame {
            waiting = reply(frame.bytes());
            waiting.reverse();
        }
        if next.read {
            talk.answer(&waiting.pop().unwrap_or_default());
        }
    }
    panic!("it never ends");
}

/// A mouse of the V9 series that says `online` and `percent`.
fn vision(asked: &[u8], online: u8, percent: u8) -> Vec<u8> {
    let mut said = asked.to_vec();
    said[8] = match asked[3] {
        0xAA => online,
        0x1A => percent,
        other => panic!("{other:02x} is not sent"),
    };
    said
}

#[test]
fn a_question_is_the_bytes_that_the_makers_programs_send() {
    let ends = |start: &[u8], length: usize| {
        let mut report = start.to_vec();
        report.resize(length, 0);
        report
    };
    assert_eq!(report(BATTERY, true), ends(&[4, 0, 0, 0x1A, 56], 64));
    assert_eq!(report(ONLINE, false), ends(&[4, 0, 0, 0xAA, 24], 64));
}

#[test]
fn a_mouse_says_its_battery_by_cable_and_receiver() {
    for ids in [CABLE, AIR] {
        let found = found(ids, |f| vec![vision(f, 1, 63)]);
        assert_eq!(found.presence, Presence::On, "{ids:x?}");
        assert_eq!((found.percent, found.charging), (Some(63), None));
    }
}

#[test]
fn off_unplugged_and_unknown_have_no_level() {
    // Its receiver says that it is not there: the question and the answer are the same bytes then, so it is no answer.
    let gone = found(AIR, |f| vec![vision(f, 0, 63)]);
    assert_eq!((gone.presence, gone.percent), (Presence::NoAnswer, None));
    for ids in [AIR, CABLE] {
        let silent = found(ids, |_| Vec::new());
        assert_eq!(
            (silent.presence, silent.percent),
            (Presence::NoAnswer, None)
        );
        let odd = found(ids, |f| vec![vision(f, 1, 101)]);
        assert_eq!((odd.presence, odd.percent), (Presence::On, None));
    }
    // It went away after its receiver had said that it is there.
    let asleep = found(AIR, |f| match f[3] {
        0xAA => vec![vision(f, 1, 0)],
        _ => Vec::new(),
    });
    assert_eq!(
        (asleep.presence, asleep.percent),
        (Presence::NoAnswer, None)
    );
}

#[test]
fn what_a_mouse_says_unasked_is_not_its_battery() {
    let event = {
        let mut event = vec![4, 0, 0, 5, 56, 0, 0, 0, 77];
        event.resize(64, 0);
        event
    };
    let one = found(CABLE, |f| vec![event.clone(), vision(f, 1, 63)]);
    assert_eq!(one.percent, Some(63));
    let none = found(CABLE, |_| vec![event.clone(); 9]);
    assert_eq!((none.presence, none.percent), (Presence::NoAnswer, None));
}

#[test]
fn nothing_but_the_questions_and_the_buttons_can_be_built() {
    for command in 0..=u8::MAX {
        // The questions and the two parts of a transfer have these four bytes; the tables are asked for with a length of their own.
        // Base information is read with a length of its own, as the tables are.
        let built = [ONLINE, BATTERY, BEGIN, END, READ_SETTINGS].contains(&u16::from(command));
        for data in [0, 1] {
            let mut report = vec![4, 0, 0, command, 56, 0, 0, 0, data];
            report.resize(64, 0);
            let taken = Frame::new(Family::Aula, report).is_ok();
            assert_eq!(taken, built && data == 0, "{command:02x}");
        }
    }
    for m in MODELS {
        assert!(settings::read(m, 0).is_some(), "{}", m.name);
        // Over a receiver the table would go in two pieces.
        let cable = m.plug == Plug::Cable;
        assert_eq!(keys::read(m, 0, (m.vendor, m.product)).is_some(), cable);
        assert!(sends_keys_too(m) && through_helper(m), "{}", m.name);
    }
    for n in NEVER_SENT {
        assert!(SENT.iter().all(|s| s.command != n.command), "{}", n.name);
    }
}

/// A table of eleven slots: left, right, wheel, back, forward, DPI, Fn and four that are empty.
const NEW: &str = "10 01 00 10 02 00 10 04 00 10 08 00 10 10 00 13 03 00 a0 01 00 00 00 00 00 00 00 00 00 00 00 00 00";

fn table_bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

struct Table {
    now: Vec<u8>,
    forgetful: bool,
    written: Vec<Vec<u8>>,
}

impl Table {
    fn new() -> Self {
        Self {
            now: table_bytes(NEW),
            forgetful: false,
            written: Vec::new(),
        }
    }

    /// What a mouse answers; the beginning and the end it says back as they are.
    fn hear(&mut self, asked: &[u8]) -> Vec<u8> {
        let mut said = asked.to_vec();
        match asked[3] {
            0x07 => said[8..41].copy_from_slice(&table_bytes(NEW)),
            0x08 => said[8..41].copy_from_slice(&self.now),
            0x09 => {
                self.written.push(asked[8..41].to_vec());
                if !self.forgetful {
                    self.now = asked[8..41].to_vec();
                }
            }
            0x01 | 0x02 => {}
            other => panic!("{other:02x} is not sent"),
        }
        said
    }

    fn run(&mut self, mut dialog: Box<dyn keys::KeyDialog>) -> keys::KeyOutcome {
        let mut waiting = Vec::new();
        for _ in 0..200 {
            let Some(next) = dialog.next() else {
                return dialog.outcome();
            };
            if let Some(frame) = &next.frame {
                assert!(Frame::new(Family::Aula, frame.bytes().to_vec()).is_ok());
                waiting = self.hear(frame.bytes());
            }
            if next.read {
                dialog.answer(&waiting);
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self) -> keys::KeyReading {
        let model = find(CABLE.0, CABLE.1).unwrap();
        let keys::KeyOutcome::Read(reading) = self.run(keys::read(model, 0, CABLE).unwrap()) else {
            panic!("not read");
        };
        reading
    }

    fn change(
        &mut self,
        backup: &mut keys::KeyBackup,
        place: u16,
        to: KeyChange,
    ) -> keys::KeyOutcome {
        let model = find(CABLE.0, CABLE.1).unwrap();
        let mut now = Timestamp::from_millis(0);
        while backup.must_rest(now) {
            now = Timestamp::from_millis(now.as_millis().saturating_add(2_000));
        }
        let dialog = keys::change(model, 0, backup, KeyPosition(place), to, now).unwrap();
        self.run(dialog)
    }
}

#[test]
fn the_buttons_are_named_by_what_they_did_when_new() {
    let mut table = Table::new();
    let reading = table.read();
    let names: Vec<_> = reading.offers.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Left button",
            "Right button",
            "Wheel click",
            "Back button",
            "Forward button",
            "DPI button"
        ]
    );
    assert!(reading.offers[0].read_only.is_some());
    assert!(reading.offers[1].read_only.is_some());
    assert!(reading.not_tried);
}

#[test]
fn one_button_is_changed_in_a_whole_table_that_keeps_the_others() {
    let mut table = Table::new();
    let mut backup = keys::back_up(&table.read()).unwrap();
    let to = KeyChange::Key(KeyStroke::new(1, 0x04).unwrap());
    let outcome = table.change(&mut backup, 3, to);
    assert!(
        matches!(outcome, keys::KeyOutcome::Confirmed(_)),
        "{outcome:?}"
    );
    let mut expected = table_bytes(NEW);
    expected[9..12].copy_from_slice(&[0x20, 1, 4]);
    assert_eq!(table.written, [expected]);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_said() {
    let mut table = Table::new();
    let mut backup = keys::back_up(&table.read()).unwrap();
    table.forgetful = true;
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = table.change(&mut backup, 4, to);
    assert!(
        matches!(outcome, keys::KeyOutcome::Differs(..)),
        "{outcome:?}"
    );
}

#[test]
fn no_table_without_one_left_and_one_right_click_is_written() {
    let model = find(CABLE.0, CABLE.1).unwrap();
    let mut table = Table::new();
    let backup = keys::back_up(&table.read()).unwrap();
    for place in [0, 1] {
        let now = Timestamp::from_millis(0);
        let refused = keys::change(
            model,
            0,
            &mut backup.clone(),
            KeyPosition(place),
            KeyChange::Mouse(MouseButton::Middle),
            now,
        );
        assert!(
            matches!(refused, Err(keys::NotChanged::ReadOnly(_))),
            "{place}"
        );
    }
    // The guard takes neither a table without them, nor one with two left clicks, nor one with a kind that no source has.
    let report = |bytes: &[u8]| {
        let mut report = vec![4, 0, 0, 9, 33, 0, 0, 0];
        report.extend_from_slice(bytes);
        report.resize(64, 0);
        report
    };
    let good = table_bytes(NEW);
    assert!(Frame::new(Family::Aula, report(&good)).is_ok());
    let mut no_left = good.clone();
    no_left[0..3].copy_from_slice(&[0x10, 4, 0]);
    let mut two_left = good.clone();
    two_left[6..9].copy_from_slice(&[0x10, 1, 0]);
    let mut strange = good.clone();
    strange[18..21].copy_from_slice(&[0x99, 0, 0]);
    for wrong in [no_left, two_left, strange] {
        assert!(Frame::new(Family::Aula, report(&wrong)).is_err());
    }
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = Table::new().read();
    let model = find(CABLE.0, CABLE.1).unwrap();
    let refused = crate::input::clicks::refused::of(model, &reading, 3);
    assert_eq!(
        refused,
        [
            "Mouse(Left)",
            "Mouse(Right)",
            "Mouse(WheelUp)",
            "Mouse(WheelDown)",
            "modifiers alone",
            "Off"
        ]
    );
}

/// A second left or right click is refused where the page asks, not only once the table is read.
#[test]
fn a_second_left_or_right_click_is_refused_before_anything_is_said_to_the_mouse() {
    let mut table = Table::new();
    let mut backup = keys::back_up(&table.read()).unwrap();
    let model = find(CABLE.0, CABLE.1).unwrap();
    for button in [MouseButton::Left, MouseButton::Right] {
        let now = Timestamp::from_millis(0);
        let to = KeyChange::Mouse(button);
        let asked = keys::change(model, 0, &mut backup, KeyPosition(3), to, now);
        assert!(matches!(asked, Err(NotChanged::NotPossible)), "{button:?}");
    }
}

/// The guard holds the left click to the first slot and the right one to the second.
#[test]
fn a_table_with_left_or_right_somewhere_else_is_not_written() {
    assert!(buttons::may_write(&table_bytes(NEW)));
    let mut swapped = table_bytes(NEW);
    swapped[..6].copy_from_slice(&[0x10, 2, 0, 0x10, 1, 0]);
    let mut moved = table_bytes(NEW);
    moved[..3].copy_from_slice(&[0x10, 8, 0]);
    moved[9..12].copy_from_slice(&[0x10, 1, 0]);
    for table in [swapped, moved] {
        assert!(!buttons::may_write(&table), "{table:02x?}");
        assert!(Frame::new(Family::Aula, table_report(SET_BUTTONS, &table)).is_err());
    }
}
