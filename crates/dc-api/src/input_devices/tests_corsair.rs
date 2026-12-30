//! The Scimitar RGB Elite on its cable in the service. The questions and values are those of `OpenMouse` mouse-protocol
//! `76b1b26`, `captures/corsair-scimitar-rgb-elite/properties.hex`, a real one; the mouse that keeps what it is told is
//! made up.

use std::collections::BTreeMap;

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

#[derive(Default)]
struct State {
    properties: BTreeMap<u8, u16>,
    /// It takes a change and does not keep it.
    forgetful: bool,
    changes: Vec<(u8, u8)>,
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(mode: u16) -> Self {
        Self(Arc::new(Mutex::new(State {
            properties: BTreeMap::from([
                (0x12, 0x1BE3),
                (0x03, mode),
                (0x01, 4),
                (0x02, 1000),
                (0x21, 1500),
                (0x22, 1500),
                (0x07, 0),
            ]),
            ..State::default()
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn respond(&self, report: &[u8]) -> Vec<u8> {
        let (command, property) = (report[2], report[3]);
        let mut answer = vec![0, 0, command, 0];
        self.with(|m| {
            if command == 1 {
                m.changes.push((property, report[5]));
                if !m.forgetful {
                    m.properties.insert(property, u16::from(report[5]));
                }
            } else if let Some(value) = m.properties.get(&property) {
                answer.extend(value.to_le_bytes());
            } else {
                answer[3] = 5;
            }
        });
        answer.resize(report.len(), 0);
        answer
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x1B1C, 0x1BE3).unwrap(),
            ids: (0x1B1C, 0x1BE3),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.respond(frame.bytes());
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    mouse: Mouse,
    clock: Clock,
    service: InputDevices,
}

impl Rig {
    fn new(mode: u16) -> Self {
        let mouse = Mouse::new(mode);
        let clock = Clock::fixed(Timestamp::from_millis(0));
        talk::QUICK.set(true);
        let bus = Box::new(mouse.clone());
        let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
        service.listed().wait().unwrap();
        let rig = Self {
            mouse,
            clock,
            service,
        };
        let id = rig.one().peripheral.id;
        rig.service.read_settings(id).wait().unwrap();
        rig
    }

    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn set(&self, on: bool) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let setting = InputSetting::StraightLines(on);
        self.service.set(self.one().peripheral.id, setting).wait()
    }
}

#[test]
fn a_cabled_scimitar_is_listed_without_a_battery_and_snapping_is_changed() {
    let rig = Rig::new(1);
    let one = rig.one();
    assert_eq!(one.state, InputState::On);
    assert!(one.battery().is_none());
    assert_eq!(one.settings_not_tried(), None);
    assert_eq!(rig.set(true), Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.with(|m| m.changes.clone()), [(0x07, 1)]);
}

#[test]
fn a_change_that_is_not_kept_is_not_done() {
    let rig = Rig::new(1);
    rig.mouse.with(|m| m.forgetful = true);
    assert_ne!(rig.set(true), Ok(WriteOutcome::Confirmed));
}

#[test]
fn a_mouse_that_a_program_holds_is_not_written_to() {
    let rig = Rig::new(2);
    assert!(rig.set(true).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
}
