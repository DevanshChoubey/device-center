//! Rapoo mice in the service. The memory is that of a real VT2, `observed` in `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`,
//! `evidence/runtime-2026-12-11.json` (firmware 1.45). The mouse that keeps what it is told is made up.

use std::collections::BTreeMap;

use dc_core::{LinkState, Percent, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;
use crate::peripherals::Charge;

const DPI: [u8; 16] = [
    0xB0, 4, 0x40, 6, 0x20, 3, 0x20, 3, 0x20, 3, 0x20, 3, 0x20, 3, 2, 0,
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
    memory: BTreeMap<u32, u8>,
    asleep: bool,
    /// It takes a change and does not keep it.
    forgetful: bool,
    port: Port,
    changes: Vec<(u32, Vec<u8>)>,
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let address = u32::from_le_bytes(frame[4..8].try_into().unwrap());
        let length = usize::from(frame[3]);
        let mut said = match frame[2] {
            _ if self.asleep => vec![0, frame[1], frame[2]],
            0xA3 => vec![1, 0x91, 0, 0, 0, 0x22, 0x46],
            0xAA => vec![1, 1, 56],
            0xA4 => {
                let bytes = (address..).take(length);
                let bytes = bytes.map(|a| self.memory.get(&a).copied().unwrap_or(0xFF));
                [1, 0, 0, 0].into_iter().chain(bytes).collect()
            }
            _ => {
                let data = frame[8..8 + length].to_vec();
                if !self.forgetful {
                    self.memory.extend((address..).zip(data.iter().copied()));
                }
                self.changes.push((address, data));
                vec![1, 0, 0, 0]
            }
        };
        said.insert(0, frame[0]);
        said
    }
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(product: u16) -> Self {
        let parts: [(u32, &[u8]); 6] = [
            (0x010C, &[0, 0, 0xFF, 0xFF]),
            (0x0880, &[0x84, 3, 0xFF, 0xFF, 2, 1, 0xFF, 0xFF]),
            (0x0888, &DPI),
            (0x0898, &[0, 0, 0, 0]),
            (0x08C0, &[4, 8, 0x0A, 3]),
            (0x08C8, &DPI),
        ];
        let memory = parts
            .iter()
            .flat_map(|(from, b)| (*from..).zip(b.iter().copied()));
        Self(Arc::new(Mutex::new(State {
            product,
            memory: memory.collect(),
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
            model: find(0x24AE, product).unwrap(),
            ids: (0x24AE, product),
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
        Ok(std::mem::take(&mut self.1))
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
    let rig = rig(Mouse::new(0x1422));
    let one = rig.opened();
    assert_eq!(one.state, InputState::On);
    assert_eq!(one.peripheral.name.as_deref(), Some("Rapoo VT2"));
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(56).unwrap()));
    assert_eq!(one.settings_not_tried(), None);
    let done = rig.set(InputSetting::PollingRate(1000));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    let sent = [(0x880, vec![1, 3, 0xFF, 0xFF])];
    assert_eq!(rig.mouse.with(|m| m.changes.clone()), sent);
}

#[test]
fn a_model_that_nobody_is_known_to_have_tried_says_so() {
    let rig = rig(Mouse::new(0x4410));
    let one = rig.opened();
    assert_eq!(one.peripheral.name.as_deref(), Some("Rapoo V200 Pro 4K"));
    assert!(one.settings_not_tried().is_some());
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done() {
    let rig = rig(Mouse::new(0x4622));
    rig.opened();
    rig.mouse.with(|m| m.forgetful = true);
    let done = rig.set(InputSetting::PollingRate(1000));
    assert_ne!(done, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 1);
    let settings = rig.one().settings.unwrap();
    let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::PollingRate) else {
        panic!("it has a rate");
    };
    assert_eq!(value.shown(), &InputSetting::PollingRate(2000));
}

#[test]
fn asleep_and_unplugged_are_two_things_and_neither_has_a_battery_now() {
    let rig = rig(Mouse::new(0x1422));
    rig.opened();
    rig.mouse.with(|m| m.asleep = true);
    rig.clock.advance(61_000);
    rig.service.refresh();
    tests::settle(&rig.service);
    let one = rig.one();
    assert_eq!(one.state, InputState::Off);
    assert!(!matches!(one.peripheral.link, LinkState::Connected { .. }));
    assert!(rig.set(InputSetting::PollingRate(1000)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    rig.mouse.with(|m| m.port = Port::Empty);
    rig.service.refresh();
    tests::settle(&rig.service);
    let left = rig.service.snapshots();
    assert!(left.iter().all(|s| s.state == InputState::Unplugged));
}

#[test]
fn a_mouse_the_system_does_not_open_takes_no_change() {
    let mouse = Mouse::new(0x1422);
    mouse.with(|m| m.port = Port::Denied);
    let rig = rig(mouse);
    assert!(rig.set(InputSetting::MotionSync(true)).is_err());
    assert_eq!(rig.mouse.with(|m| m.changes.len()), 0);
    assert_ne!(rig.one().state, InputState::On);
}

// Linux without the helper program, and macOS.
#[cfg(not(windows))]
#[test]
fn a_mouse_that_is_left_alone_says_why() {
    let mouse = Mouse::new(0x1422);
    mouse.with(|m| m.port = Port::Denied);
    let rig = rig(mouse);
    assert_eq!(rig.one().left_alone(), Some(SENDS_KEYS_TOO));
    assert!(rig.set(InputSetting::PollingRate(500)).is_err());
    // Of this one nobody wrote down whether keys come along.
    let mouse = Mouse::new(0x1211);
    mouse.with(|m| m.port = Port::Denied);
    let why = self::rig(mouse).one().left_alone();
    let known = if cfg!(target_os = "linux") {
        MAY_SEND_KEYS_TOO
    } else {
        KEYS_NOT_KNOWN
    };
    assert_eq!(why, Some(known));
}

/// The stage of a mouse with Realtek's chip: where it stands in the memory of the fake.
const STAGE: u32 = 0x898;

#[test]
fn the_stage_of_a_mouse_that_does_not_tell_it_is_never_written_or_named() {
    let rig = rig(Mouse::new(0x4410));
    let one = rig.opened();
    let settings = one.settings.as_ref().unwrap();
    assert!(settings.stage_unknown);
    let value = settings.values.get(&InputField::DpiStages).unwrap();
    let Some(InputSetting::DpiStages(mut wanted)) = value.value().map(|v| v.shown().clone()) else {
        panic!("it has stages");
    };
    let json = super::json::device(&one);
    assert!(json.contains(r#""stages""#), "{json}");
    assert!(!json.contains(r#""active""#), "{json}");

    // The button on the mouse goes on after the read.
    rig.mouse.with(|m| m.memory.insert(STAGE, 2));
    wanted.stages[0] = Dpi { x: 900, y: 900 };
    let done = rig.set(InputSetting::DpiStages(wanted.clone()));
    assert_eq!(done, Ok(WriteOutcome::Confirmed));
    let changes = rig.mouse.with(|m| m.changes.clone());
    assert!(!changes.is_empty());
    assert!(changes.iter().all(|(at, _)| *at != STAGE), "{changes:?}");
    let report = rig.service.check(rig.one().peripheral.id).wait().unwrap();
    assert!(report.text.contains("900"), "{}", report.text);
    assert!(!report.text.contains("in use,"), "{}", report.text);
    assert!(!report.text.contains(" in use\n"), "{}", report.text);

    wanted.active = 1;
    let Err(ApiError::Refused { reason }) = rig.set(InputSetting::DpiStages(wanted)) else {
        panic!("no stage is chosen");
    };
    assert!(reason.contains("does not tell which"), "{reason}");
}
