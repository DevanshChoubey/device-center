//! The number for letting go of a key, on whose meaning the sources disagree: tried on F alone, and set for one key at a time after a yes. The keyboard is
//! synthetic.

use super::trying::{look, read_with, send};
use super::*;
use crate::input::keys::{changed_bottoms, changed_let_go};
use crate::input::trial::{NotSent, Opened, Permit, Send, Trial};

const F: u8 = 27;
const G: u8 = 33;

fn board() -> Board {
    Board {
        may_let_go: true,
        ..Board::new()
    }
}

fn number(board: &Board, place: u8) -> u16 {
    u16::from_le_bytes(board.ends[0].as_chunks::<2>().0[usize::from(place)])
}

fn put(board: &mut Board, of: usize, place: u8, count: u16) {
    board.ends[of].as_chunks_mut::<2>().0[usize::from(place)] = count.to_le_bytes();
}

/// Changes something about F first.
type Spoil = fn(&mut Board);
type Memory = (Vec<u8>, Vec<u8>, Vec<u8>, [Vec<u8>; 2], [Vec<u8>; 2]);

fn everything(b: &Board) -> Memory {
    let (keys, modes, depths) = (b.keys.clone(), b.modes.clone(), b.depths.clone());
    (keys, modes, depths, b.steps.clone(), b.ends.clone())
}

fn yes(board: &mut Board) -> Vec<Opened> {
    vec![look(board, Trial::LetGo).before.unwrap().opened(1)]
}

fn to(depth: u16) -> DepthChange {
    DepthChange::LetGo(PressDepth(depth))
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

// What is on the closed way stays closed: only the permit for exactly these bytes lets such a report through.
#[test]
fn the_ordinary_way_never_takes_a_number_for_letting_go() {
    let report = magnetic::set_let_go(F, true, 100).unwrap();
    assert_eq!(report[..10], [0x65, 1, 0, F, 1, 0, 0, 0x7D, 100, 0]);
    let permit = |bytes: &[u8]| Permit::new(Trial::LetGo, bytes.to_vec());
    assert!(Frame::new(Family::RongYuan, report.clone()).is_err());
    assert!(permit(&report).frame(Family::RongYuan).is_ok());
    // All keys at once, a value behind the first, a place without a key, and another table.
    for (at, value) in [(2, 1), (10, 1), (3, 125), (1, 0xFB), (1, 0xFC)] {
        let mut other = report.clone();
        other[at] = value;
        other[7] = !other[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        assert!(permit(&other).frame(Family::RongYuan).is_err(), "{at}");
    }
    for count in [0, 9, 661, u16::MAX] {
        assert_eq!(magnetic::set_let_go(F, true, count), None);
    }
}

#[test]
fn a_trial_gives_f_another_number_and_the_old_one_goes_back() {
    for (id, firmware, per_mm) in [(FUN60_ULTRA, 0x0306, 100_u16), (4211, 0x0501, 200)] {
        let mut board = Board {
            may_let_go: true,
            ..Board::of(id, firmware)
        };
        let of = |hundredths: u16| hundredths * per_mm / 100;
        for place in 0..128 {
            put(&mut board, 0, place, of(280));
            put(&mut board, 1, place, of(30));
            board.depths.as_chunks_mut::<2>().0[usize::from(place)] = of(200).to_le_bytes();
        }
        let start = everything(&board);
        let seen = look(&mut board, Trial::LetGo);
        assert_eq!((seen.sent, seen.refused), (None, None));
        let before = seen.before.unwrap();
        assert_eq!(before.let_go().unwrap().thousandths(), 2800);
        assert_eq!(everything(&board), start);

        let tried = send(&mut board, &before, Send::Try(1));
        assert!(tried.has_it, "{tried:?}");
        assert_eq!(tried.sent.unwrap().len(), 12, "one report");
        assert_eq!((number(&board, F), number(&board, G)), (of(100), of(280)));
        assert_eq!((&board.sets[..], &board.stores[..]), (&[1][..], &[1][..]));

        // Also after the program was started again: from the file alone.
        let kept = serde_json::to_string(&before).unwrap();
        let before = serde_json::from_str(&kept).unwrap();
        let back = send(&mut board, &before, Send::Back);
        assert!(back.has_it, "{back:?}");
        assert_eq!(everything(&board), start);
        let again = send(&mut board, &before, Send::Back);
        assert!(again.has_it && again.sent.is_none());
    }
}

// The old number goes back whatever became of the key meanwhile, or F could go on typing.
#[test]
fn the_old_number_goes_back_also_when_the_key_is_in_use_since() {
    let mut board = board();
    let before = look(&mut board, Trial::LetGo).before.unwrap();
    assert!(send(&mut board, &before, Send::Try(1)).has_it);
    board.keys[usize::from(F) * 4 + 2] = 0x05;
    board.modes[usize::from(F)] = 0x80;
    put(&mut board, 1, F, 10);
    let back = send(&mut board, &before, Send::Back);
    assert!(back.has_it, "{back:?}");
    assert_eq!(
        (number(&board, F), board.modes[usize::from(F)]),
        (280, 0x80)
    );
}

#[test]
fn a_keyboard_that_does_not_keep_it_or_give_it_back_is_said_so() {
    let mut board = board();
    let before = look(&mut board, Trial::LetGo).before.unwrap();
    board.deaf_ends = true;
    let tried = send(&mut board, &before, Send::Try(1));
    assert!(!tried.has_it && tried.sent.is_some());
    board.deaf_ends = false;
    assert!(send(&mut board, &before, Send::Try(1)).has_it);
    board.deaf_ends = true;
    let back = send(&mut board, &before, Send::Back);
    assert!(!back.has_it && back.after.is_some());
}

#[test]
fn it_is_tried_only_where_a_difference_can_be_noticed() {
    let unfit: [(Spoil, NotSent); 7] = [
        (|b| b.keys[usize::from(F) * 4 + 2] = 5, NotSent::KeyInUse),
        (|b| b.modes[usize::from(F)] = 0x80, NotSent::KeyInUse),
        (|b| b.modes[usize::from(F)] = 7, NotSent::KeyInUse),
        (|b| put(b, 0, F, 100), NotSent::NothingToNotice),
        (|b| put(b, 0, F, 0), NotSent::NothingToNotice),
        (|b| put(b, 1, F, 340), NotSent::NothingToNotice),
        (
            |b| b.depths.as_chunks_mut::<2>().0[usize::from(F)] = [40, 0],
            NotSent::NothingToNotice,
        ),
    ];
    for (spoil, why) in unfit {
        let mut board = board();
        spoil(&mut board);
        let seen = look(&mut board, Trial::LetGo);
        assert_eq!((seen.before, seen.refused), (None, Some(why)));
        assert_eq!(board.sets, [0_u8; 0]);
    }
    // One that does not say it.
    let mut board = board();
    board.no_ends = true;
    let seen = look(&mut board, Trial::LetGo);
    assert_eq!((seen.before, seen.sent), (None, None));
    // Only on magnetic boards whose unit is known.
    assert!(can_try_let_go(FUN60_ULTRA, 0x0306) && can_try_let_go(4211, 0x0501));
    assert!(!can_try_let_go(FUN60_ULTRA, 0x0600) && !can_try_let_go(FUN60_ULTRA, 0));
    for old in all_boards().filter(|b| !b.magnetic) {
        assert!(old.ids.iter().all(|id| !can_try_let_go(*id, 0x0306)));
    }
}

#[test]
fn a_yes_opens_it_for_one_key_at_a_time_on_this_model_and_firmware() {
    let mut board = board();
    let opened = yes(&mut board);
    assert!(!read_with(&mut board, &[]).let_go);
    let reading = read_with(&mut board, &opened);
    assert!(reading.let_go);
    let mut backup = back_up(&reading).unwrap();
    let refused = Ok(KeyOutcome::Refused(NotChanged::Model));
    let without = ask(&mut board, &mut backup, (G, to(150)), &[], 0);
    assert_eq!(without, refused);
    let two = [KeyPosition(F.into()), KeyPosition(G.into())];
    let several = change_depths(&CABLE, &mut backup, &two, to(150), at(0)).err();
    assert_eq!(several, Some(NotChanged::NotPossible));
    // With the dead zone of 0.3 mm never more than 3.3 mm.
    for depth in [9, 331] {
        let far = ask(&mut board, &mut backup, (G, to(depth)), &opened, 0);
        assert_eq!(far, Err(NotChanged::Depth));
    }
    let far = ask(&mut board, &mut backup, (G, to(301)), &opened, 2500);
    assert_eq!(far, Ok(KeyOutcome::Refused(NotChanged::Depth)));
    // With rapid trigger it is not used.
    board.modes[usize::from(G)] = 0x80;
    let rapid = ask(&mut board, &mut backup, (G, to(150)), &opened, 5000);
    assert!(
        matches!(rapid, Ok(KeyOutcome::Refused(NotChanged::ReadOnly(_)))),
        "{rapid:?}"
    );
    board.modes[usize::from(G)] = 0;
    assert_eq!(board.sets, [0_u8; 0]);
    let done = ask(&mut board, &mut backup, (G, to(150)), &opened, 10_000);
    assert!(matches!(done, Ok(KeyOutcome::Confirmed(_))), "{done:?}");
    assert_eq!((number(&board, G), number(&board, F)), (150, 280));

    board.firmware = 0x0307;
    assert!(!read_with(&mut board, &opened).let_go);
    let other = ask(&mut board, &mut backup, (G, to(200)), &opened, 15_000);
    assert_eq!(other, refused);
}

#[test]
fn what_was_set_from_here_goes_back_and_nothing_else() {
    let mut board = board();
    let opened = yes(&mut board);
    let start = everything(&board);
    let mut backup = back_up_of(&mut board);
    ask(&mut board, &mut backup, (G, to(150)), &opened, 0).unwrap();
    let zone = DepthChange::Bottom(PressDepth(100));
    ask(&mut board, &mut backup, (G, zone), &[], 5000).unwrap();
    // Another program changed it for F: that is not ours.
    put(&mut board, 0, F, 200);
    let reading = read_with(&mut board, &[]);
    let of = |all: Vec<(KeyPosition, RapidMove)>| -> Vec<(u16, u16)> {
        all.iter().map(|(k, m)| (k.0, m.count)).collect()
    };
    let g = u16::from(G);
    let changed = of(changed_let_go(&backup, &reading).unwrap());
    assert_eq!(changed, [(g, 280)]);
    assert_eq!(of(changed_bottoms(&backup, &reading).unwrap()), [(g, 30)]);

    // The copy keeps it on the disk, and it goes back also once the setting is closed again.
    let text = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&text).unwrap();
    let back = ask(
        &mut board,
        &mut backup,
        (G, DepthChange::Original),
        &[],
        10_000,
    );
    assert!(matches!(back, Ok(KeyOutcome::Confirmed(_))), "{back:?}");
    assert_eq!((number(&board, G), number(&board, F)), (280, 200));
    ask(&mut board, &mut backup, (G, to(120)), &opened, 15_000).unwrap();
    let talk = restore(&CABLE, 0, &mut backup, at(20_000)).unwrap();
    let outcome = board.talk(talk);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(number(&board, F), 200);
    put(&mut board, 0, F, 280);
    assert_eq!(everything(&board), start);
}
