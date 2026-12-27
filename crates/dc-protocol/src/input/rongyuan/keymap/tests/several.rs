//! Several keys changed at once. What a report looks like, and what a keyboard does with one that says "store" and one that does
//! not, is in the tests beside this. The keyboard is synthetic.

use dc_core::input_keys::RapidDistances;

use super::*;

const W: u8 = 14;
const A: u8 = 9;
const S: u8 = 15;
const D: u8 = 21;
const WASD: [u8; 4] = [W, A, S, D];

fn places(keys: &[u8]) -> Vec<KeyPosition> {
    keys.iter().map(|k| KeyPosition::from(*k)).collect()
}

/// Asks for `change` of `keys`, `ms` after the first change, and gives how it ended.
fn ask(
    board: &mut Board,
    backup: &mut KeyBackup,
    keys: &[u8],
    change: DepthChange,
    ms: i64,
) -> KeyOutcome {
    board.sets.clear();
    board.stores.clear();
    let talk = change_depths(&CABLE, backup, &places(keys), change, at(ms));
    board.talk(talk.unwrap())
}

fn to(depth: u16) -> DepthChange {
    DepthChange::To(PressDepth(depth))
}

fn set_depth_of(board: &mut Board, place: u8, count: u16) {
    let (depths, _) = board.depths.as_chunks_mut::<2>();
    depths[usize::from(place)] = count.to_le_bytes();
}

fn everything(board: &Board) -> (Vec<u8>, Vec<u8>, Vec<u8>, [Vec<u8>; 2]) {
    let b = board;
    (
        b.keys.clone(),
        b.depths.clone(),
        b.modes.clone(),
        b.steps.clone(),
    )
}

#[test]
fn four_keys_get_a_depth_with_one_store_and_go_back_each_to_its_own() {
    let mut board = Board::new();
    set_depth_of(&mut board, W, 120);
    set_depth_of(&mut board, D, 310);
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, &WASD, to(80), 0);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    for key in WASD {
        assert_eq!(depth_of(&board, usize::from(key)), 80);
    }
    let other = (0..128).filter(|k| depth_of(&board, *k) != 200).count();
    assert_eq!(other, 4, "only these four");
    // The keyboard writes its memory only when a report says so: once for all four.
    assert_eq!((board.sets.len(), board.stores.as_slice()), (4, &[0][..]));
    let back = ask(
        &mut board,
        &mut backup,
        &WASD,
        DepthChange::Original,
        10_000,
    );
    assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
    assert_eq!(everything(&board), before);
}

#[test]
fn only_the_keys_that_are_not_so_already_are_written() {
    let mut board = Board::new();
    set_depth_of(&mut board, A, 80);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, &WASD, to(80), 0);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(board.sets.len(), 3);
}

#[test]
fn the_key_that_did_not_take_it_is_named() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.deaf_key = Some(D);
    let KeyOutcome::Differs(now, wrong) = ask(&mut board, &mut backup, &WASD, to(80), 0) else {
        panic!("one key did not take it");
    };
    assert_eq!(wrong, places(&[D]));
    let depth = |k: u8| now.depths.iter().find(|d| d.position == k.into());
    assert_eq!(depth(W).unwrap().press, PressDepth(80));
    assert_eq!(depth(D).unwrap().press, PressDepth(200));
}

#[test]
fn distances_and_rapid_trigger_of_four_keys_go_out_and_back() {
    let mut board = Board::new();
    board.steps = [vec![0; 256], vec![0; 256]];
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    // Without distances it is not turned on, for none of them.
    let refused = ask(&mut board, &mut backup, &WASD, RAPID_ON, 0);
    assert_eq!(refused, KeyOutcome::Refused(NotChanged::Steps));
    assert_eq!(board.sets.len(), 0);
    let both = DepthChange::Distances(RapidDistances::both(PressDepth(20)));
    for (ms, change) in [(10_000, both), (20_000, RAPID_ON)] {
        let outcome = ask(&mut board, &mut backup, &WASD, change, ms);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    }
    let fast = (0..128).filter(|k| board.modes[*k] == 0x80);
    assert_eq!(fast.collect::<Vec<_>>(), [9, 14, 15, 21]);
    // The keyboard of these tests panics when a key ever has rapid trigger with a distance of 0.
    let back = ask(
        &mut board,
        &mut backup,
        &WASD,
        DepthChange::Original,
        30_000,
    );
    assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
    assert_eq!(everything(&board), before);
}

#[test]
fn one_key_that_cannot_be_changed_stops_all_of_them_before_anything_is_sent() {
    let mut board = Board::of(4211, 0x0501);
    let mut backup = back_up_of(&mut board);
    let mut refused = |keys: &[u8], change| {
        change_depths(&CABLE, &mut backup, &places(keys), change, at(0)).err()
    };
    // Fn, a place without a key, a depth it does not take, and no key at all.
    assert_eq!(
        refused(&[W, 65], to(100)),
        Some(NotChanged::ReadOnly(super::super::FN))
    );
    assert_eq!(refused(&[W, 80], to(100)), Some(NotChanged::NoSuchKey));
    assert_eq!(refused(&WASD, to(331)), Some(NotChanged::Depth));
    assert_eq!(refused(&[], to(100)), Some(NotChanged::NoSuchKey));
    board.modes[usize::from(S)] = 2;
    let outcome = ask(&mut board, &mut backup, &WASD, to(150), 0);
    let by_press = KeyOutcome::Refused(NotChanged::ReadOnly(BY_PRESS));
    assert_eq!(outcome, by_press);
    assert_eq!(board.sets.len(), 0);
}

#[test]
fn every_key_of_a_keyboard_at_once_is_one_store_and_one_change_of_the_day() {
    let mut board = Board::of(4211, 0x0501);
    let mut backup = back_up_of(&mut board);
    let keys = super::super::board(4211).unwrap();
    let all: Vec<u8> = keys
        .keys()
        .map(|k| k.0)
        .filter(|k| keys.can_change(*k))
        .collect();
    let outcome = ask(&mut board, &mut backup, &all, to(150), 0);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(
        (board.sets.len(), board.stores.as_slice()),
        (all.len(), &[0][..])
    );
    assert!(all.iter().all(|k| depth_of(&board, usize::from(*k)) == 300));
    assert_eq!(depth_of(&board, 65), 200, "Fn stays");
    let now = at(5_000);
    assert!(backup.has_left(crate::input::keys::MOST_A_DAY as usize - 1, now));
}

/// Runs `talk` until `reports` reports of a change went out, and then hears no more of it.
fn cut_off(board: &mut Board, mut talk: Box<dyn KeyDialog>, reports: usize) -> KeyOutcome {
    let mut last = vec![0; REPORT];
    while board.sets.len() < reports
        && let Some(next) = talk.next()
    {
        last = board.respond(next.frame.unwrap().bytes(), &last);
        if next.read {
            talk.answer(&last);
        }
    }
    talk.outcome()
}

// Until a report says to store, the values are in the keyboard and not in effect (dniminenn/sharkfin fc754f09, docs/PROTOCOL.md L700
// to L703). No source says whether they can be read then: this keyboard shows them, which is the worse of the two.
#[test]
fn a_round_that_was_cut_off_is_stored_by_the_next_one() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.sets.clear();
    let talk = change_depths(&CABLE, &mut backup, &places(&WASD), to(80), at(0)).unwrap();
    assert!(backup.is_cut_off(), "it is kept before anything is sent");
    let outcome = cut_off(&mut board, talk, 2);
    assert!(matches!(outcome, KeyOutcome::NotRead(_)), "{outcome:?}");
    assert_eq!((board.stores.len(), depth_of(&board, 9)), (0, 200));

    // The keyboard says 0.8 mm for all four, and nothing would be left to write.
    for key in WASD {
        set_depth_of(&mut board, key, 80);
    }
    let outcome = ask(&mut board, &mut backup, &WASD, to(80), 10_000);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(board.stores, [0], "it is stored now");
    backup.round_ended();
    let again = ask(&mut board, &mut backup, &WASD, to(80), 20_000);
    assert!(matches!(again, KeyOutcome::Read(_)), "{again:?}");
}

#[test]
fn putting_all_back_stores_after_a_round_that_was_cut_off() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let _ = change_depths(&CABLE, &mut backup, &places(&WASD), to(80), at(0)).unwrap();
    let talk = restore(&CABLE, 0, &mut backup, at(10_000)).unwrap();
    let outcome = board.talk(talk);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(board.stores, [0]);
}

#[test]
fn only_between_the_reports_of_one_store_it_must_go_on() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let both = DepthChange::Distances(RapidDistances::both(PressDepth(20)));
    let mut talk = change_depths(&CABLE, &mut backup, &places(&[W, A]), both, at(0)).unwrap();
    let mut last = vec![0; REPORT];
    let mut before_each = Vec::new();
    loop {
        let in_a_round = talk.is_in_a_round();
        let Some(next) = talk.next() else { break };
        let frame = next.frame.unwrap();
        if frame.bytes()[0] == magnetic::SET {
            before_each.push(in_a_round);
        } else {
            assert!(!in_a_round, "a question can always wait");
        }
        last = board.respond(frame.bytes(), &last);
        if next.read {
            talk.answer(&last);
        }
    }
    // The two tables of distances are stored together, with the last report.
    assert_eq!(before_each, [false, true, true, true]);
    assert_eq!(board.stores.len(), 1);
}

#[test]
fn a_copy_keeps_that_a_round_was_cut_off_and_an_older_one_has_none() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let old = serde_json::to_string(&backup).unwrap();
    assert!(!old.contains("cut_off"));
    let _ = change_depths(&CABLE, &mut backup, &places(&[W]), to(80), at(0)).unwrap();
    assert!(
        !backup.is_cut_off(),
        "one key is stored with its only report"
    );
    let _ = change_depths(&CABLE, &mut backup, &places(&WASD), to(80), at(5_000)).unwrap();
    let text = serde_json::to_string(&backup).unwrap();
    let read: KeyBackup = serde_json::from_str(&text).unwrap();
    assert!(read.is_cut_off());
}
