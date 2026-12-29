// Keeping what was changed: to another profile and back. The mouse is made up; what each of the four profiles holds is the same memory but for one byte.
use super::mouse::*;
use crate::input::atk::keep::{End, Note, Seen, Talk, back, keep, look};

/// What happens at a turn to another profile.
type Then = Box<dyn FnMut(&mut First)>;

/// Asks and answers until it is over; `then` after each report, and nothing is answered from `mute` on.
fn talk(mouse: &mut First, mut talk: Talk, mute: usize, mut then: Then) -> (End, bool) {
    let (mut answer, mut sent) = (None, 0_usize);
    let mut turns = 0;
    while let Some(next) = talk.step() {
        turns += 1;
        assert!(turns < 400, "it never ends");
        if let Some(frame) = next.frame {
            sent += 1;
            answer = (sent <= mute).then(|| mouse.reply(frame.bytes()));
            then(mouse);
        }
        if next.read {
            talk.answer(&answer.take().unwrap_or_default());
        }
    }
    let has_sent = talk.has_sent();
    (talk.end(), has_sent)
}

fn plain(mouse: &mut First, what: Talk) -> (End, bool) {
    talk(mouse, what, usize::MAX, Box::new(|_| {}))
}

fn seen(mouse: &mut First) -> Seen {
    match plain(mouse, look(listed(NK_CABLE_V1)).unwrap()) {
        (End::Seen(seen), false) => seen,
        other => panic!("{other:?}"),
    }
}

/// A listed cable of the first protocol.
const NK_CABLE_V1: (u16, u16) = (0x373B, 0x1015);

#[test]
fn it_goes_to_another_profile_and_comes_back() {
    for (profile, through) in [(0, 1), (1, 0), (2, 0), (3, 0)] {
        let mut mouse = First::r1();
        mouse.profile = profile;
        let seen = seen(&mut mouse);
        assert_eq!(plain(&mut mouse, keep(seen)), (End::Same, true));
        assert_eq!(mouse.turns, [through, profile]);
        assert_eq!((mouse.profile, mouse.written.len()), (profile, 0));
    }
}

#[test]
fn only_the_mice_that_need_it_are_told() {
    for (numbers, needs) in [
        ([1, 3], true),
        ([2, 8], true),
        ([2, 54], true),
        ([2, 37], false),
    ] {
        let mut mouse = First::r1();
        mouse.numbers = numbers;
        let (end, _) = plain(&mut mouse, look(listed(NK_CABLE_V1)).unwrap());
        assert_eq!(matches!(end, End::Seen(_)), needs, "{numbers:?}");
        assert_eq!(end == End::OtherMouse, !needs);
    }
    // The other protocol.
    assert!(look(listed(NK_CABLE)).is_none());
}

#[test]
fn nothing_is_sent_when_the_profile_cannot_be_read_or_is_another_one_by_now() {
    let mut mouse = First::r1();
    mouse.profile = 9;
    let (end, sent) = plain(&mut mouse, look(listed(NK_CABLE_V1)).unwrap());
    assert_eq!((end, sent), (End::Silent, false));
    let mut mouse = First::r1();
    let seen = seen(&mut mouse);
    // The person pressed the button.
    mouse.profile = 2;
    assert_eq!(plain(&mut mouse, keep(seen.clone())), (End::Another, false));
    mouse.profile = 1;
    assert_eq!(plain(&mut mouse, keep(seen.clone())), (End::Between, false));
    // Another mouse behind the same receiver.
    mouse.profile = 0;
    mouse.numbers = [2, 54];
    assert_eq!(plain(&mut mouse, keep(seen)), (End::OtherMouse, false));
    assert_eq!(mouse.turns, [] as [u8; 0]);
}

#[test]
fn a_mouse_that_does_not_turn_stays_where_it_is() {
    let mut mouse = First::r1();
    let seen = seen(&mut mouse);
    mouse.stubborn = true;
    assert_eq!(plain(&mut mouse, keep(seen)), (End::First, true));
    assert_eq!(mouse.turns, [1]);
}

#[test]
fn settings_that_are_not_as_before_are_told() {
    let mut mouse = First::r1();
    let seen = seen(&mut mouse);
    let change: Then = Box::new(|m| {
        if m.turns.len() == 2 {
            m.memory[0xAB] = 9;
        }
    });
    let (end, _) = talk(&mut mouse, keep(seen), usize::MAX, change);
    assert_eq!(end, End::NotTheSame);
}

// Broken off after every message: the way back always ends in the first profile.
#[test]
fn whenever_it_is_broken_off_the_way_back_works() {
    for mute in 0..12 {
        let mut mouse = First::r1();
        let seen = seen(&mut mouse);
        let note = seen.note();
        let (end, _) = talk(&mut mouse, keep(seen), mute, Box::new(|_| {}));
        assert_eq!(end, End::Silent, "{mute}");
        // The note is what the disk had.
        let text = serde_json::to_string(&note).unwrap();
        let note: Note = serde_json::from_str(&text).unwrap();
        assert_eq!(plain(&mut mouse, back(note)).0, End::First, "{mute}");
        assert_eq!(mouse.profile, 0);
    }
}

#[test]
fn a_profile_that_the_person_chose_since_is_left_alone() {
    let mut mouse = First::r1();
    let note = seen(&mut mouse).note();
    mouse.profile = 3;
    assert_eq!(plain(&mut mouse, back(note)), (End::Another, false));
    mouse.numbers = [2, 54];
    assert_eq!(plain(&mut mouse, back(note)), (End::OtherMouse, false));
}
