//! With a made-up keyboard that has the captured messages of a real 60HE+ (`eng1n88r/wooting` 7d4c6ad0, `docs/captures/README.md`;
//! `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/wooting-support.md`) and does with a change what both say.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::VecDeque;

use dc_core::Timestamp;
use dc_core::by_depth::DepthDoes::{LetGo, Nothing, Press};
use dc_core::by_depth::{ByDepth, DepthKey, DepthPoints};
use dc_core::input_keys::{
    Counts, DepthChange, JobChange, KeyAction, KeyChange, KeyDepth, KeyJob, KeyStroke, OtherAction,
    PressDepth, RapidDistances,
};
use proptest::prelude::*;

use super::deep::Dks;
use super::proto::{Field, Value, fields, message, numbers};
use super::values::{Kind, Values, matrix};
use super::*;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed_depths, changed_jobs, changed_rapid, read,
    restore,
};
use crate::input::{ask, find, guard, opened_only_for_settings};

const PLUS: u16 = 0x1320;
const W: u8 = 44;
const A: u8 = 64;
const S: u8 = 65;
const D: u8 = 66;
/// The Fn key.
const FN: u8 = 117;

/// 1.6 mm, rapid trigger off, 0.4 mm of it, and only below the depth. observed: 60HE+, firmware 2.14.1, "actuation 1.6".
const BASE: [u8; 20] = [
    0x08, 0x99, 0xB3, 0x01, 0x10, 0x01, 0x18, 0x00, 0x20, 0xE6, 0x8C, 0x01, 0x28, 0x00, 0x30, 0x02,
    0x38, 0x01, 0x48, 0x00,
];
/// observed: the profile "Typing" of the same keyboard: rapid trigger for W, A, S and D.
const WASD: [u8; 12] = [
    0x0A, 0x0A, 0x08, 0x42, 0x08, 0x61, 0x08, 0x62, 0x08, 0x63, 0x18, 0x01,
];
/// observed: 60HE+, firmware 2.13.0, Wootility 5.4.2: of A and D the last one counts.
const PAIR: [u8; 18] = [
    0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x04, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00,
    0x18, 0x01,
];
/// observed, the same keyboard: the beginning of an answer to the question for the live depths, and made-up depths after it.
const LIVE_REPORT: [u8; 12] = [
    3, 0xD1, 0xDA, 0x4A, 0x88, 0xA8, 0, 0xEE, 0xEE, 0xEE, 0xEE, 0xEE,
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Profile {
    base: Vec<u8>,
    depths: Vec<u8>,
    rapids: Vec<u8>,
    jobs: Vec<u8>,
}

struct Keyboard {
    product: u16,
    version: [u8; 3],
    active: u8,
    /// In its memory.
    profile: Profile,
    /// The jobs it has now.
    jobs: Vec<u8>,
    /// It says nothing to these commands.
    unknown: Vec<u8>,
    /// It says yes to a change and does nothing.
    deaf: bool,
    /// It says nothing any more from this report on.
    mute_from: usize,
    /// Before the answer to this read, counted from 0, another program gets one to its question for the live depths.
    live_at: usize,
    reads: usize,
    sent: Vec<Vec<u8>>,
    waiting: VecDeque<Vec<u8>>,
}

fn codes_of() -> Vec<u8> {
    let mut codes = vec![0xFF; 126];
    for (place, code) in [(W, 23), (A, 1), (S, 19), (D, 4), (FN, 0xEA), (63, 0x36)] {
        codes[usize::from(place)] = code;
    }
    codes
}

/// As the keyboard writes a list that it was sent: the keys of a group in one field.
fn packed(rapids: &[u8]) -> Vec<u8> {
    let groups = fields(rapids).unwrap().into_iter().map(|field| {
        let Value::Bytes(group) = field.value else {
            panic!("a group");
        };
        let group = fields(&group).unwrap();
        let keys = numbers(&group, 1).unwrap();
        let keys = keys.iter().map(|k| u8::try_from(*k).unwrap());
        // As many bytes as the number needs.
        let keys: Vec<u8> = keys
            .flat_map(|k| if k < 128 { vec![k] } else { vec![k, 1] })
            .collect();
        let rest = group.into_iter().filter(|f| f.number != 1);
        let all: Vec<Field> = std::iter::once(Field::bytes(1, keys)).chain(rest).collect();
        Field::bytes(1, message(&all))
    });
    message(&groups.collect::<Vec<_>>())
}

impl Keyboard {
    fn new() -> Self {
        Self {
            product: PLUS,
            version: [2, 14, 1],
            active: 0,
            profile: Profile {
                base: BASE.to_vec(),
                depths: Vec::new(),
                rapids: Vec::new(),
                jobs: Vec::new(),
            },
            jobs: Vec::new(),
            unknown: Vec::new(),
            deaf: false,
            mute_from: usize::MAX,
            live_at: usize::MAX,
            reads: 0,
            sent: Vec::new(),
            waiting: VecDeque::new(),
        }
    }

    fn with(rapids: &[u8], jobs: &[u8]) -> Self {
        let mut keyboard = Self::new();
        keyboard.profile.rapids = rapids.to_vec();
        keyboard.profile.jobs = jobs.to_vec();
        keyboard.jobs = jobs.to_vec();
        keyboard
    }

    fn model(&self) -> &'static Model {
        find(VENDOR, self.product).unwrap()
    }

    fn answer(&mut self, command: u8, status: u8, body: &[u8]) {
        let [low, high] = u16::try_from(body.len()).unwrap().to_le_bytes();
        let mut report = vec![4, 0xD1, 0xDA, command, status, low, high];
        report.extend(body);
        report.resize(511, 0);
        self.waiting.push_back(report);
    }

    fn respond(&mut self, sent: &[u8]) {
        assert_eq!(sent[1..3], [0xD1, 0xDA]);
        if sent.len() == QUESTION {
            assert_eq!((sent[0], &sent[5..]), (1, &[0, 0, 0][..]));
            let command = sent[3];
            if self.unknown.contains(&command) {
                return self.answer(command, 0x66, &[]);
            }
            if !matches!(command, 0x01 | 0x0B) {
                assert_eq!(sent[4], self.active, "of the profile in use");
            }
            let body = match command {
                0x01 => self.version.to_vec(),
                0x0B => vec![self.active],
                0x27 => self.profile.base.clone(),
                0x30 => {
                    let codes = codes_of();
                    let rows = codes
                        .chunks(21)
                        .map(|row| Field::bytes(1, message(&[Field::bytes(1, row.to_vec())])));
                    message(&rows.collect::<Vec<_>>())
                }
                0x31 => self.profile.depths.clone(),
                0x3D => self.profile.rapids.clone(),
                0x34 => self.profile.jobs.clone(),
                0x26 => {
                    self.jobs.clone_from(&self.profile.jobs);
                    Vec::new()
                }
                0x35 => {
                    if !self.deaf {
                        self.profile.jobs.clone_from(&self.jobs);
                    }
                    Vec::new()
                }
                other => panic!("{other:02X}"),
            };
            return self.answer(command, DONE, &body);
        }
        let length = usize::from(u16::from_le_bytes([sent[5], sent[6]]));
        let (message, rest) = sent[7..].split_at(length);
        assert!(rest.iter().all(|b| *b == 0));
        if self.deaf {
            return;
        }
        let stored = self.active << 1 | 1;
        match (sent[3], sent[4]) {
            (0x15, to) if to == stored => self.profile.depths = message.to_vec(),
            (0x1D, to) if to == stored => self.profile.rapids = packed(message),
            (0x18, 0) => self.jobs = message.to_vec(),
            other => panic!("{other:02X?}"),
        }
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        self.reads = 0;
        self.waiting.clear();
        let mut turns = 0;
        while let Some(next) = dialog.next() {
            turns += 1;
            assert!(turns < 200, "it never ends");
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(guard::allowed(Family::Wooting, &sent));
                self.sent.push(sent.clone());
                if self.sent.len() <= self.mute_from {
                    self.respond(&sent);
                }
            }
            assert!(next.read, "whatever comes is looked at");
            if self.reads == self.live_at {
                self.waiting.push_front(LIVE_REPORT.to_vec());
            }
            self.reads += 1;
            dialog.answer(&self.waiting.pop_front().unwrap_or_default());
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

    fn depths(&mut self, backup: &mut KeyBackup, keys: &[u8], to: DepthChange) -> KeyOutcome {
        let keys: Vec<KeyPosition> = keys.iter().map(|k| (*k).into()).collect();
        let dialog = change_depths(self.model(), backup, &keys, to, later()).unwrap();
        self.talk(dialog)
    }

    fn job(&mut self, backup: &mut KeyBackup, key: u8, to: JobChange) -> KeyOutcome {
        let dialog = change_job(self.model(), backup, key.into(), to, later()).unwrap();
        self.talk(dialog)
    }

    /// The changes, in order: whether it is an output report, and its number.
    fn changes(&self) -> Vec<(bool, u8)> {
        let all = self.sent.iter().map(|s| (s.len() != QUESTION, s[3]));
        all.filter(|(output, id)| *output || matches!(id, 0x26 | 0x35))
            .collect()
    }
}

/// Every change at another time, far enough apart.
fn later() -> Timestamp {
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

fn to(hundredths: u16) -> DepthChange {
    DepthChange::To(PressDepth(hundredths))
}

#[test]
fn it_tells_how_every_key_reacts() {
    let mut keyboard = Keyboard::with(&WASD, &PAIR);
    // observed: 60HE+, firmware 2.14.1, "Setting key A to 2.5 mm".
    keyboard.profile.depths = vec![0x22, 0x06, 0x08, 0xE1, 0x80, 0xFC, 0xBF, 0x06];
    let reading = keyboard.read();
    let a = depth(&reading, A);
    assert_eq!((a.press, a.rapid), (PressDepth(250), true));
    assert_eq!(a.job, Some(KeyJob::LastWins { with: D.into() }));
    assert_eq!(
        depth(&reading, D).job,
        Some(KeyJob::LastWins { with: A.into() })
    );
    assert_eq!(depth(&reading, W).press, PressDepth(160));
    assert_eq!(depth(&reading, W).moves.unwrap().press.thousandths(), 400);
    let caps = depth(&reading, 63);
    assert_eq!((caps.rapid, caps.job), (false, Some(KeyJob::None)));
    let of = |key: u8| reading.map.action(key.into()).unwrap();
    assert_eq!(of(A), KeyAction::Key(KeyStroke::new(0, 4).unwrap()));
    assert_eq!(of(FN), KeyAction::Other(OtherAction::Layer));
    // Only the places with a key.
    assert_eq!((reading.offers.len(), reading.depths.len()), (6, 6));
    let limits = reading.limits.unwrap();
    assert_eq!((limits.min, limits.max), (PressDepth(10), PressDepth(400)));
    assert!(reading.kept && reading.fixed.is_some());
    // Both sources changed it on this model; what they say of the pairs was only read.
    assert!(!reading.depths_not_tried && !reading.rapid_not_tried && reading.jobs.not_tried);
    assert_eq!(keyboard.changes(), []);
}

#[test]
fn every_model_with_this_firmware_is_known_by_all_its_ids_and_says_who_tried_it() {
    assert_eq!(MODELS.len(), 24);
    for model in MODELS {
        let mut keyboard = Keyboard::new();
        keyboard.product = model.product;
        let reading = keyboard.read();
        let plus = model.name == "60HE+";
        assert_eq!(reading.depths_not_tried, !plus, "{}", model.name);
        assert_eq!(reading.rapid_not_tried, !plus);
        // A copy counts for the three ids of a model, and for no other.
        let backup = back_up(&reading).unwrap();
        assert_eq!(
            backup.layout(),
            super::super::keys::Layout::Wooting(base(model.product))
        );
    }
    // The old firmware, which has other reports: One, Two, 60HE.
    for old in [0x1100, 0x1200, 0x1210, 0x1220, 0x1300] {
        assert_eq!(find(VENDOR, old), None, "{old:04X}");
    }
}

#[test]
fn a_firmware_whose_messages_are_not_known_is_not_asked_further() {
    for version in [[1, 14, 0], [2, 9, 9], [3, 0, 0]] {
        let mut keyboard = Keyboard::new();
        keyboard.version = version;
        let dialog = read(keyboard.model(), 0, (VENDOR, PLUS)).unwrap();
        let outcome = keyboard.talk(dialog);
        assert_eq!(outcome, KeyOutcome::NotRead(ReadError::ModelNotRecognised));
        assert_eq!(keyboard.sent.len(), 1);
    }
}

#[test]
fn a_depth_is_the_captured_report_and_goes_back_byte_for_byte() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.profile.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A], to(250)));
    // observed: 60HE+, "Setting key A to 2.5 mm": `d1 da 15 00 08 00 | 22 06 08 e1 80 fc bf 06`; stored in profile 0 the flags are 1.
    let mut captured = vec![1, 0xD1, 0xDA, 0x15, 1, 8, 0];
    captured.extend([0x22, 0x06, 0x08, 0xE1, 0x80, 0xFC, 0xBF, 0x06]);
    captured.resize(33, 0);
    assert!(keyboard.sent.contains(&captured));
    assert_eq!(keyboard.changes(), [(true, 0x15), (false, 0x26)]);
    assert_eq!(depth(&reading, A).press, PressDepth(250));
    assert_eq!(
        depth(&reading, S).press,
        PressDepth(160),
        "its neighbour stays"
    );
    assert_eq!(
        changed_depths(&backup, &reading).unwrap(),
        [(KeyPosition(A.into()), Some(PressDepth(160)))]
    );
    confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Original));
    assert_eq!(keyboard.profile, before);
}

#[test]
fn several_keys_go_into_one_report_and_what_others_have_stays() {
    let mut keyboard = Keyboard::new();
    keyboard.active = 2;
    let own = |key: u8, code: u32| code << 16 | u32::from(matrix(key).unwrap());
    let one = |v: u32| Field::number(1, v);
    let s = one(own(S, 0x4ABC));
    keyboard.profile.depths = message(&[Field::bytes(4, message(std::slice::from_ref(&s)))]);
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[W, A, D], to(100)));
    // 1.0 mm.
    let new = [W, A, D].map(|k| one(own(k, 0x5000)));
    let all: Vec<Field> = std::iter::once(s).chain(new).collect();
    assert_eq!(
        keyboard.profile.depths,
        message(&[Field::bytes(4, message(&all))])
    );
    let sent = keyboard.sent.iter().find(|s| s[3] == 0x15).unwrap();
    assert_eq!(sent[4], 0b101, "stored in the third profile");
    assert_eq!(keyboard.changes().len(), 2);
}

#[test]
fn rapid_trigger_of_a_key_is_the_captured_report() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.profile.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[S], DepthChange::Rapid(true)));
    // observed: 60HE+, "Enabling RT on key S": `d1 da 1d 00 06 00 | 0a 04 08 62 18 01`.
    let mut captured = vec![
        1, 0xD1, 0xDA, 0x1D, 1, 6, 0, 0x0A, 0x04, 0x08, 0x62, 0x18, 0x01,
    ];
    captured.resize(33, 0);
    assert!(keyboard.sent.contains(&captured));
    assert!(depth(&reading, S).rapid && !depth(&reading, A).rapid);
    assert_eq!(
        changed_rapid(&backup, &reading).unwrap(),
        [(S.into(), false)]
    );
    // Its own distances.
    let new = DepthChange::Distances(RapidDistances {
        press: Some(PressDepth(20)),
        release: Some(PressDepth(30)),
    });
    let reading = confirmed(keyboard.depths(&mut backup, &[S], new));
    let moves = depth(&reading, S).moves.unwrap();
    assert_eq!(moves.press.thousandths(), 200);
    assert_eq!(moves.release.thousandths(), 300);
    confirmed(keyboard.depths(&mut backup, &[S], DepthChange::Original));
    assert_eq!(keyboard.profile, before);
    // Distances would turn it on.
    let outcome = keyboard.depths(&mut backup, &[A], new);
    assert!(is_refused(&outcome));
    assert_eq!(keyboard.changes(), []);
}

#[test]
fn one_key_leaves_its_group_and_the_rest_of_it_stays() {
    let mut keyboard = Keyboard::with(&packed(&WASD), &[]);
    let before = keyboard.profile.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Rapid(false)));
    let on = [W, A, S, D].map(|k| depth(&reading, k).rapid);
    assert_eq!(on, [true, false, true, true]);
    // Where all keys have it, one is taken out by name.
    confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Original));
    let back = keyboard.read();
    assert_eq!(back.raw_depths, backup_of(&before).raw_depths);
    let mut all = Keyboard::new();
    all.profile.base[7] = 1;
    let mut backup = back_up(&all.read()).unwrap();
    let reading = confirmed(all.depths(&mut backup, &[A], DepthChange::Rapid(false)));
    assert!(!depth(&reading, A).rapid && depth(&reading, S).rapid);
    assert_eq!(all.profile.base[7], 1, "what all keys have stays");
}

fn backup_of(profile: &Profile) -> KeyReading {
    let mut keyboard = Keyboard::new();
    keyboard.profile = profile.clone();
    keyboard.read()
}

#[test]
fn a_pair_is_the_captured_message_and_is_stored_by_a_report_of_its_own() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let pair = |with: u8| JobChange::Use(KeyJob::LastWins { with: with.into() });
    let reading = confirmed(keyboard.job(&mut backup, A, pair(D)));
    assert_eq!(keyboard.profile.jobs, PAIR);
    assert_eq!(
        keyboard.changes(),
        [(true, 0x18), (false, 0x35), (false, 0x26)]
    );
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    assert!(
        is_refused(&keyboard.job(&mut backup, S, pair(D))),
        "D has one"
    );
    // The Fn key types nothing.
    assert!(is_refused(&keyboard.job(&mut backup, S, pair(FN))));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!(keyboard.read().raw_depths, backup.depths());
    let mut refused = |to| {
        let model = keyboard.model();
        change_job(model, &mut backup, A.into(), JobChange::Use(to), later()).err()
    };
    let not = Some(NotChanged::NotPossible);
    assert_eq!(refused(KeyJob::Stays { repeats: true }), not);
    let tap = KeyStroke::new(0, 4).unwrap();
    assert_eq!(refused(KeyJob::TapHold { tap, within: 200 }), not);
    assert!(refused(KeyJob::LastWins { with: A.into() }).is_some());
}

// derived-upstream: `OpenMouse-Project/keyboard-protocol` dc94eed9, `docs/wooting-support.md` L358-L376 (Wootility 5.4.2): 1 neither, 2 the key that has
// the job, 3 the other. "Rappy Snappy" is observed: `eng1n88r/wooting` 7d4c6ad0, `docs/captures/README.md` L122.
#[test]
fn every_way_of_a_pair_is_the_message_of_the_makers_app() {
    let pair = |mode: u8| {
        vec![
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, mode, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ]
    };
    let rappy = vec![
        0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
        0x01,
    ];
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    for (from, with, counts, message) in [
        (A, D, Counts::This, pair(2)),
        // The same two keys in another way, without taking it off first, and from the other key.
        (A, D, Counts::Other, pair(3)),
        (D, A, Counts::Other, pair(2)),
        (D, A, Counts::This, pair(3)),
        (D, A, Counts::Deeper, rappy),
        (A, D, Counts::Neither, pair(1)),
    ] {
        let one_of = |with: u8, counts| KeyJob::OneOf {
            with: with.into(),
            counts,
        };
        let job = one_of(with, counts);
        let reading = confirmed(keyboard.job(&mut backup, from, JobChange::Use(job)));
        assert_eq!(keyboard.profile.jobs, message, "{counts:?}");
        assert_eq!(depth(&reading, from).job, Some(job));
        let turned = one_of(from, counts.turned());
        assert_eq!(depth(&reading, with).job, Some(turned));
        assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    }
    let with = W.into();
    let counts = Counts::This;
    let third = JobChange::Use(KeyJob::OneOf { with, counts });
    assert!(is_refused(&keyboard.job(&mut backup, A, third)));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!(keyboard.read().raw_depths, backup.depths());
}

// observed: `docs/captures/README.md` L122 there, what Wootility 5.4.2 wrote for "Rappy Snappy" of A and D. "Both" is the number 0 too, but of a pair in
// another field, which is not of ours.
#[test]
fn the_deeper_one_and_both_are_never_taken_for_each_other() {
    let rappy = [
        0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
        0x01,
    ];
    let both = [
        0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x00, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10,
        0x00, 0x18, 0x01,
    ];
    let deeper = |with: u8| KeyJob::OneOf {
        with: with.into(),
        counts: Counts::Deeper,
    };
    let reading = Keyboard::with(&[], &rappy).read();
    assert_eq!(depth(&reading, A).job, Some(deeper(D)));
    assert_eq!(depth(&reading, D).job, Some(deeper(A)));
    let mut keyboard = Keyboard::with(&[], &both);
    let reading = keyboard.read();
    for key in [A, D] {
        assert_eq!(depth(&reading, key).job, Some(KeyJob::Other));
    }
    // Neither is it written over, nor confirmed as the other.
    let mut backup = back_up(&reading).unwrap();
    let change = JobChange::Use(deeper(D));
    assert!(is_refused(&keyboard.job(&mut backup, A, change)));
    assert_eq!(keyboard.profile.jobs, both);
}

// observed: 60HE+, firmware 2.13.0: "Toggle Key" of the Menu key, with its own code (`docs/wooting-support.md` there, L145).
#[test]
fn a_key_that_stays_holds_itself() {
    let mut keyboard = Keyboard::with(&[], &PAIR);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let stays = KeyJob::Stays { repeats: false };
    let reading = confirmed(keyboard.job(&mut backup, S, JobChange::Use(stays)));
    assert_eq!(depth(&reading, S).job, Some(stays));
    let code = codes_of()[usize::from(S)];
    let toggle = [
        0x0A, 0x08, 0x1A, 0x02, 0x08, code, 0x40, 0x62, 0x48, 0x00, 0x10, 0x00, 0x18, 0x02,
    ];
    assert_eq!(keyboard.profile.jobs, [&PAIR[..14], &toggle].concat());
    confirmed(keyboard.job(&mut backup, S, JobChange::Off));
    assert_eq!(keyboard.profile.jobs, PAIR);
}

// The keyboard is asked for one way and has another afterwards.
/// observed: 60HE+, firmware 2.14.1 (`docs/captures/README.md` L124-L127): W, and the left Shift when it is fully pressed.
const RUN: [u8; 24] = [
    0x0A, 0x12, 0x0A, 0x0C, 0x0A, 0x04, 0x17, 0x64, 0xFF, 0xFF, 0x12, 0x04, 0xA9, 0xA4, 0xA8, 0xAA,
    0x40, 0x42, 0x48, 0x00, 0x10, 0x00, 0x18, 0x01,
];

/// The same in words.
fn run() -> ByDepth {
    let key = |modifiers, usage| KeyStroke::new(modifiers, usage).unwrap();
    let walk = DepthKey {
        key: key(0, 0x1A),
        does: [Press, Nothing, Nothing, LetGo],
    };
    let run = DepthKey {
        key: key(2, 0),
        does: [LetGo, Press, LetGo, LetGo],
    };
    ByDepth {
        points: None,
        keys: [Some(walk), Some(run), None, None],
    }
}

/// The jobs of a profile as they would be with this one for W.
fn with_deep(jobs: &[u8], job: ByDepth) -> Option<Values> {
    let kind = Kind::wanted(KeyJob::ByDepth(job), 23)?;
    let profile = Values {
        slot: 0,
        base: BASE.to_vec(),
        depths: Vec::new(),
        rapids: Vec::new(),
        jobs: jobs.to_vec(),
    };
    profile.with_job(W, None, kind)
}

#[test]
fn a_key_that_does_several_things_by_depth_would_be_the_captured_message() {
    let values = with_deep(&[], run()).unwrap();
    assert_eq!(values.jobs, RUN);
    assert_eq!(values.deep(W).and_then(Dks::job), Some(run()));
    // It goes beside a pair, which stays byte for byte.
    let both = with_deep(&PAIR, run()).unwrap();
    assert_eq!(both.jobs[..14], PAIR[..14]);
    assert_eq!(both.jobs[14..34], RUN[..20]);
    let can = super::deep::CAN;
    assert!(can.points.is_none() && can.fits(None) && !can.by_state);
}

#[test]
fn what_could_stay_pressed_or_has_a_second_depth_is_never_built() {
    let mut stays = run();
    stays.keys[0] = stays.keys[0].map(|k| DepthKey {
        does: [Press, Nothing, LetGo, Nothing],
        ..k
    });
    assert_eq!(with_deep(&[], stays), None);
    let points = Some(DepthPoints {
        first: PressDepth(80),
        second: PressDepth(300),
    });
    assert_eq!(with_deep(&[], ByDepth { points, ..run() }), None);
    let mut second = RUN.to_vec();
    second.splice(16..16, [0x18, 0x05]);
    (second[1], second[3]) = (0x14, 0x0E);
    let mut strange = RUN.to_vec();
    strange[7] = 0xEA;
    for jobs in [second, strange] {
        let values = Values {
            jobs,
            ..with_deep(&[], run()).unwrap()
        };
        assert_eq!(values.deep(W).and_then(Dks::job), None);
    }
}

// Until the owner opens it: `OPEN`.
#[test]
fn it_is_closed_so_nothing_of_it_is_offered_changed_or_taken_off() {
    let mut keyboard = Keyboard::with(&[], &RUN);
    let reading = keyboard.read();
    assert_eq!(reading.jobs.by_depth, None);
    assert_eq!(depth(&reading, W).job, Some(KeyJob::Other));
    let mut backup = back_up(&reading).unwrap();
    for key in [W, S] {
        let change = JobChange::Use(KeyJob::ByDepth(run()));
        let why = change_job(keyboard.model(), &mut backup, key.into(), change, later());
        assert_eq!(why.err(), Some(NotChanged::NotPossible));
    }
    assert!(is_refused(&keyboard.job(&mut backup, W, JobChange::Off)));
    assert_eq!(keyboard.changes(), []);
    assert_eq!(keyboard.profile.jobs, RUN);
}

#[test]
fn another_way_than_asked_for_is_not_confirmed() {
    let mut keyboard = Keyboard::with(&[], &PAIR);
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let with = D.into();
    let counts = Counts::Neither;
    let change = JobChange::Use(KeyJob::OneOf { with, counts });
    let outcome = keyboard.job(&mut backup, A, change);
    assert!(
        matches!(&outcome, KeyOutcome::Differs(_, places) if *places == [A.into(), D.into()]),
        "{outcome:?}"
    );
}

#[test]
fn a_job_that_is_not_ours_is_shown_as_another_and_stays() {
    // observed: 60HE+, firmware 2.14.1: a toggle of a layer key; a pair of which both count, and one that does so all the way down. The number in
    // the third was seen as 0 only.
    for jobs in [
        &[
            0x0A, 0x09, 0x1A, 0x03, 0x08, 0xEA, 0x01, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
            0x01,
        ][..],
        &[
            0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x01, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00,
            0x18, 0x01,
        ],
        &[
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x00, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ],
        &[
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x04, 0x18, 0x01, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ],
    ] {
        let mut keyboard = Keyboard::with(&[], jobs);
        let reading = keyboard.read();
        assert_eq!(depth(&reading, A).job, Some(KeyJob::Other), "{jobs:02X?}");
        let mut backup = back_up(&reading).unwrap();
        assert!(is_refused(&keyboard.job(&mut backup, A, JobChange::Off)));
        let new = JobChange::Use(KeyJob::LastWins { with: W.into() });
        assert!(is_refused(&keyboard.job(&mut backup, A, new)));
        // Another pair goes beside it.
        confirmed(keyboard.job(&mut backup, S, new));
        assert!(keyboard.profile.jobs.starts_with(&jobs[..jobs.len() - 4]));
        assert!(keyboard.profile.jobs.ends_with(&[0x10, 0x00, 0x18, 0x02]));
    }
}

#[test]
fn a_message_with_something_unknown_shows_and_changes_nothing() {
    let edits: [fn(&mut Profile); 4] = [
        |p| p.base = vec![0x08, 0x01],
        |p| p.depths = vec![0x0A, 0x02, 0x08, 0x01],
        |p| p.rapids = vec![0x0A, 0x04, 0x08, 0x62, 0x20, 0x01],
        |p| p.jobs = vec![0x0A, 0x02, 0x48, 0x00],
    ];
    for (at, edit) in edits.iter().enumerate() {
        let mut keyboard = Keyboard::new();
        edit(&mut keyboard.profile);
        let dialog = read(keyboard.model(), 0, (VENDOR, PLUS)).unwrap();
        let outcome = keyboard.talk(dialog);
        assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NotReported), "{at}");
    }
    // It says that it does not know the question.
    let mut keyboard = Keyboard::new();
    keyboard.unknown = vec![0x3D];
    let dialog = read(keyboard.model(), 0, (VENDOR, PLUS)).unwrap();
    let outcome = keyboard.talk(dialog);
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NotReported));
}

#[test]
fn a_change_that_does_not_arrive_is_told() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let outcome = keyboard.depths(&mut backup, &[A], to(100));
    assert!(matches!(outcome, KeyOutcome::Differs(_, places) if places == [A.into()]));
    assert_eq!(keyboard.changes(), [(true, 0x15)]);
}

#[test]
fn a_keyboard_that_falls_silent_is_not_believed() {
    let mut whole = Keyboard::new();
    let backup = back_up(&whole.read()).unwrap();
    confirmed(whole.depths(&mut backup.clone(), &[A], to(100)));
    for mute_from in 0..whole.sent.len() {
        let mut keyboard = Keyboard::new();
        keyboard.mute_from = mute_from;
        let outcome = keyboard.depths(&mut backup.clone(), &[A], to(100));
        let written = keyboard.changes().iter().filter(|c| c.0).count();
        if written == 0 {
            assert_eq!(
                outcome,
                KeyOutcome::NotRead(ReadError::NoReply),
                "{mute_from}"
            );
        } else {
            assert_eq!(
                outcome,
                KeyOutcome::NotConfirmed(ReadError::NoReply),
                "{mute_from}"
            );
            assert_eq!(written, 1, "it is never sent twice");
        }
    }
}

#[test]
fn everything_goes_back_and_not_to_another_profile() {
    let mut keyboard = Keyboard::with(&packed(&WASD), &PAIR);
    let before = keyboard.profile.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[A, W], to(70)));
    confirmed(keyboard.depths(&mut backup, &[A, W], DepthChange::Rapid(false)));
    confirmed(keyboard.job(&mut backup, A, JobChange::Off));
    let file = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&file).unwrap();
    keyboard.active = 1;
    let changed = keyboard.profile.clone();
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    let outcome = keyboard.talk(dialog);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    assert_eq!(keyboard.profile, changed);
    keyboard.active = 0;
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.profile, before);
    // What was cut off before the keyboard took it from its memory is taken from there now, and nothing is written.
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.changes(), [(false, 0x26)]);
    backup.round_ended();
    let outcome = keyboard.depths(&mut backup, &[A], to(160));
    assert!(matches!(outcome, KeyOutcome::Read(_)));
    assert_eq!(keyboard.changes(), []);
}

#[test]
fn what_cannot_be_is_not_sent() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let model = keyboard.model();
    let mut ask = |key: u8, to| change_depths(model, &mut backup, &[key.into()], to, later()).err();
    assert_eq!(ask(A, to(410)), Some(NotChanged::Depth));
    assert_eq!(ask(A, to(5)), Some(NotChanged::Depth));
    assert_eq!(ask(200, to(100)), Some(NotChanged::NoSuchKey));
    // A place without a key, and the Fn key.
    let outcome = keyboard.depths(&mut backup, &[0], to(100));
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::NoSuchKey));
    assert!(is_refused(&keyboard.depths(&mut backup, &[FN], to(100))));
    let off = change(model, 0, &mut backup, A.into(), KeyChange::Off, later());
    assert_eq!(off.err(), Some(NotChanged::Model));
}

// While Wootility is open the keyboard answers its questions for the live depths to every program. Not one byte of such an answer may be used.
#[test]
fn an_answer_to_another_programs_question_for_live_depths_ends_it_at_once() {
    // Of a change: every read there is, from the one before the first answer to the last.
    let mut whole = Keyboard::new();
    let backup = back_up(&whole.read()).unwrap();
    confirmed(whole.depths(&mut backup.clone(), &[A], to(100)));
    let (reads, reports) = (whole.reads, whole.sent.clone());
    let (mut before, mut after) = (0, 0);
    for live_at in 0..reads {
        let mut keyboard = Keyboard::new();
        keyboard.live_at = live_at;
        let outcome = keyboard.depths(&mut backup.clone(), &[A], to(100));
        assert_eq!(keyboard.reads, live_at + 1, "nothing is read after it");
        assert!(
            reports.starts_with(&keyboard.sent),
            "nothing is sent after it"
        );
        let wrote = keyboard.changes().iter().any(|c| c.0);
        if wrote {
            after += 1;
            let busy = KeyOutcome::NotConfirmed(ReadError::ControlChannelBusy);
            assert_eq!(outcome, busy, "{live_at}");
        } else {
            before += 1;
            let busy = KeyOutcome::NotRead(ReadError::ControlChannelBusy);
            assert_eq!(outcome, busy, "{live_at}");
            assert_eq!(keyboard.profile, Keyboard::new().profile);
        }
    }
    // One in the pause right before the write, and right after it, too.
    assert!(before > 7 && after > 3, "{before} {after}");
}

#[test]
fn nothing_of_such_an_answer_is_kept() {
    let mut dialog = Keys::read(Keyboard::new().model());
    let _ = dialog.next().unwrap();
    let fresh = format!("{dialog:?}");
    dialog.answer(&LIVE_REPORT);
    assert!(dialog.next().is_none());
    let shown = format!("{dialog:?} {:?}", dialog.outcome());
    for bytes in ["238", "EE", "ee", "168", "A8"] {
        assert!(!shown.contains(bytes) && !fresh.contains(bytes), "{shown}");
    }
    for number in [0x14, 0x2C, 0x49, 0x4A] {
        assert!(is_live(&[3, 0xD1, 0xDA, number]) && is_live(&[1, 0xD1, 0xDA, number, 0x66]));
    }
    assert!(!is_live(&[]) && !is_live(&[1, 0xD1, 0xDA]) && !is_live(&[1, 0xD1, 0xDA, 0x31, 0x88]));
}

#[test]
fn an_answer_to_another_question_is_passed_over() {
    let mut keyboard = Keyboard::new();
    let dialog = read(keyboard.model(), 0, (VENDOR, PLUS)).unwrap();
    let mut dialog = dialog;
    let first = dialog.next().unwrap().frame.unwrap();
    // Another program asked for its settings.
    dialog.answer(&[1, 0xD1, 0xDA, 0x33, 0x88, 0, 0]);
    let again = dialog.next().unwrap();
    assert_eq!((again.frame, again.read), (None, true));
    keyboard.respond(first.bytes());
    dialog.answer(&keyboard.waiting.pop_front().unwrap());
    assert_eq!(dialog.next().unwrap().frame.unwrap().bytes()[3], 0x0B);
}

#[test]
fn it_is_asked_nothing_to_see_that_it_is_there() {
    for model in MODELS {
        assert!(opened_only_for_settings(model));
        let mut battery = ask(model);
        assert!(battery.next().is_none());
        let found = battery.found();
        assert_eq!((found[0].presence, found[0].percent), (Presence::On, None));
        assert!(!crate::input::has_battery(model));
    }
}

fn allowed(report: &[u8], length: usize) -> bool {
    let mut report = report.to_vec();
    report.resize(length, 0);
    guard::allowed(Family::Wooting, &report)
}

#[test]
fn only_these_reports_may_be_sent() {
    let question = |command, slot| allowed(&[1, 0xD1, 0xDA, command, slot], QUESTION);
    for command in 0..=255 {
        let ours = [0x01, 0x0B, 0x26, 0x27, 0x30, 0x31, 0x34, 0x35, 0x3D].contains(&command);
        assert_eq!(question(command, 0), ours, "{command:02X}");
        assert!(!question(command, 4));
    }
    assert!(question(0x31, 3) && !question(0x01, 1));
    assert!(!allowed(&[1, 0xD1, 0xDA, 0x31, 0, 0, 0, 1], QUESTION));
    assert!(
        !allowed(&[0, 0xD0, 0xDA, 0x01], QUESTION),
        "the old firmware"
    );
    let change = |kind, flags, message: &[u8], length| {
        let size = u8::try_from(message.len()).unwrap();
        let mut report = vec![1, 0xD1, 0xDA, kind, flags, size, 0];
        report.extend(message);
        allowed(&report, length)
    };
    let one = [0x22, 0x06, 0x08, 0xE1, 0x80, 0xFC, 0xBF, 0x06];
    assert!(change(0x15, 1, &one, 33) && change(0x15, 7, &one, 33) && change(0x15, 1, &[], 33));
    // Not only for now, no fifth profile, no other length, and no distance above 4.0 mm.
    assert!(!change(0x15, 0, &one, 33) && !change(0x15, 9, &one, 33) && !change(0x15, 1, &one, 63));
    assert!(!change(
        0x15,
        1,
        &[0x22, 0x06, 0x08, 0xE1, 0x80, 0xFC, 0xBF, 0x08],
        33
    ));
    assert!(change(0x1D, 1, &WASD, 33) && !change(0x1D, 0, &WASD, 33));
    assert!(change(0x18, 0, &PAIR, 33) && !change(0x18, 1, &PAIR, 33));
    // What all keys have, what they do, the device, a wrong group.
    for kind in [0x07, 0x0B, 0x11, 0x12, 0x14, 0x17, 0x1A, 0x1B, 0x28] {
        assert!(
            !change(kind, 1, &BASE, 33) && !change(kind, 1, &[], 33),
            "{kind:02X}"
        );
    }
    assert!(!change(0x1D, 1, &[0x0A, 0x04, 0x08, 0x62, 0x20, 0x01], 33));
}

proptest! {
    #[test]
    fn whatever_it_says_nothing_breaks(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..91), 0..60)) {
        let mut dialog = read(find(VENDOR, PLUS).unwrap(), 0, (VENDOR, PLUS)).unwrap();
        for (at, answer) in answers.iter().enumerate() {
            if dialog.next().is_none() {
                break;
            }
            // Half of them are answers by their first bytes.
            let mut answer = answer.clone();
            if at % 2 == 0 && answer.len() > 6 {
                answer[..3].copy_from_slice(&[1, 0xD1, 0xDA]);
                (answer[4], answer[6]) = (DONE, 0);
            }
            dialog.answer(&answer);
        }
        let _ = dialog.outcome();
    }

    #[test]
    fn a_copy_of_any_bytes_is_read_or_refused(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
        if let Some(values) = Values::stored(&bytes) {
            prop_assert_eq!(values.to_store(), bytes);
        }
    }

    #[test]
    fn every_depth_comes_back(hundredths in 10_u16..=400) {
        let code = super::values::code(PressDepth(hundredths)).unwrap();
        prop_assert_eq!(super::values::distance(code), Some((PressDepth(hundredths), true)));
    }
}
