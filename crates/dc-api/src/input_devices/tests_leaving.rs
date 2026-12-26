//! A made-up Logitech keyboard on Bluetooth with a key it keeps by itself and two computers: synthetic, answering as Logitech's papers on
//! x1C00, x1814 and x1815 say. These tests are about what the service keeps and says; the messages have their own in `dc-protocol`.

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const CALCULATOR: u8 = 0x0A;

struct State {
    /// What the key was given: action, usage high and low, modifiers.
    key: Option<[u8; 4]>,
    /// Whether another computer is at the second place.
    other: u8,
    gone: bool,
    /// It refuses to go.
    stays: bool,
    writes: usize,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl State {
    fn answer(&mut self, index: u8, number: u8, params: &[u8]) -> Result<Vec<u8>, u8> {
        Ok(match (index, number, params) {
            (0, 1, [_, _, mark, ..]) => vec![4, 5, *mark],
            (0, 0, [0, 5, ..]) => vec![1],
            (0, 0, [0x10, 0x04, ..]) => vec![2],
            (0, 0, [0x1C, 0, ..]) => vec![3],
            (0, 0, [0x18, 0x15, ..]) => vec![4],
            // Where that feature is, and how long its name is.
            (0, 0, [0x18, 0x14, ..]) | (1, 0, _) => vec![5],
            (1, 1, _) => b"Craft".to_vec(),
            (2, 1, _) => vec![80, 8, 0, 0],
            (3, 0, _) => vec![0, 0x41],
            (3, 1, _) => vec![1, 2],
            (3, 2, _) => vec![0, CALCULATOR],
            (3, 3, _) => {
                let [action, high, low, modifiers] = self.key.unwrap_or([7, 1, 0x92, 0]);
                let status = u8::from(self.key.is_some());
                vec![0, CALCULATOR, 0, action, high, low, modifiers, status]
            }
            (3, 4, [_, _, _, action, high, low, modifiers, ..]) => {
                self.writes = self.writes.saturating_add(1);
                self.key = Some([*action, *high, *low, *modifiers]);
                vec![]
            }
            (3, 5, _) => {
                self.writes = self.writes.saturating_add(1);
                self.key = None;
                vec![]
            }
            (4, 0, _) => vec![0, 1, 2, 0],
            (4, 1, [at, ..]) => vec![*at, if *at == 0 { 1 } else { self.other }],
            (5, 1, _) if self.stays => return Err(5),
            (5, 1, _) => {
                self.writes = self.writes.saturating_add(1);
                self.gone = true;
                vec![]
            }
            _ => vec![],
        })
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x046D, 0xB350);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"SYNTHETIC".to_vec(),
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
        let (&[_, device, index, byte], params) = frame.bytes().split_first_chunk().unwrap();
        let mut state = self.0.0.lock().unwrap();
        self.1 = if state.gone {
            Vec::new()
        } else {
            let mut report = match state.answer(index, byte >> 4, params) {
                Ok(params) => [vec![0x11, device, index, byte], params].concat(),
                Err(code) => vec![0x11, device, 0xFF, index, byte, code],
            };
            report.resize(20, 0);
            report
        };
        if state.gone && index == 5 {
            self.1 = Vec::new();
        }
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

fn started(dir: &std::path::Path) -> (Keyboard, InputDevices, DeviceId) {
    talk::QUICK.set(true);
    let keyboard = Keyboard(Arc::new(Mutex::new(State {
        key: None,
        other: 1,
        gone: false,
        stays: false,
        writes: 0,
    })));
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir);
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    service.read_extras(id).wait().unwrap();
    (keyboard, service, id)
}

fn state(service: &InputDevices) -> InputState {
    service.snapshots()[0].state.clone()
}

#[test]
fn a_key_it_keeps_goes_back_to_its_own_function() {
    let dir = tempfile::tempdir().unwrap();
    let (keyboard, service, id) = started(dir.path());
    let key = Extra::Key(CALCULATOR.into());
    let all = service.extras(id).unwrap().all;
    let names: Vec<String> = all.iter().map(|v| extra_name(v.which, &v.label)).collect();
    assert_eq!(names, ["key-calculator", "computer-1", "computer-2"]);
    assert_eq!(extra_value(&all[0].takes, 0), "its own function");
    let escape = extra_code(&all[0].takes, key_change("esc").unwrap()).unwrap();
    let end = service.set_extra(id, key, escape).wait();
    assert_eq!(end.unwrap(), WriteOutcome::Confirmed);
    let view = service.extras(id).unwrap().all.remove(0);
    assert_eq!((view.value, view.original), (Ok(escape), Some(0)));
    let end = service.put_extra_back(id, key).wait();
    assert_eq!(end.unwrap(), WriteOutcome::Confirmed);
    assert_eq!(keyboard.0.lock().unwrap().key, None);
}

#[test]
fn it_leaves_only_for_a_place_that_is_taken_and_is_not_shown_as_on_then() {
    let dir = tempfile::tempdir().unwrap();
    let (keyboard, service, id) = started(dir.path());
    assert_eq!(state(&service), InputState::On);
    // This computer, a place there is none of, and one that was freed since it was read.
    for to in [0, 2] {
        assert!(service.send_to_computer(id, to).wait().is_err());
    }
    keyboard.0.lock().unwrap().other = 0;
    assert!(service.send_to_computer(id, 1).wait().is_err());
    keyboard.0.lock().unwrap().other = 1;
    keyboard.0.lock().unwrap().stays = true;
    assert!(service.send_to_computer(id, 1).wait().is_err());
    assert_eq!(state(&service), InputState::On);
    assert_eq!(keyboard.0.lock().unwrap().writes, 0);
    // A place is nothing that can be set.
    assert!(service.set_extra(id, Extra::Place(1), 2).wait().is_err());
    keyboard.0.lock().unwrap().stays = false;
    service.send_to_computer(id, 1).wait().unwrap();
    assert_eq!(keyboard.0.lock().unwrap().writes, 1);
    assert_ne!(state(&service), InputState::On);
    assert_eq!(service.extras(id), None);
}
