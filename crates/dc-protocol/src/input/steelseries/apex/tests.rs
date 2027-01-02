use dc_core::Timestamp;
use dc_core::input_keys::{KeyStroke, MediaKey};

use super::*;
use crate::input::keys::{back_up, change, offers, plan as plan_of, read, restore};
use crate::input::{Conversation, Presence, find};

/// A keyboard as the sources describe it. Synthetic: no bytes of a real one.
struct Board {
    keys: Vec<(u8, [u8; 5])>,
    asked: Vec<u8>,
    /// Leaves the end of this many answers empty.
    hasty: usize,
    /// Takes a change and does not keep it.
    forgetful: bool,
}

const CAPS: KeyPosition = KeyPosition(0x39);

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn model() -> &'static Model {
    find(0x1038, PRODUCT).unwrap()
}

impl Board {
    fn new() -> Self {
        let does = |(key, _)| match key {
            FN_KEY => (key, [0x62, 0, 0, 0, 0]),
            _ => (key, [0x51, key, 0, 0, 0]),
        };
        Self {
            keys: keys().map(does).collect(),
            asked: Vec::new(),
            hasty: 0,
            forgetful: false,
        }
    }

    fn does(&self, key: u8) -> [u8; 5] {
        self.keys.iter().find(|(k, _)| *k == key).unwrap().1
    }

    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        assert_eq!((frame.len(), frame[1]), (644, 0));
        self.asked.push(frame[0]);
        let fields = frame[3..].chunks(6).take(frame[2].into());
        if frame[0] == 0x36 {
            for f in fields.filter(|_| !self.forgetful) {
                let key = self.keys.iter_mut().find(|(k, _)| *k == f[0]).unwrap();
                key.1.copy_from_slice(&f[1..]);
            }
            return Vec::new();
        }
        let mut answer = vec![0xB6, 0, 0, frame[2]];
        for f in fields {
            answer.push(f[0]);
            answer.extend(self.does(f[0]));
        }
        if self.hasty > 0 {
            self.hasty = self.hasty.saturating_sub(1);
            answer.truncate(100);
        }
        answer.resize(644, 0);
        answer
    }

    fn talk(&mut self, mut talk: Box<dyn KeyDialog>) -> KeyOutcome {
        self.asked.clear();
        while let Some(next) = talk.next() {
            assert!(self.asked.len() < 20, "it never ends");
            let answer = self.respond(next.frame.unwrap().bytes());
            if next.read {
                talk.answer(&answer);
            }
        }
        talk.outcome()
    }

    fn reading(&mut self) -> KeyReading {
        match self.talk(read(model(), 0, (0, 0)).unwrap()) {
            KeyOutcome::Read(reading) => reading,
            other @ (KeyOutcome::NotRead(_)
            | KeyOutcome::Refused(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::NotStored(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..)
            | KeyOutcome::NotConfirmed(_)) => panic!("{other:?}"),
        }
    }
}

// derived-upstream: Ven0m0/steelseriesgg-rs f51f5b8 src/devices/hid_reports.rs L1288-L1296 (36, layer, count, six bytes a key;
// there with the report's number in front) and Kaan88/mdapex 2d19446 REVIEW.md L90-L91.
#[test]
fn a_change_is_the_one_of_the_sources() {
    let caps_as_esc = RawKey {
        layer: 0,
        position: 0x39,
        block: [0x51, 0x29, 0, 0, 0, 0, 0],
    };
    let bytes = change_of(&[caps_as_esc]).unwrap();
    assert_eq!(bytes[..10], [0x36, 0, 1, 0x39, 0x51, 0x29, 0, 0, 0, 0]);
    assert_eq!(bytes.len(), 644);
    assert!(Frame::new(Family::SteelSeries, bytes).is_ok());
}

// derived-upstream: PashOK7/HallJoy 753f88f steelseries_apex_gen3_protocol.h L43-L47 (B6, layer, count, six bytes a key) and
// L97-L103 (B6 00, layer, count, then the keys).
#[test]
fn the_question_and_its_answer() {
    assert_eq!(question(ONE)[..5], [0xB6, 0, 1, 4, 0]);
    let mut bytes = vec![0xB6, 0, 0, 1, 4, 0x51, 0x05, 0, 0, 0];
    bytes.resize(644, 0);
    let raw = answer(ONE, &bytes).unwrap();
    assert_eq!(
        (raw[0].position, raw[0].block),
        (4, [0x51, 5, 0, 0, 0, 0, 0])
    );
    // An error, another layer, another number of keys, another key, a report of another length.
    for (at, value) in [(1, 1), (2, 1), (3, 2), (4, 5)] {
        let mut other = bytes.clone();
        other[at] = value;
        assert_eq!(answer(ONE, &other), None);
    }
    assert_eq!(answer(ONE, &bytes[..643]), None);
    assert_eq!(answer(ONE, &question(ONE)), None);
}

#[test]
fn only_these_reports_pass_the_guard() {
    let passes = |bytes: Vec<u8>| Frame::new(Family::SteelSeries, bytes).is_ok();
    let one = |key: u8, block: [u8; 5]| {
        let mut bytes = vec![0x36, 0, 1, key];
        bytes.extend(block);
        bytes.resize(644, 0);
        bytes
    };
    let esc = [0x51, 0x29, 0, 0, 0];
    assert!(passes(one(0x39, esc)) && passes(one(0x39, [0; 5])));
    // Fn, a key it has not, a macro, a function of its own, a mouse button, and a key code of nothing.
    assert!(!passes(one(0xF0, esc)) && !passes(one(0x53, esc)));
    for block in [
        [0x71, 0, 0, 0, 0],
        [0x62, 0, 0, 0, 0],
        [1, 0, 0, 0, 0],
        [0x51, 0, 0, 0, 0],
    ] {
        assert!(!passes(one(0x39, block)), "{block:02X?}");
    }
    // Every default back, no key, another layer, something behind it, a report that is too short.
    for (at, value) in [(2, 0xFF), (2, 0), (1, 1), (1, 2), (20, 1)] {
        let mut bytes = one(0x39, esc);
        bytes[at] = value;
        assert!(!passes(bytes), "{at} {value}");
    }
    assert!(!passes(one(0x39, esc)[..643].to_vec()));
    let mut other = question(ONE);
    other[1] = 1;
    assert!(!passes(other));
}

#[test]
fn keys_are_read_changed_and_put_back() {
    let mut board = Board::new();
    board.hasty = 1;
    let reading = board.reading();
    assert_eq!(reading.offers.len(), 84);
    let fixed: Vec<_> = reading
        .offers
        .iter()
        .filter(|o| o.read_only.is_some())
        .collect();
    assert_eq!((fixed.len(), fixed[0].name.as_str()), (1, "Fn"));
    assert!(!reading.kept && !reading.not_tried);
    let esc = KeyStroke::new(0, 0x29).unwrap();
    let mut backup = back_up(&reading).unwrap();
    let text = serde_json::to_string(&backup).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), backup);

    let talk = change(model(), 0, &mut backup, CAPS, KeyChange::Key(esc), at(0)).unwrap();
    let KeyOutcome::Confirmed(now) = board.talk(talk) else {
        panic!("not changed");
    };
    assert_eq!(now.map.action(CAPS), Some(KeyAction::Key(esc)));
    assert_eq!(board.asked, [0xB6, 0x36, 0xB6]);
    let mute = KeyChange::Media(MediaKey::Mute);
    let talk = change(model(), 0, &mut backup, KeyPosition(0x45), mute, at(5000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.does(0x45), [0x61, 0xE2, 0, 0, 0]);

    let current = board.reading();
    assert_eq!(plan_of(&backup, &current).unwrap().writes.len(), 2);
    let talk = change(model(), 0, &mut backup, CAPS, KeyChange::Original, at(9000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    let talk = restore(model(), 0, &mut backup, at(15_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, Board::new().keys);
}

#[test]
fn what_could_not_be_put_back_is_not_changed() {
    let mut board = Board::new();
    let mut backup = back_up(&board.reading()).unwrap();
    let off = KeyChange::Off;
    let mut ask = |key, to| change(model(), 0, &mut backup, KeyPosition(key), to, at(0)).err();
    assert_eq!(ask(0xF0, off), Some(NotChanged::ReadOnly(FN)));
    assert_eq!(ask(0x53, off), Some(NotChanged::NoSuchKey));
    let click = KeyChange::Mouse(dc_core::input_keys::MouseButton::Left);
    assert_eq!(ask(0x39, click), Some(NotChanged::NotPossible));
    // Its own menu gave the key a macro since the copy was made: that is not ours to write over. Or before.
    let caps = |b: &mut Board| {
        let mut keys = b.keys.iter_mut();
        keys.find(|(k, _)| *k == 0x39).unwrap().1 = [0x71, 1, 0, 0, 0];
    };
    caps(&mut board);
    let talk = change(model(), 0, &mut backup, CAPS, off, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherKeys);
    assert_eq!(board.talk(talk), refused);
    assert_eq!(board.asked, [0xB6]);
    let mut backup = back_up(&board.reading()).unwrap();
    let again = change(model(), 0, &mut backup, CAPS, off, at(0)).err();
    assert_eq!(again, Some(NotChanged::NoWayBack));
}

#[test]
fn a_change_that_is_not_there_afterwards_is_not_called_done() {
    let mut board = Board::new();
    let mut backup = back_up(&board.reading()).unwrap();
    board.forgetful = true;
    let talk = change(model(), 0, &mut backup, CAPS, KeyChange::Off, at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Differs(_, wrong) if wrong == [CAPS]));
    // Its answers stay incomplete: nothing is known, and nothing more is sent.
    board.hasty = usize::MAX;
    let talk = read(model(), 0, (0, 0)).unwrap();
    assert_eq!(board.talk(talk), KeyOutcome::NotRead(ReadError::NoReply));
    assert_eq!(board.asked, [0xB6; 3]);
}

#[test]
fn the_keyboard_is_there_when_it_says_what_a_key_does() {
    let mut board = Board::new();
    let mut talk = super::super::Battery::new(model());
    let next = talk.next().unwrap();
    talk.answer(&board.respond(next.frame.unwrap().bytes()));
    assert!(talk.next().is_none());
    let found = &talk.found()[0];
    assert_eq!((found.presence, found.percent), (Presence::On, None));
}

// The keyboard has five stored profiles, each with its own keys, and one can be chosen on it (Kaan88/mdapex 2d19446
// DESIGN.md L15-L18, L380). It is not asked which is in use, so a copy may be of another than the present one.
#[test]
fn keys_of_another_profile_are_never_written_over() {
    let mut board = Board::new();
    let mut backup = back_up(&board.reading()).unwrap();
    let talk = change(model(), 0, &mut backup, CAPS, KeyChange::Off, at(0)).unwrap();
    let KeyOutcome::Confirmed(now) = board.talk(talk) else {
        panic!("not changed");
    };
    assert!(backup.confirm(&now));
    let first = board.keys.clone();

    // Another profile is chosen on the keyboard: F1 does something else there, and Caps Lock is as it was.
    let mut second = Board::new().keys;
    second.iter_mut().find(|(k, _)| *k == 0x3A).unwrap().1 = [0x51, 0x04, 0, 0, 0];
    board.keys.clone_from(&second);
    let refused = KeyOutcome::Refused(NotChanged::OtherKeys);
    let talk = restore(model(), 0, &mut backup, at(5000)).unwrap();
    assert_eq!(board.talk(talk), refused);
    for (to, when) in [(KeyChange::Off, 10_000), (KeyChange::Original, 15_000)] {
        let talk = change(model(), 0, &mut backup, CAPS, to, at(when)).unwrap();
        assert_eq!(board.talk(talk), refused);
        assert_eq!(board.asked, [0xB6]);
    }
    assert_eq!(board.keys, second);
    let reading = board.reading();
    assert_eq!(plan_of(&backup, &reading), Err(NotChanged::OtherKeys));
    let offers = offers(&reading, Some(&backup));
    assert!(offers.iter().all(|o| o.read_only.is_some()));

    // Back in the first, all of it goes back, also after the copy was stored.
    board.keys = first;
    let text = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&text).unwrap();
    let talk = restore(model(), 0, &mut backup, at(20_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, Board::new().keys);
}

#[test]
fn a_change_that_was_never_confirmed_can_still_be_put_back() {
    let mut board = Board::new();
    let mut backup = back_up(&board.reading()).unwrap();
    for (key, when) in [(CAPS, 0), (KeyPosition(0x3A), 5000)] {
        let mut talk = change(model(), 0, &mut backup, key, KeyChange::Off, at(when)).unwrap();
        // It takes the change, and is unplugged from the program before it is read again.
        for _ in 0..2 {
            let next = talk.next().unwrap();
            let answer = board.respond(next.frame.unwrap().bytes());
            if next.read {
                talk.answer(&answer);
            }
        }
        assert!(matches!(talk.outcome(), KeyOutcome::NotConfirmed(_)));
    }
    assert_eq!((board.does(0x39), board.does(0x3A)), ([0; 5], [0; 5]));
    let talk = restore(model(), 0, &mut backup, at(20_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, Board::new().keys);
}
