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

struct State {
    keys: [[u8; 4]; 128],
    depths: [[u8; 2]; 128],
    modes: [u8; 128],
    writes: usize,
    /// It takes a depth and does not keep it.
    forgetful: bool,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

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
            writes: 0,
            forgetful: false,
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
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
                answer[7..9].copy_from_slice(&0x0306_u16.to_le_bytes());
            }
            0x84 => answer[0] = 0x84,
            0x8A => return page(self.keys.as_flattened(), frame[3]),
            0xE5 if frame[1] == 0 => return page(self.depths.as_flattened(), frame[3]),
            0xE5 if frame[1] == 7 => return page(&self.modes, frame[3]),
            // How far a key moves for rapid trigger: 0.50 mm.
            0xE5 => return [50_u8, 0].repeat(32),
            0x65 if frame[1] == 7 => {
                self.writes = self.writes.saturating_add(1);
                if !self.forgetful {
                    self.modes[usize::from(frame[3])] = frame[8];
                }
            }
            0x65 => {
                self.writes = self.writes.saturating_add(1);
                if !self.forgetful {
                    self.depths[usize::from(frame[3])] = [frame[8], frame[9]];
                }
            }
            0x0A => {
                self.writes = self.writes.saturating_add(1);
                let does = [frame[8], frame[9], frame[10], frame[11]];
                self.keys[usize::from(frame[2])] = does;
            }
            other => panic!("{other:02X}"),
        }
        answer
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
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Rig {
    keyboard: Keyboard,
    service: InputDevices,
    clock: Clock,
    id: DeviceId,
    _dir: tempfile::TempDir,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let keyboard = Keyboard::new();
    let clock = Clock::fixed(Timestamp::from_millis(0));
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
        _dir: dir,
    }
}

impl Rig {
    fn keys(&self) -> InputKeys {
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
