//! How far magnetic keys are pressed, with the real conversation for a FUN60 Ultra on its cable and a made-up
//! keyboard: synthetic, in the layout `docs/research/input/remapping.md` describes.

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

/// The place and the usage of the letters and digits, as printed on it (`dc_protocol::input::rongyuan::keymap`).
#[rustfmt::skip]
const PRINTED: [(usize, u8); 36] = [
    (7, 0x1E), (13, 0x1F), (19, 0x20), (25, 0x21), (31, 0x22), (37, 0x23), (43, 0x24), (49, 0x25), (55, 0x26),
    (61, 0x27), (8, 0x14), (14, 0x1A), (20, 0x08), (26, 0x15), (32, 0x17), (38, 0x1C), (44, 0x18), (50, 0x0C),
    (56, 0x12), (62, 0x13), (9, 0x04), (15, 0x16), (21, 0x07), (27, 0x09), (33, 0x0A), (39, 0x0B), (45, 0x0D),
    (51, 0x0E), (57, 0x0F), (16, 0x1D), (22, 0x1B), (28, 0x06), (34, 0x19), (40, 0x05), (46, 0x11), (52, 0x10),
];
const Q: KeyPosition = KeyPosition(8);
const W: KeyPosition = KeyPosition(14);

pub(super) struct State {
    pub(super) keys: [[u8; 4]; 128],
    pub(super) depths: [[u8; 2]; 128],
    pub(super) modes: [u8; 128],
    /// How far each key moves for rapid trigger, down and up.
    pub(super) steps: [[[u8; 2]; 128]; 2],
    /// The number for letting go and the dead zone at the bottom of each key.
    pub(super) ends: [[[u8; 2]; 128]; 2],
    /// Every number for letting go that was written, with its key.
    pub(super) let_go: Vec<(u8, u16)>,
    /// The table of which it takes a change and does not keep it.
    pub(super) keeps: Option<u8>,
    /// The dead zones at the top.
    pub(super) tops: [u8; 128],
    /// What belongs to second jobs: the other key of a pair, the time of a tap, and what a tap types.
    pub(super) partners: [u8; 128],
    pub(super) holds: [u8; 128],
    pub(super) taps: [[u8; 4]; 128],
    pub(super) firmware: u16,
    pub(super) writes: usize,
    /// It takes a depth and does not keep it.
    forgetful: bool,
    /// The same for this key alone.
    pub(super) deaf_key: Option<KeyPosition>,
    /// Its cable is pulled after so many reports of a change.
    pub(super) leaves_after: Option<usize>,
    /// Told after the second of them, which then takes a while.
    second: Option<std::sync::mpsc::Sender<()>>,
    /// How many have it open now, and the most there ever were: it answers whoever asks last.
    open: (usize, usize),
    asked: usize,
    /// It takes a little time for each answer, so that two programs would meet.
    slow: bool,
}

#[derive(Clone)]
pub(super) struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn new() -> Self {
        let mut keys = [[10, 1, 0, 0]; 128];
        for (place, usage) in PRINTED {
            keys[place] = [0, 0, usage, 0];
        }
        let depths = [200_u16.to_le_bytes(); 128];
        Self(Arc::new(Mutex::new(State {
            keys,
            depths,
            modes: [0; 128],
            // 0.50 mm.
            steps: [[[50, 0]; 128]; 2],
            // 2.80 and 0.30 mm.
            ends: [280_u16, 30].map(|n| [n.to_le_bytes(); 128]),
            let_go: Vec::new(),
            keeps: None,
            tops: [0; 128],
            partners: [255; 128],
            holds: [0; 128],
            taps: [[0; 4]; 128],
            firmware: 0x0306,
            writes: 0,
            forgetful: false,
            deaf_key: None,
            leaves_after: None,
            second: None,
            open: (0, 0),
            asked: 0,
            slow: false,
        })))
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let page = |table: &[u8], page: u8| table.chunks(64).nth(page.into()).unwrap().to_vec();
        let mut answer = vec![0; 64];
        match frame[0] {
            // Its model id and firmware.
            0x8F => {
                answer[0] = 0x8F;
                answer[1..5].copy_from_slice(&2307_u32.to_le_bytes());
                answer[7..9].copy_from_slice(&self.firmware.to_le_bytes());
            }
            0x84 => answer[0] = 0x84,
            0x8A if frame[4] == 1 => return page(self.taps.as_flattened(), frame[3]),
            0x8A => return page(self.keys.as_flattened(), frame[3]),
            0xE5 if frame[1] == 0 => return page(self.depths.as_flattened(), frame[3]),
            0xE5 if frame[1] == 1 => return page(self.ends[0].as_flattened(), frame[3]),
            0xE5 if frame[1] == 6 => return page(self.ends[1].as_flattened(), frame[3]),
            0xE5 if frame[1] == 0xFB => return page(&self.tops, frame[3]),
            0xE5 if frame[1] == 7 => return page(&self.modes, frame[3]),
            0xE5 if frame[1] == 5 => return page(&self.holds, frame[3]),
            0xE5 if frame[1] == 9 => return page(&self.partners, frame[3]),
            0x65 if matches!(frame[1], 5 | 9) => {
                self.writes = self.writes.saturating_add(1);
                let table = if frame[1] == 5 {
                    &mut self.holds
                } else {
                    &mut self.partners
                };
                table[usize::from(frame[3])] = frame[8];
            }
            0xE5 => {
                let table = &self.steps[usize::from(frame[1] == 3)];
                return page(table.as_flattened(), frame[3]);
            }
            0x65 if matches!(frame[1], 2 | 3) => {
                self.writes = self.writes.saturating_add(1);
                if !self.forgetful {
                    let table = &mut self.steps[usize::from(frame[1] == 3)];
                    table[usize::from(frame[3])] = [frame[8], frame[9]];
                }
            }
            0x65 if matches!(frame[1], 1 | 6 | 0xFB) => self.set_end(frame),
            0x65 if frame[1] == 7 => {
                self.writes = self.writes.saturating_add(1);
                if !self.forgetful {
                    self.modes[usize::from(frame[3])] = frame[8];
                }
            }
            0x65 => {
                assert_eq!(frame[1], 0, "no other table is written");
                self.writes = self.writes.saturating_add(1);
                let deaf = self.deaf_key == Some(KeyPosition::from(frame[3]));
                if !self.forgetful && !deaf {
                    self.depths[usize::from(frame[3])] = [frame[8], frame[9]];
                }
            }
            0x0A => {
                self.writes = self.writes.saturating_add(1);
                let does = [frame[8], frame[9], frame[10], frame[11]];
                let keys = if frame[6] == 1 {
                    &mut self.taps
                } else {
                    &mut self.keys
                };
                keys[usize::from(frame[2])] = does;
            }
            // With other firmware it says its light, and gives the other questions back, as in `tests_trials`.
            0x87 if self.firmware != 0x0306 => {
                answer[..8].copy_from_slice(&[0x87, 2, 2, 3, 8, 255, 149, 0]);
            }
            0x89 if self.firmware != 0x0306 => (answer[0], answer[5]) = (0x89, 1),
            0x83 | 0x86 | 0x88 | 0x91 if self.firmware != 0x0306 => return frame.to_vec(),
            // Its settings: it does not say them.
            0x83 | 0x86 | 0x87 | 0x89 | 0x91 => return Vec::new(),
            other => panic!("{other:02X}"),
        }
        answer
    }
}

impl State {
    /// The number for letting go, or the dead zone at the bottom.
    fn set_end(&mut self, frame: &[u8]) {
        self.writes = self.writes.saturating_add(1);
        let (table, place) = (frame[1], usize::from(frame[3]));
        let value = [frame[8], frame[9]];
        if table == 1 {
            self.let_go.push((frame[3], u16::from_le_bytes(value)));
        }
        if self.forgetful || self.keeps == Some(table) {
            return;
        }
        match table {
            0xFB => self.tops[place] = frame[8],
            1 => self.ends[0][place] = value,
            _ => self.ends[1][place] = value,
        }
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x3151, 0x5030);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.with(|k| {
            let now = k.open.0.saturating_add(1);
            k.open = (now, k.open.1.max(now));
        });
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl Drop for Link {
    fn drop(&mut self) {
        self.0.with(|k| k.open.0 = k.open.0.saturating_sub(1));
    }
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self
            .0
            .with(|k| k.leaves_after.is_some_and(|n| k.writes >= n))
        {
            return Err(HidError::Unplugged);
        }
        self.0.with(|k| k.asked = k.asked.saturating_add(1));
        self.1 = self.0.with(|k| k.respond(frame.bytes()));
        let second = self.0.with(|k| (k.writes == 2).then(|| k.second.take()));
        if let Some(told) = second.flatten() {
            told.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if self.0.with(|k| k.slow) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(self.1.clone())
    }
}

pub(super) struct Rig {
    pub(super) keyboard: Keyboard,
    pub(super) service: InputDevices,
    pub(super) clock: Clock,
    pub(super) id: DeviceId,
    pub(super) dir: tempfile::TempDir,
}

/// With another keyboard than the usual one.
/// A made-up keyboard that needs none of the waits: reading every key with them takes many seconds.
pub(super) fn rig_with(change: impl FnOnce(&mut State)) -> Rig {
    talk::QUICK.set(true);
    let (keyboard, clock) = (Keyboard::new(), Clock::fixed(Timestamp::from_millis(0)));
    keyboard.with(change);
    rig_of(keyboard, tempfile::tempdir().unwrap(), clock)
}

pub(super) fn rig() -> Rig {
    rig_with(|_| {})
}

fn rig_of(keyboard: Keyboard, dir: tempfile::TempDir, clock: Clock) -> Rig {
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig {
        keyboard,
        service,
        clock,
        id,
        dir,
    }
}

impl Rig {
    pub(super) fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }

    fn depth(&self, key: KeyPosition) -> u16 {
        let keys = self.keys();
        keys.depths
            .iter()
            .find(|d| d.position == key)
            .unwrap()
            .press
            .0
    }

    fn set(&self, key: KeyPosition, change: DepthChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set_depth(self.id, key, change).wait()
    }
}

/// W, A, S and D.
pub(super) const WASD: [KeyPosition; 4] = [W, KeyPosition(9), KeyPosition(15), KeyPosition(21)];

impl Rig {
    fn set_all(
        &self,
        keys: impl IntoIterator<Item = KeyPosition>,
        change: DepthChange,
    ) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let keys = KeySet::of(keys).unwrap();
        self.service.set_depths(self.id, keys, change).wait()
    }
}

#[test]
fn several_keys_are_changed_after_one_copy_and_go_back() {
    let r = rig();
    r.keyboard.with(|k| k.depths[21] = 120_u16.to_le_bytes());
    assert_eq!(r.set_all(WASD, to(80)), Ok(WriteOutcome::Confirmed));
    assert!(r.keys().has_backup);
    assert!(WASD.iter().all(|k| r.depth(*k) == 80) && r.depth(Q) == 200);
    let mut changed: Vec<u16> = r.keys().changed_depths.iter().map(|(k, _)| k.0).collect();
    changed.sort_unstable();
    assert_eq!(changed, [9, 14, 15, 21]);
    let back = r.set_all(WASD, DepthChange::Original);
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    // Each has its own again.
    assert_eq!(WASD.map(|k| r.depth(k)), [200, 200, 200, 120]);
    assert_eq!(r.keys().changed_depths, []);
}

#[test]
fn of_several_keys_the_one_that_did_not_take_it_is_named() {
    let r = rig();
    let d = WASD[3];
    r.keyboard.with(|k| k.deaf_key = Some(d));
    assert_eq!(r.set_all(WASD, to(80)), Ok(WriteOutcome::NotConfirmed));
    assert_eq!((r.depth(W), r.depth(d)), (80, 200));
    let requested = KeyRequest::Depths(KeySet::of(WASD).unwrap(), to(80));
    let differing = vec![d];
    let told = KeyWrite::NotConfirmed {
        requested,
        differing,
    };
    assert_eq!(r.keys().change, Some(told));
    // Asked again, only what is missing goes out.
    r.keyboard.with(|k| (k.deaf_key, k.writes) = (None, 0));
    assert_eq!(r.set_all(WASD, to(80)), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keyboard.with(|k| k.writes), 1);
}

// The app and `dcx` can run together. An answer of this keyboard does not say whose question it belongs to, so a page of keys that was read
// while the other one asks can have the bytes of something else, and with it the first copy (seen with the built programs, 2026-12-27).
#[test]
fn two_device_centers_never_talk_with_a_keyboard_at_once() {
    // Each waits for the other as long as the real program: how long a change takes here is up to the computer.
    talk::PATIENT.set(true);
    let r = rig();
    let bus = Box::new(r.keyboard.clone());
    let clock = r.clock.clone();
    let dcx = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    dcx.keep_backups_in(r.dir.path());
    dcx.listed().wait().unwrap();
    r.keyboard.with(|k| (k.open, k.slow) = ((0, 0), true));
    let app = r.service.set_depth(r.id, Q, to(80));
    let other = dcx.read_keys(r.id);
    let settings = dcx.read_settings(r.id);
    assert_eq!(app.wait(), Ok(WriteOutcome::Confirmed));
    assert_eq!(other.wait(), Ok(()));
    drop(settings.wait());
    assert_eq!(r.keyboard.with(|k| k.open), (0, 1));
}

#[test]
fn a_keyboard_that_the_other_device_center_talks_with_is_not_asked_and_not_changed() {
    talk::QUICK.set(true);
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let other = std::fs::File::create(r.dir.path().join("input-devices.lock")).unwrap();
    other.lock().unwrap();
    let asked = r.keyboard.with(|k| k.asked);
    let refused = |error: Option<ApiError>| {
        let text = error.unwrap().to_string();
        assert!(
            text.contains("another Device Center, the app or dcx, talks with a device now"),
            "{text}"
        );
    };
    refused(r.set(Q, to(80)).err());
    refused(r.service.read_keys(r.id).wait().err());
    refused(r.service.read_settings(r.id).wait().err());
    r.service.refresh();
    r.service.listed().wait().unwrap();
    assert_eq!(r.keyboard.with(|k| k.asked), asked);
    // What it said before is not thrown away for that.
    let snapshot = r.service.snapshots().remove(0);
    assert_eq!(snapshot.state, InputState::On);
    drop(other);
    assert_eq!(r.set(Q, to(80)), Ok(WriteOutcome::Confirmed));
}

#[test]
fn one_that_starts_while_the_other_talks_says_so_and_asks_later() {
    talk::QUICK.set(true);
    let r = rig();
    let other = std::fs::File::create(r.dir.path().join("input-devices.lock")).unwrap();
    other.lock().unwrap();
    let asked = r.keyboard.with(|k| k.asked);
    let bus = Box::new(r.keyboard.clone());
    let begin = Begin {
        recorded: true,
        open: true,
        dialogs: Dialogs::REAL,
        data_dir: Some(r.dir.path()),
    };
    let dcx = InputDevices::begin(bus, [7; 32], r.clock.clone(), Arc::new(|| {}), &begin).unwrap();
    dcx.listed().wait().unwrap();
    let InputState::Failed(why) = &dcx.snapshots()[0].state else {
        panic!("{:?}", dcx.snapshots()[0].state);
    };
    assert!(why.contains("another Device Center"), "{why}");
    assert_eq!(r.keyboard.with(|k| k.asked), asked);
    drop(other);
    dcx.refresh();
    dcx.listed().wait().unwrap();
    assert_eq!(dcx.snapshots()[0].state, InputState::On);
}

/// Eight keyboards that are alike.
struct Eight(Keyboard);

impl InputBus for Eight {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let one = self.0.interfaces()?.remove(0);
        let nth = |n: u8| Interface {
            identity: vec![n],
            ..one.clone()
        };
        Ok((0..8).map(nth).collect())
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.0.open(interface)
    }
}

// Each of them waited for the other program by itself, so five keyboards took nearly a minute.
#[test]
fn several_keyboards_wait_for_the_other_device_center_once() {
    talk::QUICK.set(true);
    let dir = tempfile::tempdir().unwrap();
    let other = std::fs::File::create(dir.path().join("input-devices.lock")).unwrap();
    other.lock().unwrap();
    let begin = Begin {
        recorded: true,
        open: true,
        dialogs: Dialogs::REAL,
        data_dir: Some(dir.path()),
    };
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(Eight(Keyboard::new()));
    let start = std::time::Instant::now();
    let service = InputDevices::begin(bus, [7; 32], clock, Arc::new(|| {}), &begin).unwrap();
    service.listed().wait().unwrap();
    let took = start.elapsed();
    assert_eq!(service.snapshots().len(), 8);
    // One wait is 0.3 s here.
    assert!(took < std::time::Duration::from_millis(1_800), "{took:?}");
}

/// The program ends and is started again, with the same keyboard and the same files.
fn started_again(r: Rig) -> Rig {
    r.clock.advance(60_000);
    let Rig {
        keyboard,
        service,
        clock,
        dir,
        ..
    } = r;
    drop(service);
    keyboard.with(|k| (k.leaves_after, k.writes) = (None, 0));
    let r = rig_of(keyboard, dir, clock);
    r.service.read_keys(r.id).wait().unwrap();
    r
}

#[test]
fn a_cable_that_is_pulled_in_the_middle_leaves_the_way_back_on_disk() {
    let r = rig();
    r.keyboard.with(|k| k.leaves_after = Some(2));
    // Without the report that stores nothing is in effect, so this is no change that waits for a word.
    assert_eq!(r.set_all(WASD, to(80)), Err(ApiError::NotConnected));
    assert_eq!(r.keyboard.with(|k| k.writes), 2);
    // This keyboard shows the two that arrived, and they may not be in effect.
    let r = started_again(r);
    let snapshot = r.service.snapshots().remove(0);
    let says = snapshot.cut_off().unwrap();
    assert!(says.contains("may not be in effect"), "{says}");
    assert_eq!(r.keys().changed_depths.len(), 2);
    let back = r.set_all(WASD, DepthChange::Original);
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(WASD.map(|k| r.depth(k)), [200; 4]);
    assert!(!r.keys().cut_off);
    assert!(!started_again(r).keys().cut_off);
}

#[test]
fn closing_in_the_middle_waits_for_the_report_that_stores() {
    // With the waits: without them the change could be over before the app is closed.
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let mut r = rig_of(Keyboard::new(), tempfile::tempdir().unwrap(), clock);
    r.service.read_keys(r.id).wait().unwrap();
    let (told, second) = std::sync::mpsc::channel();
    r.keyboard.with(|k| k.second = Some(told));
    let _ticket = r
        .service
        .set_depths(r.id, KeySet::of(WASD).unwrap(), to(80));
    second.recv().unwrap();
    r = {
        let Rig {
            keyboard,
            service,
            clock,
            dir,
            ..
        } = r;
        drop(service);
        assert_eq!(
            keyboard.with(|k| k.writes),
            4,
            "the round went on to its end"
        );
        talk::QUICK.set(true);
        rig_of(keyboard, dir, clock)
    };
    r.service.read_keys(r.id).wait().unwrap();
    // Nobody read it back before the end, so it is not called done.
    assert!(r.keys().has_backup && r.keys().cut_off);
    r.clock.advance(60_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(WASD.map(|k| r.depth(k)), [200; 4]);
}

#[test]
fn a_change_that_was_refused_does_not_count_as_cut_off() {
    let r = rig();
    assert_eq!(r.set_all(WASD, to(80)), Ok(WriteOutcome::Confirmed));
    // Changed at the keyboard since it was read: S does several things now.
    r.keyboard.with(|k| k.modes[15] = 2);
    assert!(r.set_all(WASD, to(120)).is_err());
    r.service.read_keys(r.id).wait().unwrap();
    assert!(!r.keys().cut_off);
}

#[test]
fn a_key_that_cannot_take_it_is_named_before_anything_is_sent() {
    let r = rig();
    r.keyboard.with(|k| k.steps[1][15] = 255_u16.to_le_bytes());
    r.service.read_keys(r.id).wait().unwrap();
    let Err(ApiError::Refused { reason }) = r.set_all(WASD, DepthChange::Rapid(true)) else {
        panic!("it was turned on");
    };
    assert!(reason.starts_with("S: for rapid trigger"), "{reason}");
    let keys = r.keys();
    let can = |k: &KeyPosition| keys.can_react(*k, DepthChange::Rapid(true)).is_ok();
    assert_eq!(WASD.iter().filter(|k| can(k)).count(), 3);
    assert_eq!(
        r.set_all([], to(80)),
        Err(ApiError::InvalidValue { what: "key" })
    );
    // The right Fn key of this model, which always stays as it is.
    assert!(r.set_all([W, KeyPosition(65)], to(80)).is_err());
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
    assert!(!r.keys().has_backup);
}

#[test]
fn a_key_of_several_steps_is_known_before_it_is_asked() {
    let r = rig();
    r.keyboard.with(|k| k.modes[9] = 2);
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    for change in [to(80), DepthChange::Rapid(true), TWO] {
        assert!(
            keys.can_react(KeyPosition(9), change).is_err(),
            "{change:?}"
        );
        assert!(keys.can_react(W, change).is_ok(), "{change:?}");
    }
    assert!(r.set_all(WASD, to(80)).is_err());
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

fn to(depth: u16) -> DepthChange {
    DepthChange::To(PressDepth(depth))
}

#[test]
fn a_depth_is_changed_after_a_copy_and_goes_back() {
    let r = rig();
    // Nothing was read before: the service reads first.
    assert_eq!(r.set(Q, to(150)), Ok(WriteOutcome::Confirmed));
    assert!(r.keys().has_backup && r.keys().limits.is_some());
    assert_eq!((r.depth(Q), r.depth(W)), (150, 200));
    // A key is changed without reading the depths again: they are still shown.
    r.clock.advance(2_000);
    let off = r.service.set_key(r.id, W, KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.depth(Q), 150);
    assert_eq!(r.set(Q, DepthChange::Original), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.depth(Q), 200);
    // All of it: keys and depths.
    assert_eq!(r.set(Q, to(120)), Ok(WriteOutcome::Confirmed));
    r.clock.advance(2_000);
    let all = r.service.restore_keys(r.id).wait();
    assert_eq!(all, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.depth(Q), 200);
    let keys = r.keys();
    assert_ne!(keys.map.value().unwrap().action(W), Some(KeyAction::Off));
}

#[test]
fn a_depth_outside_the_limits_or_of_no_key_sends_nothing() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let limits = r.keys().limits.unwrap();
    for depth in [
        limits.min.0.saturating_sub(1),
        limits.max.0.saturating_add(1),
    ] {
        let error = Err(ApiError::InvalidValue { what: "depth" });
        assert_eq!(r.set(Q, to(depth)), error);
    }
    assert_eq!(
        r.set(KeyPosition(120), to(150)),
        Err(ApiError::InvalidValue { what: "key" })
    );
    assert!(r.set(Q, DepthChange::Original).is_err(), "there is no copy");
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
    assert!(!r.keys().has_backup);
}

#[test]
fn a_depth_the_keyboard_does_not_keep_is_not_confirmed() {
    let r = rig();
    r.keyboard.with(|k| k.forgetful = true);
    assert_eq!(r.set(Q, to(150)), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.depth(Q), 200);
    assert_eq!(
        r.keys().change,
        Some(KeyWrite::NotConfirmed {
            requested: KeyRequest::Depth(Q, to(150)),
            differing: vec![Q],
        })
    );
    assert_eq!(r.keyboard.with(|k| k.writes), 1);
}

#[test]
fn rapid_trigger_waits_for_the_keyboard_and_goes_back() {
    let r = rig();
    let rapid = || {
        let keys = r.keys();
        let key = keys.depths.iter().find(|d| d.position == Q);
        (key.unwrap().rapid, keys.changed_rapid)
    };
    let on = DepthChange::Rapid(true);
    assert_eq!(r.set(Q, on), Ok(WriteOutcome::Confirmed));
    assert_eq!(rapid(), (true, vec![(Q, false)]));
    assert_eq!(r.depth(Q), 200);
    // Another key is changed without reading this again: it is still shown.
    r.clock.advance(2_000);
    let off = r.service.set_key(r.id, W, KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(rapid(), (true, vec![(Q, false)]));
    assert_eq!(r.set(Q, DepthChange::Original), Ok(WriteOutcome::Confirmed));
    assert_eq!(rapid(), (false, vec![]));
    r.keyboard.with(|k| k.forgetful = true);
    assert_eq!(r.set(Q, on), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rapid(), (false, vec![]));
}

/// 0.2 mm down and up.
const TWO: DepthChange = DepthChange::Distances(RapidDistances::both(PressDepth(20)));

// What a real MonsGeek M1 V5 TMR probably answers (docs/research/input/remapping.md, "How far a key moves"). The keyboard is synthetic.
#[test]
fn a_key_with_a_distance_of_0_says_so_and_gets_two_first() {
    let r = rig();
    r.keyboard.with(|k| k.steps = [[[0, 0]; 128]; 2]);
    r.service.read_keys(r.id).wait().unwrap();
    let on = DepthChange::Rapid(true);
    let Err(ApiError::Refused { reason }) = r.set(Q, on) else {
        panic!("it was turned on");
    };
    assert_eq!(
        reason,
        "for rapid trigger the keyboard says 0 mm down and 0 mm up, and Device Center does not know such distances, so it is \
         not turned on. Set both distances first"
    );
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
    let none = DepthChange::Distances(RapidDistances {
        press: Some(PressDepth(0)),
        release: Some(PressDepth(20)),
    });
    let what = "distance";
    assert_eq!(r.set(Q, none), Err(ApiError::InvalidValue { what }));
    assert_eq!(r.set(Q, TWO), Ok(WriteOutcome::Confirmed));
    let moves = |r: &Rig| {
        let keys = r.keys();
        let key = keys.depths.iter().find(|d| d.position == Q);
        (key.unwrap().moves.unwrap(), keys.changed_moves)
    };
    let (now, changed) = moves(&r);
    assert_eq!(distance_words(now.press), "0.2 mm");
    assert_eq!((changed.len(), changed[0].1.press.count), (1, 0));
    assert_eq!(r.set(Q, on), Ok(WriteOutcome::Confirmed));
    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert!(moves(&r).1.is_empty() && r.keys().changed_rapid.is_empty());
    let q = usize::from(Q.0);
    r.keyboard.with(|k| {
        let now = (k.modes[q], k.steps[0][q], k.steps[1][q]);
        assert_eq!(now, (0, [0, 0], [0, 0]));
    });
}

#[test]
fn a_distance_nobody_knows_stays_and_is_named() {
    let r = rig();
    let q = usize::from(Q.0);
    r.keyboard.with(|k| k.steps[1][q] = 255_u16.to_le_bytes());
    r.service.read_keys(r.id).wait().unwrap();
    let Err(ApiError::Refused { reason }) = r.set(Q, DepthChange::Rapid(true)) else {
        panic!("it was turned on");
    };
    assert!(reason.contains("0.5 mm down and 2.55 mm up"), "{reason}");
    assert!(
        reason
            .ends_with("The report of \"Check my device\" has what the keyboard says of every key")
    );
    assert!(r.set(Q, TWO).is_err());
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

// Enough to settle why a key has no rapid trigger, and nothing of what the keys do.
#[test]
fn the_report_has_what_the_keyboard_says_about_rapid_trigger() {
    let r = rig();
    let q = usize::from(Q.0);
    r.keyboard.with(|k| {
        k.steps = [[[0, 0]; 128]; 2];
        k.steps[0][q] = [20, 0];
        k.steps[1][q] = [30, 0];
        k.modes[q] = 0x80;
    });
    let text = r.service.check(r.id).wait().unwrap().text;
    assert!(
        text.contains("5. Rapid trigger read: ok, firmware 3.06, 100 counts are a millimetre"),
        "{text}"
    );
    assert!(text.contains("mode 80, distances 20 and 30: Q\n"), "{text}");
    assert!(
        text.contains("mode 00, distances 0 and 0: Esc 1 2"),
        "{text}"
    );
    assert!(
        text.contains("letting go 280, dead zone 30: Esc 1 2"),
        "{text}"
    );
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

fn zone(depth: u16) -> DepthChange {
    DepthChange::Bottom(PressDepth(depth))
}

#[test]
fn a_dead_zone_at_the_bottom_is_changed_after_a_copy_and_goes_back() {
    let r = rig();
    assert_eq!(r.set(Q, zone(50)), Ok(WriteOutcome::Confirmed));
    let shown = |r: &Rig| {
        let keys = r.keys();
        let key = keys.depths.iter().find(|d| d.position == Q).unwrap();
        (key.ends.unwrap().bottom.thousandths(), keys.changed_bottoms)
    };
    let (now, changed) = shown(&r);
    assert_eq!((now, changed.len(), changed[0].0), (500, 1, Q));
    assert_eq!(changed[0].1.thousandths(), 300);
    assert_eq!((r.depth(Q), r.keys().has_backup), (200, true));
    // It stays shown when only a key was changed since.
    r.clock.advance(2_000);
    let off = r.service.set_key(r.id, W, KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(shown(&r).1.len(), 1);
    assert_eq!(r.set(Q, DepthChange::Original), Ok(WriteOutcome::Confirmed));
    assert_eq!(shown(&r), (300, Vec::new()));
    // Several, and all of it.
    assert_eq!(r.set_all(WASD, zone(0)), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keys().changed_bottoms.len(), 4);
    r.clock.advance(2_000);
    let all = r.service.restore_keys(r.id).wait();
    assert_eq!(all, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keys().changed_bottoms, []);
    assert!(r.keyboard.with(|k| k.ends[1].iter().all(|z| *z == [30, 0])));
}

#[test]
fn a_dead_zone_that_does_not_fit_or_does_not_arrive_is_told() {
    let r = rig();
    r.keyboard.with(|k| k.ends[0][14] = 310_u16.to_le_bytes());
    r.keyboard.with(|k| k.ends[1][14] = [10, 0]);
    r.keyboard.with(|k| k.ends[0][21] = [0, 0]);
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    let most = |all: &[KeyPosition]| {
        let set = KeySet::of(all.iter().copied()).unwrap();
        keys.most_at_the_bottom(set).map(|PressDepth(most)| most)
    };
    assert_eq!((most(&[Q]), most(&[Q, W])), (Some(50), Some(20)));
    // Of one that says 0 for letting go nothing is known.
    assert_eq!((most(&[WASD[3]]), most(&[Q, WASD[3]])), (None, Some(50)));
    let what = "dead zone";
    assert_eq!(r.set(Q, zone(51)), Err(ApiError::InvalidValue { what }));
    assert!(r.set_all([Q, W], zone(30)).is_err());
    let Err(ApiError::Refused { reason }) = r.set(WASD[3], zone(10)) else {
        panic!("it was changed");
    };
    assert!(reason.contains("does not know"), "{reason}");
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
    r.keyboard.with(|k| k.forgetful = true);
    assert_eq!(r.set(Q, zone(40)), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.keys().changed_bottoms, []);
}

// Nobody is known to have said that this works, on any model.
#[test]
fn nobody_is_known_to_have_tried_a_dead_zone() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let mut s = r.service.snapshots().remove(0);
    let told = s.bottoms_not_tried().unwrap();
    assert!(told.contains("to change the dead zone at the bottom of a key of this model yet"));
    assert!(s.depth_page_not_tried().unwrap().contains("dead zone"));
    let keys = s.keys.as_mut().unwrap();
    (keys.depths_not_tried, keys.rapid_not_tried) = (true, true);
    assert!(s.depth_page_not_tried().unwrap().contains(
        "to change how deep a key of this model must go, its rapid trigger or its dead zone yet"
    ));
    // Once the person opened more of it, that is named, too.
    let mut told = |tried: bool, let_go, top| {
        let keys = s.keys.as_mut().unwrap();
        (keys.depths_not_tried, keys.rapid_not_tried) = (!tried, !tried);
        (keys.let_go, keys.top) = (let_go, top);
        s.depth_page_not_tried().unwrap()
    };
    for (text, says) in [
        (
            told(true, true, false),
            "to change the dead zone at the bottom or the number for letting go of a key of this model yet",
        ),
        (
            told(true, false, true),
            "to change the dead zones of a key of this model yet",
        ),
        (
            told(false, true, true),
            "to change the depth, rapid trigger, the dead zones or the number for letting go of a key of this model yet",
        ),
    ] {
        assert!(text.contains(says), "{text}");
    }
    told(false, false, false);
    for depth in &mut s.keys.as_mut().unwrap().depths {
        depth.ends = None;
    }
    assert_eq!(s.bottoms_not_tried(), None);
    assert!(!s.depth_page_not_tried().unwrap().contains("dead zone"));
}

#[test]
fn json_has_the_dead_zone_and_the_most_it_can_be() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let text = super::json_device(&r.service.snapshots().remove(0));
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let one = &json["device"]["keys"]["depths"][0];
    assert_eq!(
        one["dead_zone"],
        serde_json::json!({ "count": 30, "per_mm": 100 })
    );
    assert_eq!(
        (&one["letting_go"]["count"], &one["dead_zone_most"]),
        (&280.into(), &50.into())
    );
}
