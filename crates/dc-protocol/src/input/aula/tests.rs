//! Tests with mice that answer in the way that the sources describe (`aula/mod.rs`). The values are made up.

use super::super::{ask, find, keys, sends_keys_too, settings, through_helper};
use super::*;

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
fn nothing_else_can_be_built_and_nothing_can_be_changed() {
    for command in 0..=u8::MAX {
        let known = SENT.iter().any(|s| s.command == u16::from(command));
        for data in [0, 1] {
            let mut report = vec![4, 0, 0, command, 56, 0, 0, 0, data];
            report.resize(64, 0);
            let taken = Frame::new(Family::Aula, report).is_ok();
            assert_eq!(taken, known && data == 0, "{command:02x}");
        }
    }
    for m in MODELS {
        assert!(settings::read(m, 0).is_none(), "{}", m.name);
        assert!(keys::read(m, 0, (m.vendor, m.product)).is_none());
        assert!(sends_keys_too(m) && through_helper(m), "{}", m.name);
    }
    for n in NEVER_SENT {
        assert!(SENT.iter().all(|s| s.command != n.command), "{}", n.name);
    }
}
