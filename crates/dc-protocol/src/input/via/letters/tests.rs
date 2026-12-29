//! Tests with a keyboard that does what the maker's firmware does: `Keychron/qmk_firmware` 57e682ca, `snap_click.c`. The keyboard is made up and has
//! the matrix of a K8 Pro.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_core::input_keys::{KeyChange, KeyStroke};

use super::super::MODEL;
use super::*;
use crate::input::keys::{self, back_up, change_job, changed_jobs, read, restore};

const K8: (u16, u16) = (0x3434, 0x0280);
/// Rows, columns and layers.
const SIZE: (u8, u8, u8) = (6, 17, 4);
const PLACES: usize = 6 * 17;
const A: u8 = 0x04;
const D: u8 = 0x07;
const W: u8 = 0x1A;
const S: u8 = 0x16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// It says that it took a pair and keeps the old one.
    Forgetful,
    /// It says that it could not store them.
    Full,
    /// It stops answering after a pair was sent.
    Mute,
    /// Its firmware is older and does not know `A7`.
    Older,
    /// It knows `A7` and says that it has no pairs.
    Without,
}

struct Keyboard {
    codes: Vec<u16>,
    pairs: Vec<Pair>,
    stored: Vec<Pair>,
    fault: Fault,
    /// Every change that was sent, without the zeros at its end.
    sent: Vec<Vec<u8>>,
}

impl Keyboard {
    fn new() -> Self {
        let (rows, cols, layers) = SIZE;
        assert_eq!(usize::from(rows) * usize::from(cols), PLACES);
        let first = (0..PLACES).map(|p| {
            if p < 0x60 {
                u16::try_from(p).unwrap() + 4
            } else {
                0
            }
        });
        let above = std::iter::repeat_n(1, PLACES * (usize::from(layers) - 1));
        Self {
            codes: first.chain(above).collect(),
            pairs: vec![[0; 3]; 20],
            stored: vec![[0; 3]; 20],
            fault: Fault::None,
            sent: Vec::new(),
        }
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut said = sent.to_vec();
        if matches!((sent[1], sent[2]), (5, _) | (0xA7, 9 | 10)) {
            let end = sent.iter().rposition(|b| *b != 0).unwrap();
            self.sent.push(sent[1..=end].to_vec());
        }
        if self.fault == Fault::Mute && !self.sent.is_empty() {
            return Vec::new();
        }
        let at = |sent: &[u8]| {
            let [layer, row, col] = [sent[2], sent[3], sent[4]].map(usize::from);
            layer * PLACES + row * usize::from(SIZE.1) + col
        };
        match sent[1] {
            1 => said[3] = 12,
            0x11 => said[2] = SIZE.2,
            0x12 => {
                let from = usize::from(u16::from_be_bytes([sent[2], sent[3]])) / 2;
                for i in 0..usize::from(sent[4]) / 2 {
                    let code = self.codes.get(from + i).copied().unwrap_or(0);
                    said[5 + i * 2..7 + i * 2].copy_from_slice(&code.to_be_bytes());
                }
            }
            4 if sent[3] < SIZE.0 && sent[4] < SIZE.1 => {
                said[5..7].copy_from_slice(&self.codes[at(sent)].to_be_bytes());
            }
            4 => {}
            5 => self.codes[at(sent)] = u16::from_be_bytes([sent[5], sent[6]]),
            0xA7 if self.fault != Fault::Older => self.more(&sent[2..], &mut said[3..]),
            _ => said[1] = 0xFF,
        }
        said
    }

    /// `said` begins where the firmware says whether it took it.
    fn more(&mut self, sent: &[u8], said: &mut [u8]) {
        let (from, count) = (usize::from(sent[1]), usize::from(sent[2]));
        match sent[0] {
            1 => {
                let has = if self.fault == Fault::Without {
                    0xF7
                } else {
                    0xFF
                };
                said[..4].copy_from_slice(&[0, 2, 0, has]);
            }
            7 => said[..2].copy_from_slice(&[0, 20]),
            8 if count > 9 || from + count > 20 => said[0] = 1,
            8 => {
                said[0] = 0;
                said[1..=count * 3].copy_from_slice(&self.pairs[from..from + count].concat());
            }
            9 => {
                assert_eq!(count, 1);
                said[0] = 0;
                if self.fault != Fault::Forgetful {
                    self.pairs[from] = [sent[3], sent[4], sent[5]];
                }
            }
            10 => {
                said[0] = u8::from(self.fault == Fault::Full);
                self.stored.clone_from(&self.pairs);
            }
            other => panic!("{other:02x} is not sent"),
        }
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        let mut answer = Vec::new();
        for _ in 0..2_000 {
            let Some(next) = dialog.next() else {
                return dialog.outcome();
            };
            if let Some(frame) = next.frame {
                answer = self.respond(frame.bytes());
            }
            dialog.answer(&std::mem::take(&mut answer));
        }
        panic!("it never ends");
    }

    fn reading(&mut self) -> KeyReading {
        let outcome = self.talk(read(&MODEL, 0, K8).unwrap());
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn copy(&mut self) -> KeyBackup {
        back_up(&self.reading()).unwrap()
    }

    /// Asks for a job of the key that types `letter` in the first layer.
    fn ask(&mut self, copy: &KeyBackup, letter: u8, change: JobChange) -> KeyOutcome {
        let mut copy = copy.clone();
        let now = Timestamp::from_millis(0);
        let dialog = change_job(&MODEL, &mut copy, key(letter), change, now).unwrap();
        self.talk(dialog)
    }
}

/// The key of the first layer that types it.
fn key(letter: u8) -> KeyPosition {
    KeyPosition(u16::from(letter - 4))
}

fn last(with: u8) -> JobChange {
    JobChange::Use(KeyJob::LastWins { with: key(with) })
}

fn one(with: u8, counts: Counts) -> JobChange {
    let with = key(with);
    JobChange::Use(KeyJob::OneOf { with, counts })
}

fn job_of(reading: &KeyReading, at: KeyPosition) -> KeyJob {
    let mut all = reading.letter_jobs.iter();
    all.find(|(p, _)| *p == at).map_or(KeyJob::None, |j| j.1)
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

fn refused(why: &'static str) -> KeyOutcome {
    KeyOutcome::Refused(NotChanged::ReadOnly(why))
}

const STORE: [u8; 2] = [0xA7, 0x0A];

#[test]
fn a_keyboard_says_its_pairs_and_how_many_it_has_room_for() {
    let mut board = Keyboard::new();
    board.pairs[3] = [2, A, D];
    board.pairs[12] = [3, W, S];
    let reading = board.reading();
    let room = PairRoom { all: 20, free: 18 };
    assert_eq!(reading.jobs.by_letter, Some(room));
    assert!(reading.jobs.not_tried);
    for (letter, change) in [
        (A, last(D)),
        (D, last(A)),
        (W, one(S, Counts::This)),
        (S, one(W, Counts::Other)),
    ] {
        assert_eq!(JobChange::Use(job_of(&reading, key(letter))), change);
    }
    assert_eq!(reading.letter_jobs.len(), 4);
    assert_eq!(board.sent, [[0_u8; 0]; 0]);
}

// Every key that types one of the two belongs to it.
#[test]
fn it_counts_by_letter_on_every_layer() {
    let mut board = Keyboard::new();
    board.pairs[0] = [2, A, D];
    let above = KeyPosition(u16::try_from(PLACES).unwrap() + 20);
    board.codes[PLACES + 20] = A.into();
    let reading = board.reading();
    assert_eq!(JobChange::Use(job_of(&reading, above)), last(D));
    // With Ctrl held it is another code, which the firmware does not look for.
    board.codes[PLACES + 20] = 0x0100 | u16::from(A);
    assert_eq!(job_of(&board.reading(), above), KeyJob::None);
}

#[test]
fn a_pair_that_is_not_known_well_enough_is_only_shown() {
    let nobody = 0x90;
    for pairs in [
        // The kind without a name in the maker's program, a letter that no key types, one letter twice, and one in two pairs.
        &[[1, A, D]][..],
        &[[2, A, nobody]],
        &[[2, A, A]],
        &[[2, A, D], [2, A, W]],
    ] {
        let mut board = Keyboard::new();
        board.pairs[..pairs.len()].copy_from_slice(pairs);
        let copy = board.copy();
        assert_eq!(job_of(&board.reading(), key(A)), KeyJob::Other, "{pairs:?}");
        let ends = matches!(board.ask(&copy, A, last(S)), KeyOutcome::Refused(_));
        assert!(ends, "{pairs:?}");
        assert_eq!(board.sent, [[0_u8; 0]; 0]);
    }
}

// A7 0A goes out only after A7 08 has confirmed the pair, once.
#[test]
fn a_pair_is_written_read_back_and_then_stored_once() {
    for (change, kind) in [
        (last(D), 2),
        (one(D, Counts::This), 3),
        (one(D, Counts::Other), 4),
        (one(D, Counts::Neither), 5),
    ] {
        let mut board = Keyboard::new();
        board.pairs[0] = [2, W, S];
        let copy = board.copy();
        let reading = confirmed(board.ask(&copy, A, change));
        assert_eq!(JobChange::Use(job_of(&reading, key(A))), change);
        // In the first place that is free; the other pair stays.
        let write = vec![0xA7, 9, 1, 1, kind, A, D];
        assert_eq!(board.sent, [write, STORE.to_vec()]);
        assert_eq!(board.stored[..3], [[2, W, S], [kind, A, D], [0; 3]]);
        let was = [(key(A), KeyJob::None), (key(D), KeyJob::None)];
        assert_eq!(changed_jobs(&copy, &reading), Ok(was.to_vec()));
    }
}

#[test]
fn the_same_two_keys_count_in_another_way_without_a_second_pair() {
    let mut board = Keyboard::new();
    board.pairs[4] = [2, A, D];
    let copy = board.copy();
    // Asked for from its second key.
    let reading = confirmed(board.ask(&copy, D, one(A, Counts::This)));
    assert_eq!(board.sent[0], [0xA7, 9, 4, 1, 4, A, D]);
    let seen = JobChange::Use(job_of(&reading, key(D)));
    assert_eq!(seen, one(A, Counts::This));
}

#[test]
fn taking_it_off_writes_the_empty_pair() {
    let mut board = Keyboard::new();
    board.pairs[4] = [2, A, D];
    let copy = board.copy();
    let reading = confirmed(board.ask(&copy, D, JobChange::Off));
    assert_eq!(reading.letter_jobs, []);
    assert_eq!(board.sent, [vec![0xA7, 9, 4, 1], STORE.to_vec()]);
    assert_eq!(board.stored, [[0; 3]; 20]);
    // There is nothing to take off now, and nothing is sent.
    let again = board.ask(&copy, D, JobChange::Off);
    assert!(matches!(again, KeyOutcome::Read(_)));
    assert_eq!(board.sent, [[0_u8; 0]; 0]);
}

#[test]
fn what_cannot_be_is_refused_before_anything_is_written() {
    let mut board = Keyboard::new();
    board.pairs[0] = [2, A, D];
    // Media, and A with Ctrl.
    board.codes[30] = 0xA8;
    board.codes[31] = 0x0104;
    let copy = board.copy();
    for (letter, change, why) in [
        (W, last(D), OTHER_TAKEN),
        (D, last(W), TAKEN),
        (W, last(W), SAME),
        (W, last(34), NO_KEY),
        (35, last(W), NO_KEY),
    ] {
        assert_eq!(board.ask(&copy, letter, change), refused(why));
        assert_eq!(board.sent, [[0_u8; 0]; 0]);
    }
    // Ordinary switches do not know which is deeper.
    let mut copy = copy.clone();
    let now = Timestamp::from_millis(0);
    for change in [
        one(S, Counts::Deeper),
        JobChange::Use(KeyJob::Stays { repeats: false }),
    ] {
        let refused = change_job(&MODEL, &mut copy, key(W), change, now);
        assert_eq!(refused.err(), Some(NotChanged::NotPossible));
    }
}

#[test]
fn a_keyboard_without_room_takes_no_other_pair() {
    let mut board = Keyboard::new();
    for (number, pair) in (0x30..).zip(&mut board.pairs) {
        *pair = [2, number, number + 0x20];
    }
    let copy = board.copy();
    let room = board.reading().jobs.by_letter.unwrap();
    assert_eq!((room.all, room.free), (20, 0));
    assert_eq!(board.ask(&copy, A, last(D)), refused(NO_ROOM));
}

#[test]
fn a_pair_that_did_not_arrive_is_not_stored() {
    let mut board = Keyboard::new();
    let copy = board.copy();
    board.fault = Fault::Forgetful;
    let outcome = board.ask(&copy, A, last(D));
    let KeyOutcome::Differs(reading, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!((reading.letter_jobs, wrong), (vec![], vec![key(A), key(D)]));
    assert_eq!(board.sent.len(), 1);
}

#[test]
fn a_keyboard_that_says_no_or_nothing_has_confirmed_nothing() {
    for (fault, error) in [
        (Fault::Full, ReadError::NotReported),
        (Fault::Mute, ReadError::NoReply),
    ] {
        let mut board = Keyboard::new();
        let copy = board.copy();
        board.fault = fault;
        let outcome = board.ask(&copy, A, last(D));
        assert_eq!(outcome, KeyOutcome::NotConfirmed(error));
    }
}

#[test]
fn firmware_without_them_shows_its_keys_and_takes_no_pair() {
    let copy = Keyboard::new().copy();
    for fault in [Fault::Older, Fault::Without] {
        let mut board = Keyboard::new();
        board.fault = fault;
        let reading = board.reading();
        assert!(!reading.jobs.any() && reading.letter_jobs.is_empty());
        assert_eq!(
            reading.map.keys.len(),
            copy.actions().len().min(reading.map.keys.len())
        );
        let outcome = board.ask(&copy, A, last(D));
        assert!(matches!(outcome, KeyOutcome::NotRead(_)), "{outcome:?}");
        assert_eq!(board.sent, [[0_u8; 0]; 0]);
    }
    // What no such keyboard says is no pair either.
    let mut board = Keyboard::new();
    board.pairs = vec![[0xFF; 3]; 20];
    assert!(!board.reading().jobs.any());
}

#[test]
fn all_goes_back_with_the_keys_and_is_stored_once() {
    let mut board = Keyboard::new();
    board.pairs[4] = [1, A, D];
    let mut copy = board.copy();
    (board.pairs[4], board.pairs[5]) = ([0; 3], [2, W, S]);
    board.codes[2] = 0x29;
    let outcome = {
        let now = Timestamp::from_millis(0);
        let dialog = restore(&MODEL, 0, &mut copy, now).unwrap();
        board.talk(dialog)
    };
    let reading = confirmed(outcome);
    assert_eq!(changed_jobs(&copy, &reading), Ok(vec![]));
    assert_eq!((board.stored[4], board.stored[5]), ([1, A, D], [0; 3]));
    assert_eq!(board.codes[2], 6);
    let stores = board.sent.iter().filter(|s| **s == STORE).count();
    assert_eq!((board.sent.len(), stores), (4, 1));
    // It was cut off before they were stored: what is as it should be is stored now.
    assert!(copy.is_cut_off());
    let now = Timestamp::from_millis(0);
    let again = restore(&MODEL, 0, &mut copy, now).unwrap();
    confirmed(board.talk(again));
    assert_eq!(board.sent, [STORE]);
}

#[test]
fn a_change_of_a_key_reads_the_pairs_again() {
    let mut board = Keyboard::new();
    board.pairs[0] = [2, A, D];
    let mut copy = board.copy();
    let now = Timestamp::from_millis(0);
    let to = KeyChange::Key(KeyStroke::new(0, W).unwrap());
    let dialog = keys::change(&MODEL, 0, &mut copy, key(A), to, now).unwrap();
    let reading = confirmed(board.talk(dialog));
    // No key types A now.
    assert_eq!(reading.letter_jobs, [(key(D), KeyJob::Other)]);
    assert_eq!(board.sent.len(), 1);
}

#[test]
fn a_copy_keeps_the_pairs_and_one_from_before_gets_them() {
    let mut board = Keyboard::new();
    board.pairs[0] = [2, A, D];
    let reading = board.reading();
    let copy = back_up(&reading).unwrap();
    let text = serde_json::to_string(&copy).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), copy);
    assert!(!copy.lacks(&reading));
    let wrong = text.replacen("\"profile_bytes\":[2,", "\"profile_bytes\":[9,", 1);
    assert_ne!(wrong, text);
    assert!(serde_json::from_str::<KeyBackup>(&wrong).is_err());

    board.fault = Fault::Without;
    let mut old = board.copy();
    board.fault = Fault::None;
    assert!(old.lacks(&reading));
    assert!(old.complete(&reading, &[]));
    assert_eq!(old, copy);
    // It is not given newer ones.
    board.pairs[0] = [0; 3];
    assert!(!old.complete(&board.reading(), &[]));
    assert_eq!(old, copy);
}

// As the versions up to 4d15bbbf wrote it, with the keys of the made-up keyboard: what is tested is that such a file on a person's disk still loads.
#[test]
fn a_file_from_before_the_pairs_loads_and_gets_them_from_the_next_reading() {
    let file = include_str!("old/copy_before_pairs.json");
    let mut old: KeyBackup = serde_json::from_str(file).unwrap();
    let again = serde_json::to_string(&old).unwrap();
    assert_eq!(again, file, "nothing is lost");
    let mut board = Keyboard::new();
    let now = Timestamp::from_millis(1_797_900_100_000);
    let ask = |copy: &mut KeyBackup| change_job(&MODEL, copy, key(A), last(D), now);
    let refused = ask(&mut old.clone()).map(|_| ());
    assert_eq!(refused, Err(NotChanged::NoWayBack));
    // What a key does can be changed and put back with it as before.
    let to = KeyChange::Key(KeyStroke::new(0, W).unwrap());
    let dialog = keys::change(&MODEL, 0, &mut old, key(A), to, now).unwrap();
    confirmed(board.talk(dialog));
    let reading = board.reading();
    assert!(old.lacks(&reading) && old.complete(&reading, &[]));
    assert!(!old.lacks(&reading));
    let later = Timestamp::from_millis(1_797_900_200_000);
    let dialog = restore(&MODEL, 0, &mut old, later).unwrap();
    confirmed(board.talk(dialog));
    assert_eq!(board.codes[0], u16::from(A));
    let dialog = change_job(
        &MODEL,
        &mut old,
        key(A),
        last(D),
        Timestamp::from_millis(1_797_900_300_000),
    );
    confirmed(board.talk(dialog.unwrap()));
}

#[test]
fn no_keyboard_with_magnetic_keys_has_them() {
    assert!(is(K8));
    let magnetic = (0x3434, 0x0B20);
    let mut both = (0..=u16::MAX).filter(|p| {
        let ids = (0x3434, *p);
        is(ids) && (super::super::tells_how_deep(ids))
    });
    assert_eq!(both.next(), None);
    assert!(!is(magnetic));
}
