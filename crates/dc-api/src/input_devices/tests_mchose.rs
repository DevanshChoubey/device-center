//! An MCHOSE mouse behind its receiver in the service. The configuration is that of a real L7 Pro+, `observed`:
//! `OpenMouse-Project/mouse-protocol` `da38edb5`, `captures/mchose-l7-pro-plus/16-dongle-connect.json` (firmware 5.32.5.0).
//! The mouse that keeps what it is told is made up.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use dc_core::{LinkState, Percent, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink, RecordedInput};

use super::*;
use crate::peripherals::Charge;

const RECEIVER: (u16, u16) = (0x5253, 0x1020);
const FORWARD: KeyPosition = KeyPosition(3);
const RIGHT: KeyPosition = KeyPosition(2);

const BLOCK: [u8; 63] = [
    0x00, 0x20, 0x20, 0x00, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
    0x01, 0x81, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0x30, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
];

struct State {
    block: [u8; 63],
    /// The number the mouse gives itself.
    product: u16,
    awake: bool,
    /// It takes a change and does not keep it.
    forgetful: bool,
    unplugged: bool,
    writes: Vec<(u8, Vec<u8>)>,
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(product: u16) -> Self {
        Self(Arc::new(Mutex::new(State {
            block: BLOCK,
            product,
            awake: true,
            forgetful: false,
            unplugged: false,
            writes: Vec::new(),
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn block(&self) -> [u8; 63] {
        self.with(|m| m.block)
    }
}

impl State {
    /// What it answers to a report, or nothing after a change. Everything behind the number is inverted.
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let plain: Vec<u8> = frame[1..].iter().map(|b| !b).collect();
        let (command, a) = (plain[0], &plain[1..]);
        let says = match (frame[0], command) {
            (0x11, 0x06) => {
                let [low, high] = self.product.to_le_bytes();
                // The receiver repeats the level of a mouse that it does not reach.
                let link = if self.awake { 0x09 } else { 0x01 };
                vec![0x37, 0x38, low, high, 0x20, 5, 5, 0, link, 80, 0]
            }
            (0x12, 0x67) => self.block.to_vec(),
            _ => {
                self.writes.push((command, a.to_vec()));
                if !self.forgetful {
                    self.keep(command, a);
                }
                return Vec::new();
            }
        };
        let mut answer = vec![frame[0], !command];
        answer.extend(says.iter().map(|b| !b));
        answer.resize(frame.len(), 0xFF);
        answer
    }

    fn keep(&mut self, command: u8, a: &[u8]) {
        let b = &mut self.block;
        match command {
            0x41 => b[2] = b[2] & 0x0F | a[1] << 4,
            0x43 => b[18] = a[0],
            0x52 => {
                let at = 20 + 4 * usize::from(a[0]);
                let kind = a[0] << 4 | a[2];
                b[at..][..4].copy_from_slice(&[kind, a[3], a[4], a[5]]);
            }
            other => panic!("{other:02x} is not sent here"),
        }
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if self.with(|m| m.unplugged) {
            return Ok(Vec::new());
        }
        Ok(vec![Interface {
            model: find(RECEIVER.0, RECEIVER.1).unwrap(),
            ids: RECEIVER,
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        if self.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        Ok(self.1.clone())
    }
}

struct Rig {
    mouse: Mouse,
    clock: Clock,
    service: InputDevices,
    _dir: tempfile::TempDir,
}

fn rig(product: u16) -> Rig {
    let mouse = Mouse::new(product);
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(mouse.clone());
    talk::QUICK.set(true);
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    Rig {
        mouse,
        clock,
        service,
        _dir: dir,
    }
}

impl Rig {
    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    /// With its settings and buttons, as its page asks for them.
    fn opened(&self) -> InputSnapshot {
        let id = self.one().peripheral.id;
        self.service.read_settings(id).wait().unwrap();
        self.service.read_keys(id).wait().unwrap();
        self.one()
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set(self.one().peripheral.id, setting).wait()
    }

    fn set_key(&self, key: KeyPosition, to: KeyChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let id = self.one().peripheral.id;
        self.service.set_key(id, key, to).wait()
    }
}

#[test]
fn an_l7_pro_plus_is_shown_changed_and_put_back() {
    let rig = rig(0x4015);
    let one = rig.one();
    assert_eq!(one.state, InputState::On);
    assert_eq!(one.peripheral.name.as_deref(), Some("MCHOSE L7 Pro+"));
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(80).unwrap()));

    for rate in [8000, 1000] {
        let set = rig.set(InputSetting::PollingRate(rate));
        assert_eq!(set, Ok(WriteOutcome::Confirmed));
    }
    assert_eq!(rig.mouse.block(), BLOCK);
    let mute = KeyChange::Media(MediaKey::Mute);
    assert_eq!(rig.set_key(FORWARD, mute), Ok(WriteOutcome::Confirmed));
    assert_ne!(rig.mouse.block(), BLOCK);
    let back = rig.service.restore_keys(rig.one().peripheral.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.block(), BLOCK);
}

#[test]
fn what_nobody_tried_on_this_model_is_said() {
    let one = rig(0x4015).opened();
    let said = one.settings_not_tried().unwrap();
    // The maker's app was recorded while it changed the others.
    assert!(said.contains("sleep") && !said.contains("rate"), "{said}");
    assert!(one.keys_not_tried().is_some());
    // An L7 Pro: its buttons and all but the two that came on 2026-12-29.
    let one = rig(0x00B0).opened();
    let said = one.settings_not_tried().unwrap();
    assert!(
        said.contains("on this model yet: rotation of the sensor, performance mode."),
        "{said}"
    );
    // An A7 V2 Ultra+: those, too.
    assert_eq!(rig(0x4021).opened().settings_not_tried(), None);
    assert_eq!(one.keys_not_tried(), None);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done() {
    let rig = rig(0x4015);
    rig.mouse.with(|m| m.forgetful = true);
    let set = rig.set(InputSetting::Debounce(5));
    assert_ne!(set, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.mouse.with(|m| m.writes.len()), 1);
    let settings = rig.one().settings.unwrap();
    let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::Debounce) else {
        panic!("it has a delay");
    };
    assert_eq!(value.shown(), &InputSetting::Debounce(0));
}

#[test]
fn a_sleeping_mouse_and_an_unplugged_receiver_show_nothing_as_current() {
    let rig = rig(0x4015);
    rig.mouse.with(|m| m.awake = false);
    rig.clock.advance(61_000);
    assert!(rig.set(InputSetting::PollingRate(500)).is_err());
    rig.service.refresh();
    tests::settle(&rig.service);
    let one = rig.one();
    assert_eq!(one.state, InputState::Off);
    assert!(!matches!(one.peripheral.link, LinkState::Connected { .. }));

    rig.mouse.with(|m| m.unplugged = true);
    rig.service.refresh();
    tests::settle(&rig.service);
    assert!(rig.set(InputSetting::PollingRate(500)).is_err());
    assert_eq!(rig.mouse.with(|m| m.writes.len()), 0);
}

#[test]
fn a_g3_v2_behind_its_receiver_says_why_it_has_no_settings() {
    let link = "out 00 55 ED 00*62\nin 00 AA ED 00*6 01 00*55\n";
    let level = "out 00 55 30 A5 0B 2E 01 01 01 00*56\nin 00 AA 30 00*6 49 00*55\n";
    let recording = format!("device 3837 4245\n{}", [link, level].concat().repeat(3));
    let bus = RecordedInput::parse(&recording).unwrap();
    let service = tests::devices(&bus, true);
    tests::settle(&service);
    let id = service.snapshots().remove(0).peripheral.id;
    service.read_settings(id).wait().unwrap();
    let one = service.snapshots().remove(0);
    assert!(one.battery().and_then(Reading::value).is_some());
    let settings = one.settings.unwrap();
    assert_eq!(settings.offers, []);
    assert!(settings.left_out.unwrap().contains("cable"));
}

#[test]
fn the_right_button_and_a_mouse_nobody_describes_take_nothing() {
    let l7 = rig(0x4015);
    assert!(l7.set_key(RIGHT, KeyChange::Off).is_err());
    assert_eq!(l7.mouse.with(|m| m.writes.len()), 0);
    // An AX5 V2: only its battery is known.
    let ax5 = rig(0x4010);
    let one = ax5.one();
    assert_eq!(one.peripheral.name.as_deref(), Some("MCHOSE AX5 V2"));
    assert!(one.battery().and_then(Reading::value).is_some());
    assert!(one.settings.is_none_or(|s| s.offers.is_empty()));
    assert!(ax5.set(InputSetting::PollingRate(500)).is_err());
    assert!(ax5.set_key(FORWARD, KeyChange::Off).is_err());
    assert_eq!(ax5.mouse.with(|m| m.writes.len()), 0);
}

/// An A7e by its cable, on a system that has no rule for it, and that the helper program does not ask.
#[cfg(not(windows))]
#[derive(Debug)]
struct Shut;

#[cfg(not(windows))]
impl InputBus for Shut {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x3837, 0x4012).unwrap(),
            ids: (0x3837, 0x4012),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: Some(dc_transport::input::Layout {
                number: 2,
                collections: vec![(1, 6), (0xFF0B, 0x104), (0xFF01, 0x10)],
            }),
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Err(HidError::PermissionDenied)
    }
}

// One report shows what is on the interface, and then the mouse can get its rule.
#[test]
#[cfg(not(windows))]
fn a_mouse_whose_interface_nobody_has_shown_says_so_and_a_report_shows_it() {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    talk::QUICK.set(true);
    let service = InputDevices::on(Box::new(Shut), [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let one = service.snapshots().remove(0);
    assert_eq!(one.state, InputState::NoAccess);
    assert_eq!(one.left_alone(), Some(KEYS_NOT_KNOWN));
    let reason = KEYS_NOT_KNOWN.to_owned();
    assert_eq!(one.battery(), Some(&Reading::Unsupported { reason }));
    let id = one.peripheral.id;
    let refused = Err(ApiError::Refused {
        reason: KEYS_NOT_KNOWN,
    });
    assert_eq!(service.read_settings(id).wait(), refused);
    let report = service.check(id).wait().unwrap();
    assert!(!report.well);
    let shown = "interface 2 has 0001:0006, ff0b:0104, ff01:0010";
    assert!(report.text.contains(shown), "{}", report.text);
}

// Of the receiver of an L7 Pro the interfaces are known: there is a rule, and the usual advice.
#[test]
fn a_mouse_with_a_rule_that_is_not_installed_gets_the_usual_advice() {
    let bus = RecordedInput::parse("device 5253 1020\ndenied").unwrap();
    let service = tests::devices(&bus, true);
    tests::settle(&service);
    let one = service.snapshots().remove(0);
    assert_eq!(one.state, InputState::NoAccess);
    assert_eq!(one.left_alone(), None);
    let reason = NO_ACCESS.to_owned();
    assert_eq!(one.battery(), Some(&Reading::Unsupported { reason }));
}

/// A V3 mouse behind its receiver, by what the helper program gives for it.
#[test]
#[cfg(target_os = "linux")]
fn a_v3_mouse_is_asked_by_the_helper_program_and_says_why() {
    let service = tests::devices(
        &RecordedInput::parse("device 3837 1018\ndenied").unwrap(),
        true,
    );
    tests::settle(&service);
    let one = service.snapshots().remove(0);
    assert_eq!(one.left_alone(), Some(MAY_SEND_KEYS_TOO));
    assert_eq!(one.through_helper(), None);
    let reason = MAY_SEND_KEYS_TOO.to_owned();
    assert_eq!(one.battery(), Some(&Reading::Unsupported { reason }));
    let report = service.check(one.peripheral.id).wait().unwrap();
    assert!(report.text.contains("helper program"), "{}", report.text);

    // `mitsimi/mchose-tray` `f76a748b`, `PROTOCOL.md`: the answer of a K7 V2 Ultra+.
    let recording = "device 3837 1018\nout 4D 01 01 00 00 09 00 00 08 00*55\n\
                     in 4D 01 01 10 00 09 00 00 37 38 26 40 04 00 00 00 00 10 02 00 53 00 08 E4 D8 00*39\n";
    let service = tests::devices(&RecordedInput::parse(recording).unwrap(), true);
    tests::settle(&service);
    let one = service.snapshots().remove(0);
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(83).unwrap()));
    assert_eq!(one.through_helper(), Some(THROUGH_HELPER_IN_CASE));
}
