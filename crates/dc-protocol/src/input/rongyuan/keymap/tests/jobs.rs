//! Second jobs of a key. The keyboard is synthetic, and fails the test when a key would be half of a pair without the other.

use dc_core::input_keys::{JobChange, KeyJob, KeyJobs};

use super::super::jobs::KNOWN;
use super::*;
use crate::input::keys::change_job;

const A: u8 = 9;
const D: u8 = 21;
const S: u8 = 15;
/// Q types Esc when it is tapped.
fn esc() -> KeyStroke {
    KeyStroke::new(0, 0x29).unwrap()
}

fn tap() -> JobChange {
    JobChange::Use(KeyJob::TapHold {
        tap: esc(),
        within: 200,
    })
}

const PAIR: JobChange = JobChange::Use(KeyJob::LastWins {
    with: KeyPosition(D as u16),
});
const STAYS: JobChange = JobChange::Use(KeyJob::Stays { repeats: false });

fn ask(
    board: &mut Board,
    backup: &mut KeyBackup,
    key: u8,
    change: JobChange,
    ms: i64,
) -> KeyOutcome {
    (board.sets, board.stores) = (Vec::new(), Vec::new());
    let talk = change_job(&CABLE, backup, key.into(), change, at(ms));
    board.talk(talk.unwrap())
}

fn refused(outcome: &KeyOutcome) -> &'static str {
    let KeyOutcome::Refused(NotChanged::ReadOnly(why)) = outcome else {
        panic!("{outcome:?}");
    };
    why
}

fn job_in(outcome: &KeyOutcome, key: u8) -> KeyJob {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    let depth = reading.depths.iter().find(|d| d.position == key.into());
    depth.unwrap().job.unwrap()
}

type Memory = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

fn everything(b: &Board) -> Memory {
    let (keys, modes) = (b.keys.clone(), b.modes.clone());
    (
        keys,
        modes,
        b.partners.clone(),
        b.holds.clone(),
        b.taps.clone(),
    )
}

fn put_back(board: &mut Board, backup: &mut KeyBackup, ms: i64) -> KeyOutcome {
    let talk = restore(&CABLE, 0, backup, at(ms)).unwrap();
    board.talk(talk)
}

// derived-upstream: hallboard e44694eb, hallboard/magnet.py L371-L401 (setSnapKeySimple): mode 7 for both, 9 of each is the other; OpenFun60
// 3f2e28f1, docs/PROTOCOL.md L72-L88: 5 in 10 ms, what is tapped in layer 1 (0A, byte 6).
#[test]
fn the_reports_are_the_ones_of_the_sources() {
    let passes = |r: &[u8]| Frame::new(Family::RongYuan, r.to_vec()).is_ok();
    let pair = magnetic::set_byte(9, A, true, D);
    assert_eq!(pair[..9], [0x65, 9, 0, A, 1, 0, 0, 0x87, D]);
    let mode = magnetic::set_byte(7, A, true, 7);
    assert_eq!(mode[..9], [0x65, 7, 0, A, 1, 0, 0, 0x89, 7]);
    let hold = magnetic::set_byte(5, A, true, 20);
    assert_eq!(hold[..9], [0x65, 5, 0, A, 1, 0, 0, 0x8B, 20]);
    let tap = super::super::jobs::set_tap(0, A, true, [0, 0, 0x29, 0]);
    assert_eq!(tap[..12], [0x0A, 0, A, 0, 0, 1, 1, 0xEA, 0, 0, 0x29, 0]);
    assert!([pair, mode, hold, tap].iter().all(|r| passes(r)));
}

#[test]
fn nothing_near_them_passes_the_guard() {
    let passes = |r: Vec<u8>| Frame::new(Family::RongYuan, r).is_ok();
    // Several actions by depth (2), what no source names (1, 6), and a time or a key that cannot be.
    for (table, value) in [
        (7, 1),
        (7, 2),
        (7, 0x82),
        (7, 6),
        (7, 8),
        (5, 101),
        (9, 128),
        (9, 254),
    ] {
        assert!(
            !passes(magnetic::set_byte(table, A, true, value)),
            "{table} {value}"
        );
    }
    // The other tables, the live travel among them, and a place that is no key. Table 6 is the dead zone at the bottom:
    // `bottom::only_a_dead_zone_of_one_key_passes`.
    for table in [1, 4, 8, 10, 0x0B, 0xFB, 0xFC, 0xFE] {
        assert!(!passes(magnetic::set_byte(table, A, true, 7)), "{table}");
    }
    assert!(!passes(magnetic::set_byte(9, 126, true, A)));
    // A macro as what is tapped, and the layers after it.
    assert!(!passes(super::super::jobs::set_tap(
        0,
        A,
        true,
        [9, 0, 1, 0]
    )));
    for layer in [2_u8, 3, 4, 0xFF] {
        let mut report = super::super::jobs::set_tap(0, A, true, [0, 0, 0x29, 0]);
        report[6] = layer;
        report[7] = !report[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        assert!(!passes(report), "{layer}");
    }
}

#[test]
fn every_model_names_its_source_and_firmware() {
    assert_eq!(
        KNOWN.iter().map(|k| k.id).collect::<Vec<_>>(),
        [2949, 2307, 4211, 2268]
    );
    for known in KNOWN {
        let hex = |w: &str| w.len() >= 8 && w.chars().all(|c| c.is_ascii_hexdigit());
        assert!(known.source.split(' ').any(hex), "{}", known.source);
        assert!(
            known.source.contains(" L") && known.source.contains("firmware") || known.id == 2307
        );
        assert!(super::super::board(known.id).is_some_and(|b| b.magnetic));
    }
}

#[test]
fn a_model_no_source_names_is_not_asked_and_shows_no_job() {
    let mut boards = super::super::all_boards();
    let other =
        boards.find(|b| b.magnetic && !b.ids.iter().any(|i| KNOWN.iter().any(|k| k.id == *i)));
    let other = other.unwrap().ids[0];
    for (id, firmware) in [(FUN60_ULTRA, 0x0401), (other, 0x0306)] {
        let mut board = Board::of(id, firmware);
        let KeyOutcome::Read(reading) = board.run() else {
            panic!("{id}");
        };
        assert!(reading.depths.iter().all(|d| d.job.is_none()));
        let mut backup = back_up(&reading).unwrap();
        let outcome = ask(&mut board, &mut backup, A, STAYS, 0);
        assert!(
            matches!(outcome, KeyOutcome::Refused(NotChanged::Model)),
            "{outcome:?}"
        );
        assert_eq!(board.sets, [0_u8; 0]);
    }
}

#[test]
fn a_pair_knows_each_other_before_it_is_one_and_goes_back() {
    let mut board = Board::new();
    board.modes[usize::from(D)] = 0x80;
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, A, PAIR, 0);
    assert_eq!(job_in(&outcome, A), KeyJob::LastWins { with: D.into() });
    assert_eq!(job_in(&outcome, D), KeyJob::LastWins { with: A.into() });
    assert_eq!(
        (board.sets.clone(), board.stores.clone()),
        (vec![9, 9, 7, 7], vec![9, 7])
    );
    let modes = [A, D].map(|k| board.modes[usize::from(k)]);
    assert_eq!(modes, [7, 0x87], "rapid trigger stays as it is");

    // Taken off at the other key: both are free, the mode first.
    let outcome = ask(&mut board, &mut backup, D, JobChange::Off, 10_000);
    assert_eq!(job_in(&outcome, A), KeyJob::None);
    assert_eq!(
        (board.sets.clone(), board.stores.clone()),
        (vec![7, 7, 9, 9], vec![7, 9])
    );
    assert_eq!(everything(&board), before);
}

#[test]
fn a_tap_and_a_key_that_stays_go_on_and_back() {
    for change in [
        tap(),
        STAYS,
        JobChange::Use(KeyJob::Stays { repeats: true }),
    ] {
        for id in KNOWN.iter().map(|k| k.id) {
            let firmware = [
                (2949, 0x0407),
                (2307, 0x0306),
                (4211, 0x0501),
                (2268, 0x0309),
            ];
            let firmware = firmware.into_iter().find(|f| f.0 == id).unwrap().1;
            let mut board = Board::of(id, firmware);
            let before = everything(&board);
            let mut backup = back_up_of(&mut board);
            let outcome = ask(&mut board, &mut backup, A, change, 0);
            assert_eq!(JobChange::Use(job_in(&outcome, A)), change);
            let outcome = ask(&mut board, &mut backup, A, JobChange::Off, 10_000);
            assert_eq!(job_in(&outcome, A), KeyJob::None);
            assert_eq!(everything(&board), before);
        }
    }
}

#[test]
fn all_goes_back_at_once_with_what_was_there_before() {
    let mut board = Board::new();
    // S was a tap and hold before we came, with rapid trigger.
    let (taps, _) = board.taps.as_chunks_mut::<4>();
    taps[usize::from(S)] = [0, 0, 0x2B, 0];
    (board.holds[usize::from(S)], board.modes[usize::from(S)]) = (15, 0x83);
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, S, JobChange::Off, 0);
    assert_eq!(job_in(&outcome, S), KeyJob::None);
    assert_eq!(board.modes[usize::from(S)], 0x80);
    let _ = ask(&mut board, &mut backup, S, STAYS, 10_000);
    let _ = ask(&mut board, &mut backup, A, PAIR, 20_000);
    let outcome = put_back(&mut board, &mut backup, 30_000);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!(everything(&board), before);
    let outcome = put_back(&mut board, &mut backup, 40_000);
    assert!(
        matches!(outcome, KeyOutcome::Read(_) | KeyOutcome::Confirmed(_)),
        "{outcome:?}"
    );
}

#[test]
fn a_depth_goes_back_with_a_job() {
    let mut board = Board::new();
    board.modes[usize::from(S)] = 0x84;
    let before = (
        everything(&board),
        board.depths.clone(),
        board.steps.clone(),
    );
    let mut backup = back_up_of(&mut board);
    let _ = ask(&mut board, &mut backup, S, JobChange::Off, 0);
    let deeper = DepthChange::To(PressDepth(80));
    let talk = change_depth(&CABLE, &mut backup, S.into(), deeper, at(10_000));
    let outcome = board.talk(talk.unwrap());
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    let outcome = put_back(&mut board, &mut backup, 30_000);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    assert_eq!((everything(&board), board.depths, board.steps), before);
}

#[test]
fn a_pair_is_not_made_when_the_other_key_was_not_kept() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.deaf_partners = true;
    let outcome = ask(&mut board, &mut backup, A, PAIR, 0);
    let KeyOutcome::Differs(_, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [A, D].map(KeyPosition::from));
    assert_eq!((board.sets, board.modes), (vec![9, 9], vec![0; 128]));
}

#[test]
fn a_mode_that_is_not_kept_is_named_and_goes_back() {
    let mut board = Board::new();
    let before = everything(&board);
    let mut backup = back_up_of(&mut board);
    board.deaf_modes = true;
    let outcome = ask(&mut board, &mut backup, A, PAIR, 0);
    assert!(
        matches!(&outcome, KeyOutcome::Differs(_, w) if *w == [A, D].map(KeyPosition::from)),
        "{outcome:?}"
    );
    board.deaf_modes = false;
    let _ = put_back(&mut board, &mut backup, 10_000);
    assert_eq!(everything(&board), before);
}

#[test]
fn a_key_that_has_a_job_does_not_get_another() {
    let mut board = Board::new();
    board.modes[usize::from(D)] = 4;
    let mut backup = back_up_of(&mut board);
    let why = refused(&ask(&mut board, &mut backup, A, PAIR, 0));
    assert!(why.starts_with("the other key"), "{why}");
    let why = refused(&ask(&mut board, &mut backup, D, tap(), 10_000));
    assert!(why.starts_with("this key"), "{why}");
    // One that does several things by its depth is not even taken off.
    board.modes[usize::from(S)] = 2;
    let why = refused(&ask(&mut board, &mut backup, S, JobChange::Off, 20_000));
    assert_eq!(why, BY_PRESS);
    assert_eq!(board.sets, [0_u8; 0]);
}

#[test]
fn a_key_with_another_meaning_is_no_half_of_a_pair() {
    for (value, tap_too) in [
        ([0, 0, 0x04, 0], true),
        ([0; 4], false),
        ([3, 0, 0xE9, 0], false),
    ] {
        for place in [A, D] {
            let mut board = Board::new();
            let mut backup = back_up_of(&mut board);
            let (keys, _) = board.keys.as_chunks_mut::<4>();
            // Neither place types the B of 05 at first; 04 is what A types itself.
            keys[usize::from(place)] = if value[2] == 4 {
                [0, 0, 0x05, 0]
            } else {
                value
            };
            let why = refused(&ask(&mut board, &mut backup, A, PAIR, 0));
            assert!(why.starts_with("one of the two keys"), "{why}");
            assert_eq!(board.sets, [0_u8; 0]);
            // Held or staying down, a key does what it types now: the sources say so for any key it types.
            let outcome = ask(&mut board, &mut backup, place, tap(), 10_000);
            assert_eq!(
                matches!(outcome, KeyOutcome::Confirmed(_)),
                tap_too,
                "{outcome:?}"
            );
        }
    }
}

#[test]
fn fn_is_neither_first_nor_second_and_no_key_is_its_own_pair() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let fn_key: u8 = super::super::board(FUN60_ULTRA).unwrap().fn_key.unwrap();
    let pair = |with: u8| JobChange::Use(KeyJob::LastWins { with: with.into() });
    for (key, change) in [(fn_key, STAYS), (fn_key, pair(A)), (A, pair(fn_key))] {
        let why = change_job(&CABLE, &mut backup, key.into(), change, at(0))
            .err()
            .unwrap();
        assert_eq!(why, NotChanged::ReadOnly(FN));
    }
    let why = change_job(&CABLE, &mut backup, A.into(), pair(A), at(0))
        .err()
        .unwrap();
    assert!(matches!(why, NotChanged::ReadOnly(_)));
    for within in [0, 5, 15, 1010] {
        let change = JobChange::Use(KeyJob::TapHold { tap: esc(), within });
        let why = change_job(&CABLE, &mut backup, A.into(), change, at(0))
            .err()
            .unwrap();
        assert_eq!(why, NotChanged::NotPossible, "{within}");
    }
    assert!(!backup.is_cut_off(), "nothing was asked for");
}

#[test]
fn half_a_pair_is_shown_and_only_that_half_is_taken_off() {
    let mut board = Board::new();
    (board.modes[usize::from(A)], board.partners[usize::from(A)]) = (7, D);
    let mut backup = back_up_of(&mut board);
    let outcome = ask(&mut board, &mut backup, A, JobChange::Off, 0);
    assert_eq!(job_in(&outcome, A), KeyJob::None);
    assert_eq!(board.sets, [7]);
}

/// However a round breaks off, the next "put all back" ends where it began, and the keyboard never has half a pair (`Board` checks).
#[test]
fn a_round_broken_off_anywhere_can_be_put_back() {
    for leaves in 0..160 {
        let mut board = Board::new();
        let before = everything(&board);
        let mut backup = back_up_of(&mut board);
        let talk = change_job(&CABLE, &mut backup, A.into(), PAIR, at(0)).unwrap();
        board.leaves = Some(leaves);
        let first = board.talk(talk);
        board.leaves = None;
        board.waiting_bytes.clear();
        board.waiting_modes.clear();
        let outcome = put_back(&mut board, &mut backup, 10_000);
        let good = matches!(outcome, KeyOutcome::Confirmed(_) | KeyOutcome::Read(_));
        assert!(good, "{leaves}: {first:?} {outcome:?}");
        assert_eq!(everything(&board), before, "{leaves}");
    }
}

// ravileal/epomaker-linux 792cf516, README.md: a HE65 V2 hung after a wrong layer byte. Whoever does not answer is not asked on.
#[test]
fn a_keyboard_that_does_not_answer_for_the_second_layer_is_asked_nothing_further() {
    let mut board = Board::new();
    board.no_taps = true;
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("its keys and depths were read");
    };
    assert_eq!(
        board.asked_taps,
        usize::from(TRIES),
        "one page, and no other after it"
    );
    assert_eq!(reading.jobs, KeyJobs::default());
    assert!(reading.depths.iter().all(|d| d.job.is_none()));
    let mut backup = back_up(&reading).unwrap();
    let outcome = ask(&mut board, &mut backup, A, STAYS, 0);
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NoReply));
    assert_eq!(board.sets, [0_u8; 0]);
    // Everything else goes on as without second jobs.
    let to = DepthChange::To(PressDepth(80));
    let talk = change_depth(&CABLE, &mut backup, A.into(), to, at(10_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));

    let mut board = Board::new();
    (board.no_taps, board.hangs) = (true, true);
    let outcome = board.run();
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NoReply));
    assert_eq!(board.asked_taps, usize::from(TRIES));
}
