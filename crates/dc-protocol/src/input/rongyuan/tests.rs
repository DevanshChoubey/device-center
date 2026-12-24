use super::*;
use crate::input::{ask, find};

fn receiver() -> &'static Model {
    find(0x38EE, 0x0002).unwrap()
}

fn report(start: &[u8]) -> Vec<u8> {
    let mut report = start.to_vec();
    report.resize(REPORT, 0);
    report
}

/// An answer to `F7`, from the layout in sharkfin's `docs/PROTOCOL.md`.
fn levels(waiting: u8, keys: (u8, u8), mouse: (u8, u8), ready: u8, paired: u8) -> Vec<u8> {
    report(&[waiting, keys.0, mouse.0, keys.1, mouse.1, ready, paired])
}

/// Answers every read with the next of `answers`, and lists the first two bytes of what was sent.
fn talk(model: &'static Model, answers: &[Vec<u8>]) -> (Vec<Found>, Vec<(u8, u8)>) {
    let mut battery = ask(model);
    let mut answers = answers.iter();
    let mut sent = Vec::new();
    while let Some(next) = battery.next() {
        let frame = next.frame.unwrap();
        sent.push((frame.bytes()[0], frame.bytes()[1]));
        if next.read {
            battery.answer(answers.next().unwrap());
        }
    }
    assert_eq!(answers.next(), None, "an answer nobody read");
    (battery.found(), sent)
}

// derived-upstream: echtzeit-solutions/monsgeek-akko-linux b9bce32b, docs/PROTOCOL.md lines 146 to 163 (F7, 8F,
// FC), and dniminenn/sharkfin 5402ec28, app/src-tauri/src/protocol/receiver.rs, test `packets` (F6 to the
// keyboard).
#[test]
fn the_requests_are_the_ones_of_the_sources() {
    for (command, argument, start) in [
        (STATUS, 0, [0xF7, 0, 0, 0, 0, 0, 0, 0x08]),
        (INFO, 0, [0x8F, 0, 0, 0, 0, 0, 0, 0x70]),
        (FETCH, 0, [0xFC, 0, 0, 0, 0, 0, 0, 0x03]),
        (SELECT, KEYBOARD, [0xF6, 0x0A, 0, 0, 0, 0, 0, 0xFF]),
    ] {
        assert_eq!(packet(command, argument), report(&start));
        assert_eq!(command_of(&report(&start)), Some(u16::from(command)));
    }
}

// derived-upstream: the status is the test `status_from_an_x86_receiver` of the sharkfin file above (read there
// from a real receiver); the id 4212 is MonsGeek M1 V5 TMR in both lists of `names`.
#[test]
fn a_level_and_the_model_of_the_keyboard() {
    let real = report(&[0x00, 0x60, 0, 0, 1, 1, 1, 0, 0]);
    let waiting = report(&[0x01, 0x60, 0, 0, 1, 1, 1, 0, 0]);
    let answer = report(&[INFO, 0x74, 0x10, 0, 0]);
    let (found, sent) = talk(receiver(), &[real.clone(), real, waiting, answer]);
    assert_eq!(
        sent,
        [
            (0xF7, 0),
            (0xF6, 0x0A),
            (0x8F, 0),
            (0xF7, 0),
            (0xF7, 0),
            (0xFC, 0)
        ]
    );
    assert_eq!(found.len(), 1, "the receiver has no mouse");
    assert_eq!(found[0].name.as_deref(), Some("MonsGeek M1 V5 TMR"));
    assert_eq!(
        (found[0].presence, found[0].percent),
        (Presence::On, Some(96))
    );
    assert_eq!(found[0].charging, None);
}

#[test]
fn a_keyboard_and_a_mouse_have_a_slot_each() {
    let both = levels(0, (80, 0), (55, 0), 1, 3);
    let waiting = levels(1, (80, 0), (55, 0), 1, 3);
    let (found, _) = talk(
        receiver(),
        &[both, waiting, report(&[INFO, 0xFF, 0xFF, 0xFF, 0xFF])],
    );
    let short: Vec<_> = found
        .iter()
        .map(|f| (f.slot, f.kind, f.name.as_deref(), f.percent))
        .collect();
    assert_eq!(
        short,
        [
            (
                0,
                Kind::Keyboard,
                Some("MonsGeek or Akko keyboard"),
                Some(80)
            ),
            (1, Kind::Mouse, Some("MonsGeek or Akko mouse"), Some(55)),
        ]
    );
}

#[test]
fn one_that_is_off_has_no_level_and_is_not_asked_its_model() {
    let (found, sent) = talk(receiver(), &[levels(0, (80, 1), (0, 0), 1, 1)]);
    assert_eq!(sent.len(), 1);
    assert_eq!((found[0].presence, found[0].percent), (Presence::Off, None));
}

#[test]
fn a_mouse_alone_is_not_a_keyboard_and_nothing_is_routed_to_it() {
    let mouse = find(0x3151, 0x402D).unwrap();
    let (found, sent) = talk(mouse, &[levels(0, (0, 0), (40, 0), 1, 2)]);
    assert_eq!(sent, [(0xF7, 0)]);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].slot, found[0].percent), (1, Some(40)));
}

#[test]
fn a_level_out_of_range_is_not_a_level() {
    for level in [0, 101, 255] {
        let (found, _) = talk(receiver(), &[levels(0, (0, 1), (level, 0), 1, 2)]);
        assert_eq!(found[0].percent, None, "{level}");
    }
}

#[test]
fn an_answer_that_is_not_a_status_is_asked_three_times() {
    // Nothing, the answer of the keyboard, and a short one.
    let other = report(&[INFO, 0x74, 0x10, 0, 0]);
    let (found, sent) = talk(
        receiver(),
        &[report(&[]), other, vec![0, 96, 0, 0, 1, 1, 1]],
    );
    assert_eq!(sent.len(), 3);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].presence, found[0].percent),
        (Presence::NoAnswer, None)
    );
}

#[test]
fn a_keyboard_that_never_answers_keeps_its_level_and_the_name_it_had() {
    let silent = vec![levels(0, (70, 0), (0, 0), 1, 1); 6];
    let (found, sent) = talk(receiver(), &silent);
    assert!(!sent.iter().any(|s| s.0 == FETCH));
    assert_eq!(found[0].percent, Some(70));
    // Not the family's name, which would take the place of a model it said before; without one it is listed
    // by the receiver's name, which is the family's.
    assert_eq!(found[0].name, None);
    let model = receiver();
    assert_eq!(
        format!("{} {}", model.maker, model.name),
        family_name(model, Kind::Keyboard)
    );
}

#[test]
fn a_command_that_changes_the_device_is_refused() {
    for never in NEVER_SENT {
        let command = u8::try_from(never.command).unwrap();
        assert!(
            Frame::new(Family::RongYuan, packet(command, 0)).is_err(),
            "{}",
            never.name
        );
    }
    // Places a receiver can forward to that are neither a keyboard nor a mouse, and ours with a byte more.
    for argument in [0x01, 0x0D, 0x00] {
        assert!(Frame::new(Family::RongYuan, packet(SELECT, argument)).is_err());
    }
    for command in [STATUS, INFO, FETCH] {
        assert!(Frame::new(Family::RongYuan, packet(command, 1)).is_err());
    }
    let mut more = packet(STATUS, 0);
    more[20] = 1;
    assert!(Frame::new(Family::RongYuan, more).is_err());
}

#[test]
fn the_names_are_in_order_and_found_by_id() {
    assert!(names::NAMES.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(name_of(4208), Some("Akko 5098 V5 HE TMR"));
    assert_eq!(name_of(0), None);
}

// 38EE:0040 is the cable id of a MonsGeek M1 V5 TMR ISO (models.rs). The answers are synthetic; 4211 is that model in both
// lists of `names`, 7 an id nobody lists.
#[test]
fn a_keyboard_on_its_cable_is_listed_by_name_without_a_level() {
    let cable = find(0x38EE, 0x0040).unwrap();
    for (id, name) in [
        (4211_u32, "MonsGeek M1 V5 TMR ISO"),
        (7, "MonsGeek or Akko keyboard"),
    ] {
        let mut answer = vec![INFO];
        answer.extend(id.to_le_bytes());
        // The first time it is busy and sends the question back.
        let (found, sent) = talk(cable, &[packet(INFO, 0), report(&answer)]);
        assert_eq!(sent, [(INFO, 0); 2]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.clone(), found[0].presence, found[0].percent),
            (Some(name.into()), Presence::On, None)
        );
    }
    let (found, sent) = talk(cable, &[report(&[]), report(&[STATUS]), vec![INFO]]);
    assert_eq!(sent.len(), 3);
    assert_eq!(
        (found.len(), found[0].kind, found[0].presence),
        (1, Kind::Keyboard, Presence::NoAnswer)
    );
}
