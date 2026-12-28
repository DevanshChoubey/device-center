//! An Apex Pro Gen 3 through the whole service, with the real conversations. The keyboard is synthetic: it does what the source says of its firmware
//! (`dc-protocol`, `input/steelseries/analog.rs`).

use dc_core::Timestamp;
use dc_core::input_keys::{KeyStroke, PressDepth};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const A: KeyPosition = KeyPosition(0x04);
const CAPS: KeyPosition = KeyPosition(0x39);

/// What a key does and how it reacts when the keyboard gets power: five bytes, then where it is pressed and let go, its mode and its distance.
fn first(key: u8) -> [u8; 9] {
    [0x51, key, 0, 0, 0, 50, 46, 0, 2]
}

fn plugged_in() -> Vec<[u8; 9]> {
    (0..=u8::MAX).map(first).collect()
}

struct State {
    keys: Vec<[u8; 9]>,
    firmware: Option<u16>,
    asked: usize,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        self.asked = self.asked.saturating_add(1);
        let command = frame[1];
        let (rest, each, at): (_, usize, usize) = match command & 0x7F {
            0x63 => (&frame[3..], 5, 0),
            0x31 => (&frame[2..], 2, 5),
            0x32 => (&frame[2..], 1, 7),
            0x34 => (&frame[2..], 1, 8),
            other => panic!("{other:02x}"),
        };
        let mut answer = vec![0];
        for field in rest[1..]
            .chunks(each.saturating_add(1))
            .take(rest[0].into())
        {
            let key = &mut self.keys[usize::from(field[0])][at..][..each];
            if command & 0x80 == 0 {
                key.copy_from_slice(&field[1..]);
            } else {
                answer.push(field[0]);
                answer.extend_from_slice(key);
            }
        }
        answer.resize(65, 0);
        answer
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x1038, 0x1640).unwrap(),
            ids: (0x1038, 0x1640),
            name: None,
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

    fn firmware(&self) -> Option<u16> {
        self.0.0.lock().unwrap().firmware
    }
}

fn rig(firmware: Option<u16>) -> (Keyboard, InputDevices, Clock, DeviceId, tempfile::TempDir) {
    let keyboard = Keyboard(Arc::new(Mutex::new(State {
        keys: plugged_in(),
        firmware,
        asked: 0,
    })));
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    talk::QUICK.set(true);
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    (keyboard, service, clock, id, dir)
}

fn keys(service: &InputDevices) -> InputKeys {
    service.snapshots().remove(0).keys.unwrap()
}

#[test]
fn a_change_is_confirmed_and_gone_when_it_was_unplugged() {
    let (keyboard, service, clock, id, _dir) = rig(Some(0x0416));
    assert_eq!(service.snapshots()[0].state, InputState::On);
    assert_eq!(
        keyboard.0.lock().unwrap().asked,
        0,
        "it is not asked to see that it is there"
    );
    let done = Ok(WriteOutcome::Confirmed);
    let deeper = DepthChange::To(PressDepth(80));
    assert_eq!(service.set_depth(id, A, deeper).wait(), done);
    clock.advance(2_000);
    let esc = KeyChange::Key(KeyStroke::new(0, 0x29).unwrap());
    assert_eq!(service.set_key(id, CAPS, esc).wait(), done);
    let now = keys(&service);
    assert_eq!((now.changed.len(), now.changed_depths.len()), (1, 1));
    assert_eq!(now.memory, KeyMemory::Working);
    let press = |keys: &InputKeys| {
        let mut all = keys.depths.iter();
        all.find(|d| d.position == A).unwrap().press
    };
    assert_eq!(press(&now), PressDepth(80));

    keyboard.0.lock().unwrap().keys = plugged_in();
    service.read_keys(id).wait().unwrap();
    let now = keys(&service);
    assert_eq!((press(&now), now.changed.len()), (PressDepth(190), 0));
}

#[test]
fn with_another_firmware_nothing_is_sent_and_the_page_says_why() {
    for firmware in [None, Some(0x0420)] {
        let (keyboard, service, _clock, id, _dir) = rig(firmware);
        let read = service.read_keys(id).wait();
        assert!(
            matches!(&read, Err(ApiError::Refused { reason }) if reason.contains("4.16.8")),
            "{read:?}"
        );
        assert_eq!(keyboard.0.lock().unwrap().asked, 0);
    }
}
