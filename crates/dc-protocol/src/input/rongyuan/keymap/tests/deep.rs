//! A key that does several things by depth. The keyboard is synthetic, and fails the test when something of it is changed while it is in use.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthKey, DepthPoints, NoDepth};
use dc_core::input_keys::{JobChange, KeyJob};

use super::super::deep::{KNOWN, can_be};
use super::*;
use crate::input::keys::{change_job, changed_jobs};

use DepthDoes::{LetGo, Nothing, Press, Tap};

const M1: u32 = 2949;
const W: u8 = 14;
const SHIFT: u8 = 2;

fn board() -> Board {
    Board::of(M1, 0x0407)
}

fn typed(modifiers: u8, usage: u8, does: [DepthDoes; 4]) -> DepthKey {
    let key = KeyStroke::new(modifiers, usage).unwrap();
    DepthKey { key, does }
}

fn job((first, second): (u16, u16), keys: &[DepthKey]) -> ByDepth {
    let mut keys = keys.iter().copied();
    ByDepth {
        points: Some(DepthPoints {
            first: PressDepth(first),
            second: PressDepth(second),
        }),
        keys: [(); 4].map(|()| keys.next()),
    }
}

/// Walk, and run when it is all the way down.
fn run() -> ByDepth {
    let walk = typed(0, 0x1A, [Press, Nothing, Nothing, LetGo]);
    let run = typed(SHIFT, 0, [Nothing, Press, LetGo, Nothing]);
    job((80, 300), &[walk, run])
}

fn ask(board: &mut Board, backup: &mut KeyBackup, change: JobChange, ms: i64) -> KeyOutcome {
    (board.sets, board.stores) = (Vec::new(), Vec::new());
    let talk = change_job(&CABLE, backup, W.into(), change, at(ms));
    board.talk(talk.unwrap())
}

fn wants(job: ByDepth) -> JobChange {
    JobChange::Use(KeyJob::ByDepth(job))
}

fn job_of(outcome: &KeyOutcome) -> KeyJob {
    let (KeyOutcome::Confirmed(reading) | KeyOutcome::Read(reading)) = outcome else {
        panic!("{outcome:?}");
    };
    let depth = reading.depths.iter().find(|d| d.position == W.into());
    depth.unwrap().job.unwrap()
}

type Memory = [Vec<u8>; 8];

fn everything(b: &Board) -> Memory {
    let [third, fourth] = b.layers.clone();
    [
        b.keys.clone(),
        b.modes.clone(),
        b.depths.clone(),
        b.taps.clone(),
        b.firsts.clone(),
        b.does.clone(),
        third,
        fourth,
    ]
}

/// The four bytes for what happens to the four keys.
fn rows(board: &Board) -> [u8; 4] {
    let rows = board.does.as_chunks::<128>().0;
    [0, 1, 2, 3].map(|row| rows[row][usize::from(W)])
}

// derived-upstream: sharkfin 717b5fc, docs/PROTOCOL.md L666-L690 and L731: 65, 4 with two bytes, 65, 8 with four, and 0A with the layer in byte 6. The checksum
// is that of every report.
#[test]
fn the_reports_are_the_ones_of_the_sources() {
    let passes = |r: &[u8]| Frame::new(Family::RongYuan, r.to_vec()).is_ok();
    let first = magnetic::set_first(W, false, 80).unwrap();
    assert_eq!(first[..10], [0x65, 4, 0, W, 0, 0, 0, 0x88, 80, 0]);
    let does = magnetic::set_does(W, true, [0x2F, 0x08, 0, 0]).unwrap();
    assert_eq!(does[..12], [0x65, 8, 0, W, 1, 0, 0, 0x83, 0x2F, 0x08, 0, 0]);
    let key = super::super::jobs::set_layer(2, (0, W), true, [0, 0, 0xE1, 0]);
    assert_eq!(key[..12], [0x0A, 0, W, 0, 0, 1, 2, 0xE4, 0, 0, 0xE1, 0]);
    let mode = magnetic::set_byte(7, W, true, 0x82);
    assert!([first, does, key, mode].iter().all(|r| passes(r)));
}

#[test]
fn what_would_stay_pressed_and_what_no_source_writes_does_not_pass_the_guard() {
    let passes = |r: Vec<u8>| Frame::new(Family::RongYuan, r).is_ok();
    let does = |does: [u8; 4]| {
        let mut report = magnetic::set_does(W, true, [0; 4]).unwrap();
        report[8..12].copy_from_slice(&does);
        report
    };
    for byte in 0..=u8::MAX {
        // Pressed at the last moment, 2 or 3 in the highest bits, nothing would let it go.
        assert_eq!(can_be(byte), byte < 0x80);
        for row in 0..4 {
            let mut four = [0; 4];
            four[row] = byte;
            assert_eq!(passes(does(four)), byte < 0x80, "{byte:02X}");
        }
    }
    let mut longer = does([1, 0, 0, 0]);
    longer[12] = 1;
    assert!(!passes(longer));
    // 0.49 mm, and 5.01 mm in halves. A key of the layers is one key: no combination, no media key, no macro.
    assert!(magnetic::set_first(W, true, 49).is_none());
    assert!(magnetic::set_first(W, true, 501).is_none());
    for value in [
        [0, 0xE0, 4, 0],
        [3, 0, 0xE9, 0],
        [9, 0, 1, 0],
        [0x0A, 1, 0, 0],
    ] {
        for layer in [2, 3] {
            assert!(!passes(super::super::jobs::set_layer(
                layer,
                (0, W),
                true,
                value
            )));
        }
    }
}

#[test]
fn every_model_names_its_source() {
    for known in KNOWN {
        assert!(known.source.contains(" L") && known.source.contains("firmware"));
        let (from, to) = known.firmware;
        assert!(super::super::deep::can(known.id, from).is_some());
        assert!(super::super::deep::can(known.id, to).is_none());
    }
    // The others: the readings differ on the second point.
    for (id, firmware) in [(FUN60_ULTRA, 0x0306), (4211, 0x0501)] {
        assert!(super::super::jobs::are_known(id, firmware));
        let mut board = Board::of(id, firmware);
        let KeyOutcome::Read(reading) = board.run() else {
            panic!("not read");
        };
        assert_eq!(reading.jobs.by_depth, None);
        assert!(reading.raw_depths.iter().all(|d| d.deep.is_none()));
        let mut backup = back_up(&reading).unwrap();
        let refused = ask(&mut board, &mut backup, wants(run()), 0);
        assert_eq!(refused, KeyOutcome::Refused(NotChanged::Model));
        assert_eq!(board.sets, [0; 0]);
    }
}

// derived-upstream: a hold from the first point down to the first one up is 3, 3, 2, 0 and one from the second down to the second up 0, 2, 0, 0, from the lowest
// bits up (sharkfin 717b5fc, app/src/lib/dks.ts `encodeDks`).
#[test]
fn everything_of_it_is_there_before_its_mode_and_goes_after_it() {
    let mut board = board();
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, wants(run()), 0);
    assert_eq!(job_of(&outcome), KeyJob::ByDepth(run()));
    assert_eq!(rows(&board), [0b00_10_11_11, 0b00_00_10_00, 0, 0]);
    assert_eq!(board.sets, [0, 4, 8, 7]);
    assert_eq!(board.stores, [0, 4, 8, 7]);
    let at = usize::from(W);
    assert_eq!(board.modes[at], 2);
    assert_eq!(board.taps.as_chunks::<4>().0[at], [0, 0, 0xE1, 0]);
    assert_eq!(board.firsts.as_chunks::<2>().0[at], [80, 0]);
    assert_eq!(depth_of(&board, at), 300);
    // What the key types itself is never written.
    assert_eq!(board.keys, before[0]);
    let KeyOutcome::Confirmed(reading) = &outcome else {
        panic!("{outcome:?}");
    };
    let changed = changed_jobs(&backup, reading).unwrap();
    assert_eq!(changed, [(W.into(), KeyJob::None)]);
    // Another job, or another one by depth, only once this is off.
    let taken = ask(&mut board, &mut backup, wants(run()), 5_000);
    assert!(matches!(
        taken,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));

    let outcome = ask(&mut board, &mut backup, JobChange::Off, 10_000);
    assert_eq!(job_of(&outcome), KeyJob::None);
    assert_eq!(board.sets.first(), Some(&7), "{:?}", board.sets);
    assert_eq!(everything(&board), before);
}

// What the maker's app left there of an earlier job, though the key has none now.
#[test]
fn taken_off_it_has_exactly_the_bytes_of_before() {
    let mut board = board();
    let at = usize::from(W);
    let (rows, _) = board.does.as_chunks_mut::<128>();
    for (row, byte) in rows.iter_mut().zip([0x05, 0x2F, 0x40, 0x01]) {
        row[at] = byte;
    }
    board.firsts.as_chunks_mut::<2>().0[at] = [120, 0];
    board.taps.as_chunks_mut::<4>().0[at] = [3, 0, 0xE9, 0];
    board.layers[1].as_chunks_mut::<4>().0[at] = [0, 0, 0x07, 0];
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, wants(run()), 0);
    assert_eq!(job_of(&outcome), KeyJob::ByDepth(run()));
    let outcome = ask(&mut board, &mut backup, JobChange::Off, 10_000);
    assert_eq!(job_of(&outcome), KeyJob::None);
    assert_eq!(everything(&board), before);
}

#[test]
fn a_key_types_three_others_beside_its_own() {
    let mut board = board();
    let mut backup = back_up_of(&mut board);
    let tap = |usage| typed(0, usage, [Tap, Nothing, Nothing, Nothing]);
    let own = typed(0, 0x1A, [Nothing, Nothing, Nothing, Tap]);
    let four = job((50, 320), &[tap(4), tap(5), own, tap(6)]);
    let outcome = ask(&mut board, &mut backup, wants(four), 0);
    let KeyJob::ByDepth(now) = job_of(&outcome) else {
        panic!("{outcome:?}");
    };
    assert!(now.is_like(&four), "{now:?}");
    assert_eq!(rows(&board), [0x40, 1, 1, 1]);
    let layer = |i: usize| board.layers[i].as_chunks::<4>().0[usize::from(W)];
    assert_eq!((layer(0), layer(1)), ([0, 0, 5, 0], [0, 0, 6, 0]));

    ask(&mut board, &mut backup, JobChange::Off, 10_000);
    let others = job((50, 320), &[tap(4), tap(5), tap(6), tap(7)]);
    let outcome = ask(&mut board, &mut backup, wants(others), 20_000);
    assert!(matches!(
        outcome,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    assert_eq!(board.sets, [0; 0]);
}

#[test]
fn what_cannot_be_is_refused_before_anything_is_sent() {
    let mut board = board();
    let mut backup = back_up_of(&mut board);
    let walk = typed(0, 0x1A, [Press, Nothing, Nothing, LetGo]);
    let mut stays = run();
    stays.keys[0] = Some(typed(0, 0x1A, [Press, Nothing, LetGo, Nothing]));
    assert!(matches!(stays.can_be(), Err(NoDepth::Stays(..))));
    let why = change_job(&CABLE, &mut backup, W.into(), wants(stays), at(0));
    assert_eq!(why.err(), Some(NotChanged::NotPossible));
    // Past 3.2 mm the sources do not agree, and a first point is 0.5 to 2.5 mm.
    let combination = typed(SHIFT, 0x1A, [Tap, Nothing, Nothing, Nothing]);
    let none = ByDepth {
        points: None,
        ..run()
    };
    let wrong = [
        job((80, 330), &[walk]),
        job((40, 300), &[walk]),
        job((260, 300), &[walk]),
        job((80, 300), &[combination]),
        none,
    ];
    for (at, wrong) in (10_000..).step_by(10_000).zip(wrong) {
        let outcome = ask(&mut board, &mut backup, wants(wrong), at);
        assert!(matches!(outcome, KeyOutcome::Refused(_)), "{outcome:?}");
        assert_eq!(board.sets, [0; 0]);
    }
}

/// The firmware of the 2268 as sharkfin 717b5fc has it (docs/PROTOCOL.md L735-L756): at an event it reads the cell of that event and the one before
/// it, and the last one lets everything go. Whether it taps at each event of a way, and whether the key is pressed after it.
fn engine(byte: u8, way: &[usize]) -> Vec<(bool, bool)> {
    let cells = [0, 2, 4, 6].map(|at| byte >> at & 3);
    let mut held = false;
    let each = way.iter().map(|event| {
        let before = event.checked_sub(1).map_or(0, |e| cells[e]);
        let cell = cells[*event];
        // "2: released at the next event; 3: stays down if this cell is 3 too, else released." With 2 after 3 it is pressed again at once.
        if *event == 3 || before == 2 || (before == 3 && cell != 3) {
            held = false;
        }
        held |= cell >= 2;
        if cell == 1 {
            held = false;
        }
        (cell == 1, held)
    });
    each.collect()
}

// All 256: what is asked for does in that firmware what it says, on every way of the key, and comes back in a form that does the same. Everything else is refused
// before anything is sent.
#[test]
fn a_job_that_is_confirmed_does_the_same_in_the_firmware_on_every_way() {
    let can = super::super::deep::can(M1, 0x0407).unwrap();
    let ways: [&[usize]; 5] = [
        &[0, 3],
        &[0, 1, 2, 3],
        &[0, 1, 2, 1, 2, 3],
        &[0, 1, 2, 1, 2, 1, 2, 3],
        &[0, 3, 0, 1, 2, 3],
    ];
    let four = DepthDoes::ALL;
    let (mut kept, mut refused) = (Vec::new(), Vec::new());
    for code in 0..256_usize {
        let does = [0, 2, 4, 6].map(|at| four[code >> at & 3]);
        let key = typed(0, 0x1A, does);
        let one = job((80, 300), &[key]);
        if one.can_be().is_err() {
            continue;
        }
        let mut board = board();
        let mut backup = back_up_of(&mut board);
        let change = change_job(&CABLE, &mut backup, W.into(), wants(one), at(0)).unwrap();
        let outcome = board.talk(change);
        let Ok(short) = can.as_kept(one) else {
            assert_eq!(outcome, KeyOutcome::Refused(NotChanged::NotPossible));
            assert_eq!(board.sets, [0; 0]);
            refused.push(code);
            continue;
        };
        assert_eq!(job_of(&outcome), KeyJob::ByDepth(short));
        assert!(short.keys[0].unwrap().does_the_same(key), "{does:?}");
        for way in ways {
            let mut pressed = false;
            let told = way.iter().map(|event| {
                pressed = match does[*event] {
                    Nothing => pressed,
                    Press => true,
                    Tap | LetGo => false,
                };
                (does[*event] == Tap, pressed)
            });
            let told: Vec<_> = told.collect();
            assert_eq!(engine(rows(&board)[0], way), told, "{does:?} {way:?}");
        }
        kept.push(code);
    }
    assert!(
        kept.len() > 50 && refused.len() > 10,
        "{kept:?} {refused:?}"
    );
}

#[test]
fn halves_of_a_hundredth_are_counted() {
    // No model with that unit has it now; the conversion is the one of all of them.
    let mut board = board();
    let mut backup = back_up_of(&mut board);
    let _ = ask(&mut board, &mut backup, wants(run()), 0);
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let mut raw = *reading.raw_depths.iter().find(|d| d.position == W).unwrap();
    let own = [0, 0, 0x1A, 0];
    raw.per_mm = 200;
    let half = super::super::deep::job(&raw, own).unwrap();
    let points = half.points.unwrap();
    assert_eq!(
        (points.first, points.second),
        (PressDepth(40), PressDepth(150))
    );
    raw.count = 301;
    assert_eq!(
        super::super::deep::job(&raw, own),
        None,
        "it is not rounded"
    );
}

/// However a round breaks off, "put all back" ends where it began, and before its mode is there the key is an ordinary one.
#[test]
fn a_round_broken_off_anywhere_can_be_put_back() {
    let pages = {
        let mut board = board();
        board.run();
        board.asked.len()
    };
    for leaves in (pages..).take(12) {
        let mut board = board();
        let before = everything(&board);
        let mut backup = back_up_of(&mut board);
        board.leaves = Some(leaves);
        let talk = change_job(&CABLE, &mut backup, W.into(), wants(run()), at(0)).unwrap();
        let first = board.talk(talk);
        board.leaves = None;
        board.waiting_deep.clear();
        board.waiting_types.clear();
        board.waiting_modes.clear();
        assert_eq!(board.modes[usize::from(W)], 0, "{leaves}: {first:?}");
        let talk = restore(&CABLE, 0, &mut backup, at(10_000)).unwrap();
        let outcome = board.talk(talk);
        let good = matches!(outcome, KeyOutcome::Confirmed(_) | KeyOutcome::Read(_));
        assert!(good, "{leaves}: {first:?} {outcome:?}");
        assert_eq!(everything(&board), before, "{leaves}");
    }
}

#[test]
fn a_restore_takes_it_off_first_and_brings_back_one_of_the_makers_app() {
    let mut board = board();
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    ask(&mut board, &mut backup, wants(run()), 0);
    (board.sets, board.stores) = (Vec::new(), Vec::new());
    let talk = restore(&CABLE, 0, &mut backup, at(10_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.sets.first(), Some(&7));
    assert_eq!(everything(&board), before);

    // One that was there before the first change.
    ask(&mut board, &mut backup, wants(run()), 20_000);
    let theirs = everything(&board);
    let mut backup = back_up_of(&mut board);
    ask(&mut board, &mut backup, JobChange::Off, 0);
    let talk = restore(&CABLE, 0, &mut backup, at(10_000)).unwrap();
    let outcome = board.talk(talk);
    assert_eq!(job_of(&outcome), KeyJob::ByDepth(run()));
    assert_eq!(everything(&board), theirs);
}

#[test]
fn a_keyboard_that_does_not_keep_it_gets_no_mode() {
    let mut board = board();
    let mut backup = back_up_of(&mut board);
    board.deaf_deep = true;
    let outcome = ask(&mut board, &mut backup, wants(run()), 0);
    assert!(matches!(outcome, KeyOutcome::Differs(..)), "{outcome:?}");
    assert_eq!(board.modes[usize::from(W)], 0);
    assert!(!board.sets.contains(&7));
}

#[test]
fn one_that_does_not_answer_for_it_has_the_other_jobs_all_the_same() {
    let mut board = board();
    board.no_deep = true;
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("everything else was read");
    };
    assert_eq!(reading.jobs.by_depth, None);
    assert!(reading.jobs.last_wins && reading.jobs.tap_hold);
    assert!(reading.raw_depths.iter().all(|d| d.deep.is_none()));
    let mut backup = back_up(&reading).unwrap();
    let outcome = ask(&mut board, &mut backup, wants(run()), 0);
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NoReply));
    assert_eq!(board.sets, [0; 0]);
}

#[test]
fn what_nobody_can_name_is_shown_as_another_job_and_left_alone() {
    let mut board = board();
    let at = usize::from(W);
    board.modes[at] = 2;
    // "Until the next one" and pressed again there; and pressed at the last moment.
    for byte in [0b00_00_10_10, 0b10_00_00_00] {
        board.does[at] = byte;
        let outcome = board.run();
        assert_eq!(job_of(&outcome), KeyJob::Other, "{byte:08b}");
    }
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, JobChange::Off, 0);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::NoWayBack));
}

// A copy from before this app read it: nothing of it was ever changed from here.
#[test]
fn an_older_copy_gets_what_it_lacks() {
    let mut board = board();
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let backup = back_up(&reading).unwrap();
    let mut json = serde_json::to_value(&backup).unwrap();
    for depth in json["depths"].as_array_mut().unwrap() {
        assert!(depth.as_object_mut().unwrap().remove("deep").is_some());
    }
    let mut older: KeyBackup = serde_json::from_value(json).unwrap();
    assert!(older.lacks(&reading));
    assert!(older.complete(&reading, &[]));
    assert_eq!(older, backup);
    assert!(!older.lacks(&reading));
}
