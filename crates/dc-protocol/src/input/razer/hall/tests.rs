//! The analog keys of the Huntsman V3 Pro family, with a synthetic keyboard that does what the reading of the maker's firmware says
//! (`janeblower/easyrazer` 695830eb, `docs/en/devices/huntsman-v3-analog/protocol.md`). No such keyboard was read.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_core::input_keys::{
    DepthChange, JobChange, KeyChange, KeyDepth, KeyJob, KeyStroke, PressDepth, RapidDistances,
};
use proptest::prelude::*;

use super::super::VENDOR;
use super::change::{LEAST_GAP, reacting};
use super::*;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed_depths, changed_jobs, changed_rapid, read,
    restore,
};
use crate::input::{find, guard};

pub(super) const MINI: u16 = 0x02B0;
pub(super) const A: u8 = 31;
pub(super) const S: u8 = 32;
pub(super) const D: u8 = 33;
pub(super) const W: u8 = 18;

/// 1.2 mm, which the maker's app has at first, and let go a little above; 0.5 mm for rapid trigger, which is off.
const FIRST: ([u16; 2], bool, [u16; 2]) = ([18_018, 19_656], false, [8_190, 8_190]);

/// What a profile has of a key: release and press, whether rapid trigger is on, up and down.
type OfKey = ([u16; 2], bool, [u16; 2]);

#[derive(Clone)]
pub(super) struct Keyboard {
    pub(super) product: u16,
    pub(super) profile: u8,
    /// Release and press, whether rapid trigger is on, up and down; by the number of the key.
    pub(super) keys: Vec<OfKey>,
    pub(super) pair: [u8; 3],
    /// The same in the stored profile in use.
    pub(super) rest: (Vec<OfKey>, [u8; 3]),
    /// It does not know these commands.
    unknown: Vec<u16>,
    /// It does not say what its stored profile has.
    pub(super) stored_unknown: bool,
    /// It says yes to a change and does nothing.
    pub(super) deaf: bool,
    /// It says nothing any more from this message on.
    pub(super) mute_from: usize,
    pub(super) sent: Vec<Vec<u8>>,
}

impl Keyboard {
    pub(super) fn new(product: u16) -> Self {
        Self {
            product,
            profile: 2,
            keys: vec![FIRST; 256],
            pair: [0; 3],
            rest: (vec![FIRST; 256], [0; 3]),
            unknown: Vec::new(),
            stored_unknown: false,
            deaf: false,
            mute_from: usize::MAX,
            sent: Vec::new(),
        }
    }

    fn model_keys(&self) -> Vec<u8> {
        super::super::buttons::numbers_of(self.product)
            .into_iter()
            .filter(|k| *k != 59)
            .collect()
    }

    pub(super) fn model(&self) -> &'static Model {
        find(VENDOR, self.product).unwrap()
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let id = u16::from_be_bytes([sent[CLASS], sent[ID]]);
        let args = &sent[8..88];
        let (head, said) = answer.split_at_mut(8);
        head[STATUS] = 2;
        let count = |each: usize| (usize::from(sent[LENGTH]) - 2) / each;
        let word = |b: &[u8]| u16::from_be_bytes([b[0], b[1]]);
        let of = if matches!(id, 0x02A1 | 0x0221) { 0 } else { 1 };
        let is_live = args[of] == 0;
        if matches!(id, 0x0299 | 0x029A | 0x02A1 | 0x0219 | 0x021A | 0x0221) {
            assert!(is_live || args[of] == self.profile, "another profile");
            assert!(of == 0 || args[0] == 0, "words");
        }
        let (keys, pair) = if is_live {
            (&mut self.keys, &mut self.pair)
        } else {
            (&mut self.rest.0, &mut self.rest.1)
        };
        match id {
            _ if self.unknown.contains(&id) => head[STATUS] = 5,
            0x0299 | 0x029A | 0x02A1 if !is_live && self.stored_unknown => head[STATUS] = 5,
            0x0584 => said[0] = self.profile,
            0x028D => {
                assert_eq!(args[0], 0, "what it does now");
                let usage = crate::input::keys::printed::usage(name(args[1])).unwrap_or(0x65);
                said[3..7].copy_from_slice(&[2, 2, 0, usage]);
            }
            0x0299 => {
                for i in 0..count(5) {
                    let key = args[2 + i];
                    let ([up, down], ..) = keys[usize::from(key)];
                    let at = 2 + i * 5;
                    said[at] = key;
                    said[at + 1..at + 3].copy_from_slice(&up.to_be_bytes());
                    said[at + 3..at + 5].copy_from_slice(&down.to_be_bytes());
                }
            }
            0x029A => {
                for i in 0..count(6) {
                    let key = args[2 + i];
                    let (_, on, [up, down]) = keys[usize::from(key)];
                    let at = 2 + i * 6;
                    (said[at], said[at + 1]) = (key, on.into());
                    said[at + 2..at + 4].copy_from_slice(&up.to_be_bytes());
                    said[at + 4..at + 6].copy_from_slice(&down.to_be_bytes());
                }
            }
            0x02A1 => said[1..4].copy_from_slice(&*pair),
            0x0219 | 0x021A | 0x0221 if self.deaf => {}
            0x0219 => {
                for key in args[2..].chunks(5).take(count(5)) {
                    keys[usize::from(key[0])].0 = [word(&key[1..]), word(&key[3..])];
                }
            }
            0x021A => {
                for key in args[2..].chunks(6).take(count(6)) {
                    let to = &mut keys[usize::from(key[0])];
                    to.1 = key[1] == 1;
                    to.2 = [word(&key[2..]), word(&key[4..])];
                }
            }
            0x0221 => {
                *pair = [args[1], args[2], args[3]];
            }
            other => panic!("{other:04X}"),
        }
        answer[CHECKSUM] = checksum(&answer);
        // What the profile in use gets counts at once.
        if !is_live && id & 0x80 == 0 {
            (self.keys, self.pair) = self.rest.clone();
        }
        answer
    }

    pub(super) fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        let mut answer = Vec::new();
        let mut turns = 0;
        while let Some(next) = dialog.next() {
            turns += 1;
            assert!(turns < 2000, "it never ends");
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                let kept = next_is_kept(&sent);
                assert_eq!(guard::allowed(Family::Razer, &sent), !kept);
                self.sent.push(sent.clone());
                answer = if self.sent.len() <= self.mute_from {
                    self.respond(&sent)
                } else {
                    Vec::new()
                };
            }
            dialog.answer(&answer);
        }
        dialog.outcome()
    }

    pub(super) fn read(&mut self) -> KeyReading {
        let dialog = read(self.model(), 0, (VENDOR, self.product)).unwrap();
        let outcome = self.talk(dialog);
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    /// The commands that change something, in order.
    fn changes(&self) -> Vec<u8> {
        let ids = self.sent.iter().map(|s| (s[CLASS], s[ID]));
        ids.filter(|(_, id)| id & 0x80 == 0)
            .map(|(_, id)| id)
            .collect()
    }

    pub(super) fn depths(
        &mut self,
        backup: &mut KeyBackup,
        keys: &[u8],
        to: DepthChange,
    ) -> KeyOutcome {
        let keys: Vec<KeyPosition> = keys.iter().map(|k| (*k).into()).collect();
        let dialog = change_depths(self.model(), backup, &keys, to, later()).unwrap();
        self.talk(dialog)
    }

    pub(super) fn job(&mut self, backup: &mut KeyBackup, key: u8, to: JobChange) -> KeyOutcome {
        let dialog = change_job(self.model(), backup, key.into(), to, later()).unwrap();
        self.talk(dialog)
    }
}

/// Whether it changes a stored profile, which the guard takes only from that one job.
fn next_is_kept(sent: &[u8]) -> bool {
    let of = if sent[ID] == 0x21 { 8 } else { 9 };
    matches!(sent[ID], 0x19 | 0x1A | 0x21) && sent[of] != 0
}

/// What is printed on the key with this number.
fn name(number: u8) -> &'static str {
    super::super::buttons::name_of(MINI, number).unwrap_or("")
}

/// Every change at another time, far enough apart.
pub(super) fn later() -> Timestamp {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NOW: AtomicI64 = AtomicI64::new(1_000_000);
    Timestamp::from_millis(NOW.fetch_add(2_000, Ordering::Relaxed))
}

fn depth(reading: &KeyReading, key: u8) -> KeyDepth {
    let mut depths = reading.depths.iter();
    *depths.find(|d| d.position == key.into()).unwrap()
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

fn is_refused(outcome: &KeyOutcome) -> bool {
    matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(_)))
}

#[test]
fn it_tells_how_every_key_reacts_and_that_it_forgets() {
    let mut keyboard = Keyboard::new(MINI);
    keyboard.keys[usize::from(A)] = ([1_638, 3_276], true, [1_638, 4_914]);
    // It is no whole tenth, and is not rounded.
    keyboard.keys[usize::from(S)].0 = [100, 20_000];
    let reading = keyboard.read();
    let a = depth(&reading, A);
    assert_eq!((a.press, a.rapid), (PressDepth(20), true));
    let moves = a.moves.unwrap();
    assert_eq!(moves.press.thousandths(), 300);
    assert_eq!(moves.release.thousandths(), 100);
    assert_eq!(depth(&reading, D).press, PressDepth(120));
    assert!(reading.depths.iter().all(|d| d.position != S.into()));
    assert_eq!((reading.offers.len(), reading.depths.len()), (61, 60));
    assert_eq!(reading.map.profile, 2);
    assert!(!reading.kept && reading.fixed.is_some());
    assert_eq!(reading.limits.unwrap().max, PressDepth(400));
    // The author of the source changed it on this model.
    assert!(!reading.depths_not_tried && !reading.jobs.not_tried);
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
}

#[test]
fn every_model_has_its_keys_and_says_who_tried_it() {
    for (product, keys, most) in [
        (0x02A6, 104, 400),
        (0x02CF, 104, 400),
        (0x02A7, 84, 400),
        (0x02D0, 84, 400),
        (0x02D8, 84, 400),
        (0x02E5, 87, 400),
        (0x02E6, 84, 280),
    ] {
        let mut keyboard = Keyboard::new(product);
        let reading = keyboard.read();
        assert_eq!(reading.depths.len(), keys, "{product:04X}");
        assert_eq!(reading.limits.unwrap().max, PressDepth(most));
        assert!(reading.depths_not_tried && reading.rapid_not_tried && reading.jobs.not_tried);
        assert!(back_up(&reading).is_some());
    }
}

#[test]
fn a_keyboard_that_does_not_know_the_questions_only_shows_its_keys() {
    let mut keyboard = Keyboard::new(MINI);
    for unknown in [0x0299, 0x029A, 0x02A1] {
        keyboard.unknown = vec![unknown];
        let reading = keyboard.read();
        assert!(reading.depths.is_empty() && reading.limits.is_none());
        assert_eq!(reading.offers.len(), 61);
        assert_eq!(back_up(&reading), None);
    }
}

#[test]
fn several_keys_get_a_depth_in_what_it_does_now() {
    let mut keyboard = Keyboard::new(MINI);
    keyboard.keys[usize::from(D)].0 = [0, 65_520];
    let before = keyboard.keys.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A, D], DepthChange::To(PressDepth(80))));
    // One message, and the same way back up as before.
    assert_eq!(keyboard.changes(), [0x19]);
    assert_eq!(keyboard.keys[usize::from(A)].0, [11_466, 13_104]);
    // From 4.0 mm all the way up: that is too far for 0.8 mm, so it is half of the way.
    assert_eq!(keyboard.keys[usize::from(D)].0, [6_552, 13_104]);
    assert_eq!(depth(&reading, A).press, PressDepth(80));
    assert_eq!(
        changed_depths(&backup, &reading).unwrap(),
        [
            (KeyPosition(A.into()), Some(PressDepth(120))),
            (KeyPosition(D.into()), Some(PressDepth(400)))
        ]
    );
    assert!(!backup.is_cut_off());
    confirmed(keyboard.depths(&mut backup, &[A, D], DepthChange::Original));
    assert_eq!(keyboard.keys, before);
}

// A key that is let go only at 0 stays down with the least noise of its sensor (review of 2026-12-27).
#[test]
fn a_new_depth_never_leaves_a_key_that_is_let_go_only_at_the_very_top() {
    let most = 40_u16;
    for old in (1..=most).map(|n| n * TENTH) {
        // Each distance it can have now, in steps that no number of the keyboard has in common, and both ends.
        for gap in (1..=old).step_by(97).chain([1, LEAST_GAP, old - 1, old]) {
            let is = Key {
                form: Form::Words,
                does: None,
                number: A,
                release: old - gap,
                press: old,
                rapid: false,
                up: 8_190,
                down: 8_190,
            };
            for tenths in 1..=most {
                let to = DepthChange::To(PressDepth(tenths * 10));
                let new = reacting(is, to, is).unwrap();
                assert_eq!(new.press, tenths * TENTH);
                let now = new.press - new.release;
                assert!(new.release > 0 && new.release < new.press, "{is:?} {new:?}");
                assert!(now <= new.press / 2 && now >= LEAST_GAP, "{is:?} {new:?}");
                // The distance it had, wherever there is room for it.
                if (LEAST_GAP..=new.press / 2).contains(&gap) {
                    assert_eq!(now, gap);
                }
            }
            // What it had goes back as it was, also a release of 0.
            assert_eq!(reacting(is, DepthChange::Original, is), Ok(is));
        }
    }
}

#[test]
fn rapid_trigger_is_changed_only_while_a_key_has_it() {
    let mut keyboard = Keyboard::new(MINI);
    let mut backup = back_up(&keyboard.read()).unwrap();
    // No key has it: whether the switch of the whole profile is on is not known.
    for keys in [vec![A], keyboard.model_keys()] {
        let outcome = keyboard.depths(&mut backup, &keys, DepthChange::Rapid(true));
        assert!(is_refused(&outcome));
    }
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
    // Its distances can be set all the same.
    let new = DepthChange::Distances(RapidDistances::both(PressDepth(30)));
    confirmed(keyboard.depths(&mut backup, &[A], new));
    assert_eq!(keyboard.keys[usize::from(A)].2, [4_914, 4_914]);

    let mut keyboard = Keyboard::new(MINI);
    keyboard.keys[usize::from(W)].1 = true;
    let before = keyboard.keys.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A, S], DepthChange::Rapid(true)));
    assert_eq!(keyboard.changes(), [0x1A]);
    assert_eq!(changed_rapid(&backup, &reading).unwrap().len(), 2);
    // The last one keeps it.
    let outcome = keyboard.depths(&mut backup, &[A, S, W], DepthChange::Rapid(false));
    assert!(is_refused(&outcome));
    confirmed(keyboard.depths(&mut backup, &[A, S], DepthChange::Rapid(false)));
    assert_eq!(keyboard.keys, before);
}

#[test]
fn a_pair_is_made_once_and_taken_off() {
    let mut keyboard = Keyboard::new(MINI);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let with = KeyPosition(D.into());
    let pair = JobChange::Use(KeyJob::LastWins { with });
    let reading = confirmed(keyboard.job(&mut backup, A, pair));
    assert_eq!((keyboard.changes(), keyboard.pair), (vec![0x21], [1, A, D]));
    assert_eq!(depth(&reading, A).job, Some(KeyJob::LastWins { with }));
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    // There is room for one.
    let outcome = keyboard.job(
        &mut backup,
        W,
        JobChange::Use(KeyJob::LastWins { with: S.into() }),
    );
    assert!(is_refused(&outcome));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!(keyboard.pair, [0; 3]);
    let mut refused = |to| {
        let model = keyboard.model();
        change_job(model, &mut backup, A.into(), JobChange::Use(to), later()).err()
    };
    let not = Some(NotChanged::NotPossible);
    assert_eq!(refused(KeyJob::Stays { repeats: false }), not);
    let tap = KeyStroke::new(0, 4).unwrap();
    assert_eq!(refused(KeyJob::TapHold { tap, within: 200 }), not);
    assert!(refused(KeyJob::LastWins { with: A.into() }).is_some());
}

#[test]
fn what_cannot_be_is_not_sent() {
    let mut keyboard = Keyboard::new(0x02E6);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let model = keyboard.model();
    let mut ask = |key: u8, to| change_depths(model, &mut backup, &[key.into()], to, later()).err();
    let to = |d| DepthChange::To(PressDepth(d));
    assert_eq!(ask(A, to(290)), Some(NotChanged::Depth));
    assert_eq!(ask(A, to(0)), Some(NotChanged::Depth));
    assert!(matches!(ask(A, to(125)), Some(NotChanged::ReadOnly(_))));
    let distances = |d| DepthChange::Distances(RapidDistances::both(PressDepth(d)));
    assert_eq!(ask(A, distances(110)), Some(NotChanged::Steps));
    // No number pad.
    assert_eq!(ask(91, to(100)), Some(NotChanged::NoSuchKey));
    // The Fn key stays, and so does what a key does.
    let outcome = keyboard.depths(&mut backup, &[59], to(100));
    assert!(is_refused(&outcome));
    let off = change(model, 0, &mut backup, A.into(), KeyChange::Off, later());
    assert_eq!(off.err(), Some(NotChanged::Model));
}

#[test]
fn what_a_key_never_had_cannot_go_back_and_stays() {
    let mut keyboard = Keyboard::new(MINI);
    // 0 would mean "as it is".
    keyboard.keys[usize::from(A)].2 = [0, 8_190];
    let mut backup = back_up(&keyboard.read()).unwrap();
    let new = DepthChange::Distances(RapidDistances::both(PressDepth(30)));
    let refused = change_depths(keyboard.model(), &mut backup, &[A.into()], new, later());
    assert_eq!(refused.err(), Some(NotChanged::NoWayBack));
}

#[test]
fn a_change_that_does_not_arrive_is_told() {
    let mut keyboard = Keyboard::new(MINI);
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let outcome = keyboard.depths(&mut backup, &[A], DepthChange::To(PressDepth(80)));
    assert!(matches!(outcome, KeyOutcome::Differs(_, places) if places == [A.into()]));
    assert_eq!(keyboard.changes(), [0x19]);
}

#[test]
fn a_keyboard_that_falls_silent_is_not_believed() {
    let mut whole = Keyboard::new(MINI);
    let backup = back_up(&whole.read()).unwrap();
    let to = DepthChange::To(PressDepth(80));
    confirmed(whole.depths(&mut backup.clone(), &[A], to));
    for mute_from in 0..whole.sent.len() {
        let mut keyboard = Keyboard::new(MINI);
        keyboard.mute_from = mute_from;
        let outcome = keyboard.depths(&mut backup.clone(), &[A], to);
        if keyboard.changes().is_empty() {
            assert!(matches!(outcome, KeyOutcome::NotRead(_)), "{mute_from}");
        } else {
            assert!(
                matches!(outcome, KeyOutcome::NotConfirmed(_)),
                "{mute_from}"
            );
            assert_eq!(keyboard.changes(), [0x19], "it is never sent twice");
        }
    }
}

#[test]
fn everything_goes_back_and_not_to_another_profile() {
    let mut keyboard = Keyboard::new(MINI);
    keyboard.keys[usize::from(W)].1 = true;
    keyboard.pair = [1, S, W];
    let before = (keyboard.keys.clone(), keyboard.pair);
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[A, W], DepthChange::To(PressDepth(70))));
    confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Rapid(true)));
    confirmed(keyboard.job(&mut backup, S, JobChange::Off));
    let file = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&file).unwrap();
    keyboard.profile = 3;
    let changed = keyboard.keys.clone();
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    let outcome = keyboard.talk(dialog);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    assert_eq!(keyboard.keys, changed);
    keyboard.profile = 2;
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!((keyboard.keys.clone(), keyboard.pair), before);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    assert!(matches!(keyboard.talk(dialog), KeyOutcome::Read(_)));
}

#[test]
fn rapid_trigger_of_all_keys_does_not_go_back_to_none() {
    let mut keyboard = Keyboard::new(MINI);
    let mut backup = back_up(&keyboard.read()).unwrap();
    // Somebody turned it on at the keyboard.
    keyboard.keys[usize::from(A)].1 = true;
    keyboard.keys[usize::from(S)].1 = true;
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    let outcome = keyboard.talk(dialog);
    assert!(matches!(outcome, KeyOutcome::Differs(_, left) if left == [A.into()]));
    assert!(keyboard.keys[usize::from(A)].1 && !keyboard.keys[usize::from(S)].1);
}

fn allowed(id: u8, length: u8, args: &[u8]) -> bool {
    let id = u16::from_be_bytes([2, id]);
    let bytes = report(OURS, &Command::new(id, length, args.to_vec()));
    guard::allowed(Family::Razer, &bytes)
}

#[test]
fn only_these_messages_may_be_sent() {
    // How deep a key is now, and the mode of a key's own.
    for id in [0x1F, 0x27, 0x9C, 0x9F] {
        assert!(!allowed(id, 7, &[0, 0, A]) && !allowed(id, 2, &[0, 1]));
    }
    // Rapid trigger all the way: of what the keyboard does now alone, on or off, and nothing after it.
    assert!(allowed(0xA0, 2, &[0]) && allowed(0x20, 2, &[0, 0]) && allowed(0x20, 2, &[0, 1]));
    for id in [0x20, 0xA0] {
        assert!((1..=6).all(|p| !allowed(id, 2, &[p]) && !allowed(id, 2, &[p, 1])));
        assert!(!allowed(id, 7, &[0, 0, A]) && !allowed(id, 2, &[0, 2]));
        assert!(!allowed(id, 3, &[0, 1]) && !allowed(id, 2, &[0, 1, 1]));
    }
    let depth = [0x46, 0x62, 0x4C, 0xC8];
    let set = |head: [u8; 3], values: &[u8]| allowed(0x19, 7, &[&head[..], values].concat());
    assert!(set([0, 0, A], &depth));
    // A byte for a word, every stored profile, all keys at once, a key that is none, 0 mm, and let go below where it counts.
    assert!(!set([1, 0, A], &depth) && !set([0, 0, 0xFF], &depth) && !set([0, 0, 200], &depth));
    assert!((1..=6).all(|p| !set([0, p, A], &depth)));
    assert!(!set([0, 0, A], &[0, 0, 0, 0]) && !set([0, 0, A], &[0x4C, 0xC8, 0x46, 0x62]));
    assert!(!allowed(0x19, 8, &[0, 0, A, 0x46, 0x62, 0x4C, 0xC8]));
    let rapid = |key, on, up: u8, down: u8| allowed(0x1A, 8, &[0, 0, key, on, up, 0, down, 0]);
    assert!(rapid(A, 1, 8, 8) && rapid(A, 0, 8, 8));
    assert!(!rapid(0xFF, 1, 8, 8) && !rapid(A, 2, 8, 8) && !rapid(A, 1, 0, 8));
    assert!(!allowed(0x1A, 8, &[0, 1, A, 1, 8, 0, 8, 0]));
    assert!(allowed(0x21, 4, &[0, 1, A, D]) && allowed(0x21, 4, &[0, 0, 0, 0]));
    assert!(!allowed(0x21, 4, &[0, 1, A, A]) && !allowed(0x21, 4, &[0, 1, A, 0]));
    assert!(!allowed(0x21, 4, &[1, 1, A, D]) && !allowed(0x21, 4, &[0, 2, A, D]));
    assert!(allowed(0x99, 7, &[0, 0, A]) && !allowed(0x99, 7, &[0, 0, 0]));
    assert!(!allowed(0x99, 72, &[0, 0, A]));
    // What the stored profiles have is asked before it is kept (approved 2026-12-28 by the coordinator, under the owner's delegation); there are six.
    for profile in 1..=6 {
        assert!(allowed(0x99, 7, &[0, profile, A]) && allowed(0x9A, 8, &[0, profile, A]));
        assert!(allowed(0xA1, 4, &[profile]) && !allowed(0x21, 4, &[profile, 1, A, D]));
        assert!(!allowed(0x1A, 8, &[0, profile, A, 1, 8, 0, 8, 0]));
        assert!(!allowed(0x92, 80, &[profile, A, 0]) && !allowed(0xA0, 2, &[profile]));
    }
    assert!(!allowed(0x99, 7, &[0, 7, A]) && !allowed(0xA1, 4, &[7]));
}

proptest! {
    #[test]
    fn whatever_it_says_nothing_breaks(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..91), 0..60)) {
        let model = find(VENDOR, MINI).unwrap();
        let mut dialog = read(model, 0, (VENDOR, MINI)).unwrap();
        for answer in answers {
            if dialog.next().is_none() {
                break;
            }
            dialog.answer(&answer);
        }
        let _ = dialog.outcome();
    }

    #[test]
    fn a_copy_of_any_bytes_is_read_or_refused(bytes in prop::collection::vec(any::<u8>(), 0..700)) {
        for form in [Form::Words, Form::Assigned] {
            if let Some(values) = Values::stored(form, &bytes) {
                prop_assert_eq!(values.to_store(), bytes.clone());
            }
        }
    }
}
