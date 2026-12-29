//! Second jobs that are tried on a model of which nobody says that it has them. The keyboard is synthetic.

use dc_core::input_keys::{JobChange, KeyJob, KeyJobs};

use super::super::jobs::{KNOWN, can_try};
use super::*;
use crate::input::keys::change_job;
use crate::input::trial::{self, Before, Heard, NotSent, Opened, Send, Talk, Trial};

const A: u8 = 9;
const D: u8 = 21;
const BOTH: [Trial; 2] = [Trial::LastWins, Trial::TapHold];

/// A model with these keys that no source names.
fn unknown() -> u32 {
    let ids = || super::super::all_boards().flat_map(|b| b.ids.iter().copied());
    ids().find(|id| can_try(*id, 0x0306)).unwrap()
}

pub(super) fn talk(board: &mut Board, mut talk: Box<dyn Talk>) -> Heard {
    let mut last = vec![0; REPORT];
    let mut count = 0;
    while let Some(next) = talk.next() {
        count = usize::saturating_add(count, 1);
        assert!(count < 500, "it never ends");
        let answer = board.respond(next.frame.unwrap().bytes(), &last);
        if next.read {
            last = answer;
            talk.answer(&last);
        }
    }
    talk.heard()
}

pub(super) fn look(board: &mut Board, trial: Trial) -> Heard {
    talk(board, trial::look(&CABLE, 0, trial).unwrap())
}

pub(super) fn send(board: &mut Board, before: &Before, what: Send) -> Heard {
    talk(board, trial::send(&CABLE, 0, before, what).unwrap())
}

type Memory = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

fn everything(b: &Board) -> Memory {
    let (keys, modes, depths) = (b.keys.clone(), b.modes.clone(), b.depths.clone());
    (
        keys,
        modes,
        depths,
        b.partners.clone(),
        b.holds.clone(),
        b.taps.clone(),
    )
}

#[test]
fn only_models_no_source_names_can_be_tried() {
    for known in KNOWN {
        assert!((0x0300..0x0600).any(|f| super::super::jobs::are_known(known.id, f)));
    }
    assert!(!can_try(FUN60_ULTRA, 0x0306), "it is open");
    assert!(
        can_try(FUN60_ULTRA, 0x0401),
        "with other firmware it is not"
    );
    for board in super::super::all_boards().filter(|b| !b.magnetic) {
        assert!(board.ids.iter().all(|id| !can_try(*id, 0x0306)));
    }
    assert!(!can_try(unknown(), 0x0600) && !can_try(unknown(), 0));
}

#[test]
fn a_trial_is_seen_read_back_and_put_back_byte_for_byte() {
    for trial in BOTH {
        let mut board = Board::of(unknown(), 0x0306);
        board.modes[usize::from(A)] = 0x80;
        let start = everything(&board);
        let seen = look(&mut board, trial);
        assert_eq!((seen.sent, seen.refused), (None, None));
        let before = seen.before.unwrap();
        assert_eq!(
            before.old().len(),
            if trial == Trial::LastWins { 16 } else { 8 }
        );
        assert_eq!(everything(&board), start);

        let tried = send(&mut board, &before, Send::Try(1));
        assert!(tried.has_it && tried.refused.is_none(), "{tried:?}");
        assert_ne!(tried.after.as_deref(), Some(before.old()));
        let reports = if trial == Trial::LastWins { 4 } else { 3 };
        assert_eq!(tried.sent.unwrap().len(), reports * 12);
        assert_ne!(everything(&board), start);

        // Also after the program was started again: from the file alone.
        let kept = serde_json::to_string(&before).unwrap();
        let before: Before = serde_json::from_str(&kept).unwrap();
        let back = send(&mut board, &before, Send::Back);
        assert!(back.has_it, "{back:?}");
        assert_eq!(everything(&board), start);
        let again = send(&mut board, &before, Send::Back);
        assert!(
            again.has_it && again.sent.is_none(),
            "nothing is left to send"
        );
    }
}

#[test]
fn a_keyboard_that_answers_in_another_form_is_not_written_to() {
    let spoil: [fn(&mut Board); 4] = [
        |b| b.partners = vec![0; 128],
        |b| b.partners[14] = 200,
        |b| b.modes[14] = 0x11,
        |b| b.holds[14] = 101,
    ];
    for spoil in spoil {
        let mut board = Board::of(unknown(), 0x0306);
        // A place that is a key.
        let places: Vec<u8> = super::super::board(board.id)
            .unwrap()
            .keys()
            .map(|k| k.0)
            .collect();
        assert!(places.contains(&14));
        spoil(&mut board);
        let seen = look(&mut board, Trial::LastWins);
        assert_eq!(
            (seen.before, seen.refused),
            (None, Some(NotSent::AnotherForm))
        );
        assert_eq!(board.sets, [0_u8; 0]);
    }
}

#[test]
fn keys_that_are_in_use_are_not_tried() {
    let mut board = Board::of(unknown(), 0x0306);
    board.modes[usize::from(D)] = 4;
    let seen = look(&mut board, Trial::LastWins);
    assert_eq!((seen.before, seen.refused), (None, Some(NotSent::KeyInUse)));

    let mut board = Board::of(unknown(), 0x0306);
    board.keys[usize::from(D) * 4 + 2] = 0x05;
    let before = look(&mut board, Trial::LastWins).before.unwrap();
    let tried = send(&mut board, &before, Send::Try(1));
    assert_eq!((tried.sent, tried.refused), (None, Some(NotSent::KeyInUse)));
}

#[test]
fn it_goes_only_to_what_the_old_value_is_of() {
    let mut board = Board::of(unknown(), 0x0306);
    let before = look(&mut board, Trial::TapHold).before.unwrap();
    board.firmware = 0x0307;
    for what in [Send::Try(1), Send::Back] {
        let heard = send(&mut board, &before, what);
        assert_eq!(
            (heard.sent, heard.refused),
            (None, Some(NotSent::AnotherDevice))
        );
    }
    (board.firmware, board.profile) = (0x0306, 1);
    let heard = send(&mut board, &before, Send::Back);
    assert_eq!(
        (heard.sent, heard.refused),
        (None, Some(NotSent::AnotherProfile))
    );
    board.profile = 0;
    let place = usize::from(before.old()[0]);
    board.holds[place] = 7;
    let heard = send(&mut board, &before, Send::Try(1));
    assert_eq!((heard.sent, heard.refused), (None, Some(NotSent::Changed)));
}

#[test]
fn a_keyboard_that_does_not_keep_it_is_said_not_to_have_it() {
    let mut board = Board::of(unknown(), 0x0306);
    let before = look(&mut board, Trial::LastWins).before.unwrap();
    board.deaf_modes = true;
    let tried = send(&mut board, &before, Send::Try(1));
    assert!(!tried.has_it && tried.sent.is_some());
    assert!(send(&mut board, &before, Send::Back).has_it);
}

pub(super) fn read_with(board: &mut Board, opened: &[Opened]) -> KeyReading {
    let mut dialog = read(&CABLE, 0, (0, 0)).unwrap();
    dialog.open(opened);
    let KeyOutcome::Read(reading) = board.talk(dialog) else {
        panic!("not read");
    };
    reading
}

#[test]
fn a_yes_opens_one_job_for_one_model_and_firmware() {
    let mut board = Board::of(unknown(), 0x0306);
    let yes = look(&mut board, Trial::LastWins).before.unwrap().opened(1);
    let opened = [yes];
    let reading = read_with(&mut board, &opened);
    let only = KeyJobs {
        last_wins: true,
        ..KeyJobs::default()
    };
    assert_eq!(reading.jobs, only);
    let mut backup = back_up(&reading).unwrap();
    let ask = |board: &mut Board, backup: &mut KeyBackup, change, open: &[Opened], ms| {
        let mut talk = change_job(&CABLE, backup, A.into(), change, at(ms)).unwrap();
        talk.open(open);
        board.talk(talk)
    };
    let pair = JobChange::Use(KeyJob::LastWins { with: D.into() });
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    let start = everything(&board);
    let refused = KeyOutcome::Refused(NotChanged::Model);
    assert_eq!(ask(&mut board, &mut backup, stays, &opened, 0), refused);
    assert_eq!(ask(&mut board, &mut backup, pair, &[], 10_000), refused);
    let done = ask(&mut board, &mut backup, pair, &opened, 20_000);
    assert!(matches!(done, KeyOutcome::Confirmed(_)), "{done:?}");

    // Closed again, it can still be taken off and put back.
    let back = restore(&CABLE, 0, &mut backup, at(30_000)).unwrap();
    let back = board.talk(back);
    assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
    assert_eq!(everything(&board), start);

    // After an update it is closed.
    board.firmware = 0x0307;
    let reading = read_with(&mut board, &opened);
    assert_eq!(reading.jobs, KeyJobs::default());
    assert!(reading.depths.iter().all(|d| d.job.is_none()));
}

#[test]
fn what_a_yes_opens_goes_back_all_the_same() {
    for entry in trial::TRIED {
        let ours = BOTH.contains(&entry.trial) || matches!(entry.trial, Trial::LetGo | Trial::Top);
        assert_eq!(trial::always_goes_back(entry.trial), ours);
    }
}
