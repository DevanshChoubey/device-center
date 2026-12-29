//! Keys that do several things by depth. The bytes that are expected are written out by hand from `analog_matrix_type.h` L95-L118 and
//! `action_okmc.c` L21-L27 there.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthKey, DepthPoints};

use super::*;

use DepthDoes::{LetGo, Nothing, Press, Tap};

/// `KC_LSFT` there is E1.
const SHIFT: u8 = 0x02;
const SEVERAL_AT: usize = 4 * 97;

fn typed(key: KeyStroke, does: [DepthDoes; 4]) -> DepthKey {
    DepthKey { key, does }
}

/// Walk, and run when it is all the way down.
fn walk_and_run() -> ByDepth {
    ByDepth {
        points: Some(DepthPoints {
            first: PressDepth(80),
            second: PressDepth(300),
        }),
        keys: [
            Some(typed(stroke(0x1A), [Press, Nothing, Nothing, LetGo])),
            Some(typed(
                KeyStroke::new(SHIFT, 0).unwrap(),
                [Nothing, Press, LetGo, LetGo],
            )),
            None,
            None,
        ],
    }
}

/// 8 and 7 tenths, 30 and 29, six bits each: 08 | 07 << 6 | 1E << 12 | 1D << 18.
const BYTES: [u8; 19] = [
    0xC8, 0xE1, 0x75, 0x1A, 0, 0xE1, 0, 0, 0, 0, 0, 0x12, 0x00, 0x10, 0x12, 0, 0, 0, 0,
];

impl Keyboard {
    fn several(&self, number: usize) -> [u8; 19] {
        let at = SEVERAL_AT + number * 19;
        self.ram[usize::from(self.current)][at..at + 19]
            .try_into()
            .unwrap()
    }

    fn put_several(&mut self, key: u16, number: u8, bytes: [u8; 19]) {
        self.put(key, slot(1, 12, 3, 3, 3 | u32::from(number) << 4));
        let at = SEVERAL_AT + usize::from(number) * 19;
        for of in [&mut self.ram, &mut self.flash] {
            of[usize::from(self.current)][at..at + 19].copy_from_slice(&bytes);
        }
    }
}

fn wants(job: ByDepth) -> JobChange {
    JobChange::Use(KeyJob::ByDepth(job))
}

fn refused(outcome: &KeyOutcome) -> bool {
    matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(_)))
}

#[test]
fn it_is_written_in_one_message_read_back_and_stored() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.ram.clone();
    let reading = keyboard.read();
    let can = reading.jobs.by_depth.unwrap();
    assert_eq!(can.points, reading.limits.map(|limits| [limits, limits]));
    assert!(can.up_first_only_after_second);
    let mut backup = back_up(&reading).unwrap();
    let reading = confirmed(keyboard.job(&mut backup, W, wants(walk_and_run())));
    let job = Some(KeyJob::ByDepth(walk_and_run()));
    assert_eq!(depth(&reading, W).job, job);
    assert_eq!(keyboard.several(0), BYTES);
    assert_eq!(keyboard.key(W), slot(0, 0, 0, 0, 3));
    assert_eq!(keyboard.changes(), [0x15, 0x1F]);
    assert_eq!(keyboard.ram, keyboard.flash);
    let sent = keyboard.sent.iter().find(|s| s[1..3] == [0xA9, 0x15]);
    assert_eq!(
        sent.unwrap()[3..28],
        [
            0, 1, 2, 2, 0, 8, 7, 30, 29, 0x1A, 0, 0xE1, 0, 0, 0, 0, 0, 0x12, 0x00, 0x10, 0x12, 0,
            0, 0, 0
        ]
    );
    let was = vec![(KeyPosition(W), KeyJob::None)];
    assert_eq!(changed_jobs(&backup, &reading), Ok(was));
    // Taken off, its bytes stay and do nothing; the key is as it was.
    let reading = confirmed(keyboard.job(&mut backup, W, JobChange::Off));
    assert_eq!(depth(&reading, W).job, Some(KeyJob::None));
    assert_eq!(keyboard.ram[0][..SEVERAL_AT], before[0][..SEVERAL_AT]);
    assert_eq!(changed_jobs(&backup, &reading), Ok(vec![]));
}

// The four things of the firmware, each at each moment.
#[test]
fn every_action_has_the_number_of_the_firmware() {
    for (does, number) in [(Nothing, 0), (LetGo, 1), (Press, 2), (Tap, 6)] {
        for (at, byte, shift) in [(0, 11, 0), (1, 12, 0), (2, 12, 4), (3, 11, 4)] {
            let mut four = [Nothing; 4];
            four[at] = does;
            let job = ByDepth {
                keys: [Some(typed(stroke(4), four)), None, None, None],
                ..walk_and_run()
            };
            let bytes = Several::of(job).unwrap();
            assert_eq!(bytes.0[byte], number << shift, "{does:?} {at}");
            assert_eq!(bytes.job(), Some(job));
        }
    }
}

#[test]
fn another_job_by_depth_takes_the_same_place_and_another_key_the_next() {
    let mut keyboard = Keyboard::new();
    keyboard.put_several(D, 0, BYTES);
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.job(&mut backup, W, wants(walk_and_run())));
    assert_eq!(keyboard.key(W), slot(0, 0, 0, 0, 3 | 1 << 4));
    let mut other = walk_and_run();
    other.keys = [
        Some(typed(stroke(4), [Tap, Nothing, Nothing, Tap])),
        None,
        None,
        None,
    ];
    confirmed(keyboard.job(&mut backup, W, wants(other)));
    assert_eq!(keyboard.key(W), slot(0, 0, 0, 0, 3 | 1 << 4));
    assert_eq!(
        (keyboard.several(0), keyboard.several(1)[11]),
        (BYTES, 0x66)
    );
    // Two keys with the same bytes: a change of one is none of the other.
    keyboard.put_several(A, 0, BYTES);
    confirmed(keyboard.job(&mut backup, A, wants(other)));
    assert_eq!(keyboard.several(0), BYTES);
    assert_eq!(keyboard.key(A)[3], 2);
}

#[test]
fn what_would_stay_pressed_or_is_not_known_is_neither_sent_nor_written_over() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let mut ask = |job| change_job(&MODEL, &mut backup, KeyPosition(W), wants(job), later()).err();
    let stays = ByDepth {
        keys: [
            Some(typed(stroke(4), [Press, Nothing, LetGo, Nothing])),
            None,
            None,
            None,
        ],
        ..walk_and_run()
    };
    assert_eq!(ask(stays), Some(NotChanged::NotPossible));
    let points = |first, second| ByDepth {
        points: Some(DepthPoints {
            first: PressDepth(first),
            second: PressDepth(second),
        }),
        ..walk_and_run()
    };
    assert_eq!(ask(points(85, 300)), Some(NotChanged::Depth));
    assert_eq!(ask(points(80, 390)), Some(NotChanged::Depth));
    let none = ByDepth {
        points: None,
        ..walk_and_run()
    };
    assert_eq!(ask(none), Some(NotChanged::Depth));
    // And not when it is built by hand: the guard looks at the bytes.
    let message = |bytes: Several| Hall::Several(0, (2, 2), 0, bytes);
    let sent = |ask: Hall| [ask.head(), ask.rest()].concat();
    assert!(allowed(&sent(message(Several(BYTES)))[1..]));
    let wrong = Several::of(stays).unwrap();
    assert!(!allowed(&sent(message(wrong))[1..]));
    let mut again = BYTES;
    again[11] = 0x17;
    let mut far = sent(message(Several(BYTES)));
    far[6] = 20;
    assert!(!allowed(&sent(message(Several(again)))[1..]) && !allowed(&far[1..]));

    // "Press it again" is no word of ours, and a key that stays pressed could not be put back: both are left alone.
    for bytes in [again, wrong.0] {
        let mut keyboard = Keyboard::new();
        keyboard.put_several(W, 0, bytes);
        let mut backup = back_up(&keyboard.read()).unwrap();
        for to in [JobChange::Off, wants(walk_and_run())] {
            assert!(refused(&keyboard.job(&mut backup, W, to)));
        }
        assert_eq!(keyboard.several(0), bytes);
    }
    // A key with another job, and one in a pair.
    let mut keyboard = Keyboard::new();
    keyboard.put(W, slot(1, 12, 3, 3, 5));
    let mut backup = back_up(&keyboard.read()).unwrap();
    assert!(refused(&keyboard.job(
        &mut backup,
        W,
        wants(walk_and_run())
    )));
}

#[test]
fn a_keyboard_without_room_takes_no_other_one() {
    let mut keyboard = Keyboard::new();
    for (key, number) in (0..20_u16).zip(0..) {
        keyboard.put_several(key, number, BYTES);
    }
    let mut backup = back_up(&keyboard.read()).unwrap();
    assert!(refused(&keyboard.job(
        &mut backup,
        A,
        wants(walk_and_run())
    )));
}

#[test]
fn all_of_it_goes_back() {
    let mut keyboard = Keyboard::new();
    keyboard.put_several(D, 4, BYTES);
    let before = keyboard.ram[0].clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let mut other = walk_and_run();
    other.keys[1] = None;
    confirmed(keyboard.job(&mut backup, D, wants(other)));
    confirmed(keyboard.job(&mut backup, W, wants(other)));
    let file = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&file).unwrap();
    let dialog = restore(&MODEL, 0, &mut backup, later()).unwrap();
    let reading = confirmed(keyboard.talk(dialog));
    assert_eq!(changed_jobs(&backup, &reading), Ok(vec![]));
    assert_eq!(keyboard.several(4), BYTES);
    assert_eq!(keyboard.ram[0][..SEVERAL_AT], before[..SEVERAL_AT]);
}
