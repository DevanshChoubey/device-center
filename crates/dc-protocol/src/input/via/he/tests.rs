//! Magnetic keys, with a synthetic keyboard that does what the firmware does that the maker published (`Keychron/qmk_firmware` 57e682ca,
//! `keyboards/keychron/common/analog_matrix/`). No such keyboard was read.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

mod selected;
mod several;

use dc_core::Timestamp;
use dc_core::input_keys::{
    Counts, DepthChange, JobChange, KeyChange, KeyDepth, KeyJob, KeyStroke, PressDepth,
    RapidDistances,
};
use proptest::prelude::*;

use super::super::{MESSAGE, MODEL};
use super::*;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed, changed_depths, changed_jobs,
    changed_moves, changed_rapid, read, restore,
};
use crate::input::{Family, guard};

/// A Keychron K2 HE: 6 rows, 16 columns.
const K2: (u16, u16) = (0x3434, 0x0E20);
/// Places of keys that exist, and one that does not.
const A: u16 = 3 * 16 + 1;
const D: u16 = 3 * 16 + 3;
const W: u16 = 2 * 16 + 2;
const NONE: u16 = 16 + 15;

/// `analog_matrix_type.h`: what all keys have, the keys, 20 of 19 bytes, 20 pairs of 3, a name of 30 and two more.
const PAIRS_AT: usize = 4 * 97 + 20 * 19;
const SIZE: usize = PAIRS_AT + 20 * 3 + 32;

#[derive(Clone)]
struct Keyboard {
    ids: (u16, u16),
    codes: Vec<u16>,
    /// What it works with, and what is there after it was unplugged.
    ram: [Vec<u8>; 3],
    flash: [Vec<u8>; 3],
    current: u8,
    hall: u8,
    size: u16,
    /// It answers that a change was taken and does nothing.
    deaf: bool,
    /// This key changes with every change.
    astray: Option<usize>,
    /// It says nothing any more from this message on.
    mute_from: usize,
    sent: Vec<Vec<u8>>,
}

fn slot(mode: u32, act: u32, down: u32, up: u32, job: u32) -> [u8; 4] {
    (mode | act << 2 | down << 8 | up << 14 | job << 20).to_le_bytes()
}

impl Keyboard {
    fn new() -> Self {
        let mut profile = vec![0; SIZE];
        // `profile_reset`: 2.0 mm, 0.4 mm, the first profile without rapid trigger; every key has what all have.
        profile[..4].copy_from_slice(&slot(1, 20, 4, 4, 0));
        profile[SIZE - 20] = b'n';
        let first = (0..96).map(|p| p % 0x20 + 0x04);
        Self {
            ids: K2,
            codes: first.chain((0..96 * 3).map(|_| 1)).collect(),
            ram: [profile.clone(), profile.clone(), profile.clone()],
            flash: [profile.clone(), profile.clone(), profile],
            current: 0,
            hall: 4,
            size: u16::try_from(SIZE).unwrap(),
            deaf: false,
            astray: None,
            mute_from: usize::MAX,
            sent: Vec::new(),
        }
    }

    fn key(&self, place: u16) -> [u8; 4] {
        let at = 4 + usize::from(place) * 4;
        self.ram[usize::from(self.current)][at..at + 4]
            .try_into()
            .unwrap()
    }

    fn put(&mut self, place: u16, to: [u8; 4]) {
        let at = 4 + usize::from(place) * 4;
        for of in [&mut self.ram, &mut self.flash] {
            of[usize::from(self.current)][at..at + 4].copy_from_slice(&to);
        }
    }

    fn pair(&self, number: usize) -> [u8; 3] {
        let at = PAIRS_AT + number * 3;
        self.ram[usize::from(self.current)][at..at + 3]
            .try_into()
            .unwrap()
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let code = |i: usize| self.codes.get(i).copied().unwrap_or(0).to_be_bytes();
        match sent[1] {
            1 => answer[3] = 12,
            0x11 => answer[2] = 4,
            0x12 => {
                let from = usize::from(u16::from_be_bytes([sent[2], sent[3]])) / 2;
                for i in 0..usize::from(sent[4]) / 2 {
                    answer[5 + i * 2..7 + i * 2].copy_from_slice(&code(from + i));
                }
            }
            4 if sent[3] < 6 && sent[4] < 16 => {
                let [layer, row, col] = [2, 3, 4].map(|i| usize::from(sent[i]));
                answer[5..7].copy_from_slice(&code((layer * 6 + row) * 16 + col));
            }
            4 => {}
            5 => {
                let [layer, row, col] = [2, 3, 4].map(|i| usize::from(sent[i]));
                self.codes[(layer * 6 + row) * 16 + col] = u16::from_be_bytes([sent[5], sent[6]]);
            }
            0xA9 if self.hall > 0 => self.hall(&sent[2..], &mut answer[3..]),
            _ => answer[1] = 0xFF,
        }
        answer
    }

    /// `profile_set_adv_mode`: the four depths are packed into three bytes.
    fn several_by_depth(&mut self, data: &[u8]) {
        let at = 4 + (usize::from(data[2]) * 16 + usize::from(data[3])) * 4;
        let bits = (0..4).fold(0, |all, i| all | u32::from(data[5 + i]) << (6 * i));
        let several = 4 * 97 + usize::from(data[4]) * 19;
        if !self.deaf {
            let ram = &mut self.ram[usize::from(data[0])];
            ram[several..several + 3].copy_from_slice(&bits.to_le_bytes()[..3]);
            ram[several + 3..several + 19].copy_from_slice(&data[9..25]);
            ram[at + 2] = ram[at + 2] & 0x0F | 3 << 4;
            ram[at + 3] = data[4];
        }
    }

    fn fine_write(&mut self, profile: usize, data: &[u8], answer: &mut [u8]) {
        assert_eq!(data[8], 1, "v5 never changes individual keys");
        assert!(data[9..].iter().all(|byte| *byte == 0));
        let word = |at| u16::from_le_bytes([data[at], data[at + 1]]);
        let packed = u64::from(data[1])
            | u64::from(word(2)) << 2
            | u64::from(word(4)) << 16
            | u64::from(word(6)) << 30;
        if !self.deaf {
            self.ram[profile][..6].copy_from_slice(&packed.to_le_bytes()[..6]);
        }
        answer[0] = 0;
    }

    /// `analog_matrix_rx`. `answer` begins with what is `data[2]` there.
    fn hall(&mut self, sent: &[u8], answer: &mut [u8]) {
        let data = &sent[1..];
        let profile = usize::from(data[0]);
        let key = |row: u8, col: u8| 4 + (usize::from(row) * 16 + usize::from(col)) * 4;
        match sent[0] {
            0x01 => answer[0] = self.hall,
            0x10 => {
                let [low, high] = self.size.to_le_bytes();
                answer[..6].copy_from_slice(&[self.current, 3, low, high, 20, 20]);
                if self.hall == 5 {
                    answer[6] = if self.ids == K2 { 2 } else { 3 };
                }
            }
            0x12 => {
                let from = usize::from(u16::from_le_bytes([data[1], data[2]]));
                let bytes = self.ram[profile][from..].iter().take(data[3].into());
                for (to, byte) in answer[4..].iter_mut().zip(bytes) {
                    *to = *byte;
                }
            }
            0x14 if self.hall == 5 => self.fine_write(profile, data, answer),
            0x14 => {
                let [mode, act, down, up] = [1, 2, 3, 4].map(|i| u32::from(data[i]));
                assert!(mode <= 2 && act <= 39, "it would refuse");
                let new = slot(mode, act, down, up, 0);
                let all = data[5] != 0;
                assert!(!(all && mode == 0), "it would refuse");
                for at in 0..97_usize {
                    let hit = if all {
                        at == 0
                    } else {
                        at > 0 && {
                            let (row, col) = ((at - 1) / 16, (at - 1) % 16);
                            data[6 + row * 3 + col / 8] >> (col % 8) & 1 == 1
                        }
                    };
                    if hit && !self.deaf {
                        let old = &mut self.ram[profile][at * 4..at * 4 + 4];
                        old[0] = new[0];
                        old[1] = new[1];
                        old[2] = old[2] & 0xF0 | new[2] & 0x0F;
                    }
                }
                answer[0] = 0;
            }
            0x15 if data[1] == 1 => {
                self.several_by_depth(data);
                answer[0] = 0;
            }
            0x15 => {
                assert!(matches!(data[1], 0 | 3), "only on and off");
                let at = key(data[2], data[3]);
                let job = if data[1] == 3 { 5 << 4 } else { 0 };
                let old = &mut self.ram[profile][at..at + 4];
                if !self.deaf {
                    old[2] = old[2] & 0x0F | job;
                    old[3] = 0;
                }
                answer[0] = 0;
            }
            0x16 => {
                let at = PAIRS_AT + usize::from(data[5]) * 3;
                let new = [data[1] | data[2] << 3, data[3] | data[4] << 3, data[6]];
                assert!(data[6] == 0 || new[0] != new[1], "it would refuse");
                let new = if data[6] == 0 { [0; 3] } else { new };
                if !self.deaf {
                    self.ram[profile][at..at + 3].copy_from_slice(&new);
                }
                answer[0] = 0;
            }
            0x1F => {
                self.flash[profile] = self.ram[profile].clone();
                answer[0] = 0;
            }
            other => panic!("{other:02X} is never sent"),
        }
        if let Some(at) = self.astray.filter(|_| (0x14..0x17).contains(&sent[0])) {
            self.ram[profile][at] ^= 1;
        }
    }

    fn talk(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.sent.clear();
        let mut answer = None;
        let mut turns = 0;
        while let Some(next) = dialog.next() {
            turns += 1;
            assert!(turns < 600, "it never ends");
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(guard::allowed(Family::Via, &sent));
                self.sent.push(sent.clone());
                answer = (self.sent.len() <= self.mute_from).then(|| self.respond(&sent));
            }
            dialog.answer(&answer.take().unwrap_or_default());
        }
        assert!(!dialog.is_in_a_round());
        dialog.outcome()
    }

    fn read(&mut self) -> KeyReading {
        let outcome = self.talk(read(&MODEL, 0, self.ids).unwrap());
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    /// The commands after `A9` that changed something, in order.
    fn changes(&self) -> Vec<u8> {
        let hall = self.sent.iter().filter(|s| s[1] == 0xA9);
        hall.map(|s| s[2]).filter(|c| *c >= 0x14).collect()
    }

    fn depths(&mut self, backup: &mut KeyBackup, keys: &[u16], to: DepthChange) -> KeyOutcome {
        let keys: Vec<_> = keys.iter().map(|k| KeyPosition(*k)).collect();
        let dialog = change_depths(&MODEL, backup, &keys, to, later()).unwrap();
        self.talk(dialog)
    }

    fn job(&mut self, backup: &mut KeyBackup, key: u16, to: JobChange) -> KeyOutcome {
        let dialog = change_job(&MODEL, backup, KeyPosition(key), to, later()).unwrap();
        self.talk(dialog)
    }
}

fn stroke(usage: u8) -> KeyStroke {
    KeyStroke::new(0, usage).unwrap()
}

/// Every change at another time, far enough apart.
fn later() -> Timestamp {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NOW: AtomicI64 = AtomicI64::new(1_000_000);
    Timestamp::from_millis(NOW.fetch_add(2_000, Ordering::Relaxed))
}

fn depth(reading: &KeyReading, key: u16) -> KeyDepth {
    let mut depths = reading.depths.iter();
    *depths.find(|d| d.position == KeyPosition(key)).unwrap()
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

#[test]
fn it_tells_how_every_key_reacts_and_what_it_does() {
    let mut keyboard = Keyboard::new();
    keyboard.put(A, slot(2, 12, 3, 5, 0));
    // Its own depth, and the rest as all keys.
    keyboard.put(W, slot(0, 8, 0, 0, 0));
    keyboard.put(D, slot(1, 9, 1, 1, 3));
    let reading = keyboard.read();
    assert_eq!(reading.map.profile, 0);
    let a = depth(&reading, A);
    assert_eq!((a.press, a.rapid), (PressDepth(120), true));
    let moves = a.moves.unwrap();
    assert_eq!(moves.press.thousandths(), 300);
    assert_eq!(moves.release.thousandths(), 500);
    let w = depth(&reading, W);
    assert_eq!((w.press, w.rapid), (PressDepth(80), false));
    assert_eq!(w.moves.unwrap().press.thousandths(), 400);
    assert_eq!(depth(&reading, D).job, Some(KeyJob::Other));
    assert_eq!(depth(&reading, D - 1).press, PressDepth(200));
    let has = |k: u16| reading.depths.iter().any(|d| d.position == KeyPosition(k));
    assert!(!has(NONE) && reading.depths.len() == 84);
    // The other layers have no depths of their own.
    assert!(!has(96 + A) && reading.offers.len() == 84 * 4);
    let limits = reading.limits.unwrap();
    assert_eq!((limits.min, limits.max), (PressDepth(20), PressDepth(380)));
    assert!(reading.depths_not_tried && reading.rapid_not_tried && reading.jobs.not_tried);
    assert!(reading.jobs.last_wins && reading.jobs.stays && !reading.jobs.tap_hold);
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
}

#[test]
fn another_firmware_has_only_its_keys() {
    // Older versions do not speak the supported profile formats.
    for hall in [0, 1, 3] {
        let mut keyboard = Keyboard::new();
        keyboard.hall = hall;
        let reading = keyboard.read();
        assert!(reading.depths.is_empty() && reading.limits.is_none());
        assert_eq!(reading.offers.len(), 84 * 4, "{hall}");
        let asked = keyboard.sent.iter().filter(|s| s[1] == 0xA9);
        assert!(asked.clone().all(|s| s[2] == 1), "{hall}");
        let mut backup = back_up(&reading).unwrap();
        let to = DepthChange::To(PressDepth(100));
        let refused = change_depths(&MODEL, &mut backup, &[KeyPosition(A)], to, later());
        assert_eq!(refused.err(), Some(NotChanged::NoWayBack));
        // A key can still be changed.
        let new = KeyChange::Key(stroke(0x05));
        let dialog = change(&MODEL, 0, &mut backup, KeyPosition(A), new, later()).unwrap();
        confirmed(keyboard.talk(dialog));
        assert_eq!(keyboard.codes[usize::from(A)], 5);
    }
}

#[test]
fn version_five_reads_hundredths_without_enabling_per_key_changes() {
    // derived-upstream: OpenMouse-Project/keyboard-protocol 518e27c7,
    // src/keychron/index.ts decodeKeychronProfilesInfo and decodeKeychronKeySlot.
    // Global mode 1, 2.55 mm actuation, 0.49 mm press, 0.13 mm release.
    let mut keyboard = Keyboard::new();
    keyboard.hall = 5;
    let profile = &mut keyboard.ram[0];
    profile.fill(0);
    profile[..7].copy_from_slice(&[0xfd, 3, 49, 0x40, 3, 0, 0]);
    // D has its own mode 2 and 3.01 mm actuation.
    let at = 7 * (usize::from(D) + 1);
    profile[at..at + 7].copy_from_slice(&[0xb6, 4, 40, 0x80, 2, 0, 0]);
    let reading = keyboard.read();
    assert_eq!(reading.depths.len(), 84);
    let a = reading
        .depths
        .iter()
        .find(|d| d.position == KeyPosition(A))
        .unwrap();
    let d = reading
        .depths
        .iter()
        .find(|d| d.position == KeyPosition(D))
        .unwrap();
    assert_eq!(a.press, PressDepth(255));
    assert!(!a.rapid);
    assert_eq!(d.press, PressDepth(301));
    assert!(d.rapid);
    assert_eq!(d.moves.unwrap().release.thousandths(), 100);
    assert!(reading.limits.is_none());
    let mut backup = back_up(&reading).unwrap();
    let result = change_depths(
        &MODEL,
        &mut backup,
        &[KeyPosition(A)],
        DepthChange::To(PressDepth(80)),
        later(),
    );
    assert_eq!(result.err(), Some(NotChanged::NoWayBack));
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
}

/// derived-upstream: Keychron/MKF 09cef81f, `analog_matrix_type.h` and
/// `profile.c`. This is the Q1 HE 8K ANSI with an override and an opaque tail.
fn fifth() -> Keyboard {
    let mut keyboard = Keyboard::new();
    keyboard.hall = 5;
    keyboard.ids = (0x3434, 0x1010);
    let size = 7 * 97 + 20 * 21 + 20 * 3 + 32;
    let mut profile = vec![0; size];
    // Mode 1, 1700 raw (1.7 mm), 20 raw down and 30 raw up.
    profile[..7].copy_from_slice(&[0x91, 0x1a, 20, 0x80, 7, 0, 0]);
    let at = 7 * (usize::from(D) + 1);
    profile[at..at + 7].copy_from_slice(&[0xe2, 1, 40, 0x80, 2, 0, 0]);
    profile[size - 20] = b'n';
    keyboard.ram = [profile.clone(), profile.clone(), profile.clone()];
    keyboard.flash = [profile.clone(), profile.clone(), profile];
    keyboard.size = u16::try_from(size).unwrap();
    keyboard
}

fn whole(keyboard: &Keyboard) -> Vec<u16> {
    boards::find(keyboard.ids)
        .unwrap()
        .used
        .iter()
        .map(|place| u16::try_from(*place).unwrap())
        .collect()
}

#[test]
fn version_five_q1_variants_are_discovered_through_via() {
    // Keychron/MKF 09cef81f, apps/configs/raw_config.h.
    let raw = [
        0x06, 0x60, 0xff, 0x09, 0x61, 0xa1, 0x01, 0x75, 0x08, 0x95, 0x20, 0x09, 0x62, 0x81, 0x02,
        0x09, 0x63, 0x91, 0x02, 0xc0,
    ];
    let descriptor = crate::headsets::descriptor::parse(&raw).unwrap();
    for product in [0x1010, 0x1011, 0x1012, 0x1013, 0x1016] {
        let mut keyboard = fifth();
        keyboard.ids.1 = product;
        assert!(super::super::is_listed(keyboard.ids));
        assert!(super::super::tells_how_deep(keyboard.ids));
        let model = crate::input::recognise(keyboard.ids, &descriptor).unwrap();
        let result = keyboard.talk(read(model, 0, keyboard.ids).unwrap());
        let KeyOutcome::Read(reading) = result else {
            panic!("{result:?}");
        };
        assert!(reading.profile_depth().is_some(), "{product:04x}");
    }
}

#[test]
fn version_five_saves_and_restores_only_the_profile_default() {
    let mut keyboard = fifth();
    let old = keyboard.ram.clone();
    let reading = keyboard.read();
    let (before, limits) = reading.profile_depth().unwrap();
    assert_eq!(before, PressDepth(170));
    assert_eq!((limits.min, limits.max), (PressDepth(10), PressDepth(300)));
    let mut backup = back_up(&reading).unwrap();
    assert_eq!(backup.original_profile_depth(), Some(before));
    let to = DepthChange::To(PressDepth(120));
    let partial = change_depths(&MODEL, &mut backup, &[KeyPosition(A)], to, later());
    assert!(matches!(partial, Err(NotChanged::ReadOnly(_))));
    let all = whole(&keyboard);
    let changed = confirmed(keyboard.depths(&mut backup, &all, to));
    assert_eq!(changed.profile_depth().unwrap().0, PressDepth(120));
    assert_eq!(keyboard.changes(), [0x14, 0x1f]);
    // 1200 raw, low-endian: the board is asked once, with no key bitmap.
    let sent = keyboard
        .sent
        .iter()
        .find(|s| s.starts_with(&[0, 0xa9, 0x14]))
        .unwrap();
    assert_eq!(
        &sent[..12],
        &[0, 0xa9, 0x14, 0, 1, 0xb0, 4, 20, 0, 30, 0, 1]
    );
    assert!(sent[12..].iter().all(|byte| *byte == 0));
    assert_eq!(&keyboard.ram[0][2..], &old[0][2..]);
    assert_eq!(keyboard.ram[1..], old[1..]);
    assert_eq!(keyboard.flash, keyboard.ram);
    let back = confirmed(keyboard.depths(&mut backup, &all, DepthChange::Original));
    assert_eq!(back.profile_depth().unwrap().0, PressDepth(170));
    assert_eq!(keyboard.ram, old);
    assert_eq!(keyboard.flash, old);
}

#[test]
fn version_five_does_not_save_a_changed_profile_tail() {
    let mut keyboard = fifth();
    let old = keyboard.flash.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.astray = Some(700);
    let all = whole(&keyboard);
    let outcome = keyboard.depths(&mut backup, &all, DepthChange::To(PressDepth(120)));
    assert_eq!(outcome, KeyOutcome::NotConfirmed(ReadError::NotReported));
    assert_eq!(keyboard.changes(), [0x14]);
    assert_eq!(keyboard.flash, old);
}

#[test]
fn a_profile_of_another_length_is_not_taken_for_one_of_this_keyboard() {
    let mut keyboard = Keyboard::new();
    keyboard.size += 4;
    let outcome = keyboard.talk(read(&MODEL, 0, K2).unwrap());
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::ModelNotRecognised));
    assert!(keyboard.sent.iter().all(|s| s[2] != 0x12));
}

#[test]
fn several_keys_get_a_depth_and_nothing_else_changes() {
    let mut keyboard = Keyboard::new();
    keyboard.put(D, slot(2, 12, 3, 5, 5));
    let before = keyboard.ram.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let outcome = keyboard.depths(&mut backup, &[A, D], DepthChange::To(PressDepth(70)));
    let reading = confirmed(outcome);
    assert_eq!(depth(&reading, A).press, PressDepth(70));
    assert_eq!(depth(&reading, D).press, PressDepth(70));
    // Stored once, after everything was read again.
    assert_eq!(keyboard.changes(), [0x14, 0x14, 0x1F]);
    let stored = keyboard.sent.iter().rposition(|s| s[2] == 0x1F).unwrap();
    assert_eq!(stored, keyboard.sent.len() - 1);
    assert_eq!(keyboard.ram, keyboard.flash);
    // The first has numbers of its own now, the second keeps the rest of its own.
    let mut expected = before;
    for (key, new) in [(A, slot(1, 7, 4, 4, 0)), (D, slot(2, 7, 3, 5, 5))] {
        let at = 4 + usize::from(key) * 4;
        expected[0][at..at + 4].copy_from_slice(&new);
    }
    assert_eq!(keyboard.ram, expected);
    assert!(backup.is_cut_off());
    let changed = changed_depths(&backup, &reading).unwrap();
    assert_eq!(
        changed,
        [
            (KeyPosition(A), Some(PressDepth(200))),
            (KeyPosition(D), Some(PressDepth(120)))
        ]
    );
}

#[test]
fn rapid_trigger_and_its_distances_go_there_and_back() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.ram.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let reading = confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Rapid(true)));
    assert!(depth(&reading, A).rapid);
    assert_eq!(
        changed_rapid(&backup, &reading).unwrap(),
        [(KeyPosition(A), false)]
    );
    let new = RapidDistances {
        press: Some(PressDepth(10)),
        release: None,
    };
    let reading = confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Distances(new)));
    assert_eq!(keyboard.key(A), slot(2, 20, 1, 4, 0));
    assert_eq!(changed_moves(&backup, &reading).unwrap().len(), 1);
    // Back byte for byte: it has again what all keys have, not numbers of its own that are the same.
    let reading = confirmed(keyboard.depths(&mut backup, &[A], DepthChange::Original));
    assert_eq!(keyboard.ram, before);
    assert_eq!(keyboard.flash, before);
    assert_eq!(changed_rapid(&backup, &reading), Ok(Vec::new()));
}

#[test]
fn what_it_does_not_take_is_not_sent() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let mut ask = |keys: &[u16], to| {
        let keys: Vec<_> = keys.iter().map(|k| KeyPosition(*k)).collect();
        change_depths(&MODEL, &mut backup, &keys, to, later()).err()
    };
    let to = |d| DepthChange::To(PressDepth(d));
    assert_eq!(ask(&[A], to(10)), Some(NotChanged::Depth));
    assert_eq!(ask(&[A], to(390)), Some(NotChanged::Depth));
    assert!(matches!(ask(&[A], to(125)), Some(NotChanged::ReadOnly(_))));
    assert_eq!(ask(&[NONE], to(100)), Some(NotChanged::NoSuchKey));
    assert_eq!(ask(&[A, 96 + A], to(100)), Some(NotChanged::NoSuchKey));
    assert_eq!(ask(&[A, 300], to(100)), Some(NotChanged::NoSuchKey));
    assert_eq!(ask(&[], to(100)), Some(NotChanged::NoSuchKey));
    let distances = |d| DepthChange::Distances(RapidDistances::both(PressDepth(d)));
    assert!(matches!(
        ask(&[A], distances(15)),
        Some(NotChanged::ReadOnly(_))
    ));
    assert_eq!(ask(&[A], distances(210)), Some(NotChanged::Steps));
}

#[test]
fn a_key_that_acts_by_depth_stays_as_it_is() {
    let mut keyboard = Keyboard::new();
    keyboard.put(A, slot(1, 12, 3, 3, 3 | 2 << 4));
    let before = keyboard.ram.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    for to in [DepthChange::To(PressDepth(100)), DepthChange::Rapid(true)] {
        let outcome = keyboard.depths(&mut backup, &[D, A], to);
        assert!(matches!(
            outcome,
            KeyOutcome::Refused(NotChanged::ReadOnly(_))
        ));
    }
    for to in [
        JobChange::Off,
        JobChange::Use(KeyJob::Stays { repeats: false }),
    ] {
        let outcome = keyboard.job(&mut backup, A, to);
        assert!(matches!(
            outcome,
            KeyOutcome::Refused(NotChanged::ReadOnly(_))
        ));
    }
    assert_eq!(keyboard.ram, before);
}

#[test]
fn a_pair_is_made_and_taken_off() {
    let mut keyboard = Keyboard::new();
    // Somebody else's pair is in the first place.
    keyboard.ram[0][PAIRS_AT..PAIRS_AT + 3].copy_from_slice(&[0, 1 << 3, 1]);
    keyboard.flash = keyboard.ram.clone();
    let before = keyboard.ram.clone();
    let first = keyboard.read();
    assert_eq!(depth(&first, 0).job, Some(KeyJob::Other));
    let mut backup = back_up(&first).unwrap();
    let with = KeyPosition(D);
    let pair = JobChange::Use(KeyJob::LastWins { with });
    let reading = confirmed(keyboard.job(&mut backup, A, pair));
    assert_eq!(keyboard.changes(), [0x16, 0x1F]);
    // Row 3, columns 1 and 3, the last one pressed.
    assert_eq!(keyboard.pair(1), [3 | 1 << 3, 3 | 3 << 3, 3]);
    assert_eq!(depth(&reading, A).job, Some(KeyJob::LastWins { with }));
    let back = KeyJob::LastWins {
        with: KeyPosition(A),
    };
    assert_eq!(depth(&reading, D).job, Some(back));
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    // Neither of them gets another.
    for key in [A, D] {
        let outcome = keyboard.job(
            &mut backup,
            key,
            JobChange::Use(KeyJob::Stays { repeats: false }),
        );
        assert!(matches!(
            outcome,
            KeyOutcome::Refused(NotChanged::ReadOnly(_))
        ));
    }
    let outcome = keyboard.job(&mut backup, W, JobChange::Use(KeyJob::LastWins { with }));
    assert!(matches!(
        outcome,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    // From the other key, too.
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!((&keyboard.ram, &keyboard.flash), (&before, &before));
}

// derived-upstream: `Keychron/qmk_firmware` 57e682ca, `action_socd.h` L17-L26 and `action_socd.c` L46-L99: 2 the deeper one alone, 4 the first key,
// 5 the second, 6 none. With 1 both count once both are all the way down.
#[test]
fn every_way_of_a_pair_has_the_number_of_the_firmware() {
    let one_of = |with: u16, counts| KeyJob::OneOf {
        with: KeyPosition(with),
        counts,
    };
    let mut keyboard = Keyboard::new();
    let before = keyboard.ram.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    for (from, with, counts, kind) in [
        (A, D, Counts::This, 4),
        // The same two keys in another way, without taking it off first, and from the other key.
        (A, D, Counts::Other, 5),
        (D, A, Counts::Other, 4),
        (D, A, Counts::This, 5),
        (D, A, Counts::Deeper, 2),
        (A, D, Counts::Neither, 6),
    ] {
        let job = one_of(with, counts);
        let reading = confirmed(keyboard.job(&mut backup, from, JobChange::Use(job)));
        assert_eq!(keyboard.changes(), [0x16, 0x1F], "{counts:?}");
        assert_eq!(keyboard.pair(0), [3 | 1 << 3, 3 | 3 << 3, kind]);
        assert_eq!(depth(&reading, from).job, Some(job));
        let turned = one_of(from, counts.turned());
        assert_eq!(depth(&reading, with).job, Some(turned));
        assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    }
    let last = KeyJob::LastWins {
        with: KeyPosition(D),
    };
    confirmed(keyboard.job(&mut backup, A, JobChange::Use(last)));
    assert_eq!(keyboard.pair(0)[2], 3);
    // Not with a third key.
    let third = JobChange::Use(one_of(W, Counts::This));
    let outcome = keyboard.job(&mut backup, A, third);
    assert!(matches!(
        outcome,
        KeyOutcome::Refused(NotChanged::ReadOnly(_))
    ));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!((&keyboard.ram, &keyboard.flash), (&before, &before));
}

#[test]
fn the_other_kind_of_the_deeper_one_is_only_shown_and_stays() {
    let mut keyboard = Keyboard::new();
    keyboard.ram[0][PAIRS_AT..PAIRS_AT + 3].copy_from_slice(&[3 | 1 << 3, 3 | 3 << 3, 1]);
    keyboard.flash = keyboard.ram.clone();
    let before = keyboard.ram.clone();
    let reading = keyboard.read();
    for key in [A, D] {
        assert_eq!(depth(&reading, key).job, Some(KeyJob::Other));
    }
    let mut backup = back_up(&reading).unwrap();
    let counts = Counts::Deeper;
    let with = KeyPosition(D);
    for change in [
        JobChange::Off,
        JobChange::Use(KeyJob::OneOf { with, counts }),
    ] {
        let outcome = keyboard.job(&mut backup, A, change);
        assert!(matches!(
            outcome,
            KeyOutcome::Refused(NotChanged::ReadOnly(_))
        ));
    }
    assert_eq!(keyboard.ram, before);
}

// Older versions called every pair but one "by depth" in the part of the copy beside the bytes of the profile.
#[test]
fn a_copy_of_an_older_version_still_counts() {
    let mut keyboard = Keyboard::new();
    keyboard.ram[0][PAIRS_AT..PAIRS_AT + 3].copy_from_slice(&[3 | 1 << 3, 3 | 3 << 3, 5]);
    keyboard.flash = keyboard.ram.clone();
    let before = keyboard.ram.clone();
    let new = back_up(&keyboard.read()).unwrap();
    let mut file = serde_json::to_value(&new).unwrap();
    for place in [A, D] {
        let depths = file["depths"].as_array_mut().unwrap();
        let one = depths.iter_mut().find(|d| d["position"] == place).unwrap();
        assert!(one["mode"] != 2 && one["job"]["partner"] != 255);
        one["mode"] = 2.into();
        one["job"]["partner"] = 255.into();
    }
    let mut backup: KeyBackup = serde_json::from_value(file.clone()).unwrap();
    assert_eq!(backup, new);
    confirmed(keyboard.job(&mut backup, A, JobChange::Off));
    let dialog = restore(&MODEL, 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.ram, before);
    // The depth is not in doubt: another one than the bytes say is no copy.
    file["depths"][usize::from(A)]["count"] = 99.into();
    assert!(serde_json::from_value::<KeyBackup>(file).is_err());
}

#[test]
fn a_press_that_stays_is_set_and_taken_off() {
    let mut keyboard = Keyboard::new();
    keyboard.put(A, slot(2, 12, 3, 5, 0));
    let before = keyboard.ram.clone();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    let reading = confirmed(keyboard.job(&mut backup, A, stays));
    assert_eq!(keyboard.key(A), slot(2, 12, 3, 5, 5));
    assert_eq!(
        depth(&reading, A).job,
        Some(KeyJob::Stays { repeats: false })
    );
    confirmed(keyboard.job(&mut backup, A, JobChange::Off));
    assert_eq!(keyboard.ram, before);
    let refused = |to, backup: &mut KeyBackup| {
        change_job(&MODEL, backup, KeyPosition(A), JobChange::Use(to), later()).err()
    };
    let not = Some(NotChanged::NotPossible);
    assert_eq!(refused(KeyJob::Stays { repeats: true }, &mut backup), not);
    let tap = stroke(4);
    assert_eq!(
        refused(KeyJob::TapHold { tap, within: 200 }, &mut backup),
        not
    );
    let with = KeyPosition(A);
    assert!(refused(KeyJob::LastWins { with }, &mut backup).is_some());
}

#[test]
fn a_change_that_does_not_arrive_or_reaches_another_key_is_not_stored() {
    let to = DepthChange::To(PressDepth(70));
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let outcome = keyboard.depths(&mut backup, &[A], to);
    assert!(matches!(outcome, KeyOutcome::Differs(_, places) if places == [KeyPosition(A)]));
    assert_eq!(keyboard.changes(), [0x14]);
    keyboard.deaf = false;
    keyboard.astray = Some(4 + usize::from(W) * 4 + 1);
    let before = keyboard.flash.clone();
    let outcome = keyboard.depths(&mut backup, &[A], to);
    assert!(matches!(outcome, KeyOutcome::Differs(_, places) if places == [KeyPosition(W)]));
    assert_eq!(keyboard.changes(), [0x14]);
    assert_eq!(keyboard.flash, before);
}

#[test]
fn a_keyboard_that_falls_silent_is_not_believed() {
    let to = DepthChange::To(PressDepth(70));
    let mut whole = Keyboard::new();
    let backup = back_up(&whole.read()).unwrap();
    let asked = whole.sent.len();
    confirmed(whole.depths(&mut backup.clone(), &[A], to));
    let all = whole.sent.len();
    for mute_from in 2..all {
        let mut keyboard = Keyboard::new();
        keyboard.mute_from = mute_from;
        let outcome = keyboard.depths(&mut backup.clone(), &[A], to);
        let written = !keyboard.changes().is_empty();
        match &outcome {
            KeyOutcome::NotRead(_) => assert!(!written, "{mute_from}"),
            KeyOutcome::NotConfirmed(_) => assert!(written, "{mute_from}"),
            // Its version of the magnetic keys was not told, so nothing can be changed.
            KeyOutcome::Refused(why) => {
                assert!(!written && *why == NotChanged::Model, "{mute_from}: {why}");
            }
            KeyOutcome::Read(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::NotStored(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..) => panic!("{mute_from}: {outcome:?}"),
        }
        let sets: Vec<u8> = keyboard
            .changes()
            .into_iter()
            .filter(|c| *c == 0x14)
            .collect();
        assert!(sets.len() <= 1, "it is never sent twice");
    }
    assert!(all > asked);
}

#[test]
fn what_was_cut_off_is_stored_by_the_next_change() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    // The power stayed on, and the app was closed before the end.
    let at = 4 + usize::from(A) * 4;
    keyboard.ram[0][at..at + 4].copy_from_slice(&slot(1, 7, 4, 4, 0));
    let to = DepthChange::To(PressDepth(70));
    let place = [KeyPosition(A)];
    drop(change_depths(&MODEL, &mut backup, &place, to, later()).unwrap());
    // The copy says so, and nothing is left to set.
    let outcome = keyboard.depths(&mut backup, &[A], to);
    confirmed(outcome);
    assert_eq!(keyboard.changes(), [0x1F]);
    assert_eq!(keyboard.ram, keyboard.flash);
}

#[test]
fn everything_goes_back_byte_for_byte() {
    let mut keyboard = Keyboard::new();
    keyboard.put(W, slot(2, 33, 2, 0, 5));
    let before = (keyboard.codes.clone(), keyboard.ram.clone());
    let mut backup = back_up(&keyboard.read()).unwrap();
    confirmed(keyboard.depths(&mut backup, &[A, W], DepthChange::To(PressDepth(70))));
    let with = KeyPosition(D);
    confirmed(keyboard.job(&mut backup, A, JobChange::Use(KeyJob::LastWins { with })));
    confirmed(keyboard.job(&mut backup, W, JobChange::Off));
    let new = KeyChange::Key(stroke(0x1E));
    let dialog = change(&MODEL, 0, &mut backup, KeyPosition(A), new, later()).unwrap();
    let reading = confirmed(keyboard.talk(dialog));
    assert_eq!(depth(&reading, A).press, PressDepth(70));
    // What all keys have was changed in the maker's app meanwhile.
    keyboard.ram[0][..4].copy_from_slice(&slot(2, 11, 2, 2, 0));
    // It can be stored and read in again.
    let file = serde_json::to_string(&backup).unwrap();
    let mut backup: KeyBackup = serde_json::from_str(&file).unwrap();
    let dialog = restore(&MODEL, 0, &mut backup, later()).unwrap();
    let reading = confirmed(keyboard.talk(dialog));
    assert_eq!((&keyboard.codes, &keyboard.ram), (&before.0, &before.1));
    assert_eq!(keyboard.ram, keyboard.flash);
    assert_eq!(changed(&backup, &reading), Ok(Vec::new()));
    assert_eq!(changed_depths(&backup, &reading), Ok(Vec::new()));
    // Nothing is written when nothing differs.
    let mut again = backup.clone();
    again.round_ended();
    let file = serde_json::to_string(&again).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&file).unwrap(), again);
}

#[test]
fn another_profile_is_not_changed_by_mistake() {
    let mut keyboard = Keyboard::new();
    let first = keyboard.read();
    let mut backup = back_up(&first).unwrap();
    let new = KeyChange::Key(stroke(0x1E));
    let dialog = change(&MODEL, 0, &mut backup, KeyPosition(A), new, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    keyboard.current = 1;
    let before = keyboard.ram.clone();
    let outcome = keyboard.depths(&mut backup, &[A], DepthChange::To(PressDepth(70)));
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    let dialog = restore(&MODEL, 0, &mut backup, later()).unwrap();
    assert_eq!(
        keyboard.talk(dialog),
        KeyOutcome::Refused(NotChanged::OtherProfile)
    );
    assert_eq!(keyboard.ram, before);
    assert!(keyboard.sent.iter().all(|s| s[1] != 5));
    // Its own copy knows what the keys did before the first change.
    let second = keyboard.read();
    assert_eq!(second.map.profile, 1);
    let mut other = back_up(&second).unwrap();
    assert!(other.takes_keys_of(&backup) && !backup.takes_keys_of(&backup.clone()));
    assert_eq!(changed(&other, &second).unwrap().len(), 1);
    confirmed(keyboard.depths(&mut other, &[A], DepthChange::To(PressDepth(70))));
    assert_eq!(
        (&keyboard.ram[0], &keyboard.ram[2]),
        (&before[0], &before[2])
    );
    let dialog = restore(&MODEL, 0, &mut other, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.ram, before);
    assert_eq!(keyboard.codes, Keyboard::new().codes);
}

#[test]
fn a_copy_from_before_the_firmware_told_how_keys_react_is_completed() {
    let mut keyboard = Keyboard::new();
    keyboard.hall = 0;
    let mut old = back_up(&keyboard.read()).unwrap();
    keyboard.hall = 4;
    let reading = keyboard.read();
    assert!(old.lacks(&reading));
    let told = back_up(&reading).unwrap();
    // Another copy tells how the keys reacted: whether they were changed since is not known.
    assert!(!old.clone().complete(&reading, &[&told]));
    assert!(old.complete(&reading, &[]));
    assert!(!old.lacks(&reading));
    assert_eq!(old, told);
}

#[test]
fn a_copy_that_does_not_fit_together_is_refused() {
    let mut keyboard = Keyboard::new();
    let backup = back_up(&keyboard.read()).unwrap();
    let file = serde_json::to_value(&backup).unwrap();
    for (what, change) in [("profile_bytes", 9), ("depths", 0)] {
        let mut wrong = file.clone();
        let list = wrong[what].as_array_mut().unwrap();
        list.remove(change);
        assert!(
            serde_json::from_value::<KeyBackup>(wrong).is_err(),
            "{what}"
        );
    }
    let mut wrong = file;
    wrong["profile"] = 1.into();
    assert!(serde_json::from_value::<KeyBackup>(wrong).is_err());
}

fn allowed(bytes: &[u8]) -> bool {
    let mut report = vec![0, 0xA9];
    report.extend(bytes);
    report.resize(MESSAGE + 1, 0);
    guard::allowed(Family::Via, &report)
}

#[test]
fn only_these_messages_may_be_sent() {
    // The reset of a key and of a profile, another profile, its name, the stick, how deep a key is now, calibration, the kind of switches.
    let ours = [0x01, 0x10, 0x12, 0x14, 0x15, 0x16, 0x1F];
    for command in (0..=u8::MAX).filter(|c| !ours.contains(c)) {
        for first in 0..=u8::MAX {
            assert!(!allowed(&[command, first]) && !allowed(&[command, 0, first, 1, 1, 1]));
        }
    }
    let set = |fields: [u8; 5], bits: &[(usize, u8)]| {
        let mut message = vec![0x14, 0];
        message.extend(fields);
        message.resize(31, 0);
        for (at, bit) in bits {
            message[7 + at] = *bit;
        }
        allowed(&message)
    };
    assert!(set([1, 20, 4, 4, 0], &[(9, 2)]) && set([0, 0, 0, 0, 0], &[(23, 0x80)]));
    assert!(set([2, 20, 4, 0, 1], &[]));
    // No key, two keys, all keys and one; a mode, a depth and a distance it does not have; all keys without a depth.
    assert!(!set([1, 20, 4, 4, 0], &[]) && !set([1, 20, 4, 4, 0], &[(9, 3)]));
    assert!(!set([1, 20, 4, 4, 0], &[(9, 2), (12, 1)]) && !set([1, 20, 4, 4, 1], &[(9, 2)]));
    for wrong in [
        [3, 20, 4, 4, 0],
        [1, 40, 4, 4, 0],
        [1, 64, 4, 4, 0],
        [1, 20, 40, 4, 0],
        [1, 20, 4, 40, 0],
        [1, 20, 4, 4, 2],
    ] {
        assert!(!set(wrong, &[(9, 2)]), "{wrong:?}");
    }
    assert!(!set([0, 20, 4, 4, 1], &[]) && !set([1, 0, 4, 4, 1], &[]));
    // Several actions by depth, and the stick.
    assert!(allowed(&[0x15, 0, 0, 3, 1]) && allowed(&[0x15, 2, 3, 3, 1]));
    assert!(!allowed(&[0x15, 0, 1, 3, 1]) && !allowed(&[0x15, 0, 2, 3, 1]));
    assert!(!allowed(&[0x15, 0, 3, 8, 1]) && !allowed(&[0x15, 0, 3, 3, 24]));
    // A pair with itself, of a kind nobody knows, and none that has keys.
    assert!(allowed(&[0x16, 0, 3, 1, 3, 3, 4, 3]) && allowed(&[0x16, 0, 0, 0, 0, 0, 4, 0]));
    assert!(!allowed(&[0x16, 0, 3, 1, 3, 1, 4, 3]) && !allowed(&[0x16, 0, 3, 1, 3, 3, 4, 7]));
    assert!(!allowed(&[0x16, 0, 3, 1, 3, 3, 4, 0]));
    assert!(allowed(&[0x1F, 2]) && !allowed(&[0x1F, 8]) && !allowed(&[0x1F, 0, 1]));
    assert!(allowed(&[0x12, 0, 26, 0, 26]) && !allowed(&[0x12, 0, 26, 0, 27]));
}

proptest! {
    #[test]
    fn whatever_it_says_nothing_breaks(answers in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..40), 0..40)) {
        let mut dialog = read(&MODEL, 0, K2).unwrap();
        for answer in answers {
            if dialog.next().is_none() {
                break;
            }
            dialog.answer(&answer);
        }
        let _ = dialog.outcome();
    }

    #[test]
    fn a_profile_of_any_bytes_is_read_or_refused(bytes in prop::collection::vec(any::<u8>(), SIZE)) {
        let mut keyboard = Keyboard::new();
        keyboard.ram[0] = bytes;
        let outcome = keyboard.talk(read(&MODEL, 0, K2).unwrap());
        if let KeyOutcome::Read(reading) = outcome {
            prop_assert!(back_up(&reading).is_some());
        }
    }
}

// The other list has the keyboards of the VIA project. None of Keychron or Lemokey in it is built with magnetic keys, on any branch of the maker's
// firmware (`Keychron/qmk_firmware`: the folders with `common/analog_matrix/analog_matrix.mk`).
#[test]
fn every_magnetic_keyboard_is_known_to_tell_how_deep_its_keys_are() {
    let ids = |list: &str| -> Vec<(u16, u16)> {
        let lines = list.lines().filter(|l| !l.starts_with('#'));
        let number = |text| u16::from_str_radix(text, 16).unwrap();
        lines.map(|l| (number(&l[..4]), number(&l[5..9]))).collect()
    };
    let magnetic = ids(include_str!("../keychron.txt"));
    assert_eq!(magnetic.len(), 175);
    for ids in magnetic {
        assert!(crate::input::via::tells_how_deep(ids), "{ids:04X?}");
    }
    for ids in ids(include_str!("../boards.txt")) {
        assert!(!crate::input::via::tells_how_deep(ids), "{ids:04X?}");
    }
}
