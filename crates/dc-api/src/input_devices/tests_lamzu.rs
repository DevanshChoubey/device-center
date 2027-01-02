//! Lamzu and `WLmouse` mice in the service. What the mouse says is what a real Inca said, `observed` in `OpenMouse-Project/mouse-protocol`
//! `ef29e64d`, `docs/lamzu-inca-testing.md` (its receiver, firmware 0.0.0.18, Windows 11). The mouse that keeps what it is told is made up.

use std::collections::BTreeMap;

use dc_core::{LinkState, Percent, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;
use crate::peripherals::Charge;

/// Receivers that come with one mouse.
const INCA: u16 = 0x0010;
const THORN: u16 = 0x002E;

/// The answers, without the profile, by class and command.
const SAYS: [(u16, &[u8]); 11] = [
    (0x0083, &[0, 100]),
    (0x0087, &[0, 60]),
    (0x0088, &[0]),
    (0x0180, &[0x40]),
    (
        0x0181,
        &[
            5, 1, 0x90, 1, 0x90, 7, 0xD0, 7, 0xD0, 6, 0x40, 6, 0x40, 0x0C, 0x80, 0x0C, 0x80, 0x19,
            0, 0x19, 0,
        ],
    ),
    (0x0182, &[2]),
    (0x0184, &[0]),
    (0x0188, &[1]),
    (0x0189, &[0]),
    (0x018A, &[0]),
    (0x018D, &[0]),
];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Port {
    #[default]
    Open,
    Empty,
    /// The system does not let it be opened.
    Denied,
}

#[derive(Default)]
struct State {
    product: u16,
    says: BTreeMap<u16, Vec<u8>>,
    asleep: bool,
    /// It takes a change and does not keep it.
    forgetful: bool,
    port: Port,
    changes: Vec<(u16, Vec<u8>)>,
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([frame[4], frame[5]]);
        let mut said = frame[..6].to_vec();
        said[0] = if self.asleep { 0xA0 } else { 0xA1 };
        let profile = frame[6];
        match command {
            0x0085 => said.push(1),
            // The receiver says which mouse it has: the Thorn V2 of the 54H20, revision 2.
            0x008B => said.extend([0, 0, 0x37, 0xB0, 0, 0x40]),
            0x0083 => said.extend(&self.says[&command]),
            asked if asked & 0x80 != 0 => {
                said.push(profile);
                said.extend(&self.says[&asked]);
            }
            told => {
                let length = self.says[&(told | 0x80)].len();
                let data = frame[7..][..length].to_vec();
                if !self.forgetful {
                    self.says.insert(told | 0x80, data.clone());
                }
                self.changes.push((told, data));
                said.extend(&frame[6..]);
            }
        }
        said.resize(64, 0);
        said
    }
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(product: u16) -> Self {
        Self(Arc::new(Mutex::new(State {
            product,
            says: SAYS.iter().map(|(c, v)| (*c, v.to_vec())).collect(),
            ..State::default()
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn there(&self) -> Result<(), HidError> {
        match self.with(|m| m.port) {
            Port::Empty => Err(HidError::Unplugged),
            Port::Denied => Err(HidError::PermissionDenied),
            Port::Open => Ok(()),
        }
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let (product, port) = self.with(|m| (m.product, m.port));
        if port == Port::Empty {
            return Ok(Vec::new());
        }
        Ok(vec![Interface {
            model: find(0x37B0, product).unwrap(),
            ids: (0x37B0, product),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.there()?;
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.0.there()?;
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        self.0.there()?;
        Ok(self.1.clone())
    }
}

struct Rig {
    mouse: Mouse,
    clock: Clock,
    service: InputDevices,
}

fn rig(mouse: Mouse) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    talk::QUICK.set(true);
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    Rig {
        mouse,
        clock,
        service,
    }
}

impl Rig {
    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn opened(&self) -> InputSnapshot {
        let id = self.one().peripheral.id;
        self.service.read_settings(id).wait().unwrap();
        self.one()
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set(self.one().peripheral.id, setting).wait()
    }
}

#[test]
fn a_mouse_is_named_read_and_changed() {
    let rig = rig(Mouse::new(THORN));
    let one = rig.opened();
    assert_eq!(one.state, InputState::On);
    assert_eq!(
        one.peripheral.name.as_deref(),
        Some("Lamzu Thorn V2 (54H20, revision 2)")
    );
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(100).unwrap()));
    assert_eq!(one.settings_not_tried(), None);
    let done = rig.set(InputSetting::MotionSync(true));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.with(|m| m.changes.clone()), [(0x0109, vec![1])]);
}

#[test]
fn a_model_that_nobody_is_known_to_have_tried_says_so() {
    let one = rig(Mouse::new(INCA)).opened();
    assert_eq!(one.peripheral.name.as_deref(), Some("Lamzu Inca"));
    assert!(one.settings_not_tried().is_some());
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done() {
    let rig = rig(Mouse::new(THORN));
    rig.opened();
    rig.mouse.with(|m| m.forgetful = true);
    let done = rig.set(InputSetting::StraightLines(true));
    assert_ne!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 1);
    let settings = rig.one().settings.unwrap();
    let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::StraightLines) else {
        panic!("it has straight lines");
    };
    assert_eq!(value.shown(), &InputSetting::StraightLines(false));
}

#[test]
fn asleep_and_unplugged_are_two_things_and_neither_has_a_battery_now() {
    let rig = rig(Mouse::new(THORN));
    rig.opened();
    rig.mouse.with(|m| m.asleep = true);
    rig.clock.advance(61_000);
    rig.service.refresh();
    tests::settle(&rig.service);
    let one = rig.one();
    assert_ne!(one.state, InputState::On);
    assert!(!matches!(one.peripheral.link, LinkState::Connected { .. }));
    assert!(rig.set(InputSetting::MotionSync(true)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    rig.mouse.with(|m| m.port = Port::Empty);
    rig.service.refresh();
    tests::settle(&rig.service);
    let left = rig.service.snapshots();
    assert!(left.iter().all(|s| s.state == InputState::Unplugged));
}

#[test]
fn a_mouse_the_system_does_not_open_takes_no_change() {
    let mouse = Mouse::new(INCA);
    mouse.with(|m| m.port = Port::Denied);
    let rig = rig(mouse);
    assert!(rig.set(InputSetting::MotionSync(true)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    assert_ne!(rig.one().state, InputState::On);
}

// Its settings have an interface of their own, so what is missing on Linux is the rule, and not a reason to leave it alone.
#[cfg(target_os = "linux")]
#[test]
fn without_the_rule_the_app_asks_for_it_and_does_not_speak_of_keys() {
    let mouse = Mouse::new(INCA);
    mouse.with(|m| m.port = Port::Denied);
    let rig = rig(mouse);
    assert_eq!(rig.one().left_alone(), None);
    assert!(rig.set(InputSetting::MotionSync(true)).is_err());
}
