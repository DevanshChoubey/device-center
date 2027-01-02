//! An MCHOSE magnetic keyboard through the whole service, with the real conversations. Its first answers are those of
//! `dc-protocol`, `input/mchose_he/tests.rs`; its tables are made up after the same source.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::VecDeque;

use dc_core::Timestamp;
use dc_core::input_keys::{Counts, KeyAction, KeyStroke};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

/// An Ace 68 Air III.
const IDS: (u16, u16) = (0x41E4, 0x2132);
const INFO: &[u8] = b"\x16\x01Nov  8 2025,16:25:57GL8KH-PRO";
const CONFIG: [u8; 40] = [
    0x50, 0x04, 0xAA, 0xBB, 0x01, 0x01, 0x00, 0x06, 0x02, 0x64, 0x02, 0x00, 0x01, 0x00, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x01, 0x50, 0x02, 0x00, 0x01, 0x66, 0xE2, 0xFF,
    0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10,
];
const RECORD: [u8; 8] = [0xA0, 0x01, 0x1E, 0x00, 0x09, 0x1E, 0x0C, 0x1E];
const FN: u8 = 127;
const A: u8 = 0x04;
const S: u8 = 0x16;

/// The places of the keys of a made-up layout, with what each types.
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

struct State {
    profiles: Vec<u8>,
    config: Vec<u8>,
    table: Vec<u8>,
    /// The keymap of the layer of each of the four profiles.
    maps: Vec<Vec<u8>>,
    factory: Vec<u8>,
    modtap: Vec<u8>,
    toggle: Vec<u8>,
    /// Its switch is on Mac: the third layer of the profile is in use, which has keys of its own.
    mac: bool,
    mac_map: Vec<u8>,
    /// How many more changes it takes; it answers none after them.
    changes_left: usize,
    /// The numbers of the changes it got.
    written: Vec<u8>,
    waiting: VecDeque<Vec<u8>>,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn new() -> Self {
        let mut factory = vec![0; 512];
        for entry in factory.chunks_mut(3) {
            entry[0] = 0x10;
        }
        for (place, usage) in printed() {
            factory[usize::from(place) * 3 + 2] = usage;
        }
        factory[usize::from(FN) * 3..][..3].copy_from_slice(&[0xF0, 0xFF, 1]);
        let mut config = CONFIG.to_vec();
        config.resize(64, 0x10);
        // Three profiles, the second in use.
        let mut profiles = vec![1, 3, 0, 1, 2, 3, 0xAA, 0xBB];
        profiles.resize(56, 0xA2);
        Self(Arc::new(Mutex::new(State {
            profiles,
            config,
            table: RECORD.repeat(4 * 128),
            maps: vec![factory.clone(); 4],
            changes_left: usize::MAX,
            mac: false,
            mac_map: factory.clone(),
            factory,
            modtap: vec![0; 4 * 256],
            toggle: vec![0; 4 * 128],
            written: Vec::new(),
            waiting: VecDeque::new(),
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn profile(&self) -> usize {
        usize::from(self.profiles[2 + usize::from(self.profiles[0])])
    }

    fn layer(&self) -> u8 {
        u8::try_from(self.profile() * 4).unwrap() + if self.mac { 2 } else { 0 }
    }

    fn respond(&mut self, sent: &[u8]) {
        let (command, count) = (sent[2], usize::from(sent[5]));
        let at = usize::from(u16::from_le_bytes([sent[6], sent[7]]));
        let part = |all: &[u8], start: usize| all[at - start..at - start + count].to_vec();
        let write = |all: &mut Vec<u8>, from: usize| {
            all[from..from + count].copy_from_slice(&sent[9..9 + count]);
            sent[9..9 + count].to_vec()
        };
        if [0x09, 0x0E, 0xA1, 0xA5, 0xA7].contains(&command) {
            let Some(left) = self.changes_left.checked_sub(1) else {
                return;
            };
            self.changes_left = left;
        }
        let profile = self.profile();
        let data = match command {
            0x03 => INFO.to_vec(),
            0x04 => part(&self.profiles, 0),
            // Of another profile, as of this one but its layer.
            0x05 => {
                let mut config = self.config.clone();
                if at / 64 != profile {
                    config[1] = u8::try_from(at / 64 * 4).unwrap();
                }
                config[..count].to_vec()
            }
            0x07 => part(&self.factory, 0),
            0x08 | 0x09 => {
                // The layer that is asked for, whichever is in use.
                let start = at / 512 * 512;
                let mac = (at / 512) % 4 == 2;
                let map = if mac {
                    &mut self.mac_map
                } else {
                    &mut self.maps[profile]
                };
                if command == 0x08 {
                    part(map, start)
                } else {
                    write(map, at - start)
                }
            }
            0x0E => {
                let data = write(&mut self.profiles, at);
                self.config[1] = self.layer();
                data
            }
            0xA0 => part(&self.table, 0),
            0xA1 => write(&mut self.table, at),
            0xA4 => part(&self.modtap, 0),
            0xA5 => write(&mut self.modtap, at),
            0xA6 => part(&self.toggle, 0),
            0xA7 => write(&mut self.toggle, at),
            other => panic!("{other:02X}"),
        };
        if [0x09, 0x0E, 0xA1, 0xA5, 0xA7].contains(&command) {
            self.written.push(command);
        }
        let mut answer = sent[..9].to_vec();
        (answer[1], answer[5]) = (0xAA, u8::try_from(data.len()).unwrap());
        answer.extend(data);
        answer[4] = answer[5..].iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
        answer.resize(65, 0);
        self.waiting.push_back(answer);
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(IDS.0, IDS.1).unwrap(),
            ids: IDS,
            name: None,
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn may_open(&self, _: &Interface) -> Result<(), HidError> {
        Ok(())
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        // The first layer of the profile in use.
        self.with(|k| {
            k.waiting.clear();
            k.config[1] = k.layer();
        });
        Ok(Box::new(Link(self.clone())))
    }
}

struct Link(Keyboard);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.0.with(|k| k.waiting.pop_front().unwrap_or_default()))
    }
}

struct Rig {
    keyboard: Keyboard,
    service: InputDevices,
    clock: Clock,
    id: DeviceId,
    dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        talk::QUICK.set(true);
        let keyboard = Keyboard::new();
        let dir = tempfile::tempdir().unwrap();
        let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
        let bus = Box::new(keyboard.clone());
        let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
        service.keep_backups_in(dir.path());
        service.listed().wait().unwrap();
        let id = service.snapshots()[0].peripheral.id;
        service.read_keys(id).wait().unwrap();
        Self {
            keyboard,
            service,
            clock,
            id,
            dir,
        }
    }

    /// The program started again, with what it had on the disk.
    fn restart(&mut self) {
        let bus = Box::new(self.keyboard.clone());
        let clock = self.clock.clone();
        self.service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
        self.service.keep_backups_in(self.dir.path());
        self.service.listed().wait().unwrap();
        self.service.read_keys(self.id).wait().unwrap();
    }

    fn copy_file(&self) -> std::path::PathBuf {
        let folder = self.dir.path().join("key-backups");
        folder.join(format!("{}-1.json", self.id))
    }

    fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }

    fn does(&self, usage: u8) -> KeyAction {
        let position = KeyPosition(place(usage).into());
        self.keys().map.value().unwrap().action(position).unwrap()
    }

    fn written(&self) -> Vec<u8> {
        self.keyboard.with(|k| std::mem::take(&mut k.written))
    }
}

fn types(usage: u8) -> KeyStroke {
    KeyStroke::new(0, usage).unwrap()
}

#[test]
fn a_key_is_changed_read_back_and_put_back() {
    let r = Rig::new();
    let a = KeyPosition(place(A).into());
    let was = r.does(A);
    let factory = r.keyboard.with(|k| k.maps[1].clone());
    let change = KeyChange::Key(types(S));
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.set_key(r.id, a, change).wait(), done);
    assert_eq!(r.does(A), KeyAction::Key(types(S)));
    assert_eq!(r.written(), [0x09]);
    assert_eq!(r.keys().changed.len(), 1);
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), done);
    assert_eq!(r.does(A), was);
    assert_eq!(r.keyboard.with(|k| k.maps[1].clone()), factory);
}

#[test]
fn a_second_job_is_given_and_taken_off_again() {
    let r = Rig::new();
    let a = KeyPosition(place(A).into());
    let job = KeyJob::TapHold {
        tap: types(S),
        within: 200,
    };
    let done = Ok(WriteOutcome::Confirmed);
    let (slots, map) = r.keyboard.with(|k| (k.modtap.clone(), k.maps[1].clone()));
    assert_eq!(r.service.set_job(r.id, a, JobChange::Use(job)).wait(), done);
    // The slot is filled before the key names it.
    assert_eq!(r.written(), [0xA5, 0x09]);
    assert!(r.keys().changed_jobs.iter().any(|(p, _)| *p == a));
    r.clock.advance(2_000);
    assert_eq!(r.service.set_job(r.id, a, JobChange::Off).wait(), done);
    assert_eq!(r.written(), [0x09, 0xA5]);
    assert_eq!(
        r.keyboard.with(|k| (k.modtap.clone(), k.maps[1].clone())),
        (slots, map)
    );
}

#[test]
fn another_profile_is_put_in_use_and_its_keys_are_shown() {
    let r = Rig::new();
    let profiles = r.keys().more.profiles.unwrap();
    assert_eq!((profiles.in_use, profiles.count), (1, 3));
    assert_eq!(r.keys().map.value().unwrap().profile, 1);
    r.keyboard
        .with(|k| k.maps[2][usize::from(place(A)) * 3 + 2] = S);
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.use_key_profile(r.id, 2).wait(), done);
    assert_eq!(r.written(), [0x0E]);
    assert_eq!(r.keys().more.profiles.unwrap().in_use, 2);
    assert_eq!(r.keys().map.value().unwrap().profile, 2);
    assert_eq!(r.does(A), KeyAction::Key(types(S)));
    // Nothing of it was changed here, so there is nothing of it to put back.
    assert_eq!(r.keys().changed, []);
    assert!(r.service.use_key_profile(r.id, 3).wait().is_err());
    assert_eq!(r.written(), [0_u8; 0]);
}

#[test]
fn each_layer_has_its_own_copy_and_what_the_profile_has_goes_back_from_both() {
    let r = Rig::new();
    let a = KeyPosition(place(A).into());
    let done = Ok(WriteOutcome::Confirmed);
    let table = r.keyboard.with(|k| k.table.clone());
    let to = DepthChange::To(PressDepth(200));
    assert_eq!(r.service.set_depth(r.id, a, to).wait(), done);
    r.clock.advance(2_000);
    let change = KeyChange::Key(types(S));
    assert_eq!(r.service.set_key(r.id, a, change).wait(), done);
    let windows = r.keyboard.with(|k| k.maps[1].clone());
    let mac = r.keyboard.with(|k| {
        k.mac = true;
        k.mac_map[usize::from(FN) * 3..][..3].copy_from_slice(&[0xF0, 0xFF, 3]);
        k.mac_map.clone()
    });
    r.service.read_keys(r.id).wait().unwrap();
    r.written();
    // No key of Windows counts as a changed one here. The depth is changed, and goes back.
    assert_eq!(r.keys().changed, []);
    assert!(r.keys().has_backup);
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), done);
    assert_eq!(r.written(), [0xA1]);
    r.keyboard.with(|k| {
        assert_eq!(k.mac_map, mac);
        assert_eq!(k.maps[1], windows);
        assert_eq!(k.table, table);
    });
}

#[test]
fn half_a_pair_is_undone_by_taking_it_off_by_original_and_by_put_back() {
    let (a, with) = (KeyPosition(place(A).into()), KeyPosition(place(S).into()));
    let pair = JobChange::Use(KeyJob::LastWins { with });
    for way in 0..3 {
        let r = Rig::new();
        let map = r.keyboard.with(|k| k.maps[1].clone());
        // The two slots and one of the two pieces of the keymap arrive.
        let slots = 1;
        r.keyboard.with(|k| k.changes_left = slots + 1);
        let end = r.service.set_job(r.id, a, pair).wait();
        assert_ne!(end, Ok(WriteOutcome::Confirmed));
        r.keyboard.with(|k| k.changes_left = usize::MAX);
        assert_ne!(
            r.keyboard.with(|k| k.maps[1].clone()),
            map,
            "one key has it"
        );
        r.clock.advance(2_000);
        r.service.read_keys(r.id).wait().unwrap();
        let half = [a, with]
            .into_iter()
            .find(|p| r.keys().changed_jobs.iter().any(|(at, _)| at == p))
            .unwrap();
        let end = match way {
            0 => r.service.set_job(r.id, half, JobChange::Off).wait(),
            1 => r.service.set_key(r.id, half, KeyChange::Original).wait(),
            _ => r.service.restore_keys(r.id).wait(),
        };
        assert_eq!(end, Ok(WriteOutcome::Confirmed), "way {way}");
        assert_eq!(r.keyboard.with(|k| k.maps[1].clone()), map, "way {way}");
    }
}

#[test]
fn putting_another_profile_in_use_finishes_nothing_of_a_change_that_was_cut_off() {
    let r = Rig::new();
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.use_key_profile(r.id, 2).wait(), done);
    // A change of a depth in the third profile that no answer comes to.
    r.keyboard.with(|k| k.changes_left = 0);
    r.clock.advance(2_000);
    let a = KeyPosition(place(A).into());
    let to = DepthChange::To(PressDepth(200));
    assert_ne!(r.service.set_depth(r.id, a, to).wait(), done);
    r.keyboard.with(|k| k.changes_left = usize::MAX);
    r.service.read_keys(r.id).wait().unwrap();
    assert!(r.keys().cut_off);
    assert_eq!(r.service.use_key_profile(r.id, 1).wait(), done);
    assert_eq!(r.service.use_key_profile(r.id, 2).wait(), done);
    assert!(
        r.keys().cut_off,
        "it was put in use, and nothing was finished"
    );
}

#[test]
fn a_change_that_was_not_confirmed_names_the_key_until_it_is_put_right() {
    let mut r = Rig::new();
    let a = KeyPosition(place(A).into());
    let pair = JobChange::Use(KeyJob::LastWins {
        with: KeyPosition(place(S).into()),
    });
    r.keyboard.with(|k| k.changes_left = 2);
    assert_ne!(
        r.service.set_job(r.id, a, pair).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    r.keyboard.with(|k| k.changes_left = usize::MAX);
    r.restart();
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    // Both keys of the pair: for several, all are put back.
    assert!(
        said.contains("A and S") && said.contains("\u{201c}Put all back\u{201d}"),
        "{said}"
    );
    r.clock.advance(2_000);
    let done = r.service.set_key(r.id, a, KeyChange::Original).wait();
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.service.snapshots()[0].may_be_wrong(), None);
    assert!(r.service.set_job(r.id, a, JobChange::Off).wait().is_err());
}

#[test]
fn a_copy_that_no_key_can_be_changed_against_can_be_made_again_and_the_old_file_stays() {
    let mut r = Rig::new();
    let a = KeyPosition(place(A).into());
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.set_key(r.id, a, KeyChange::Off).wait(), done);
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), done);
    // The copy of before, which says no layer, and beside it one of another port with the layer.
    let file = r.copy_file();
    let folder = file.parent().unwrap().to_owned();
    std::fs::copy(&file, folder.join(format!("{}-1.json", "ab".repeat(16)))).unwrap();
    let mut old: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    old["profile_bytes"].as_array_mut().unwrap().pop();
    let old = serde_json::to_vec(&old).unwrap();
    std::fs::write(&file, &old).unwrap();
    // Another program changed a key since.
    r.keyboard
        .with(|k| k.maps[1][usize::from(place(A)) * 3 + 2] = S);
    r.restart();
    assert!(r.keys().more.no_keys_in_copy);
    r.clock.advance(2_000);
    assert!(r.service.set_key(r.id, a, KeyChange::Off).wait().is_err());
    r.service
        .choose_key_copy(r.id, KeyCopyChoice::New)
        .wait()
        .unwrap();
    assert!(!r.keys().more.no_keys_in_copy);
    // It is there under another name, with the bytes it had.
    let aside = folder.join(format!("{}-1.json.before-1", r.id));
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(aside).unwrap()).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&old).unwrap();
    assert_eq!(kept["profile_bytes"], old["profile_bytes"]);
    assert_eq!(r.service.set_key(r.id, a, KeyChange::Off).wait(), done);
}

/// A pair of A and C: the entry of C, at place 74, is cut in two by the pieces of the keymap.
fn cut_pair_taken_off(r: &Rig) -> (KeyPosition, KeyPosition) {
    const C: u8 = 0x06;
    assert_eq!(place(C), 74);
    let (a, c) = (KeyPosition(place(A).into()), KeyPosition(place(C).into()));
    let pair = JobChange::Use(KeyJob::LastWins { with: c });
    assert_eq!(
        r.service.set_job(r.id, a, pair).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    r.clock.advance(2_000);
    r.keyboard.with(|k| k.changes_left = 2);
    let end = r.service.set_job(r.id, a, JobChange::Off).wait();
    assert_ne!(end, Ok(WriteOutcome::Confirmed));
    r.keyboard.with(|k| k.changes_left = usize::MAX);
    (a, c)
}

#[test]
fn every_key_of_a_change_that_was_not_confirmed_is_named_until_it_is_read_back_whole() {
    let mut r = Rig::new();
    let (a, c) = cut_pair_taken_off(&r);
    // Said at once, before any further reading.
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    assert!(said.contains("A and C") || said.contains("A, C"), "{said}");
    assert!(said.contains("\u{201c}Put all back\u{201d}"), "{said}");
    r.restart();
    r.clock.advance(2_000);
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.service.set_key(r.id, a, KeyChange::Original).wait(), done);
    // C types nothing and is still named.
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    assert!(
        said.contains("of C ") && said.contains("\u{201c}Original\u{201d}"),
        "{said}"
    );
    r.clock.advance(2_000);
    assert_eq!(r.service.set_key(r.id, c, KeyChange::Original).wait(), done);
    assert_eq!(r.service.snapshots()[0].may_be_wrong(), None);
}

#[test]
fn a_whole_second_job_that_was_not_confirmed_is_to_be_taken_off() {
    let r = Rig::new();
    let (a, c) = (KeyPosition(place(A).into()), KeyPosition(place(S).into()));
    let pair = JobChange::Use(KeyJob::OneOf {
        with: c,
        counts: Counts::This,
    });
    // The slots and everything of the keymap arrive, and not the rule of the pair.
    r.keyboard.with(|k| k.changes_left = 3);
    let end = r.service.set_job(r.id, a, pair).wait();
    r.keyboard.with(|k| k.changes_left = usize::MAX);
    assert_ne!(end, Ok(WriteOutcome::Confirmed));
    r.service.read_keys(r.id).wait().unwrap();
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    assert!(said.contains("A and S") || said.contains("A, S"), "{said}");
}

#[test]
fn a_new_copy_keeps_how_deep_the_keys_went_before() {
    let mut r = Rig::new();
    let a = KeyPosition(place(A).into());
    let done = Ok(WriteOutcome::Confirmed);
    let table = r.keyboard.with(|k| k.table.clone());
    let to = DepthChange::To(PressDepth(200));
    assert_eq!(r.service.set_depth(r.id, a, to).wait(), done);
    let file = r.copy_file();
    let folder = file.parent().unwrap().to_owned();
    std::fs::copy(&file, folder.join(format!("{}-1.json", "ab".repeat(16)))).unwrap();
    let mut old: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    old["profile_bytes"].as_array_mut().unwrap().pop();
    std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
    r.keyboard
        .with(|k| k.maps[1][usize::from(place(A)) * 3 + 2] = S);
    r.restart();
    r.service
        .choose_key_copy(r.id, KeyCopyChoice::New)
        .wait()
        .unwrap();
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), done);
    assert_eq!(r.keyboard.with(|k| k.table.clone()), table);
}

#[test]
fn half_a_job_for_a_mac_that_the_copy_has_too_is_not_said_to_go_back_with_original() {
    let mut r = Rig::new();
    let w = KeyPosition(place(0x1A).into());
    r.keyboard.with(|k| {
        k.mac = true;
        let at = usize::from(place(0x1A)) * 3;
        k.mac_map[at..at + 3].copy_from_slice(&[0x94, 0x01, 0x2E]);
    });
    r.restart();
    r.keyboard.with(|k| k.changes_left = 0);
    r.clock.advance(2_000);
    let end = r.service.set_key(r.id, w, KeyChange::Key(types(S))).wait();
    assert_ne!(end, Ok(WriteOutcome::Confirmed));
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    assert!(said.contains("Give it a key on the keys page."), "{said}");
    assert!(!said.contains("\u{201c}Original\u{201d}"), "{said}");
}

#[test]
fn a_job_that_the_copy_has_too_and_was_not_taken_off_is_not_said_to_go_back_by_taking_it_off() {
    let mut r = Rig::new();
    let a = KeyPosition(place(A).into());
    let job = JobChange::Use(KeyJob::TapHold {
        tap: types(S),
        within: 200,
    });
    assert_eq!(
        r.service.set_job(r.id, a, job).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    // The copy is lost: the next one is made of a keyboard that has the job.
    std::fs::remove_file(r.copy_file()).unwrap();
    r.restart();
    r.keyboard.with(|k| k.changes_left = 0);
    r.clock.advance(2_000);
    let end = r.service.set_job(r.id, a, JobChange::Off).wait();
    assert_ne!(end, Ok(WriteOutcome::Confirmed));
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    assert!(said.contains("\u{201c}Put all back\u{201d}"), "{said}");
    assert!(!said.contains("Take it off"), "{said}");
}

#[test]
fn from_five_keys_on_three_are_named_and_the_others_counted() {
    let r = Rig::new();
    // A to E.
    for usage in 0x04..=0x08 {
        r.clock.advance(2_000);
        let key = KeyPosition(place(usage).into());
        assert_eq!(
            r.service.set_key(r.id, key, KeyChange::Off).wait(),
            Ok(WriteOutcome::Confirmed)
        );
    }
    r.keyboard.with(|k| k.changes_left = 0);
    r.clock.advance(2_000);
    assert_ne!(
        r.service.restore_keys(r.id).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    let said = r.service.snapshots()[0].may_be_wrong().unwrap();
    // In the order of the list of keys.
    assert!(
        said.starts_with("A change of E, A, D and 2 more was not confirmed"),
        "{said}"
    );
}
