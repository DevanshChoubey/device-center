//! The older analog keyboards, with a synthetic one that does what `janeblower/easyrazer` 695830eb says of a real Huntsman V2 Analog
//! (`docs/en/devices/huntsman-v2-analog/protocol.md` L46-L91). No such keyboard was read here.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::BTreeMap;

use dc_core::Timestamp;
use dc_core::input_keys::{DepthChange, JobChange, KeyChange, KeyJob, PressDepth, RapidDistances};
use proptest::prelude::*;

use super::super::VENDOR;
use super::*;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed_depths, changed_rapid, plan, read, restore,
};
use crate::input::{find, guard, opened_only_for_settings, rule_comes_along, tells_how_deep};

const V2: u16 = 0x0266;
const MINI: u16 = 0x0282;
const A: u8 = 31;
const S: u8 = 32;
const D: u8 = 33;
const FN: u8 = 59;

struct Keyboard {
    product: u16,
    profile: u8,
    /// Press, release, and what the key does.
    keys: BTreeMap<u8, ([u8; 2], Block)>,
    /// Its answers are about the key of the question before.
    late: bool,
    deaf: bool,
    /// Puts something else on the key, too.
    careless: bool,
    writes: Vec<Vec<u8>>,
}

impl Keyboard {
    fn new(product: u16) -> Self {
        let types = |number: u8| {
            let name = super::super::buttons::name_of(product, number).unwrap();
            let usage = crate::input::keys::printed::usage(name).unwrap_or(0x65);
            ([0, 0], [2, 2, 0, usage, 0, 0, 0])
        };
        let numbers = super::super::buttons::numbers_of(product).into_iter();
        Self {
            product,
            profile: 1,
            keys: numbers.map(|n| (n, types(n))).collect(),
            late: false,
            deaf: false,
            careless: false,
            writes: Vec::new(),
        }
    }

    fn model(&self) -> &'static Model {
        find(VENDOR, self.product).unwrap()
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let args = sent[8..88].to_vec();
        answer[STATUS] = 2;
        let said = &mut answer[8..88];
        match u16::from_be_bytes([sent[CLASS], sent[ID]]) {
            0x0584 => said[0] = self.profile,
            0x028D => {
                assert_eq!((args[0], args[2]), (0, 0), "what it does now, without Fn");
                said[3..10].copy_from_slice(&self.keys[&args[1]].1);
            }
            0x0292 => {
                assert_eq!((sent[LENGTH], args[0], args[2]), (80, 0, 0));
                let (depths, does) = self.keys[&args[1]];
                said[3..5].copy_from_slice(&depths);
                said[5..12].copy_from_slice(&does);
                if self.late {
                    said[1] = 110;
                }
            }
            0x0212 => {
                assert_eq!((sent[LENGTH], args[0], args[2]), (80, 0, 0));
                self.writes.push(args[..12].to_vec());
                if !self.deaf {
                    let does = if self.careless {
                        [0; 7]
                    } else {
                        *args[5..].first_chunk().unwrap()
                    };
                    self.keys.insert(args[1], ([args[3], args[4]], does));
                }
            }
            // It does not know what the V3 Pro has (L122).
            0x0299 | 0x029A | 0x02A1 => panic!("asked for what it does not have"),
            other => panic!("{other:04X}"),
        }
        answer[CHECKSUM] = checksum(&answer);
        answer
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.writes.clear();
        let mut answer = Vec::new();
        let mut turns = 0;
        while let Some(next) = dialog.next() {
            turns += 1;
            assert!(turns < 5000, "it never ends");
            if let Some(frame) = next.frame {
                assert!(guard::allowed(Family::Razer, frame.bytes()));
                answer = self.respond(frame.bytes());
            }
            dialog.answer(&answer);
        }
        dialog.outcome()
    }

    fn read(&mut self) -> KeyReading {
        let dialog = read(self.model(), 0, (VENDOR, self.product)).unwrap();
        let outcome = self.talk(dialog);
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn deep(&mut self, backup: &mut KeyBackup, keys: &[u8], to: DepthChange) -> KeyOutcome {
        let keys: Vec<KeyPosition> = keys.iter().map(|k| (*k).into()).collect();
        let dialog = change_depths(self.model(), backup, &keys, to, later()).unwrap();
        self.talk(dialog)
    }
}

fn later() -> Timestamp {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NOW: AtomicI64 = AtomicI64::new(1_000_000);
    Timestamp::from_millis(NOW.fetch_add(2_000, Ordering::Relaxed))
}

fn press(reading: &KeyReading, key: u8) -> u16 {
    let mut depths = reading.depths.iter();
    depths.find(|d| d.position == key.into()).unwrap().press.0
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

#[test]
fn it_tells_how_deep_each_key_must_go_as_the_keyboard_takes_it() {
    for (product, keys, not_tried) in [(V2, 104, false), (MINI, 61, true)] {
        let mut keyboard = Keyboard::new(product);
        // The maker's app leaves 0, which the keyboard takes for 15 (L79-L82). 100 is 2.3235 mm.
        keyboard.keys.get_mut(&S).unwrap().0 = [100, 80];
        keyboard.keys.get_mut(&D).unwrap().0 = [255, 0];
        let reading = keyboard.read();
        assert_eq!(reading.depths.len(), keys, "{product:04X}");
        assert_eq!(
            [A, S, D].map(|key| press(&reading, key)),
            [162, 232, 356],
            "1.62 mm, 2.32 mm and 3.56 mm"
        );
        let limits = reading.limits.unwrap();
        assert_eq!((limits.min, limits.max), (PressDepth(160), PressDepth(350)));
        assert_eq!(reading.depths_not_tried, not_tried);
        assert!(!reading.kept && reading.fixed.is_some());
        // It has no rapid trigger and no pairs of its own (L122, L149).
        assert!(
            reading
                .depths
                .iter()
                .all(|d| !d.rapid && d.moves.is_none() && d.job.is_none())
        );
        assert_eq!(reading.farthest_move, Some(PressDepth(0)));
        assert!(!reading.jobs.last_wins && !reading.rapid_needs_one);
        assert_eq!(keyboard.writes, [] as [Vec<u8>; 0]);
        // Its rule came with an earlier version, for its light.
        let model = keyboard.model();
        assert!(
            tells_how_deep(model) && rule_comes_along(model) && !opened_only_for_settings(model)
        );
    }
}

#[test]
fn a_new_depth_goes_out_once_with_what_the_key_does() {
    let mut keyboard = Keyboard::new(V2);
    // S is let go 28 steps above, and plays the volume.
    let volume = [0x0A, 2, 0, 0xE9, 0, 0, 0];
    keyboard.keys.insert(S, ([100, 72], volume));
    let before = keyboard.keys.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let to = DepthChange::To(PressDepth(230));
    let reading = confirmed(keyboard.deep(&mut backup, &[A, S], to));
    // (2.3 - 1.5) / 2.1 * 255 is 97.1.
    assert_eq!(
        keyboard.writes,
        [
            vec![0, A, 0, 97, 85, 2, 2, 0, 4, 0, 0, 0],
            vec![0, S, 0, 97, 69, 0x0A, 2, 0, 0xE9, 0, 0, 0],
        ]
    );
    assert_eq!((press(&reading, A), press(&reading, S)), (230, 230));
    assert_eq!(
        changed_depths(&backup, &reading).unwrap(),
        [
            (KeyPosition(A.into()), Some(PressDepth(162))),
            (KeyPosition(S.into()), Some(PressDepth(232)))
        ]
    );
    assert_eq!(changed_rapid(&backup, &reading).unwrap(), []);
    assert_eq!(plan(&backup, &reading).unwrap().depths.len(), 2);
    confirmed(keyboard.deep(&mut backup, &[A], DepthChange::Original));
    assert_eq!(keyboard.writes, [vec![0, A, 0, 0, 0, 2, 2, 0, 4, 0, 0, 0]]);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.keys, before);
}

#[test]
fn every_depth_that_can_be_chosen_is_one_the_keyboard_keeps() {
    for tenths in 16..=35_u16 {
        for old in [[0, 0], [15, 5], [250, 5], [250, 240], [100, 95], [255, 255]] {
            let (key, _) = assigned::of(&[&[0, A, 0], &old[..], &[0; 7]].concat()).unwrap();
            let (press, release) = assigned::deep(key, PressDepth(tenths * 10)).unwrap();
            assert!((15..=250).contains(&press), "{press}");
            assert!(release >= 5 && release + 10 <= press, "{press} {release}");
            assert!(tenths == 16 || release + 12 <= press);
            let is = press * 21 / 255 + 15;
            assert!(is.abs_diff(tenths) <= 1, "{tenths} {press}");
        }
    }
}

#[test]
fn what_it_does_not_have_is_not_asked_for() {
    let mut keyboard = Keyboard::new(V2);
    // D plays a macro, which is not put back from here: its depth stays, too.
    keyboard
        .keys
        .insert(D, ([0, 0], [3, 3, 0x12, 0x34, 1, 0, 0]));
    let mut backup = back_up(&keyboard.read()).unwrap();
    let model = keyboard.model();
    let mut ask = |keys: &[u8], to| {
        let keys: Vec<KeyPosition> = keys.iter().map(|k| (*k).into()).collect();
        change_depths(model, &mut backup, &keys, to, later()).map(|_| ())
    };
    assert_eq!(
        ask(&[A], DepthChange::Rapid(true)),
        Err(NotChanged::NotPossible)
    );
    let moves = RapidDistances {
        press: Some(PressDepth(50)),
        release: None,
    };
    assert_eq!(
        ask(&[A], DepthChange::Distances(moves)),
        Err(NotChanged::NotPossible)
    );
    for depth in [150, 360, 400] {
        let to = DepthChange::To(PressDepth(depth));
        assert_eq!(ask(&[A], to), Err(NotChanged::Depth), "{depth}");
    }
    let pair = JobChange::Use(KeyJob::LastWins { with: S.into() });
    let job = change_job(model, &mut backup, A.into(), pair, later());
    assert_eq!(job.map(|_| ()), Err(NotChanged::NotPossible));
    let off = change(model, 0, &mut backup, A.into(), KeyChange::Off, later());
    assert_eq!(off.map(|_| ()), Err(NotChanged::Model));
    for key in [D, FN] {
        let to = DepthChange::To(PressDepth(200));
        let outcome = keyboard.deep(&mut backup, &[A, key], to);
        assert!(matches!(outcome, KeyOutcome::Refused(_)), "{outcome:?}");
        assert_eq!(keyboard.writes, [] as [Vec<u8>; 0], "nothing in part");
    }
}

#[test]
fn a_change_counts_only_when_it_is_read_back() {
    let to = DepthChange::To(PressDepth(200));
    let mut keyboard = Keyboard::new(V2);
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let outcome = keyboard.deep(&mut backup, &[A], to);
    assert!(matches!(outcome, KeyOutcome::Differs(_, keys) if keys == [A.into()]));
    assert_eq!(keyboard.writes.len(), 1, "a write is never sent twice");
    (keyboard.deaf, keyboard.careless) = (false, true);
    let outcome = keyboard.deep(&mut backup, &[A], to);
    assert!(matches!(outcome, KeyOutcome::Differs(_, keys) if keys == [A.into()]));
    // The copy is of another profile.
    (keyboard.careless, keyboard.profile) = (false, 2);
    let outcome = keyboard.deep(&mut backup, &[S], to);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    // An answer about another key is none.
    keyboard.late = true;
    let dialog = read(keyboard.model(), 0, (VENDOR, V2)).unwrap();
    assert!(matches!(keyboard.talk(dialog), KeyOutcome::NotRead(_)));
}

fn allowed(id: u8, length: u8, args: &[u8]) -> bool {
    let id = u16::from_be_bytes([2, id]);
    let bytes = report(OURS, &Command::new(id, length, args.to_vec()));
    guard::allowed(Family::Razer, &bytes)
}

#[test]
fn only_these_messages_may_be_sent() {
    let set =
        |head: [u8; 3], does: Block| allowed(0x12, 80, &[&head[..], &[97, 85], &does[..]].concat());
    let types = [2, 2, 0, 4, 0, 0, 0];
    assert!(set([0, A, 0], types));
    // Every stored profile, the layer of the Fn key, the Fn key, and a key that is none.
    assert!((1..=6).all(|p| !set([p, A, 0], types)));
    assert!(!set([0, A, 1], types) && !set([0, FN, 0], types) && !set([0, 200, 0], types));
    // A macro, the Fn key on another key, the mode of the driver, and bytes that are nothing.
    for does in [
        [3, 3, 0x12, 0x34, 1, 0, 0],
        [0x11, 1, 1, 0, 0, 0, 0],
        [0x11, 1, 3, 0, 0, 0, 0],
        [0xFF; 7],
    ] {
        assert!(!set([0, A, 0], does), "{does:?}");
    }
    assert!(!allowed(0x12, 12, &[0, A, 0, 97, 85, 2, 2, 0, 4, 0, 0, 0]));
    assert!(!allowed(
        0x12,
        80,
        &[0, A, 0, 97, 85, 2, 2, 0, 4, 0, 0, 0, 1]
    ));
    assert!(allowed(0x92, 80, &[0, A, 0]) && allowed(0x92, 80, &[0, FN, 0]));
    assert!(!allowed(0x92, 80, &[1, A, 0]) && !allowed(0x92, 80, &[0, A, 1]));
    assert!(!allowed(0x92, 80, &[0, 200, 0]) && !allowed(0x92, 80, &[0, A, 0, 1]));
    // What only the firmware has, and nobody tried.
    assert!(!allowed(0x11, 5, &[0, A, 0, 97, 85]) && !allowed(0x91, 5, &[0, A]));
}

proptest! {
    #[test]
    fn whatever_it_says_nothing_breaks(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..91), 0..60)) {
        let mut dialog = read(find(VENDOR, V2).unwrap(), 0, (VENDOR, V2)).unwrap();
        for answer in answers {
            if dialog.next().is_none() {
                break;
            }
            dialog.answer(&answer);
        }
        let _ = dialog.outcome();
    }
}
