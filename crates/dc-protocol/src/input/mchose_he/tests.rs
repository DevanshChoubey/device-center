//! With a made-up keyboard that has the captured answers of a real Ace 68 Air III with firmware 116 (`OpenMouse-Project/keyboard-protocol` 518e27c7,
//! `src/mchose/protocol.test.ts` L33-L41) and does with a change what `docs/mchose-support.md` there says.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::VecDeque;

use dc_core::Timestamp;
use dc_core::input_keys::{
    Counts, JobChange, KeyAction, KeyChange, KeyDepth, KeyJob, KeyStroke, MediaKey, MouseButton,
    OtherAction, PressDepth, RapidDistances, RapidMove,
};
use proptest::prelude::*;

use super::values::{MAP, Record};
use super::*;
use crate::headsets::descriptor;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed_bottoms, changed_depths, changed_jobs,
    changed_rapid, changed_tops, depths_as_before, read, restore, use_profile,
};
use crate::input::{ask, find, guard, opened_only_for_settings};

const AIR: (u16, u16) = (0x41E4, 0x2132);
const PRO: (u16, u16) = (0x41E4, 0x2116);
/// Of the captured answers, from the first byte of the data.
const INFO: &[u8] = b"\x16\x01Nov  8 2025,16:25:57GL8KH-PRO";
const PROFILES_SAID: [u8; 8] = [1, 3, 0, 1, 2, 3, 0xAA, 0xBB];
const CONFIG: [u8; 40] = [
    0x50, 0x04, 0xAA, 0xBB, 0x01, 0x01, 0x00, 0x06, 0x02, 0x64, 0x02, 0x00, 0x01, 0x00, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x01, 0x50, 0x02, 0x00, 0x01, 0x66, 0xE2, 0xFF,
    0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10,
];
/// 0.31 mm, rapid trigger, 0.1 mm down and 0.13 mm up, 0.15 mm of dead zone at both ends.
const RECORD: [u8; 8] = [0xA0, 0x01, 0x1E, 0x00, 0x09, 0x1E, 0x0C, 0x1E];
/// "A key report": which key, and how far it is pressed; made up after the table in the source.
const LIVE: [u8; 12] = [0, 0xA0, 0x10, 0, 0x17, 0xE7, 0xE7, 0xE7, 0xE7, 0, 0xFF, 0];
/// The place of Fn.
const FN: u8 = 127;

/// The usage of the key at each place: 66 of them, all over the table.
fn printed() -> Vec<(u8, u8)> {
    let usages = (0x04..=0x39).chain([0x49, 0x4C, 0x4F, 0x50, 0x51, 0x52]);
    let mut keys: Vec<(u8, u8)> = (0_u8..)
        .zip(usages.filter(|u| *u != 0x32))
        .map(|(at, usage)| (u8::try_from(u16::from(at) * 37 % 128).unwrap(), usage))
        .collect();
    keys.retain(|(place, _)| *place != FN);
    keys
}

fn place(usage: u8) -> u8 {
    printed().into_iter().find(|(_, u)| *u == usage).unwrap().0
}

const A: u8 = 0x04;
const D: u8 = 0x07;
const S: u8 = 0x16;
const W: u8 = 0x1A;

struct Keyboard {
    ids: (u16, u16),
    info: Vec<u8>,
    profiles: Vec<u8>,
    config: Vec<u8>,
    /// Of four profiles.
    table: Vec<u8>,
    map: Vec<u8>,
    factory: Vec<u8>,
    /// The keymap of the other layer of the profile in use, for a Mac.
    other_map: Vec<u8>,
    /// Of four profiles.
    modtap: Vec<u8>,
    toggle: Vec<u8>,
    /// The profile, other than the one in use, whose settings have the keyboard tell which key moves.
    tells_in: Option<usize>,
    /// How many more changes it takes; it answers none after them.
    changes_left: usize,
    /// It says yes to a change and does nothing.
    deaf: bool,
    mute_from: usize,
    live_at: usize,
    reads: usize,
    sent: Vec<Vec<u8>>,
    waiting: VecDeque<Vec<u8>>,
}

impl Keyboard {
    fn new() -> Self {
        let mut factory = vec![0; MAP];
        // Places without a key.
        for entry in factory.chunks_mut(3) {
            entry[0] = 0x10;
        }
        for (place, usage) in printed() {
            factory[usize::from(place) * 3 + 2] = usage;
        }
        factory[usize::from(FN) * 3..][..3].copy_from_slice(&[0xF0, 0xFF, 1]);
        let mut config = CONFIG.to_vec();
        config.resize(64, 0x10);
        let mut profiles = PROFILES_SAID.to_vec();
        profiles.resize(56, 0xA2);
        Self {
            ids: AIR,
            info: INFO.to_vec(),
            profiles,
            config,
            table: RECORD.repeat(4 * 128),
            map: factory.clone(),
            other_map: factory.clone(),
            factory,
            modtap: vec![0; 4 * 256],
            toggle: vec![0; 4 * 128],
            tells_in: None,
            changes_left: usize::MAX,
            deaf: false,
            mute_from: usize::MAX,
            live_at: usize::MAX,
            reads: 0,
            sent: Vec::new(),
            waiting: VecDeque::new(),
        }
    }

    fn model(&self) -> &'static Model {
        find(self.ids.0, self.ids.1).unwrap()
    }

    /// The bytes of a key in the second profile, which is the one in use.
    fn at(place: u8) -> std::ops::Range<usize> {
        let from = 1024 + usize::from(place) * 8;
        from..from + 8
    }

    /// The settings of each profile; only those of the one in use are held whole.
    fn settings_at(&self, at: usize, count: usize) -> Vec<u8> {
        let profile = at / 64;
        let mut config = self.config.clone();
        if profile != usize::from(self.profiles[2 + usize::from(self.profiles[0])]) {
            config[1] = u8::try_from(profile * 4).unwrap();
            config[7] = if self.tells_in == Some(profile) {
                0x08
            } else {
                0
            };
        }
        config[..count].to_vec()
    }

    /// The keymap of the layer in use, or of the other one of its profile.
    fn keymap_at(&self, at: usize, count: usize) -> Vec<u8> {
        let start = usize::from(self.config[1]) * 512;
        let other = usize::from(self.config[1] ^ 2) * 512;
        let (map, from) = if (other..other + 512).contains(&at) {
            (&self.other_map, other)
        } else {
            (&self.map, start)
        };
        map[at - from..at - from + count].to_vec()
    }

    fn respond(&mut self, sent: &[u8]) {
        assert_eq!((sent.len(), sent[0], sent[1], sent[3]), (65, 0, 0x55, 0));
        let (command, count) = (sent[2], usize::from(sent[5]));
        if [0x09, 0x0E, 0xA1, 0xA5, 0xA7].contains(&command) {
            let Some(left) = self.changes_left.checked_sub(1) else {
                return;
            };
            self.changes_left = left;
        }
        let at = usize::from(u16::from_le_bytes([sent[6], sent[7]]));
        let sum = sent[5..].iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
        assert_eq!(sum, sent[4]);
        let part = |all: &[u8], start: usize| all[at - start..at - start + count].to_vec();
        let data = match command {
            0x03 => self.info.clone(),
            0x04 => part(&self.profiles, 0),
            0x05 => self.settings_at(at, count),
            0x07 => part(&self.factory, 0),
            0x08 => self.keymap_at(at, count),
            0x09 => {
                let data = sent[9..9 + count].to_vec();
                let from = at - usize::from(self.config[1]) * 512;
                if !self.deaf {
                    self.map[from..from + count].copy_from_slice(&data);
                }
                data
            }
            0xA0 => part(&self.table, 0),
            0xA4 => part(&self.modtap, 0),
            0xA6 => part(&self.toggle, 0),
            0x0E => {
                let data = sent[9..9 + count].to_vec();
                if !self.deaf {
                    self.profiles.copy_from_slice(&data);
                    // The settings of a profile name its first layer.
                    self.config[1] = data[2 + usize::from(data[0])] * 4;
                }
                data
            }
            0xA5 | 0xA7 => {
                let data = sent[9..9 + count].to_vec();
                let table = if command == 0xA5 {
                    &mut self.modtap
                } else {
                    &mut self.toggle
                };
                if !self.deaf {
                    table[at..at + count].copy_from_slice(&data);
                }
                data
            }
            0xA1 => {
                let data = sent[9..9 + count].to_vec();
                if !self.deaf {
                    self.table[at..at + count].copy_from_slice(&data);
                }
                data
            }
            other => panic!("{other:02X}"),
        };
        let mut answer = sent[..9].to_vec();
        (answer[1], answer[5]) = (0xAA, u8::try_from(data.len()).unwrap());
        answer.extend(data);
        answer[4] = answer[5..].iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
        answer.resize(65, 0);
        self.waiting.push_back(answer);
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        self.waiting.clear();
        self.reads = 0;
        while let Some(next) = dialog.next() {
            assert!(self.reads < 400, "it never ends");
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(guard::allowed(Family::MchoseHe, &sent));
                self.sent.push(sent.clone());
                if self.sent.len() <= self.mute_from {
                    self.respond(&sent);
                }
            }
            assert!(next.read, "whatever comes is looked at");
            if self.reads == self.live_at {
                self.waiting.push_front(LIVE.to_vec());
            }
            self.reads += 1;
            dialog.answer(&self.waiting.pop_front().unwrap_or_default());
        }
        dialog.outcome()
    }

    fn outcome(&mut self) -> KeyOutcome {
        let dialog = read(self.model(), 0, self.ids).unwrap();
        self.talk(dialog)
    }

    fn read(&mut self) -> KeyReading {
        let outcome = self.outcome();
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn depths(&mut self, backup: &mut KeyBackup, usages: &[u8], to: DepthChange) -> KeyOutcome {
        let keys: Vec<KeyPosition> = usages.iter().map(|u| place(*u).into()).collect();
        let dialog = change_depths(self.model(), backup, &keys, to, later()).unwrap();
        self.talk(dialog)
    }

    /// Where each change starts in the table of the profile.
    fn changes(&self) -> Vec<usize> {
        let changes = self.sent.iter().filter(|s| s[2] == 0xA1);
        let at = |s: &Vec<u8>| usize::from(u16::from_le_bytes([s[6], s[7]])) - 1024;
        changes.map(at).collect()
    }
}

/// Every change at another time, far enough apart.
fn later() -> Timestamp {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NOW: AtomicI64 = AtomicI64::new(1_000_000);
    Timestamp::from_millis(NOW.fetch_add(2_000, Ordering::Relaxed))
}

fn depth(reading: &KeyReading, usage: u8) -> KeyDepth {
    let mut depths = reading.depths.iter();
    *depths.find(|d| d.position == place(usage).into()).unwrap()
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

fn to(hundredths: u16) -> DepthChange {
    DepthChange::To(PressDepth(hundredths))
}

#[test]
fn it_tells_how_every_key_reacts_in_the_profile_in_use() {
    let mut keyboard = Keyboard::new();
    // Another profile has other depths.
    keyboard.table[..1024].copy_from_slice(&[0xA0, 0, 0xFF, 0, 9, 0, 9, 0].repeat(128));
    // Steps of 0.005 mm down and of 0.001 mm up.
    keyboard.table[Keyboard::at(place(S))].copy_from_slice(&[0xA0, 2, 99, 0x0C, 40, 0, 80, 0]);
    let reading = keyboard.read();
    let a = depth(&reading, A);
    assert_eq!((a.press, a.rapid), (PressDepth(31), true));
    let moves = a.moves.unwrap();
    assert_eq!(
        (moves.press.thousandths(), moves.release.thousandths()),
        (100, 130)
    );
    let s = depth(&reading, S);
    let moves = s.moves.unwrap();
    assert_eq!((s.press, s.rapid), (PressDepth(100), true));
    assert_eq!(
        (moves.press.thousandths(), moves.release.thousandths()),
        (205, 81)
    );
    let keys = printed().len() + 1;
    assert_eq!((reading.offers.len(), reading.depths.len()), (keys, keys));
    assert_eq!(reading.map.profile, 1);
    let names: Vec<&str> = reading
        .offers
        .iter()
        .take(4)
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(names, ["Esc", "`", "1", "2"], "along the rows");
    let of = |place: u8| reading.map.action(place.into()).unwrap();
    assert_eq!(of(place(A)), KeyAction::Key(KeyStroke::new(0, A).unwrap()));
    assert_eq!(of(FN), KeyAction::Other(OtherAction::Layer));
    assert!(reading.kept && reading.fixed.is_none() && reading.jobs.last_wins);
    assert_eq!(keyboard.changes(), [] as [usize; 0]);
}

#[test]
fn every_model_says_who_tried_it() {
    // "Hardware checks" of the source: the Ace 68 II on firmware 121, the Ace 68 Air III on 116.
    for (ids, firmware, [depths, rapid, keys]) in [
        (PRO, 0x21, [true, true, true]),
        (PRO, 0x16, [false, false, false]),
        (AIR, 0x16, [true, false, true]),
        (AIR, 0x21, [false, false, false]),
        ((0x41E4, 0x2120), 0x16, [false, false, false]),
        ((0x3837, 0x3024), 0x16, [false, false, false]),
        ((0x3837, 0x300D), 0x16, [false, false, false]),
    ] {
        let mut keyboard = Keyboard::new();
        (keyboard.ids, keyboard.info[0]) = (ids, firmware);
        let reading = keyboard.read();
        let said = [
            !reading.depths_not_tried,
            !reading.rapid_not_tried,
            !reading.not_tried,
        ];
        assert_eq!(said, [depths, rapid, keys], "{ids:04X?} {firmware:02X}");
        // Of the entries only one that types a key was seen to be written: no media key, mouse button or several keys.
        assert!(reading.media_not_tried && reading.more.not_tried);
        assert!(reading.jobs.not_tried);
        assert!(back_up(&reading).is_some());
    }
    assert_eq!(MODELS.len(), 5);
}

// The first answers must have the known form before anything else is asked, and long before anything is written.
#[test]
fn a_keyboard_that_answers_another_way_is_left_alone() {
    type Edit = fn(&mut Keyboard);
    let edits: [(Edit, usize); 7] = [
        (|k| k.info[1] = 2, 1),
        (|k| k.info[5] = 0x07, 1),
        (|k| k.info.truncate(10), 1),
        (|k| k.profiles[0] = 3, 2),
        (|k| k.profiles[2..6].copy_from_slice(&[0, 0, 1, 2]), 2),
        (|k| k.profiles[1] = 9, 2),
        // The layer of another profile.
        (|k| k.config[1] = 0, 4),
    ];
    for (at, (edit, sent)) in edits.iter().enumerate() {
        let mut keyboard = Keyboard::new();
        edit(&mut keyboard);
        let left = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
        assert_eq!(keyboard.outcome(), left, "{at}");
        assert_eq!(keyboard.sent.len(), *sent, "{at}");
    }
    // What the table has is not all known: nothing is shown and changed.
    let edits: [fn(&mut Keyboard); 4] = [
        |k| k.table[Keyboard::at(place(A))][0] = 0x10,
        |k| k.table[Keyboard::at(place(A))][1] = 3,
        // More than 3.4 mm, and steps of a fourth kind.
        |k| k.table[Keyboard::at(place(A))][2..4].copy_from_slice(&[0x60, 1]),
        |k| k.table[Keyboard::at(place(A))][3] = 0x18,
    ];
    for (at, edit) in edits.iter().enumerate() {
        let mut keyboard = Keyboard::new();
        edit(&mut keyboard);
        let left = KeyOutcome::NotRead(ReadError::NotReported);
        assert_eq!(keyboard.outcome(), left, "{at}");
    }
}

#[test]
fn a_depth_goes_out_in_the_piece_that_has_it_and_goes_back() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.table.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A, D], to(300)));
    let pieces = |usages: &[u8]| {
        let start = |u: &u8| (usize::from(place(*u)) * 8 / 56 * 56).min(1024 - 56);
        let mut all: Vec<usize> = usages.iter().map(start).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(keyboard.changes(), pieces(&[A, D]));
    // Its ninth bit. The switch, the dead zones and the distances stay.
    let a = &keyboard.table[Keyboard::at(place(A))];
    assert_eq!(a, [0xA0, 0x01, 0x2B, 0x01, 0x09, 0x1E, 0x0C, 0x1E]);
    assert_eq!(depth(&reading, A).press, PressDepth(300));
    assert_eq!(depth(&reading, S).press, PressDepth(31));
    let was = Some(PressDepth(31));
    let mut changed = changed_depths(&backup, &reading).unwrap();
    changed.sort_unstable_by_key(|c| c.0.0);
    let mut both = [(place(A).into(), was), (place(D).into(), was)];
    both.sort_unstable_by_key(|c: &(KeyPosition, _)| c.0.0);
    assert_eq!(changed, both);
    confirmed(keyboard.depths(&mut backup, &[A, D], DepthChange::Original));
    assert_eq!(keyboard.table, before);
}

#[test]
fn keys_go_back_to_a_later_copy_and_not_to_the_first() {
    let mut keyboard = Keyboard::new();
    let mut first = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut first, &[A, D, W], to(300)));
    let between = keyboard.table.clone();
    let before = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut first, &[A, D], to(80)));
    confirmed(keyboard.depths(&mut first, &[A], DepthChange::Rapid(false)));
    // Not one of those that go back.
    confirmed(keyboard.depths(&mut first, &[W], to(120)));
    let keys: Vec<KeyPosition> = [A, D].map(|u| place(u).into()).to_vec();
    let model = keyboard.model();
    let dialog = depths_as_before(model, &mut first, &before, &keys, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    for key in [A, D] {
        let at = Keyboard::at(place(key));
        assert_eq!(keyboard.table[at.clone()], between[at]);
    }
    let w = depth(&keyboard.read(), W).press;
    assert_eq!(w, PressDepth(120));
}

#[test]
fn the_last_piece_ends_with_the_table_and_splits_a_key_that_stays() {
    let mut keyboard = Keyboard::new();
    // A key behind the last piece that starts at a multiple of 56, 1008.
    let last = printed()
        .into_iter()
        .find(|(p, _)| *p >= 126)
        .map(|(p, _)| p);
    let old = keyboard.read();
    let values = Values::stored(&old.stored).unwrap();
    let mut new = values.clone();
    let place = last.unwrap_or(126);
    let record = values.record(place).unwrap();
    new.set_record(place, record.with_depth(PressDepth(200)).unwrap());
    let writes = Ask::writes(Part::Table(1), &values.table, &new.table);
    assert_eq!(writes.len(), 1);
    let report = writes[0].report().unwrap();
    assert_eq!(report[6..8], (1024_u16 + 968).to_le_bytes());
    assert!(guard::allowed(Family::MchoseHe, &report));
    keyboard.respond(&report);
    assert_eq!(keyboard.table[1024..2048], new.table);
}

#[test]
fn rapid_trigger_and_its_distances() {
    let mut keyboard = Keyboard::new();
    let off = [0xA1, 0x30, 0x95, 0x0C, 0x31, 0x1F, 0x31, 0x1E];
    keyboard.table[Keyboard::at(place(W))].copy_from_slice(&off);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let on = DepthChange::Rapid(true);
    let reading = confirmed(keyboard.depths(&mut backup, &[W], on));
    // As the keyboards ship; which key of a pair counts stays in the other half of the byte.
    assert_eq!(keyboard.table[Keyboard::at(place(W))][1], 0x32);
    assert_eq!(
        changed_rapid(&backup, &reading).unwrap(),
        [(place(W).into(), false)]
    );
    let new = DepthChange::Distances(RapidDistances {
        press: Some(PressDepth(20)),
        release: None,
    });
    let reading = confirmed(keyboard.depths(&mut backup, &[W], new));
    // Counted in hundredths now; the other way stays as it was, in thousandths.
    let w = &keyboard.table[Keyboard::at(place(W))];
    assert_eq!(w, [0xA1, 0x32, 0x95, 0x04, 19, 0x1E, 0x31, 0x1E]);
    let moves = depth(&reading, W).moves.unwrap();
    assert_eq!(
        (moves.press.thousandths(), moves.release.thousandths()),
        (200, 50)
    );
    confirmed(keyboard.depths(&mut backup, &[W], DepthChange::Original));
    assert_eq!(keyboard.table[Keyboard::at(place(W))], off);
    let refused = keyboard.depths(&mut backup, &[W], new);
    assert!(matches!(
        refused,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    // The kind that a key had comes back with it.
    confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Rapid(false)));
    confirmed(keyboard.depths(&mut backup, &[A], on));
    assert_eq!(keyboard.table[Keyboard::at(place(A))], RECORD);
}

/// derived-upstream: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md` L127-L142: the top is in byte 5, the bottom in
/// byte 7, each in the upper seven bits and in hundredths of a millimetre, up to 0.5 mm. The record is a captured one with 0.15 mm.
#[test]
fn the_dead_zones_change_alone_and_go_back() {
    let mut keyboard = Keyboard::new();
    let first = keyboard.read();
    let mut backup = back_up(&first).unwrap();
    let zones = |reading: &KeyReading, usage| {
        let ends = depth(reading, usage).ends.unwrap();
        assert_eq!((ends.release, ends.most()), (None, Some(PressDepth(50))));
        (ends.top.unwrap().thousandths(), ends.bottom.thousandths())
    };
    assert!(first.top && !first.let_go);
    assert_eq!(zones(&first, W), (150, 150));
    let top = DepthChange::Top(PressDepth(50));
    let bottom = DepthChange::Bottom(PressDepth(0));
    confirmed(keyboard.depths(&mut backup, &[W], top));
    let reading = confirmed(keyboard.depths(&mut backup, &[W, A], bottom));
    assert_eq!(
        (zones(&reading, W), zones(&reading, A)),
        ((500, 0), (150, 0))
    );
    let w = &keyboard.table[Keyboard::at(place(W))];
    assert_eq!(w, [0xA0, 0x01, 0x1E, 0x00, 0x09, 100, 0x0C, 0x00]);
    let old = RapidMove {
        count: 15,
        per_mm: 100,
    };
    let tops = changed_tops(&backup, &reading).unwrap();
    assert_eq!(tops, [(place(W).into(), old)]);
    let bottoms = changed_bottoms(&backup, &reading).unwrap();
    assert_eq!(bottoms.len(), 2);
    assert!(bottoms.iter().all(|(_, was)| *was == old));
    assert_eq!(changed_depths(&backup, &reading).unwrap(), []);
    // Both are counted among what goes back.
    let plan = crate::input::keys::plan(&backup, &reading).unwrap();
    assert_eq!(plan.depths.len(), 2);
    confirmed(keyboard.depths(&mut backup, &[W], DepthChange::Original));
    assert_eq!(keyboard.table[Keyboard::at(place(W))], RECORD);
    let back = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(back));
    assert_eq!(keyboard.table, RECORD.repeat(4 * 128));
    for change in [DepthChange::Top, DepthChange::Bottom] {
        let far = change(PressDepth(51));
        let model = keyboard.model();
        let asked = change_depths(model, &mut backup, &[place(W).into()], far, later());
        assert_eq!(asked.err(), Some(NotChanged::Depth));
    }
    let let_go = DepthChange::LetGo(PressDepth(100));
    let asked = change_depths(
        keyboard.model(),
        &mut backup,
        &[place(W).into()],
        let_go,
        later(),
    );
    assert_eq!(asked.err(), Some(NotChanged::NotPossible));
}

#[test]
fn a_dead_zone_that_is_not_confirmed_is_told() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let top = DepthChange::Top(PressDepth(30));
    let outcome = keyboard.depths(&mut backup, &[W], top);
    let KeyOutcome::Differs(reading, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [place(W).into()]);
    let is = depth(&reading, W).ends.unwrap().top.unwrap();
    assert_eq!(is.thousandths(), 150);
}

#[test]
fn what_cannot_be_is_not_sent() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let model = keyboard.model();
    let mut ask = |key: u8, to| change_depths(model, &mut backup, &[key.into()], to, later()).err();
    assert_eq!(ask(place(A), to(341)), Some(NotChanged::Depth));
    assert_eq!(ask(place(A), to(9)), Some(NotChanged::Depth));
    assert_eq!(ask(200, to(100)), Some(NotChanged::NoSuchKey));
    // Fn, and a place without a key.
    let mut change_of = |place: u8| {
        let dialog = change_depths(model, &mut backup, &[place.into()], to(100), later());
        keyboard.talk(dialog.unwrap())
    };
    assert!(matches!(
        change_of(FN),
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    let empty = (0..128).find(|p| *p != FN && printed().iter().all(|k| k.0 != *p));
    let none = KeyOutcome::Refused(NotChanged::NoSuchKey);
    assert_eq!(change_of(empty.unwrap()), none);
    // A function of a mouse is nothing that these keyboards can be given.
    let dpi = KeyChange::Function(dc_core::input_keys::MouseFunction::DpiUp);
    let refused = change(model, 0, &mut backup, place(A).into(), dpi, later());
    assert_eq!(refused.err(), Some(NotChanged::NotPossible));
    // A press that comes again and again is not a thing these keyboards are known to do.
    let again = JobChange::Use(KeyJob::Stays { repeats: true });
    let dialog = change_job(model, &mut backup, place(A).into(), again, later()).unwrap();
    assert_eq!(
        keyboard.talk(dialog),
        KeyOutcome::Refused(NotChanged::NotPossible)
    );
}

#[test]
fn a_key_with_another_job_is_shown_with_it() {
    let mut keyboard = Keyboard::new();
    keyboard.map[usize::from(place(A)) * 3..][..3].copy_from_slice(&[0x94, 3, 1]);
    let reading = keyboard.read();
    assert_eq!(depth(&reading, A).job, Some(KeyJob::Other));
    let name = reading
        .offers
        .iter()
        .find(|o| o.position == place(A).into());
    assert_eq!(name.unwrap().name, "A", "by what is printed on it");
}

#[test]
fn a_change_that_does_not_arrive_is_told_and_silence_is_not_believed() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let outcome = keyboard.depths(&mut backup, &[A], to(100));
    assert!(matches!(outcome, KeyOutcome::Differs(_, keys) if keys == [place(A).into()]));

    let mut whole = Keyboard::new();
    let backup = back_up(&whole.read()).unwrap();
    confirmed(whole.depths(&mut backup.clone(), &[A, D], to(100)));
    let (total, writes) = (whole.sent.len(), whole.changes().len());
    for mute_from in [0, 1, 5, 20, total - 21, total - 20, total - 19, total - 1] {
        let mut keyboard = Keyboard::new();
        keyboard.mute_from = mute_from;
        let outcome = keyboard.depths(&mut backup.clone(), &[A, D], to(100));
        if keyboard.changes().is_empty() {
            assert_eq!(
                outcome,
                KeyOutcome::NotRead(ReadError::NoReply),
                "{mute_from}"
            );
        } else {
            let silent = KeyOutcome::NotConfirmed(ReadError::NoReply);
            assert_eq!(outcome, silent, "{mute_from}");
            assert!(keyboard.changes().len() <= writes, "none is sent twice");
        }
    }
}

#[test]
fn everything_goes_back_and_not_to_another_profile() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.table.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[A, W], to(70)));
    confirmed(keyboard.depths(&mut backup, &[A, S], DepthChange::Rapid(false)));
    let file = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&file).unwrap();
    let changed = keyboard.table.clone();
    // The first profile.
    (keyboard.profiles[0], keyboard.config[1]) = (0, 0);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    let other = KeyOutcome::Refused(NotChanged::OtherProfile);
    assert_eq!(keyboard.talk(dialog), other);
    assert_eq!(keyboard.table, changed);
    (keyboard.profiles[0], keyboard.config[1]) = (1, 4);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.table, before);
    assert_ne!(changed, before);
}

// While M HUB shows how far keys are pressed, the keyboard says it to every program. Not one byte of that may be used.
#[test]
fn a_report_about_a_moving_key_ends_it_at_once() {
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
        let busy = ReadError::ControlChannelBusy;
        if keyboard.changes().is_empty() {
            before += 1;
            assert_eq!(outcome, KeyOutcome::NotRead(busy), "{live_at}");
        } else {
            after += 1;
            assert_eq!(outcome, KeyOutcome::NotConfirmed(busy), "{live_at}");
        }
    }
    assert!(before > 30 && after > 19, "{before} {after}");
    // The mode is on, and no key moved yet.
    let mut keyboard = Keyboard::new();
    keyboard.config[7] |= 8;
    let busy = KeyOutcome::NotRead(ReadError::ControlChannelBusy);
    assert_eq!(keyboard.outcome(), busy);
    assert!(keyboard.sent.iter().all(|s| matches!(s[2], 3..=5)));
}

#[test]
fn nothing_of_such_a_report_is_kept() {
    let mut dialog = Keys::read(Keyboard::new().model());
    let _ = dialog.next().unwrap();
    dialog.answer(&LIVE);
    assert!(dialog.next().is_none());
    let shown = format!("{dialog:?} {:?}", dialog.outcome());
    for bytes in ["231", "E7", "e7", "160"] {
        assert!(!shown.contains(bytes), "{shown}");
    }
}

#[test]
fn it_is_asked_nothing_to_see_that_it_is_there() {
    for model in MODELS {
        assert!(opened_only_for_settings(model) && !crate::input::has_battery(model));
        let mut battery = ask(model);
        assert!(battery.next().is_none());
        assert_eq!(battery.found()[0].presence, Presence::On);
    }
}

// Decided by name for these five (2026-12-27): one test for each thing that must close it.
#[test]
fn its_interface_has_nothing_but_the_64_bytes_in_and_out() {
    let of = |page: u8, usage: u8, inside: &[u8], length: u8| {
        let head = [
            0x05, page, 0x09, usage, 0xA1, 0x01, 0x75, 0x08, 0x95, length,
        ];
        let reports = [0x09, 0x00, 0x81, 0x02, 0x09, 0x00, 0x91, 0x02];
        descriptor::parse(&[&head[..], inside, &reports, &[0xC0]].concat()).unwrap()
    };
    assert!(is_its_interface(&of(1, 0, &[], 64)));
    // Another usage, page and length.
    assert!(!is_its_interface(&of(1, 6, &[], 64)) && !is_its_interface(&of(0x0C, 0, &[], 64)));
    assert!(!is_its_interface(&of(1, 0, &[], 32)));
    for inside in [
        // A number, a feature report, a second input report, keys, media keys, movement, a keypad inside.
        &[0x85, 0x01][..],
        &[0x09, 0x00, 0xB1, 0x02],
        &[0x85, 0x02, 0x09, 0x00, 0x81, 0x02, 0x85, 0x01],
        &[0x05, 0x07, 0x09, 0x04, 0x81, 0x02, 0x05, 0x01],
        &[0x05, 0x0C, 0x09, 0xE9, 0x81, 0x02, 0x05, 0x01],
        &[0x09, 0x31, 0x81, 0x06],
        &[0x09, 0x07, 0xA1, 0x02, 0xC0],
    ] {
        assert!(!is_its_interface(&of(1, 0, inside, 64)), "{inside:02X?}");
    }
    let keys: &[u8] = &[0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
    let own: &[u8] = &[0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0xC0];
    let its: &[u8] = &[
        0x05, 0x01, 0x09, 0x00, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0x00, 0x81, 0x02, 0x09,
        0x00, 0x91, 0x02, 0xC0,
    ];
    for beside in [keys, own] {
        let both = descriptor::parse(&[its, beside].concat()).unwrap();
        assert!(!is_its_interface(&both), "alone, whatever the other is");
    }
}

#[test]
fn only_these_reports_may_be_sent() {
    let report = |command: u8, count: u8, at: u16, data: &[u8]| {
        let [low, high] = at.to_le_bytes();
        let mut report = vec![0, 0x55, command, 0, 0, count, low, high, 0];
        report.extend(data);
        report.resize(65, 0);
        report[4] = report[5..].iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
        report
    };
    let allowed = |r: &[u8]| guard::allowed(Family::MchoseHe, r);
    // observed: the question of the source's own test, and the sum it has.
    let question = report(0xA0, 56, 1024, &[]);
    assert_eq!(question[4], 0x3C);
    assert!(allowed(&question));
    for command in 0..=255 {
        // The slots of the second jobs can be emptied, so a piece of zeros for them is allowed; the keymap cannot be.
        let ours = [0x03, 0x04, 0x05, 0x07, 0x08, 0xA0, 0xA4, 0xA5, 0xA6, 0xA7].contains(&command);
        assert_eq!(allowed(&report(command, 56, 0, &[])), ours, "{command:02X}");
    }
    let table = RECORD.repeat(7);
    let write = report(0xA1, 56, 1024, &table);
    // The sum of the echo in the capture.
    assert_eq!(write[4], 0xAC);
    assert!(allowed(&write) && allowed(&report(0xA1, 56, 1024 + 56 * 17, &table)));
    // Not at any place, not less, no fifth profile, no wrong sum, and no number that the source does not have.
    assert!(!allowed(&report(0xA1, 56, 1032, &table)));
    assert!(!allowed(&report(0xA1, 48, 1024, &table[..48])));
    assert!(!allowed(&report(0xA1, 56, 4096, &table)));
    let mut wrong = write;
    wrong[4] ^= 1;
    assert!(!allowed(&wrong));
    for (at, value) in [(1, 0x03), (3, 0x19), (2, 0x05)] {
        let mut table = table.clone();
        table[8 + at] = value;
        assert!(!allowed(&report(0xA1, 56, 1024, &table)), "{at}");
    }
    // The debug mode, the calibration and the reset.
    for command in [0x06, 0xA8, 0xA9, 0xB1, 0xEE] {
        assert!(NEVER_SENT.iter().any(|n| n.command == command));
    }
}

proptest! {
    #[test]
    fn whatever_it_says_nothing_breaks(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..70), 0..60)) {
        let mut dialog = Keys::read(find(AIR.0, AIR.1).unwrap());
        for mut answer in answers {
            if dialog.next().is_none() {
                break;
            }
            if answer.len() > 2 {
                (answer[0], answer[1]) = (0, 0xAA);
            }
            dialog.answer(&answer);
        }
        let _ = dialog.outcome();
    }

    #[test]
    fn a_copy_of_any_bytes_is_read_or_refused(bytes in prop::collection::vec(any::<u8>(), 0..2000)) {
        if let Some(values) = Values::stored(&bytes) {
            prop_assert_eq!(values.to_store(), bytes);
        }
    }

    #[test]
    fn a_change_of_a_record_changes_only_that(bytes in any::<[u8; 8]>(), depth in 10_u16..=340) {
        let record = Record(bytes);
        let new = record.with_depth(PressDepth(depth)).unwrap();
        prop_assert_eq!(new.0[2], u8::try_from((depth - 1) & 0xFF).unwrap());
        prop_assert_eq!(new.0[3] & 1, u8::try_from((depth - 1) >> 8).unwrap());
        let mut same = new.0;
        (same[2], same[3]) = (bytes[2], same[3] & 0xFE | bytes[3] & 1);
        prop_assert_eq!(same, bytes);
        let zone = depth % 51;
        let new = record.with_top(PressDepth(zone)).unwrap().with_bottom(PressDepth(zone)).unwrap();
        let mut same = new.0;
        for at in [5, 7] {
            prop_assert_eq!(u16::from(same[at] >> 1), zone);
            same[at] = bytes[at] & 0xFE | same[at] & 1;
        }
        prop_assert_eq!(same, bytes);
    }
}

fn give(keyboard: &mut Keyboard, backup: &mut KeyBackup, usage: u8, to: KeyChange) -> KeyOutcome {
    let dialog = change(
        keyboard.model(),
        0,
        backup,
        place(usage).into(),
        to,
        later(),
    )
    .unwrap();
    keyboard.talk(dialog)
}

/// The bytes of a key in what the keys do, in the second profile's first layer, which the keyboard is on.
fn entry_at(keyboard: &Keyboard, usage: u8) -> [u8; 3] {
    let at = usize::from(place(usage)) * 3;
    keyboard.map[at..at + 3].try_into().unwrap()
}

// derived-upstream: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md` "Key actions" and `src/mchose/keymap.ts`: `10 modifiers usage`,
// `20 mask 00`, `30 usage low high`, and `0x08`/`0x09` for the keymap of a layer at 512 bytes each.
#[test]
fn what_a_key_does_is_changed_in_the_layer_in_use_and_goes_back() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let before = keyboard.map.clone();
    let cases: [(KeyChange, [u8; 3]); 4] = [
        (KeyChange::Key(KeyStroke::new(1, S).unwrap()), [0x10, 1, S]),
        (KeyChange::Mouse(MouseButton::Right), [0x20, 2, 0]),
        (KeyChange::Media(MediaKey::PlayPause), [0x30, 0xCD, 0]),
        (KeyChange::Off, [0x10, 0, 0]),
    ];
    for (to, entry) in cases {
        let reading = confirmed(give(&mut keyboard, &mut backup, A, to));
        assert_eq!(entry_at(&keyboard, A), entry);
        let action = reading.map.action(place(A).into()).unwrap();
        assert_eq!(action == KeyAction::Off, to == KeyChange::Off);
    }
    // The write is 09, and it goes into the layer of the profile, 512 bytes a layer.
    let writes: Vec<u16> = keyboard
        .sent
        .iter()
        .filter(|s| s[2] == 0x09)
        .map(|s| u16::from_le_bytes([s[6], s[7]]))
        .collect();
    assert!(!writes.is_empty() && writes.iter().all(|at| (4 * 512..5 * 512).contains(at)));
    assert_eq!(keyboard.map.len(), before.len());
    confirmed(give(&mut keyboard, &mut backup, A, KeyChange::Original));
    assert_eq!(keyboard.map, before);
    // The profile of the copy, and its depths, were not touched.
    assert!(keyboard.sent.iter().all(|s| s[2] != 0xA1));
}

#[test]
fn a_key_with_a_second_job_and_the_fn_key_are_left_as_they_are() {
    let mut keyboard = Keyboard::new();
    let at = usize::from(place(A)) * 3;
    keyboard.map[at..at + 3].copy_from_slice(&[0x92, 0, 20]);
    let mut backup = back_up(&keyboard.read()).unwrap();
    assert!(matches!(
        give(&mut keyboard, &mut backup, A, KeyChange::Off),
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    let off = change(
        keyboard.model(),
        0,
        &mut backup,
        FN.into(),
        KeyChange::Off,
        later(),
    );
    let refused = keyboard.talk(off.unwrap());
    assert!(matches!(
        refused,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    assert!(keyboard.sent.iter().all(|s| s[2] != 0x09));
}

fn jobs_of(
    keyboard: &mut Keyboard,
    backup: &mut KeyBackup,
    usage: u8,
    to: JobChange,
) -> KeyOutcome {
    let model = keyboard.model();
    let dialog = change_job(model, backup, place(usage).into(), to, later()).unwrap();
    keyboard.talk(dialog)
}

fn slot(keyboard: &Keyboard, slot: usize) -> [u8; 6] {
    // The second profile is in use.
    let from = 256 + slot * 6;
    keyboard.modtap[from..from + 6].try_into().unwrap()
}

// derived-upstream: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md` "Rapid snap and SOCD pairs": two slots `{ its own, the
// other's }`, both keys `94 slot partner`, and the rule in the upper half of byte 1 of each record, mirrored for the second.
#[test]
fn a_pair_is_two_slots_two_entries_and_a_rule_and_goes_away_byte_for_byte() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let before = (
        keyboard.map.clone(),
        keyboard.modtap.clone(),
        keyboard.table.clone(),
    );
    let pair = JobChange::Use(KeyJob::OneOf {
        with: place(D).into(),
        counts: Counts::This,
    });
    let reading = confirmed(jobs_of(&mut keyboard, &mut backup, A, pair));
    assert_eq!(slot(&keyboard, 0), [0x10, 0, A, 0x10, 0, D]);
    assert_eq!(slot(&keyboard, 1), [0x10, 0, D, 0x10, 0, A]);
    assert_eq!(entry_at(&keyboard, A), [0x94, 0, place(D)]);
    assert_eq!(entry_at(&keyboard, D), [0x94, 1, place(A)]);
    // The first holds the rule as chosen, the second holds it mirrored; the kind of the switch stays.
    let rule = |usage: u8| keyboard.table[Keyboard::at(place(usage))][1] >> 4;
    assert_eq!((rule(A), rule(D)), (1, 2));
    assert_eq!(
        depth(&reading, A).job,
        Some(KeyJob::OneOf {
            with: place(D).into(),
            counts: Counts::This
        })
    );
    assert_eq!(
        depth(&reading, D).job,
        Some(KeyJob::OneOf {
            with: place(A).into(),
            counts: Counts::Other
        })
    );
    // What the key types is what is shown, not the job.
    let typed = KeyAction::Key(KeyStroke::new(0, A).unwrap());
    assert_eq!(reading.map.action(place(A).into()), Some(typed));
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    // The same two keys in another way, without taking it off.
    let last = JobChange::Use(KeyJob::LastWins {
        with: place(D).into(),
    });
    confirmed(jobs_of(&mut keyboard, &mut backup, A, last));
    assert_eq!(
        (
            keyboard.table[Keyboard::at(place(A))][1] >> 4,
            keyboard.table[Keyboard::at(place(D))][1] >> 4
        ),
        (0, 0)
    );
    confirmed(jobs_of(&mut keyboard, &mut backup, D, JobChange::Off));
    assert_eq!(
        (
            keyboard.map.clone(),
            keyboard.modtap.clone(),
            keyboard.table.clone()
        ),
        before
    );
}

#[test]
fn tap_and_hold_and_a_key_that_stays_use_their_own_tables_and_go_away() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let before = (
        keyboard.map.clone(),
        keyboard.modtap.clone(),
        keyboard.toggle.clone(),
    );
    let hold = JobChange::Use(KeyJob::TapHold {
        tap: KeyStroke::new(0, D).unwrap(),
        within: 200,
    });
    let reading = confirmed(jobs_of(&mut keyboard, &mut backup, A, hold));
    assert_eq!(slot(&keyboard, 0), [0x10, 0, D, 0x10, 0, A]);
    assert_eq!(entry_at(&keyboard, A), [0x92, 0, 20]);
    assert_eq!(
        depth(&reading, A).job,
        Some(KeyJob::TapHold {
            tap: KeyStroke::new(0, D).unwrap(),
            within: 200
        })
    );
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    let reading = confirmed(jobs_of(&mut keyboard, &mut backup, S, stays));
    assert_eq!(entry_at(&keyboard, S), [0x91, 0, 0]);
    assert_eq!(keyboard.toggle[128..131], [0x10, 0, S]);
    assert_eq!(
        depth(&reading, S).job,
        Some(KeyJob::Stays { repeats: false })
    );
    confirmed(jobs_of(&mut keyboard, &mut backup, A, JobChange::Off));
    confirmed(jobs_of(&mut keyboard, &mut backup, S, JobChange::Off));
    assert_eq!(
        (
            keyboard.map.clone(),
            keyboard.modtap.clone(),
            keyboard.toggle.clone()
        ),
        before
    );
}

#[test]
fn everything_of_a_job_goes_back_with_put_back() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let before = (
        keyboard.map.clone(),
        keyboard.modtap.clone(),
        keyboard.table.clone(),
    );
    let pair = JobChange::Use(KeyJob::LastWins {
        with: place(D).into(),
    });
    confirmed(jobs_of(&mut keyboard, &mut backup, A, pair));
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(
        (
            keyboard.map.clone(),
            keyboard.modtap.clone(),
            keyboard.table.clone()
        ),
        before
    );
}

#[test]
fn a_job_is_not_given_where_it_cannot_be() {
    let mut keyboard = Keyboard::new();
    // A key that does not type a key.
    let at = usize::from(place(S)) * 3;
    keyboard.map[at..at + 3].copy_from_slice(&[0x30, 0xCD, 0]);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let refused =
        |outcome: KeyOutcome| assert!(matches!(outcome, KeyOutcome::Refused(_)), "{outcome:?}");
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    refused(jobs_of(&mut keyboard, &mut backup, S, stays));
    let pair = |with: u8| {
        JobChange::Use(KeyJob::LastWins {
            with: place(with).into(),
        })
    };
    refused(jobs_of(&mut keyboard, &mut backup, A, pair(S)));
    refused(jobs_of(&mut keyboard, &mut backup, A, pair(A)));
    let long = JobChange::Use(KeyJob::TapHold {
        tap: KeyStroke::new(0, D).unwrap(),
        within: 2000,
    });
    refused(jobs_of(&mut keyboard, &mut backup, A, long));
    // A second job that is there keeps the key.
    confirmed(jobs_of(&mut keyboard, &mut backup, A, stays));
    refused(jobs_of(&mut keyboard, &mut backup, A, pair(D)));
    assert!(keyboard.sent.iter().all(|s| s[2] != 0x09));
}

#[test]
fn another_profile_is_put_in_use_with_the_rest_of_the_list_as_it_was() {
    let mut keyboard = Keyboard::new();
    let said = keyboard.profiles.clone();
    let model = keyboard.model();
    let outcome = keyboard.talk(use_profile(model, 2).unwrap());
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    // The third of the three, with its keys.
    assert_eq!(reading.map.profile, 2);
    let profiles = reading.more.profiles.unwrap();
    assert_eq!(
        (profiles.in_use, profiles.count, profiles.not_tried),
        (2, 3, false)
    );
    let writes: Vec<&Vec<u8>> = keyboard.sent.iter().filter(|r| r[2] == 0x0E).collect();
    let [write] = writes.as_slice() else {
        panic!("{writes:02X?}");
    };
    assert_eq!(write[9], 2);
    assert_eq!(write[10..], said[1..]);
    // Nothing else of the keyboard is changed.
    let changes = [0x09, 0xA1, 0xA5, 0xA7];
    assert!(keyboard.sent.iter().all(|r| !changes.contains(&r[2])));
}

#[test]
fn a_profile_that_is_not_taken_or_there_already_or_missing_is_said_so() {
    let mut keyboard = Keyboard::new();
    keyboard.deaf = true;
    let model = keyboard.model();
    let outcome = keyboard.talk(use_profile(model, 0).unwrap());
    assert!(matches!(outcome, KeyOutcome::Differs(..)), "{outcome:?}");
    keyboard.deaf = false;
    let outcome = keyboard.talk(use_profile(model, 1).unwrap());
    assert!(matches!(outcome, KeyOutcome::Read(_)), "{outcome:?}");
    assert!(keyboard.sent.iter().all(|r| r[2] != 0x0E));
    // It has three of them.
    let outcome = keyboard.talk(use_profile(model, 3).unwrap());
    let refused = KeyOutcome::Refused(NotChanged::NotPossible);
    assert_eq!(outcome, refused);
    assert!(keyboard.sent.iter().all(|r| r[2] != 0x0E));
}

/// The keyboard as its switch for a Mac leaves it: the third layer of the profile, with other keys on it, Fn among them.
fn turn_to_mac(keyboard: &mut Keyboard) -> Vec<u8> {
    let mut mac = keyboard.factory.clone();
    mac[usize::from(FN) * 3..][..3].copy_from_slice(&[0xF0, 0xFF, 3]);
    mac[usize::from(place(A)) * 3 + 2] = D;
    keyboard.map.clone_from(&mac);
    keyboard.config[1] = 6;
    mac
}

#[test]
fn a_copy_of_the_keys_for_windows_is_never_written_to_those_for_a_mac() {
    let mut keyboard = Keyboard::new();
    let first = keyboard.read();
    let mut backup = back_up(&first).unwrap();
    confirmed(give(&mut keyboard, &mut backup, A, KeyChange::Off));
    let mac = turn_to_mac(&mut keyboard);
    let reading = keyboard.read();
    // Each layer has a copy of its own.
    assert_ne!(reading.map.profile, first.map.profile);
    let refused = KeyOutcome::Refused(NotChanged::OtherProfile);
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    assert_eq!(keyboard.talk(dialog), refused);
    assert_eq!(give(&mut keyboard, &mut backup, S, KeyChange::Off), refused);
    assert_eq!(keyboard.map, mac);
    assert!(keyboard.sent.iter().all(|r| r[2] != 0x09));
}

#[test]
fn a_copy_that_does_not_say_which_layer_it_is_of_puts_back_depths_and_no_keys() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[W], to(200)));
    // As a file of before: the same without the last byte of its bytes.
    let mut file = serde_json::to_value(&backup).unwrap();
    file["profile_bytes"].as_array_mut().unwrap().pop();
    let mut old: KeyBackup = serde_json::from_value(file).unwrap();
    keyboard.map[usize::from(place(A)) * 3 + 2] = D;
    let map = keyboard.map.clone();
    let dialog = restore(keyboard.model(), 0, &mut old, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.table[Keyboard::at(place(W))], RECORD);
    assert_eq!(keyboard.map, map);
    // Nothing of its keymap is an original: a key is not changed against it.
    let refused = give(&mut keyboard, &mut old, S, KeyChange::Off);
    assert!(matches!(refused, KeyOutcome::Refused(_)), "{refused:?}");
    assert_eq!(keyboard.map, map);
}

/// The job that `kind` names, for the key at W: with S for a pair.
fn job_of(kind: usize) -> KeyJob {
    let tap = KeyStroke::new(0, 0x29).unwrap();
    let with = KeyPosition::from(place(S));
    [
        KeyJob::LastWins { with },
        KeyJob::TapHold { tap, within: 200 },
        KeyJob::Stays { repeats: false },
    ][kind]
}

/// The copy as it is read from its file by a program that was started again.
fn restarted(copy: &KeyBackup) -> KeyBackup {
    serde_json::from_str(&serde_json::to_string(copy).unwrap()).unwrap()
}

/// A change that was cut off is undone, and the keys react and do as in the copy.
fn undone(keyboard: &mut Keyboard, copy: &KeyBackup, map: &[u8], table: &[u8], at: &str) {
    keyboard.changes_left = usize::MAX;
    let mut copy = restarted(copy);
    let dialog = restore(keyboard.model(), 0, &mut copy, later()).unwrap();
    let outcome = keyboard.talk(dialog);
    assert!(
        matches!(outcome, KeyOutcome::Confirmed(_) | KeyOutcome::Read(_)),
        "{at}: {outcome:?}"
    );
    assert_eq!(keyboard.map, map, "{at}");
    assert_eq!(keyboard.table, table, "{at}");
}

#[test]
fn a_second_job_cut_off_after_any_change_is_undone_from_the_copy() {
    for kind in 0..3 {
        for remove in [false, true] {
            for cut in 0.. {
                let mut keyboard = Keyboard::new();
                let plain = (keyboard.map.clone(), keyboard.table.clone());
                let mut before = back_up(&keyboard.read()).unwrap();
                let job = JobChange::Use(job_of(kind));
                if remove {
                    confirmed(jobs_of(&mut keyboard, &mut before, W, job));
                }
                // The copy of a keyboard that had the job before anything was done here.
                let had = back_up(&keyboard.read()).unwrap();
                let with = (keyboard.map.clone(), keyboard.table.clone());
                keyboard.changes_left = cut;
                let change = if remove { JobChange::Off } else { job };
                let outcome = jobs_of(&mut keyboard, &mut restarted(&before), W, change);
                let whole = matches!(outcome, KeyOutcome::Confirmed(_));
                let at = format!("kind {kind}, remove {remove}, cut {cut}");
                let (map, table) = (keyboard.map.clone(), keyboard.table.clone());
                let (slots, toggles) = (keyboard.modtap.clone(), keyboard.toggle.clone());
                undone(&mut keyboard, &before, &plain.0, &plain.1, &at);
                if remove {
                    (keyboard.map, keyboard.table) = (map, table);
                    (keyboard.modtap, keyboard.toggle) = (slots, toggles);
                    undone(&mut keyboard, &had, &with.0, &with.1, &at);
                }
                if whole {
                    break;
                }
                assert!(cut < 12, "{at}");
            }
        }
    }
}

#[test]
fn one_key_of_a_half_made_pair_goes_back_with_original_and_with_taking_the_job_off() {
    for cut in 0..8 {
        for (usage, take_off) in [(W, false), (W, true), (S, false), (S, true)] {
            let mut keyboard = Keyboard::new();
            let map = keyboard.map.clone();
            let copy = back_up(&keyboard.read()).unwrap();
            keyboard.changes_left = cut;
            let job = JobChange::Use(job_of(0));
            let _ = jobs_of(&mut keyboard, &mut restarted(&copy), W, job);
            keyboard.changes_left = usize::MAX;
            let entry = |m: &[u8], u: u8| m[usize::from(place(u)) * 3..][..3].to_vec();
            // Nothing arrived for this key; or all of the keymap did, and the pair is a whole one.
            let whole = [W, S]
                .iter()
                .all(|u| entry(&keyboard.map, *u) != entry(&map, *u));
            if entry(&keyboard.map, usage) == entry(&map, usage) || whole {
                continue;
            }
            let mut copy = restarted(&copy);
            let outcome = if take_off {
                jobs_of(&mut keyboard, &mut copy, usage, JobChange::Off)
            } else {
                give(&mut keyboard, &mut copy, usage, KeyChange::Original)
            };
            confirmed(outcome);
            assert_eq!(entry(&keyboard.map, usage), entry(&map, usage), "{cut}");
        }
    }
}

#[test]
fn no_profile_is_put_in_use_in_which_the_keyboard_would_tell_which_key_moves() {
    let mut keyboard = Keyboard::new();
    keyboard.tells_in = Some(2);
    let model = keyboard.model();
    let outcome = keyboard.talk(use_profile(model, 2).unwrap());
    assert!(
        matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(_))),
        "{outcome:?}"
    );
    assert!(keyboard.sent.iter().all(|r| r[2] != 0x0E));
    // Nor one whose settings do not come.
    keyboard.tells_in = None;
    for mute in 1..6 {
        keyboard.mute_from = mute;
        let _ = keyboard.talk(use_profile(model, 2).unwrap());
        let read_them = keyboard
            .sent
            .iter()
            .take(mute)
            .any(|r| r[2] == 0x05 && r[6] == 128);
        assert!(
            read_them || keyboard.sent.iter().all(|r| r[2] != 0x0E),
            "{mute}"
        );
    }
}

#[test]
fn the_rule_of_a_pair_that_the_keys_for_a_mac_use_stays_as_it_is() {
    let mut keyboard = Keyboard::new();
    // For a Mac the two are a pair in which A counts: 94, slot, the other key; the rule in the upper half of byte 1.
    let (a, d) = (place(A), place(D));
    keyboard.other_map[usize::from(a) * 3..][..3].copy_from_slice(&[0x94, 30, d]);
    keyboard.other_map[usize::from(d) * 3..][..3].copy_from_slice(&[0x94, 31, a]);
    keyboard.table[Keyboard::at(a)][1] |= 0x10;
    keyboard.table[Keyboard::at(d)][1] |= 0x20;
    let table = keyboard.table.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let pair = |counts| {
        JobChange::Use(KeyJob::OneOf {
            with: d.into(),
            counts,
        })
    };
    let refused = jobs_of(&mut keyboard, &mut backup, A, pair(Counts::Neither));
    assert!(
        matches!(refused, KeyOutcome::Refused(NotChanged::ReadOnly(_))),
        "{refused:?}"
    );
    confirmed(jobs_of(&mut keyboard, &mut backup, A, pair(Counts::This)));
    confirmed(jobs_of(&mut keyboard, &mut backup, A, JobChange::Off));
    assert_eq!(
        keyboard.table, table,
        "taking it off leaves the rule to the Mac keys"
    );
}

/// Where the entry and the slot of the key that has a job of its own are, to see that nothing else touches them.
fn job_bytes(keyboard: &Keyboard, place: u8) -> (Vec<u8>, Vec<u8>) {
    let entry = keyboard.map[usize::from(place) * 3..][..3].to_vec();
    let slot = usize::from(entry[1]) * 6;
    (entry, keyboard.modtap[256..][slot..slot + 6].to_vec())
}

fn change_at(
    keyboard: &mut Keyboard,
    copy: &KeyBackup,
    at: u8,
    to: JobChange,
) -> Option<KeyOutcome> {
    let model = keyboard.model();
    let dialog = change_job(model, &mut restarted(copy), at.into(), to, later()).ok()?;
    Some(keyboard.talk(dialog))
}

/// Every place, each kind of job, made and taken off, cut after each change: pieces of 56 bytes cut an entry of three bytes at some
/// places. Another key's job is never touched, and "Put back" brings back the copy.
#[test]
fn a_cut_at_any_change_of_any_key_leaves_nothing_that_cannot_be_undone() {
    let places: Vec<u8> = printed().into_iter().map(|(place, _)| place).collect();
    // The key with a job of its own, made after the copy: it is in slot 0, which an entry cut in half can name.
    let (other, partner, spare) = (place(D), place(S), place(A));
    for &at in places.iter().filter(|p| **p != other) {
        let with = if at == partner { spare } else { partner };
        for kind in 0..3 {
            // A pair is with another key than itself.
            let job = if kind == 0 {
                KeyJob::LastWins { with: with.into() }
            } else {
                job_of(kind)
            };
            for remove in [false, true] {
                for cut in 0.. {
                    let mut keyboard = Keyboard::new();
                    let plain = (keyboard.map.clone(), keyboard.table.clone());
                    let copy = back_up(&keyboard.read()).unwrap();
                    let own = JobChange::Use(job_of(1));
                    confirmed(change_at(&mut keyboard, &copy, other, own).unwrap());
                    let kept = job_bytes(&keyboard, other);
                    let say = format!("place {at}, kind {kind}, remove {remove}, cut {cut}");
                    if remove {
                        let made = change_at(&mut keyboard, &copy, at, JobChange::Use(job));
                        confirmed(made.expect(&say));
                    }
                    keyboard.changes_left = cut;
                    let to = if remove {
                        JobChange::Off
                    } else {
                        JobChange::Use(job)
                    };
                    let outcome = change_at(&mut keyboard, &copy, at, to).expect(&say);
                    let whole = matches!(outcome, KeyOutcome::Confirmed(_));
                    keyboard.changes_left = usize::MAX;
                    assert_eq!(job_bytes(&keyboard, other), kept, "{say}: by the change");
                    // Taking it off on the key itself never harms the other one, and "done" means that no half is left.
                    let half = keyboard.read().more.half.contains(&Some(at.into()));
                    let off = change_at(&mut keyboard, &copy, at, JobChange::Off).expect(&say);
                    assert_eq!(job_bytes(&keyboard, other), kept, "{say}: by taking off");
                    if half {
                        assert!(matches!(off, KeyOutcome::Confirmed(_)), "{say}: {off:?}");
                        let after = keyboard.read().more.half;
                        assert!(!after.contains(&Some(at.into())), "{say}");
                    }
                    undone(&mut keyboard, &copy, &plain.0, &plain.1, &say);
                    if whole {
                        break;
                    }
                    assert!(cut < 12, "{say}");
                }
            }
        }
    }
}

/// A change cut off on another computer, on another port, or before the copy was lost: the copy holds the same half.
#[test]
fn half_a_job_that_the_copy_has_too_is_never_called_done_and_goes_to_what_the_key_was_new_with() {
    for way in 0..3 {
        let mut keyboard = Keyboard::new();
        let at = usize::from(place(W)) * 3;
        let new = keyboard.factory[at..at + 3].to_vec();
        keyboard.map[at..at + 3].copy_from_slice(&[0x94, 0x01, 0x2E]);
        let mut copy = back_up(&keyboard.read()).unwrap();
        let outcome = match way {
            0 => jobs_of(&mut keyboard, &mut copy, W, JobChange::Off),
            1 => give(&mut keyboard, &mut copy, W, KeyChange::Original),
            _ => {
                let dialog = restore(keyboard.model(), 0, &mut copy, later()).unwrap();
                keyboard.talk(dialog)
            }
        };
        confirmed(outcome);
        assert_eq!(keyboard.map[at..at + 3], new, "way {way}");
        assert!(!keyboard.read().more.half.contains(&Some(place(W).into())));
    }
}

#[test]
fn putting_keys_back_leaves_the_rule_of_a_pair_that_the_other_layer_has() {
    let mut keyboard = Keyboard::new();
    let mut copy = back_up(&keyboard.read()).unwrap();
    // Made after the copy, with another program: for a Mac the two are a pair in which A counts.
    let (a, d) = (place(A), place(D));
    keyboard.other_map[usize::from(a) * 3..][..3].copy_from_slice(&[0x94, 30, d]);
    keyboard.other_map[usize::from(d) * 3..][..3].copy_from_slice(&[0x94, 31, a]);
    keyboard.table[Keyboard::at(a)][1] |= 0x10;
    keyboard.table[Keyboard::at(d)][1] |= 0x20;
    let table = keyboard.table.clone();
    confirmed(keyboard.depths(&mut copy, &[A], to(200)));
    confirmed(keyboard.depths(&mut copy, &[A], DepthChange::Original));
    assert_eq!(keyboard.table, table, "Original");
    confirmed(keyboard.depths(&mut copy, &[A, D], to(200)));
    let dialog = restore(keyboard.model(), 0, &mut copy, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.table, table, "Put back");
}

/// A copy of before the layer was kept, with `usage` on A in its keymap.
fn without_layer(keyboard: &mut Keyboard, usage: u8) -> KeyBackup {
    let at = usize::from(place(A)) * 3 + 2;
    let was = std::mem::replace(&mut keyboard.map[at], usage);
    let copy = back_up(&keyboard.read()).unwrap();
    keyboard.map[at] = was;
    let mut file = serde_json::to_value(&copy).unwrap();
    file["profile_bytes"].as_array_mut().unwrap().pop();
    // As such a copy was: its keys are those of its keymap.
    serde_json::from_value(file).unwrap()
}

#[test]
fn the_keymap_of_a_copy_without_a_layer_is_kept_in_it_and_never_written() {
    let mut keyboard = Keyboard::new();
    let mut copy = without_layer(&mut keyboard, S);
    let old = copy.stored()[1 + 1024..][..MAP].to_vec();
    let reading = keyboard.read();
    assert!(copy.complete(&reading, &[]));
    assert!(copy.stored().ends_with(&old), "it is still in the file");
    // It reads back as a whole copy, and nothing of the old keymap goes out.
    let mut copy = restarted(&copy);
    let map = keyboard.map.clone();
    let dialog = restore(keyboard.model(), 0, &mut copy, later()).unwrap();
    let _ = keyboard.talk(dialog);
    assert_eq!(keyboard.map, map);
}

#[test]
fn a_copy_without_a_layer_is_not_given_the_keys_that_another_copy_says_were_changed() {
    let mut keyboard = Keyboard::new();
    // Made at another port, before the key was changed there.
    let other = back_up(&keyboard.read()).unwrap();
    let mut copy = without_layer(&mut keyboard, D);
    keyboard.map[usize::from(place(A)) * 3 + 2] = S;
    let reading = keyboard.read();
    assert!(!copy.complete(&reading, &[&other]));
}

#[test]
fn taking_a_job_off_a_key_without_one_is_not_called_done() {
    let mut keyboard = Keyboard::new();
    let mut copy = back_up(&keyboard.read()).unwrap();
    let outcome = jobs_of(&mut keyboard, &mut copy, W, JobChange::Off);
    assert!(
        matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(why)) if why.contains("no second job")),
        "{outcome:?}"
    );
    assert!(keyboard.sent.iter().all(|r| r[2] != 0x09));
}

/// `07` is read for the first layer only; the source gives it per layer, so it says nothing of the keys for a Mac.
#[test]
fn half_a_job_on_the_keys_for_a_mac_that_the_copy_has_too_is_mended_by_hand() {
    let mut keyboard = Keyboard::new();
    keyboard.config[1] = 6;
    let at = usize::from(place(W)) * 3;
    keyboard.map[at..at + 3].copy_from_slice(&[0x94, 0x01, 0x2E]);
    let mut copy = back_up(&keyboard.read()).unwrap();
    let refused = jobs_of(&mut keyboard, &mut copy, W, JobChange::Off);
    assert!(matches!(refused, KeyOutcome::Refused(_)), "{refused:?}");
    let refused = give(&mut keyboard, &mut copy, W, KeyChange::Original);
    assert!(matches!(refused, KeyOutcome::Refused(_)), "{refused:?}");
    let key = KeyChange::Key(KeyStroke::new(0, S).unwrap());
    confirmed(give(&mut keyboard, &mut copy, W, key));
    assert_eq!(keyboard.map[at..at + 3], [0x10, 0, S]);
}

#[test]
fn taking_a_pair_off_keeps_a_slot_that_the_other_layer_names() {
    let mut keyboard = Keyboard::new();
    let mut copy = back_up(&keyboard.read()).unwrap();
    let pair = JobChange::Use(job_of(0));
    confirmed(jobs_of(&mut keyboard, &mut copy, W, pair));
    // For a Mac another key, with another program, names the slot that W has.
    let slot = keyboard.map[usize::from(place(W)) * 3 + 1];
    keyboard.other_map[usize::from(place(A)) * 3..][..3].copy_from_slice(&[0x92, slot, 20]);
    let from = 256 + usize::from(slot) * 6;
    let had = keyboard.modtap[from..from + 6].to_vec();
    confirmed(jobs_of(&mut keyboard, &mut copy, W, JobChange::Off));
    assert_eq!(keyboard.modtap[from..from + 6], had);
}
