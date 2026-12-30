//! A Keychron keyboard with magnetic keys, through the whole service, with the real conversations. The keyboard is synthetic: it does what
//! the firmware does that the maker published (`dc-protocol`, `input/via/he.rs`), with the matrix of a Q0 HE.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_protocol::input::{Frame, via};
use dc_transport::input::{HidError, InputLink};

use super::*;

const Q0: (u16, u16) = (0x3434, 0x0B00);
const ROWS: usize = 6;
const COLS: usize = 5;
const PLACES: usize = ROWS * COLS;
const PAIRS_AT: usize = 4 * (PLACES + 1) + 20 * 19;
const SIZE: usize = PAIRS_AT + 20 * 3 + 32;
/// Keys that are there, the second and the third in the second row.
const ONE: KeyPosition = KeyPosition(6);
const OTHER: KeyPosition = KeyPosition(7);

struct State {
    codes: Vec<u16>,
    ram: [Vec<u8>; 3],
    flash: [Vec<u8>; 3],
    current: usize,
    /// The minutes until it sleeps, and whether it keeps others.
    sleep: u8,
    keeps: bool,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl State {
    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        let place = |s: &[u8]| usize::from(s[0]) * COLS + usize::from(s[1]);
        match sent[1] {
            1 => answer[3] = 12,
            0x11 => answer[2] = 2,
            0x12 => {
                let from = usize::from(sent[3]) / 2;
                let codes = self.codes[from..].iter().take(usize::from(sent[4]) / 2);
                for (to, code) in answer[5..].chunks_mut(2).zip(codes) {
                    to.copy_from_slice(&code.to_be_bytes());
                }
            }
            4 if usize::from(sent[3]) >= ROWS || usize::from(sent[4]) >= COLS => {}
            4 => {
                let code = self.codes[usize::from(sent[2]) * PLACES + place(&sent[3..])];
                answer[5..7].copy_from_slice(&code.to_be_bytes());
            }
            5 => {
                self.codes[usize::from(sent[2]) * PLACES + place(&sent[3..])] =
                    u16::from_be_bytes([sent[5], sent[6]]);
            }
            // Of what else it can have, it is built only with the time until it sleeps. The light goes out after 40 seconds.
            0xA7 => {
                let [low, high] = (u16::from(self.sleep) * 60).to_le_bytes();
                match sent[2] {
                    1 => answer[3..7].copy_from_slice(&[0, 2, 0, 1 << 4]),
                    0x0B => answer[3..8].copy_from_slice(&[0, 40, 0, low, high]),
                    0x0C => {
                        assert_eq!(sent[3..5], [40, 0]);
                        let new = u16::from_le_bytes([sent[5], sent[6]]) / 60;
                        if self.keeps {
                            self.sleep = u8::try_from(new).unwrap();
                        }
                        answer[3] = 0;
                    }
                    other => panic!("{other:02X}"),
                }
            }
            0xA9 => self.hall(sent[2], &sent[3..], &mut answer[3..]),
            _ => answer[1] = 0xFF,
        }
        answer
    }

    fn hall(&mut self, command: u8, data: &[u8], answer: &mut [u8]) {
        let profile = usize::from(data[0]);
        match command {
            0x01 => answer[0] = 4,
            0x10 => {
                let [low, high] = u16::try_from(SIZE).unwrap().to_le_bytes();
                let current = u8::try_from(self.current).unwrap();
                answer[..6].copy_from_slice(&[current, 3, low, high, 20, 20]);
            }
            0x12 => {
                let from = usize::from(u16::from_le_bytes([data[1], data[2]]));
                let bytes = &self.ram[profile][from..from + usize::from(data[3])];
                answer[4..4 + bytes.len()].copy_from_slice(bytes);
            }
            0x14 => {
                assert_eq!(data[5], 0, "what all keys have is left alone");
                let bits = data[6..30].iter().enumerate().find(|(_, b)| **b != 0);
                let (at, bit) = bits.map(|(at, b)| (at, b.trailing_zeros())).unwrap();
                let col = at % 3 * 8 + usize::try_from(bit).unwrap();
                let at = 4 * (at / 3 * COLS + col + 1);
                let [mode, act, down, up] = [1, 2, 3, 4].map(|i| u32::from(data[i]));
                let new = (mode | act << 2 | down << 8 | up << 14).to_le_bytes();
                self.ram[profile][at..at + 3].copy_from_slice(&new[..3]);
                answer[0] = 0;
            }
            0x15 => {
                // The number of the job, and of the place for a key that does several things (`profile.c` L221-L257 there).
                let job = if data[1] == 0 {
                    0
                } else {
                    3 | u32::from(data[4]) << 4
                };
                let at = 4 * (usize::from(data[2]) * COLS + usize::from(data[3]) + 1);
                let old = &mut self.ram[profile][at..at + 4];
                let new = u32::from_le_bytes(old.try_into().unwrap()) & 0xF_FFFF | job << 20;
                old.copy_from_slice(&new.to_le_bytes());
                if data[1] == 1 {
                    let depths = data[5..9].iter().rev();
                    let bits = depths.fold(0_u32, |all, depth| all << 6 | u32::from(*depth));
                    let at = 4 * (PLACES + 1) + usize::from(data[4]) * 19;
                    self.ram[profile][at..at + 3].copy_from_slice(&bits.to_le_bytes()[..3]);
                    self.ram[profile][at + 3..at + 19].copy_from_slice(&data[9..25]);
                }
                answer[0] = 0;
            }
            0x16 => {
                let at = PAIRS_AT + usize::from(data[5]) * 3;
                let new = [data[1] | data[2] << 3, data[3] | data[4] << 3, data[6]];
                self.ram[profile][at..at + 3].copy_from_slice(&new);
                answer[0] = 0;
            }
            0x1F => {
                self.flash[profile] = self.ram[profile].clone();
                answer[0] = 0;
            }
            other => panic!("{other:02X}"),
        }
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: &via::MODEL,
            ids: Q0,
            name: Some("Keychron Q0 HE".to_owned()),
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.0.lock().unwrap().respond(frame.bytes());
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    keyboard: Keyboard,
    service: InputDevices,
    id: DeviceId,
    clock: Clock,
    dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let mut profile = vec![0; SIZE];
        // 2.0 mm for all keys, and 0.4 mm for rapid trigger, which is off.
        let all = 1_u32 | 20 << 2 | 4 << 8 | 4 << 14;
        profile[..4].copy_from_slice(&all.to_le_bytes());
        let first = (4..).take(PLACES);
        let codes = first.chain((0..PLACES).map(|_| 1)).collect();
        let keyboard = Keyboard(Arc::new(Mutex::new(State {
            codes,
            ram: [profile.clone(), profile.clone(), profile.clone()],
            flash: [profile.clone(), profile.clone(), profile],
            current: 0,
            sleep: 10,
            keeps: true,
        })));
        let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
        let bus = Box::new(keyboard.clone());
        talk::QUICK.set(true);
        let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
        let dir = tempfile::tempdir().unwrap();
        service.keep_backups_in(dir.path());
        service.listed().wait().unwrap();
        let id = service.snapshots()[0].peripheral.id;
        Self {
            keyboard,
            service,
            id,
            clock,
            dir,
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.keyboard.0.lock().unwrap())
    }

    /// Each with some time between, which the memory of the keyboard gets.
    fn depths(&self, change: DepthChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let keys = KeySet::of([ONE, OTHER]).unwrap();
        self.service.set_depths(self.id, keys, change).wait()
    }

    fn job(&self, change: JobChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set_job(self.id, ONE, change).wait()
    }

    fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }
}

const TO: DepthChange = DepthChange::To(PressDepth(80));
const DONE: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::Confirmed);

#[test]
fn two_keys_are_changed_after_one_copy_and_go_back() {
    let r = Rig::new();
    let before = r.with(|k| k.ram.clone());
    assert_eq!(r.depths(TO), DONE);
    let keys = r.keys();
    let press = |k| keys.depths.iter().find(|d| d.position == k).unwrap().press;
    assert_eq!((press(ONE), press(OTHER)), (PressDepth(80), PressDepth(80)));
    assert_eq!(press(KeyPosition(8)), PressDepth(200));
    assert!(keys.has_backup && !keys.cut_off);
    assert_eq!(keys.changed_depths.len(), 2);
    // Only the keys of the first layer are keys of the keyboard; the second has none of its own.
    assert_eq!(keys.offers.len(), 2 * keys.depths.len());
    assert_eq!(keys.physical().count(), keys.depths.len());
    assert!(keys.can_react(KeyPosition(30 + 6), TO).is_err());
    // It counts in tenths.
    let fine = RapidDistances::both(PressDepth(15));
    for wrong in [
        DepthChange::To(PressDepth(85)),
        DepthChange::Distances(fine),
    ] {
        assert!(matches!(r.depths(wrong), Err(ApiError::Refused { .. })));
    }
    assert_eq!(r.depths(DepthChange::Original), DONE);
    r.with(|k| assert_eq!((&k.ram, &k.flash), (&before, &before)));
    assert_eq!(r.keys().changed_depths, []);
}

#[test]
fn nobody_is_known_to_have_tried_it() {
    let r = Rig::new();
    r.service.read_keys(r.id).wait().unwrap();
    let s = r.service.snapshots().remove(0);
    assert!(s.depths_not_tried().is_some() && s.rapid_not_tried().is_some());
    assert!(s.jobs_not_tried().is_some() && s.keys_not_tried().is_some());
}

#[test]
fn the_time_until_it_sleeps_counts_only_when_the_keyboard_says_so() {
    for (keeps, minutes) in [(true, 30), (false, 10)] {
        let r = Rig::new();
        r.with(|k| k.keeps = keeps);
        r.service.read_settings(r.id).wait().unwrap();
        assert!(r.service.snapshots()[0].settings_not_tried().is_some());
        r.clock.advance(2_000);
        let done = r.service.set(r.id, InputSetting::SleepAfter(1800)).wait();
        assert_eq!(done == DONE, keeps, "{done:?}");
        assert_eq!(r.with(|k| k.sleep), minutes);
        let settings = r.service.snapshots().remove(0).settings.unwrap();
        let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::SleepAfter)
        else {
            panic!("it sleeps");
        };
        let shown = InputSetting::SleepAfter(u16::from(minutes) * 60);
        assert_eq!(value.shown(), &shown);
    }
}

#[test]
fn a_pair_is_made_and_what_it_cannot_do_is_refused() {
    let r = Rig::new();
    let before = r.with(|k| k.ram.clone());
    r.service.read_keys(r.id).wait().unwrap();
    let pair = KeyJob::LastWins { with: OTHER };
    assert_eq!(r.job(JobChange::Use(pair)), DONE);
    assert_eq!(r.keys().changed_jobs.len(), 2);
    let keys = r.keys();
    let tap = KeyJob::TapHold {
        tap: KeyStroke::new(0, 4).unwrap(),
        within: 200,
    };
    for not in [tap, KeyJob::Stays { repeats: true }] {
        assert!(keys.can_get(KeyPosition(8), JobChange::Use(not)).is_err());
    }
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    assert_eq!(keys.can_get(KeyPosition(8), stays), Ok(()));
    // Another way for the same two keys, but not with a third one, and not a second job beside it.
    let counts = Counts::This;
    let other_way = |with| JobChange::Use(KeyJob::OneOf { with, counts });
    let has = keys.depths.iter().find(|d| d.job == Some(pair)).unwrap();
    assert_eq!(keys.can_get(has.position, other_way(OTHER)), Ok(()));
    assert!(
        keys.can_get(has.position, other_way(KeyPosition(8)))
            .is_err()
    );
    assert!(keys.can_get(has.position, stays).is_err());
    assert_eq!(r.job(other_way(OTHER)), DONE);
    let json: serde_json::Value =
        serde_json::from_str(&json_device(&r.service.snapshots()[0])).unwrap();
    let told = &json["device"]["keys"];
    assert_eq!(
        told["jobs"],
        serde_json::json!(["last-wins", "stays", "one-of", "by-depth"])
    );
    let depths = told["depths"].as_array().unwrap();
    let back = depths.iter().find(|d| d["position"] == OTHER.0).unwrap();
    assert_eq!(
        back["job"],
        serde_json::json!({ "kind": "one-of", "with": has.position.0, "counts": "other" })
    );
    assert_eq!(r.job(JobChange::Off), DONE);
    r.with(|k| assert_eq!(k.flash, before));
}

#[test]
fn a_key_that_does_several_things_is_changed_and_goes_back() {
    let r = Rig::new();
    let before = r.with(|k| k.ram[0].clone());
    r.service.read_keys(r.id).wait().unwrap();
    let points = |second| {
        let (first, second) = (PressDepth(80), PressDepth(second));
        Some(DepthPoints { first, second })
    };
    let job = |points, words: &[&str]| {
        let mut keys = words.iter().map(|word| depth_key_of(word).unwrap());
        let keys = [(); 4].map(|()| keys.next());
        JobChange::Use(KeyJob::ByDepth(ByDepth { points, keys }))
    };
    let walk = "w=press,nothing,nothing,let-go";
    let run = "shift=nothing,press,nothing,let-go";
    assert_eq!(r.job(job(points(300), &[walk, run])), DONE);
    assert_eq!(r.keys().changed_jobs, [(ONE, KeyJob::None)]);
    // Another way comes in place of it, at once.
    assert_eq!(r.job(job(points(250), &[walk])), DONE);
    let stuck = "w=press,nothing,let-go,nothing";
    for (wrong, why) in [
        (job(points(300), &[stuck]), "stay pressed"),
        (job(points(300), &[walk, walk]), "twice"),
        (job(points(80), &[walk]), "below the first"),
        (job(points(300), &[]), "nothing would be typed"),
        (job(None, &[walk]), "two points"),
        (job(points(305), &[walk]), "depth"),
        (job(points(900), &[walk]), "depth"),
        (JobChange::Use(KeyJob::LastWins { with: OTHER }), "job"),
    ] {
        let said = r.job(wrong).unwrap_err().to_string();
        assert!(said.contains(why), "{why}: {said}");
    }
    let stored = r.with(|k| k.flash[0].clone());
    assert_eq!(r.job(JobChange::Off), DONE);
    // What it typed stays in its place, which no key has now.
    let keys = 4 * (PLACES + 1);
    r.with(|k| {
        assert_eq!(k.flash[0][..keys], before[..keys]);
        assert_eq!(k.flash[0][keys..], stored[keys..]);
    });
    assert_eq!(r.keys().changed_jobs, []);
}

#[test]
fn a_second_profile_knows_what_the_keys_did_before_the_first_change() {
    let r = Rig::new();
    let codes = r.with(|k| k.codes.clone());
    let set = r.service.set_key(r.id, ONE, KeyChange::Off).wait();
    assert_eq!(set, DONE);
    assert_eq!(r.depths(TO), DONE);
    let first = r.with(|k| k.ram[0].clone());
    // The person changes the profile at the keyboard.
    r.with(|k| k.current = 1);
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    assert_eq!(keys.map.value().unwrap().profile, 1);
    // The key is still changed, the depth of this profile is not.
    assert_eq!((keys.changed.len(), keys.changed_depths.len()), (1, 0));
    assert!(keys.has_backup);
    assert_eq!(r.depths(TO), DONE);
    r.clock.advance(2_000);
    assert_eq!(r.service.restore_keys(r.id).wait(), DONE);
    r.with(|k| {
        assert_eq!(k.codes, codes);
        assert_eq!(k.flash[1], k.flash[2]);
        // That of the first is for when it is in use again.
        assert_eq!(k.flash[0], first);
    });
    let files = std::fs::read_dir(r.dir.path().join("key-backups")).unwrap();
    assert_eq!(files.count(), 2);
}

#[test]
fn a_change_after_the_profile_was_switched_is_not_made() {
    let r = Rig::new();
    assert_eq!(r.depths(TO), DONE);
    r.with(|k| k.current = 2);
    let before = r.with(|k| k.ram.clone());
    assert!(matches!(
        r.depths(DepthChange::Rapid(true)),
        Err(ApiError::Refused { .. })
    ));
    r.with(|k| assert_eq!(k.ram, before));
}

#[test]
fn a_ready_set_goes_on_and_every_byte_goes_back() {
    let r = Rig::new();
    // Two keys type W and A.
    r.with(|k| (k.codes[6], k.codes[7]) = (0x1A, 0x04));
    let before = r.with(|k| k.ram.clone());
    let _time = super::tests_ready::Ticking::with(&r.clock);
    for set in ReadySet::ALL {
        assert_eq!(r.service.use_ready_set(r.id, set).wait(), DONE, "{set:?}");
        assert!(r.keys().ready.unwrap().whole);
        assert_eq!(r.service.leave_ready_set(r.id).wait(), DONE, "{set:?}");
        r.with(|k| assert_eq!((&k.ram, &k.flash), (&before, &before)));
    }
}
