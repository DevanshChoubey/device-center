//! The dead zone at the top of a key, which one reading found in the firmware of one model only: tried on F, and set for one key at a time after a yes. The
//! keyboard is synthetic.

use super::trying::{look, read_with, send};
use super::*;
use crate::input::keys::{changed_depths, changed_tops};
use crate::input::trial::{NotSent, Opened, Permit, Send, Trial};

const F: u8 = 27;
const G: u8 = 33;
const NEWER: u16 = 0x0401;

fn board() -> Board {
    board_with(2949, NEWER, 200)
}

/// With every key pressed at `depth` counts and no dead zone at the top.
fn board_with(id: u32, firmware: u16, depth: u16) -> Board {
    Board {
        tops: Some(vec![0; 128]),
        depths: depth.to_le_bytes().repeat(128),
        ..Board::of(id, firmware)
    }
}

fn top(board: &Board, place: u8) -> u8 {
    board.tops.as_ref().unwrap()[usize::from(place)]
}

fn put(board: &mut Board, place: u8, zone: u8) {
    board.tops.as_mut().unwrap()[usize::from(place)] = zone;
}

fn yes(board: &mut Board) -> Vec<Opened> {
    vec![look(board, Trial::Top).before.unwrap().opened(1)]
}

fn to(depth: u16) -> DepthChange {
    DepthChange::Top(PressDepth(depth))
}

fn ask(
    board: &mut Board,
    backup: &mut KeyBackup,
    (key, change): (u8, DepthChange),
    opened: &[Opened],
    ms: i64,
) -> Result<KeyOutcome, NotChanged> {
    let mut talk = change_depth(&CABLE, backup, key.into(), change, at(ms))?;
    talk.open(opened);
    Ok(board.talk(talk))
}

// derived-upstream: hallboard e44694eb hallboard/magnet.py L317-L332 and PlayerintheBUG e805f865 ui/PROTOCOLLO.md L90 and L98-L100: 65, FB, one byte.
#[test]
fn the_ordinary_way_never_takes_a_dead_zone_at_the_top() {
    let report = magnetic::set_top(F, true, 100).unwrap();
    assert_eq!(report[..10], [0x65, 0xFB, 0, F, 1, 0, 0, 0x83, 100, 0]);
    let permit = |trial, bytes: &[u8]| {
        Permit::new(trial, bytes.to_vec())
            .frame(Family::RongYuan)
            .is_ok()
    };
    assert!(Frame::new(Family::RongYuan, report.clone()).is_err());
    assert!(permit(Trial::Top, &report) && !permit(Trial::LetGo, &report));
    for (at, value) in [(2, 1), (9, 1), (3, 125), (1, 0xFC), (1, 0xFE)] {
        let mut other = report.clone();
        other[at] = value;
        other[7] = !other[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        assert!(!permit(Trial::Top, &other), "{at}");
    }
    assert_eq!(magnetic::set_top(F, true, 201), None);
}

#[test]
fn it_is_there_only_with_firmware_that_has_the_table() {
    assert!(can_try_top(2949, 0x0400) && can_try_top(4211, 0x0501));
    assert!(!can_try_top(2949, 0x03FF) && !can_try_top(2949, 0x0600));
    for old in all_boards().filter(|b| !b.magnetic) {
        assert!(old.ids.iter().all(|id| !can_try_top(*id, NEWER)));
    }
    // An ordinary reading never asks for it: this one would give no answer.
    let mut board = board();
    board.tops = None;
    let reading = read_with(&mut board, &[]);
    assert!(!reading.top && reading.jobs.any());
    assert!(reading.depths.iter().all(|d| d.ends.unwrap().top.is_none()));
}

#[test]
fn a_trial_gives_f_both_values_and_both_go_back() {
    for (id, firmware, per_mm) in [(2949, NEWER, 100_u16), (4211, 0x0501, 200)] {
        let of = |hundredths: u16| hundredths * per_mm / 100;
        let mut board = board_with(id, firmware, of(200));
        for number in 0..2 {
            board.ends[number] = of([280, 30][number]).to_le_bytes().repeat(128);
        }
        let start = (
            board.depths.clone(),
            board.tops.clone(),
            board.modes.clone(),
        );
        let seen = look(&mut board, Trial::Top);
        assert_eq!((seen.sent, seen.refused), (None, None));
        let before = seen.before.unwrap();
        let (press, zone) = before.top().unwrap();
        assert_eq!((press.thousandths(), zone.thousandths()), (2000, 0));

        let tried = send(&mut board, &before, Send::Try(1));
        assert!(tried.has_it, "{tried:?}");
        assert_eq!(tried.sent.unwrap().len(), 24, "two reports");
        assert_eq!(depth_of(&board, F.into()), of(30));
        assert_eq!(u16::from(top(&board, F)), of(100));
        assert_eq!((depth_of(&board, G.into()), top(&board, G)), (of(200), 0));

        let kept = serde_json::to_string(&before).unwrap();
        let before = serde_json::from_str(&kept).unwrap();
        let back = send(&mut board, &before, Send::Back);
        assert!(back.has_it, "{back:?}");
        assert_eq!(
            (
                board.depths.clone(),
                board.tops.clone(),
                board.modes.clone()
            ),
            start
        );
    }
}

#[test]
fn it_is_not_back_while_one_of_the_two_is_missing() {
    let mut board = board();
    let before = look(&mut board, Trial::Top).before.unwrap();
    assert!(send(&mut board, &before, Send::Try(1)).has_it);
    board.deaf_tops = true;
    let back = send(&mut board, &before, Send::Back);
    assert!(!back.has_it && back.after.is_some());
    assert_eq!((depth_of(&board, F.into()), top(&board, F)), (200, 100));
    (board.deaf_tops, board.deaf_key) = (false, Some(F));
    assert!(
        send(&mut board, &before, Send::Back).has_it,
        "the rest of it"
    );
    assert!(
        !send(&mut board, &before, Send::Try(1)).has_it,
        "the depth is missing"
    );
    let back = send(&mut board, &before, Send::Back);
    assert!(back.has_it, "{back:?}");
}

#[test]
fn a_keyboard_that_does_not_make_sense_is_not_written_to() {
    let mut silent = board();
    silent.tops = None;
    let seen = look(&mut silent, Trial::Top);
    assert_eq!((seen.before, seen.sent), (None, None));
    let unfit: [(u8, u8, NotSent); 3] = [
        (G, 101, NotSent::AnotherForm),
        (F, 0xFF, NotSent::AnotherForm),
        (F, 80, NotSent::NothingToNotice),
    ];
    for (place, zone, why) in unfit {
        let mut board = board();
        put(&mut board, place, zone);
        let seen = look(&mut board, Trial::Top);
        assert_eq!((seen.before, seen.refused), (None, Some(why)));
        assert_eq!(board.sets, [0_u8; 0]);
    }
    let mut busy = board();
    busy.modes[usize::from(F)] = 0x80;
    let seen = look(&mut busy, Trial::Top);
    assert_eq!((seen.before, seen.refused), (None, Some(NotSent::KeyInUse)));
}

/// A keyboard with two bytes for each dead zone at the top, all of them `zones` over and over.
fn wide(zones: &[u8]) -> Board {
    let all = zones.iter().flat_map(|z| [*z, 0]).cycle().take(256);
    Board {
        tops: Some(all.collect()),
        wide_tops: true,
        ..board()
    }
}

// monsgeek-akko-linux, `docs/PROTOCOL.md` L370, has two bytes a key there, three other readings one.
#[test]
fn a_table_that_can_have_two_bytes_a_key_is_not_written_to() {
    for zones in [&[20_u8][..], &[0, 20, 0, 0, 35], &[100]] {
        let mut board = wide(zones);
        let seen = look(&mut board, Trial::Top);
        let refused = Some(NotSent::AnotherForm);
        assert_eq!((seen.before, seen.refused), (None, refused), "{zones:?}");
        assert_eq!(board.sets, [0_u8; 0]);
    }
    // One byte a key, the same everywhere.
    let mut board = board();
    board.tops = Some(vec![20; 128]);
    let before = look(&mut board, Trial::Top).before.unwrap();
    assert!(send(&mut board, &before, Send::Try(1)).has_it);
    assert!(send(&mut board, &before, Send::Back).has_it);
    assert_eq!(board.tops, Some(vec![20; 128]));
}

#[test]
fn two_bytes_a_key_that_show_only_after_the_change_are_not_taken_and_go_back() {
    // Also when the depth was not taken: then only the dead zone has changed.
    for deaf in [None, Some(F)] {
        let mut board = wide(&[0]);
        let start = board.tops.clone();
        let before = look(&mut board, Trial::Top).before.unwrap();
        board.deaf_key = deaf;
        let tried = send(&mut board, &before, Send::Try(1));
        assert!(!tried.has_it, "{tried:?}");
        assert_eq!(board.tops.as_ref().unwrap()[usize::from(F) * 2], 100);
        assert_ne!(
            tried.after.unwrap(),
            before.old,
            "something is not as before"
        );

        board.deaf_tops = true;
        assert!(!send(&mut board, &before, Send::Back).has_it);
        board.deaf_tops = false;
        let back = send(&mut board, &before, Send::Back);
        assert!(back.has_it, "{back:?}");
        assert_eq!(board.tops, start);
        assert_eq!(depth_of(&board, F.into()), 200);
    }
}

#[test]
fn a_yes_opens_it_for_one_key_and_what_was_set_goes_back() {
    let mut board = board();
    put(&mut board, G, 10);
    // The first copy is from before the yes: it knows nothing of it.
    let mut backup = back_up_of(&mut board);
    let opened = yes(&mut board);
    let lacking = ask(&mut board, &mut backup, (G, to(50)), &opened, 0);
    assert_eq!(lacking, Err(NotChanged::NoWayBack));
    let reading = read_with(&mut board, &opened);
    assert!(reading.top && backup.lacks(&reading) && backup.complete(&reading, &[]));

    let refused = Ok(KeyOutcome::Refused(NotChanged::Model));
    assert_eq!(ask(&mut board, &mut backup, (G, to(50)), &[], 0), refused);
    let two = [KeyPosition(F.into()), KeyPosition(G.into())];
    let several = change_depths(&CABLE, &mut backup, &two, to(50), at(0)).err();
    assert_eq!(several, Some(NotChanged::NotPossible));
    let far = ask(&mut board, &mut backup, (G, to(101)), &opened, 0);
    assert_eq!(far, Err(NotChanged::Depth));
    let done = ask(&mut board, &mut backup, (G, to(50)), &opened, 5000);
    assert!(matches!(done, Ok(KeyOutcome::Confirmed(_))), "{done:?}");
    assert_eq!((top(&board, G), depth_of(&board, G.into())), (50, 200));

    // Another program changed the one of F: that is not ours. Closed again, ours goes back all the same.
    put(&mut board, F, 20);
    let text = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&text).unwrap();
    let reading = read_with(&mut board, &opened);
    let changed = changed_tops(&backup, &reading).unwrap();
    assert_eq!(
        (changed.len(), changed[0].0, changed[0].1.count),
        (1, KeyPosition(G.into()), 10)
    );
    assert_eq!(changed_depths(&backup, &reading), Ok(Vec::new()));
    let back = ask(
        &mut board,
        &mut backup,
        (G, DepthChange::Original),
        &[],
        10_000,
    );
    assert!(matches!(back, Ok(KeyOutcome::Confirmed(_))), "{back:?}");
    assert_eq!((top(&board, G), top(&board, F)), (10, 20));
    ask(&mut board, &mut backup, (G, to(70)), &opened, 15_000).unwrap();
    let talk = restore(&CABLE, 0, &mut backup, at(20_000)).unwrap();
    let outcome = board.talk(talk);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!((top(&board, G), top(&board, F)), (10, 20));
    // One that does not say it any more is not called back.
    ask(&mut board, &mut backup, (G, to(70)), &opened, 25_000).unwrap();
    board.tops = None;
    let talk = restore(&CABLE, 0, &mut backup, at(30_000)).unwrap();
    assert_eq!(board.talk(talk), KeyOutcome::NotRead(ReadError::NoReply));
}
