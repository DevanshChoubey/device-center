//! "Keep it in the keyboard" for the Huntsman V3 Pro family, with the synthetic keyboard of [`super::tests`]. No such keyboard was written to.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use super::tests::{A, D, Keyboard, MINI, S, W, later};
use super::*;
use crate::input::guard::Refused;
use crate::input::keys::{back_up, keep, not_kept, plan, restore, stored_changed};
use dc_core::input_keys::{DepthChange, JobChange, KeyJob, PressDepth};

/// One whose A, S and D react otherwise than what is stored, with a pair of A and D, and its copy.
fn changed() -> (Keyboard, KeyBackup) {
    let mut keyboard = Keyboard::new(MINI);
    keyboard.keys[usize::from(W)].1 = true;
    keyboard.rest.0[usize::from(W)].1 = true;
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.depths(&mut backup, &[A, S], DepthChange::To(PressDepth(80)));
    keyboard.depths(&mut backup, &[D], DepthChange::Rapid(true));
    let pair = JobChange::Use(KeyJob::LastWins { with: D.into() });
    keyboard.job(&mut backup, A, pair);
    (keyboard, backup)
}

fn kept(keyboard: &mut Keyboard, backup: &mut KeyBackup) -> KeyOutcome {
    let dialog = keep(keyboard.model(), backup, later()).unwrap();
    keyboard.talk(dialog)
}

/// The changes that went out, each with its profile.
fn sent(keyboard: &Keyboard) -> Vec<(u8, u8)> {
    let changes = keyboard.sent.iter().filter(|s| s[ID] & 0x80 == 0);
    let of = |s: &Vec<u8>| s[8 + profile_at(u16::from_be_bytes([s[CLASS], s[ID]]))];
    changes.map(|s| (s[ID], of(s))).collect()
}

#[test]
fn what_differs_is_told_and_kept_with_as_few_messages_as_can_be() {
    let (mut keyboard, mut backup) = changed();
    let reading = keyboard.read();
    let expected: Vec<KeyPosition> = [A, S, D].map(KeyPosition::from).to_vec();
    assert_eq!(not_kept(&reading), Some(expected));
    assert!(!stored_changed(&backup, &reading));
    let live = keyboard.keys.clone();
    let KeyOutcome::Confirmed(reading) = kept(&mut keyboard, &mut backup) else {
        panic!("not kept");
    };
    assert_eq!(sent(&keyboard), [(0x19, 2), (0x1A, 2), (0x21, 2)]);
    assert_eq!((&keyboard.rest.0, &keyboard.keys), (&live, &live));
    assert_eq!(keyboard.rest.1, [1, A, D]);
    assert_eq!(not_kept(&reading), Some(Vec::new()));
    assert!(stored_changed(&backup, &reading));
    // Each message was read back before the next one.
    let ids: Vec<u8> = keyboard.sent.iter().map(|s| s[ID]).collect();
    for (at, id) in ids.iter().enumerate() {
        assert!(id & 0x80 != 0 || ids.get(at + 1) == Some(&0x99), "{at}");
    }
    // Once more there is nothing to write.
    assert!(matches!(
        kept(&mut keyboard, &mut backup),
        KeyOutcome::Read(_)
    ));
    assert_eq!(sent(&keyboard), []);
}

#[test]
fn the_originals_go_back_to_the_stored_profile_too() {
    let (mut keyboard, mut backup) = changed();
    let was = Keyboard::new(MINI).rest;
    kept(&mut keyboard, &mut backup);
    let reading = keyboard.read();
    assert_ne!(plan(&backup, &reading).unwrap().depths, []);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    let outcome = keyboard.talk(dialog);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    let mut first = was.0;
    first[usize::from(W)].1 = true;
    assert_eq!(keyboard.rest, (first.clone(), was.1));
    assert_eq!((keyboard.keys.clone(), keyboard.pair), (first, was.1));
}

// The coordinator's condition of 2026-12-28.
#[test]
fn it_can_be_broken_off_after_each_message_and_all_goes_back() {
    let (keyboard, backup) = changed();
    let mut whole = keyboard.clone();
    kept(&mut whole, &mut backup.clone());
    let changes: Vec<usize> = whole
        .sent
        .iter()
        .enumerate()
        .filter(|(_, s)| s[ID] & 0x80 == 0)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(changes.len(), 3);
    for last in changes {
        let (mut keyboard, mut backup) = (keyboard.clone(), backup.clone());
        // This message arrives, and nothing is heard after it.
        keyboard.mute_from = last + 1;
        let outcome = kept(&mut keyboard, &mut backup);
        assert!(
            matches!(outcome, KeyOutcome::NotConfirmed(_)),
            "{outcome:?}"
        );
        keyboard.mute_from = usize::MAX;
        let reading = keyboard.read();
        let left = not_kept(&reading).unwrap();
        assert!(stored_changed(&backup, &reading));
        let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
        let outcome = keyboard.talk(dialog);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
        let mut first = Keyboard::new(MINI).rest;
        first.0[usize::from(W)].1 = true;
        assert_eq!(keyboard.rest, first, "{left:?}");
        assert_eq!(keyboard.keys, first.0);
    }
}

#[test]
fn a_message_that_does_not_arrive_ends_it_and_the_keys_are_named() {
    let (mut keyboard, mut backup) = changed();
    keyboard.deaf = true;
    let outcome = kept(&mut keyboard, &mut backup);
    let all: Vec<KeyPosition> = [A, S, D].map(KeyPosition::from).to_vec();
    assert!(matches!(outcome, KeyOutcome::Differs(_, keys) if keys == all));
    assert_eq!(sent(&keyboard).len(), 1, "nothing more, and nothing twice");
}

#[test]
fn nothing_is_written_without_a_copy_of_the_profile_or_in_another_one() {
    let (mut keyboard, backup) = changed();
    // The person changed the profile at the keyboard.
    keyboard.profile = 3;
    let outcome = kept(&mut keyboard, &mut backup.clone());
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    assert_eq!(sent(&keyboard), []);
    keyboard.profile = 2;
    // A copy from before the stored profile was read gets it from the next reading.
    let half = backup.stored().len() / 2;
    let mut json = serde_json::to_value(&backup).unwrap();
    let bytes = json["profile_bytes"].as_array_mut().unwrap();
    bytes.truncate(half);
    let mut older: KeyBackup = serde_json::from_value(json).unwrap();
    let refused = keep(keyboard.model(), &mut older, later()).map(|_| ());
    assert_eq!(refused, Err(NotChanged::NoWayBack));
    let reading = keyboard.read();
    assert!(older.lacks(&reading) && older.complete(&reading, &[]));
    assert_eq!(older.stored(), backup.stored());
    // One that does not say what is stored is not written to, and is read all the same.
    let mut silent = Keyboard::new(MINI);
    silent.stored_unknown = true;
    let reading = silent.read();
    assert!(!reading.depths.is_empty() && not_kept(&reading).is_none());
    let mut backup = back_up(&reading).unwrap();
    assert!(keep(silent.model(), &mut backup, later()).is_err());
}

#[test]
fn the_guard_takes_a_stored_profile_only_from_this_job() {
    let live = Ask::SetPair([1, A, D]);
    let ask = Ask::Of(2, Box::new(live.clone()));
    let bytes = report(OURS, &ask.command());
    assert!(Frame::new(Family::Razer, bytes.clone()).is_err());
    let permit = Permit::new(bytes.clone());
    assert!(Frame::razer_kept(bytes.clone(), &permit).is_ok());
    let other = report(OURS, &Ask::Of(3, Box::new(live.clone())).command());
    assert_eq!(Frame::razer_kept(other, &permit), Err(Refused));
    // A permit helps nothing else: no other profile number, no question, not what a key does, and not the switch for all keys.
    for wrong in [
        report(OURS, &live.command()),
        report(OURS, &Ask::Of(7, Box::new(live)).command()),
        report(OURS, &Ask::Of(2, Box::new(Ask::Pair)).command()),
        report(OURS, &Command::new(0x0220, 2, vec![2, 1])),
        report(OURS, &Command::new(0x020D, 80, vec![2, A, 0, 2, 2, 0, 5])),
        report(
            OURS,
            &Command::new(0x021A, 8, vec![0, 2, 0xFF, 1, 8, 0, 8, 0]),
        ),
    ] {
        let permit = Permit::new(wrong.clone());
        assert_eq!(Frame::razer_kept(wrong, &permit), Err(Refused));
    }
}

#[test]
fn only_a_keyboard_that_can_keep_it_is_asked_what_is_stored() {
    let bytes = |profile, ask| report(OURS, &Ask::Of(profile, Box::new(ask)).command());
    let asks = || [Ask::Depths(vec![A]), Ask::Rapids(vec![A]), Ask::Pair];
    for ask in asks() {
        for profile in 1..=6 {
            let bytes = bytes(profile, ask.clone());
            assert!(Frame::new(Family::Razer, bytes.clone()).is_err());
            // Every product id there is.
            for product in 0..=u16::MAX {
                let keeps = of(product).is_some_and(|h| h.form == Form::Words);
                let taken = Frame::razer_at_rest(product, bytes.clone()).is_ok();
                assert_eq!(taken, keeps, "{product:04X}");
            }
        }
        for profile in [0, 7] {
            assert!(Frame::razer_at_rest(MINI, bytes(profile, ask.clone())).is_err());
        }
    }
    // F1 is no key of the Mini. A change, what a key does, and the switch for all keys are no such question.
    let f1 = bytes(1, Ask::Depths(vec![112]));
    assert!(Frame::razer_at_rest(0x02A6, f1.clone()).is_ok());
    for wrong in [
        f1,
        bytes(1, Ask::SetPair([1, A, D])),
        report(OURS, &Command::new(0x028D, 80, vec![1, A, 0])),
        report(OURS, &Command::new(0x02A0, 2, vec![1])),
    ] {
        assert!(Frame::razer_at_rest(MINI, wrong).is_err());
    }
}

/// The keyboards that can keep it.
const KEEP: [u16; 8] = [
    0x02A6, 0x02A7, 0x02B0, 0x02CF, 0x02D0, 0x02D8, 0x02E5, 0x02E6,
];

/// A report as it goes out, written here byte by byte: its command, how many bytes it announces, and what it says.
fn frame(command: [u8; 2], announced: u8, says: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0x1F, 0, 0, 0, announced, command[0], command[1]];
    bytes.extend(says);
    bytes.resize(90, 0);
    summed(bytes)
}

/// With its checksum: every byte from the third on, up to it.
fn summed(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes[88] = bytes[2..88].iter().fold(0, |sum, b| sum ^ b);
    bytes
}

/// The three questions about the key A, which has the number 31.
fn questions(profile: u8) -> [Vec<u8>; 3] {
    [
        frame([0x02, 0x99], 7, &[0, profile, 31]),
        frame([0x02, 0x9A], 8, &[0, profile, 31]),
        frame([0x02, 0xA1], 4, &[profile]),
    ]
}

#[test]
fn of_a_stored_profile_these_frames_pass_and_no_other() {
    let passes = |product, bytes: &[u8]| Frame::razer_at_rest(product, bytes.to_vec()).is_ok();
    for product in KEEP {
        for profile in 0..=u8::MAX {
            for question in questions(profile) {
                let stored = (1..=6).contains(&profile);
                assert_eq!(passes(product, &question), stored, "{profile}");
            }
        }
        // Every other command there is, with the same words.
        for command in 0..=u16::MAX {
            let command = command.to_be_bytes();
            for (announced, says) in [(7, [0, 1, 31]), (8, [0, 1, 31]), (4, [1, 0, 0])] {
                let bytes = frame(command, announced, &says);
                let known = questions(1).contains(&bytes);
                assert_eq!(passes(product, &bytes), known, "{command:02X?}");
            }
        }
    }
    for product in (0..=u16::MAX).filter(|p| !KEEP.contains(p)) {
        assert!(!questions(1).iter().any(|q| passes(product, q)));
    }
}

#[test]
fn one_byte_otherwise_and_the_frame_is_refused() {
    let numbers = crate::input::razer::buttons::numbers_of(MINI);
    for (n, question) in questions(1).into_iter().enumerate() {
        // Where the profile is, and where the key.
        let (profile, key) = if n == 2 { (8, None) } else { (9, Some(10)) };
        for at in 0..question.len() {
            for value in (0..=u8::MAX).filter(|v| *v != question[at]) {
                let mut bytes = question.clone();
                bytes[at] = value;
                let allowed = (at == profile && (1..=6).contains(&value))
                    || (Some(at) == key && numbers.contains(&value));
                // With a checksum that fits, but where the checksum itself is the other byte.
                let bytes = if at == 88 { bytes } else { summed(bytes) };
                let taken = Frame::razer_at_rest(MINI, bytes).is_ok();
                assert_eq!(taken, allowed, "question {n}, byte {at}: {value:02X}");
            }
        }
    }
}

// Written by Device Center itself as it was at e22d3cd4, before a copy had what the profile in the keyboard has, from the synthetic keyboard of these
// tests. What the file says is not what is tested: only that such a file on a person's disk still loads, and helps.
#[test]
fn a_copy_from_before_the_stored_profile_loads_and_gets_it_from_the_next_reading() {
    let file = include_str!("old/copy_before_keep.json");
    let mut old: KeyBackup = serde_json::from_str(file).unwrap();
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        file,
        "nothing is lost"
    );
    let mut keyboard = Keyboard::new(MINI);
    let refused = keep(keyboard.model(), &mut old.clone(), later()).map(|_| ());
    assert_eq!(refused, Err(NotChanged::NoWayBack));
    let now = keyboard.read();
    assert!(old.lacks(&now) && old.complete(&now, &[]));
    assert!(!old.lacks(&now));
    assert!(keep(keyboard.model(), &mut old, later()).is_ok());
}
