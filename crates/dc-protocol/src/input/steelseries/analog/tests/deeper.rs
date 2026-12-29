//! The second press and the guard against slips.

use dc_core::input_keys::{DeeperChange, DeeperKeys, KeyDeeper, SecondPress};

use super::*;
use crate::input::keys::{change_deeper, deeper, deeper_before};

const S: u8 = 0x16;
const D: u8 = 0x07;

fn of(reading: &KeyReading, number: u8) -> KeyDeeper {
    *deeper(reading).unwrap().of(key(number)).unwrap()
}

fn at_mm(tenths: u16) -> DeeperChange {
    DeeperChange::Second(Some(PressDepth(tenths.saturating_mul(10))))
}

impl Board {
    fn deeper(&mut self, product: u16, number: u8, to: DeeperChange) -> KeyOutcome {
        let mut backup = back_up(&self.read(product)).unwrap();
        let dialog = change_deeper(model(product), &mut backup, key(number), to, at(0)).unwrap();
        self.asked.clear();
        self.run(dialog)
    }

    /// The changes it got, in their order.
    fn changes(&self) -> Vec<u8> {
        self.asked
            .iter()
            .copied()
            .filter(|c| c & 0x80 == 0)
            .collect()
    }
}

// derived-upstream: milescoviello/steelmc c3555bcf, `apex-analog/tests/keyboard.json`, "deep-actuation", "bindings" and "set-bindings"; the guard is in
// no recording there: `README.md` L452-L454 and L470-L472.
#[test]
fn the_reports_are_those_of_the_source() {
    let keys = |k: &[u8]| k.to_vec();
    assert_eq!(
        sent(&Ask::Seconds(keys(&[W, A, S, D]))),
        [0xB3, 2, 4, 0x1A, 0, 0, 0x04, 0, 0, 0x16, 0, 0, 0x07]
    );
    assert_eq!(sent(&Ask::Keys(SECOND, keys(&[W]))), [0xE3, 2, 1, 0x1A]);
    assert_eq!(sent(&Ask::Guards(keys(&[S]))), [0xB5, 1, 0x16]);
    assert_eq!(sent(&Ask::Bys(keys(&[S, D]))), [0xB6, 2, 0x16, 0, 0x07]);
    assert_eq!(sent(&Ask::Lasts), [0xB7]);
    let set = |w| sent(&Ask::Set(w));
    let second = |number, pair| Key {
        second: pair,
        ..Key::numbered(number)
    };
    let all = [W, A, S, D].map(|k| second(k, (0x8B, 0x80)));
    assert_eq!(
        set(Write::Seconds(all.to_vec())),
        [
            0x33, 2, 4, 0x1A, 0x8B, 0x80, 0x04, 0x8B, 0x80, 0x16, 0x8B, 0x80, 0x07, 0x8B, 0x80
        ]
    );
    let bottom = Write::Seconds(vec![second(S, BOTTOM)]);
    assert_eq!(set(bottom), [0x33, 2, 1, 0x16, 0xFF, 0xFF]);
    let guarded = Key {
        guarded: 1,
        by: 15,
        ..Key::numbered(S)
    };
    assert_eq!(set(Write::Guards(vec![guarded])), [0x35, 1, 0x16, 1]);
    assert_eq!(set(Write::Bys(vec![guarded])), [0x36, 1, 0x16, 15]);
    assert_eq!(set(Write::Lasts(1000)), [0x37, 0xE8, 3]);
}

use super::super::values::BOTTOM;

#[test]
fn a_keyboard_says_where_a_second_press_starts_and_what_is_guarded() {
    let mut board = Board::new();
    board.key(W).second = (84, 77);
    // Set by another program: none of the places of the maker's app.
    board.key(A).second = (139, 128);
    board.second[usize::from(W)] = [W, 0x51, 0x08, 0, 0, 0];
    (board.key(S).guarded, board.key(D).by) = (1, 0xF6);
    for product in [0x1640, 0x1610, 0x1614] {
        let now = board.read(product);
        let w = of(&now, W);
        assert_eq!(w.second, SecondPress::At(PressDepth(250)));
        // The first press is at 1.9 mm.
        assert_eq!(w.least, Some(PressDepth(200)));
        assert_eq!(
            (of(&now, A).second, of(&now, S).second),
            (SecondPress::Other, SecondPress::Bottom)
        );
        assert_eq!(
            (of(&now, S).guarded, of(&now, S).by),
            (true, Some(PressDepth(200)))
        );
        assert_eq!(
            of(&now, D).by,
            None,
            "a number below 0 is not shown as a depth"
        );
        let all = deeper(&now).unwrap();
        assert_eq!((all.lasts, all.not_tried), (500, product != 0x1640));
        assert_eq!((all.of(key(LEFT_WIN)), all.of(key(FN))), (None, None));
        let second = KeyPosition::in_layer(1, W);
        assert_eq!(
            now.map.action(second),
            KeyStroke::new(0, 8).map(KeyAction::Key)
        );
        assert_eq!(
            now.map.action(KeyPosition::in_layer(1, A)),
            Some(KeyAction::Off)
        );
        assert!(
            now.offers
                .iter()
                .any(|o| o.position == second && o.name == "Layer 2, W")
        );
        let backup = back_up(&now).unwrap();
        let text = serde_json::to_string(&backup).unwrap();
        assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), backup);
        assert_eq!(deeper_before(&backup), Some(all));
    }
}

#[test]
fn a_second_press_and_a_guard_are_changed_and_read_back() {
    let mut board = Board::new();
    let now = confirmed(board.deeper(0x1640, W, at_mm(30)));
    assert_eq!(of(&now, W).second, SecondPress::At(PressDepth(300)));
    assert_eq!(
        (board.key(W).second, board.changes()),
        ((128, 118), vec![0x33])
    );
    confirmed(board.deeper(0x1610, W, DeeperChange::Second(None)));
    assert_eq!(board.key(W).second, BOTTOM);
    confirmed(board.deeper(0x1614, S, DeeperChange::Guard(true)));
    confirmed(board.deeper(0x1640, S, DeeperChange::By(PressDepth(150))));
    let now = confirmed(board.deeper(0x1640, S, DeeperChange::Lasts(250)));
    assert_eq!(
        (of(&now, S).guarded, of(&now, S).by),
        (true, Some(PressDepth(150)))
    );
    assert_eq!((deeper(&now).unwrap().lasts, board.lasts), (250, 250));
    assert_eq!((board.key(D).guarded, board.key(D).by), (0, 20));
    // What the second press does.
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    let e = KeyChange::Key(KeyStroke::new(0, 0x08).unwrap());
    let place = KeyPosition::in_layer(1, W);
    let dialog = change(model(0x1640), 0, &mut backup, place, e, at(0)).unwrap();
    let now = confirmed(board.run(dialog));
    assert_eq!(board.second[usize::from(W)], [W, 0x51, 0x08, 0, 0, 0]);
    assert_eq!(board.does[usize::from(W)], [W, 0x51, W, 0, 0, 0]);
    let changes = changed(&backup, &now).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].position, changes[0].action),
        (place, KeyAction::Off)
    );
    let back = restore(model(0x1640), 0, &mut backup, at(60_000)).unwrap();
    confirmed(board.run(back));
    assert_eq!(board.second[usize::from(W)], [W, 0, 0, 0, 0, 0]);
}

#[test]
fn what_cannot_be_is_refused_before_anything_is_sent() {
    let mut board = Board::new();
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    for (number, bad) in [
        (LEFT_WIN, DeeperChange::Guard(true)),
        (FN, DeeperChange::Guard(true)),
        (0x29, at_mm(30)),
        (W, at_mm(41)),
        (W, DeeperChange::Second(Some(PressDepth(305)))),
        (W, DeeperChange::By(PressDepth(0))),
        (W, DeeperChange::By(PressDepth(410))),
        (W, DeeperChange::Lasts(0)),
        (W, DeeperChange::Lasts(1001)),
    ] {
        let dialog = change_deeper(model(0x1640), &mut backup, key(number), bad, at(0));
        assert!(dialog.is_err(), "{number:02x} {bad:?}");
    }
    for (layer, number) in [(1, LEFT_WIN), (1, 0x29), (1, FN), (2, W)] {
        let place = KeyPosition::in_layer(layer, number);
        let dialog = change(model(0x1640), 0, &mut backup, place, KeyChange::Off, at(0));
        assert!(dialog.is_err(), "{layer} {number:02x}");
    }
    // Neither at the first press nor above it: 1.9 mm.
    for tenths in [5, 19] {
        let outcome = board.deeper(0x1640, W, at_mm(tenths));
        assert!(
            matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(why)) if why.contains("further down")),
            "{outcome:?}"
        );
        assert_eq!(board.changes(), Vec::<u8>::new());
    }
}

// Coordinator, 2026-12-29: a later change of the first depth, also of several keys, must not break the second press without a word.
#[test]
fn a_first_press_never_goes_down_to_the_second_without_a_word() {
    let mut board = Board::new();
    confirmed(board.deeper(0x1640, W, at_mm(30)));
    for keys in [&[W][..], &[A, W, S]] {
        for tenths in [30, 35] {
            let outcome = board.depths(0x1640, keys, mm(tenths));
            assert!(
                matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(why)) if why.contains("second press")),
                "{outcome:?}"
            );
            assert_eq!(board.changes(), Vec::<u8>::new());
            assert_eq!((board.key(A).press, board.key(W).press), (50, 50));
        }
        confirmed(board.depths(0x1640, keys, mm(29)));
        confirmed(board.depths(0x1640, keys, mm(19)));
        assert_eq!(board.key(W).second, (128, 118));
    }
    // Rapid trigger does not move it.
    confirmed(board.depths(0x1640, &[W], DepthChange::Rapid(true)));
    // Without a second press the first goes everywhere.
    confirmed(board.depths(0x1640, &[A], mm(40)));
}

#[test]
fn the_originals_of_both_presses_go_back_in_an_order_that_works() {
    // The second press was at 1.0 mm and the first at 0.5; both are further down now, so that each is in the way of the other.
    let mut board = Board::new();
    let first = [(14, 12), (23, 20)];
    (board.key(W).press, board.key(W).release) = first[0];
    board.key(W).second = first[1];
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    confirmed(board.deeper(0x1640, W, DeeperChange::Second(None)));
    confirmed(board.depths(0x1640, &[W], mm(30)));
    confirmed(board.deeper(0x1640, W, at_mm(38)));
    let before = (board.key(W).press, board.key(W).second);
    assert_eq!(before, (128, (215, 197)));
    let put = DepthChange::Original;
    let dialog = change_depths(model(0x1640), &mut backup, &[key(W)], put, at(0)).unwrap();
    board.asked.clear();
    confirmed(board.run(dialog));
    let w = *board.key(W);
    assert_eq!([(w.press, w.release), w.second], first);
    assert_eq!(board.changes(), [0x33, 0x31, 0x33]);
}

#[test]
fn a_keyboard_that_does_not_answer_one_of_the_questions_has_none_of_it() {
    for silent in [0xB3, 0xB5, 0xB6, 0xB7] {
        let mut board = Board::new();
        board.without = Some(silent);
        let now = board.read(0x1610);
        assert_eq!(deeper(&now), None);
        assert!(now.offers.iter().all(|o| o.position.of_layer().0 == 0));
        assert_eq!(now.depths.len(), values::sensors().len());
        let mut backup = back_up(&now).unwrap();
        let text = serde_json::to_string(&backup).unwrap();
        assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), backup);
        let guard = DeeperChange::Guard(true);
        let refused = change_deeper(model(0x1610), &mut backup, key(W), guard, at(0));
        assert!(matches!(refused.err(), Some(NotChanged::ReadOnly(_))));
        // The rest is changed as before, and goes back.
        confirmed(board.depths(0x1610, &[W], mm(10)));
        let back = restore(model(0x1610), 0, &mut backup, at(60_000)).unwrap();
        confirmed(board.run(back));
        assert_eq!(board.key(W).press, 50);
        // It answers later: the copy gets what was never changed from here, unless another copy knows something else.
        board.without = None;
        let now = board.read(0x1610);
        let mut other = back_up(&now).unwrap();
        confirmed(board.deeper(0x1610, W, guard));
        let later = board.read(0x1610);
        assert!(backup.lacks(&later));
        assert!(!backup.clone().complete(&later, &[&other]));
        assert!(backup.complete(&now, &[&other]) && !backup.lacks(&later));
        assert_eq!(deeper_before(&backup), deeper(&now));
        assert!(!other.complete(&later, &[]));
    }
}

#[test]
fn an_answer_that_stops_after_a_change_is_told_only_when_it_is_about_that() {
    let mut board = Board::new();
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    board.without = Some(0xB7);
    let dialog = change_depths(model(0x1640), &mut backup, &[key(W)], mm(10), at(0));
    confirmed(board.run(dialog.unwrap()));
    // It does not answer before the change: then nothing is sent.
    let guard = DeeperChange::Guard(true);
    let dialog = change_deeper(model(0x1640), &mut backup, key(W), guard, at(60_000)).unwrap();
    board.asked.clear();
    let outcome = board.run(dialog);
    assert!(
        matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(_))),
        "{outcome:?}"
    );
    assert_eq!(board.changes(), Vec::<u8>::new());
}

#[test]
fn a_change_that_the_keyboard_ignores_is_said() {
    let mut board = Board::new();
    board.forgetful = true;
    for to in [
        at_mm(30),
        DeeperChange::Guard(true),
        DeeperChange::By(PressDepth(10)),
    ] {
        let outcome = board.deeper(0x1640, W, to);
        let KeyOutcome::Differs(_, wrong) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(wrong, [key(W)]);
    }
    assert!(DeeperKeys::LASTS.contains(&500));
}

// Written by Device Center itself as it was at e22d3cd4, before a copy had the second press, from the synthetic keyboard of these tests. What the file says
// is not what is tested: only that such a file on a person's disk still loads, and helps.
#[test]
fn a_copy_from_before_the_second_press_loads_and_gets_it_from_the_next_reading() {
    let file = include_str!("copy_before_second_press.json");
    let mut old: KeyBackup = serde_json::from_str(file).unwrap();
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        file,
        "nothing is lost"
    );
    assert_eq!(deeper_before(&old), None);
    let mut board = Board::new();
    let now = board.read(0x1640);
    assert!(old.lacks(&now) && old.complete(&now, &[]));
    assert!(!old.complete(&now, &[]), "it has all now");
    // How far down a second press must start depends on the first one, and that of the copy stays its own.
    let (had, has) = (deeper_before(&old).unwrap(), deeper(&now).unwrap());
    let what = |d: &KeyDeeper| (d.position, d.second, d.guarded, d.by);
    assert!(had.keys.iter().map(what).eq(has.keys.iter().map(what)));
    assert_eq!(had.lasts, has.lasts);
    let text = serde_json::to_string(&old).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), old);
}
