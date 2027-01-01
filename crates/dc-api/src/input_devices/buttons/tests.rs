//! A made-up Bolt receiver with one mouse, laid out as Logitech's papers say (see `dc_protocol::input::logitech::divert`).
#![expect(
    clippy::many_single_char_names,
    clippy::arithmetic_side_effects,
    reason = "the bytes of a report, and deadlines of a test"
)]

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_core::Clock;
use dc_core::buttons::ButtonMove;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputBus, InputLink, Interface};

use super::*;

#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "switches of a made-up mouse")]
struct Mouse {
    /// 3 is a mouse, 0 a keyboard.
    kind: u8,
    reporting: BTreeMap<u16, u8>,
    events: VecDeque<Vec<u8>>,
    sent: Vec<Vec<u8>>,
    away: bool,
    /// So many changes of a button get no answer and are not taken.
    deaf: u8,
    /// Where a button reports is never answered.
    never_says: bool,
    /// No question is answered; what the mouse says by itself still comes.
    silent: bool,
    /// Two mice by Bluetooth in place of one at a receiver, and how often each was opened.
    two_by_bluetooth: bool,
    opened: BTreeMap<Vec<u8>, usize>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<Mouse>>);

impl Fake {
    fn new(kind: u8) -> Self {
        let mouse = Mouse {
            kind,
            ..Mouse::default()
        };
        Self(Arc::new(Mutex::new(mouse)))
    }

    fn with<T>(&self, what: impl FnOnce(&mut Mouse) -> T) -> T {
        what(&mut self.0.lock().unwrap())
    }

    fn push(&self, function: u8, params: &[u8]) {
        let mut report = vec![0x11, 1, 9, function];
        report.extend(params);
        report.resize(20, 0);
        self.with(|m| m.events.push_back(report));
    }

    fn reporting(&self, cid: u16) -> u8 {
        self.with(|m| m.reporting.get(&cid).copied().unwrap_or(0))
    }
}

/// What the mouse answers to `q`.
fn reply(m: &mut Mouse, q: &[u8]) -> Vec<u8> {
    let (device, index, byte) = (q[1], q[2], q[3]);
    if device != 1 && !(m.two_by_bluetooth && device == 0xFF) {
        return vec![0x10, device, 0x8F, index, byte, 0x08, 0];
    }
    let p = &q[4..];
    let mut params = [0_u8; 16];
    let mut put = |from: &[u8]| params[..from.len()].copy_from_slice(from);
    match (index, byte >> 4) {
        (0, 1) => put(&[4, 5, p[2]]),
        (0, 0) => {
            let at = match u16::from_be_bytes([p[0], p[1]]) {
                0x0005 => 3,
                0x1B04 => 9,
                0x1D4B => 4,
                _ => 0,
            };
            put(&[at, 0, 4]);
        }
        (3, 0) => put(&[5]),
        (3, 1) => put(b"Mouse"),
        (3, 2) => put(&[m.kind]),
        (9, 0) => put(&[3]),
        (9, 1) => {
            let (cid, flags, more) =
                [(0x50_u16, 0x21, 0), (0x52, 0x21, 0), (0xC3, 0x21, 1)][usize::from(p[0])];
            let [h, l] = cid.to_be_bytes();
            put(&[h, l, 0, 0, flags, 0, 0, 0, more]);
        }
        (9, 2) => {
            let cid = u16::from_be_bytes([p[0], p[1]]);
            let now = m.reporting.get(&cid).copied().unwrap_or(0);
            put(&[p[0], p[1], now]);
        }
        (9, 3) => {
            let cid = u16::from_be_bytes([p[0], p[1]]);
            let mut now = m.reporting.get(&cid).copied().unwrap_or(0);
            for (bit, meant) in [(0x01, 0x02), (0x10, 0x20)] {
                if p[2] & meant != 0 {
                    now = (now & !bit) | (p[2] & bit);
                }
            }
            m.reporting.insert(cid, now);
            put(&p[..5]);
        }
        other => panic!("a question nobody asks: {other:?}"),
    }
    let mut answer = vec![0x11, device, index, byte];
    answer.extend(params);
    answer
}

struct Link {
    mouse: Fake,
    answers: VecDeque<Vec<u8>>,
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes().to_vec();
        let answer = self.mouse.with(|m| {
            if m.away {
                return None;
            }
            m.sent.push(bytes.clone());
            let change = bytes[2] == 9 && bytes[3] >> 4 == 3;
            if change && m.deaf > 0 {
                m.deaf -= 1;
                return None;
            }
            let answer = reply(m, &bytes);
            let look = bytes[2] == 9 && bytes[3] >> 4 == 2;
            (!(m.silent || look && m.never_says)).then_some(answer)
        });
        self.answers.extend(answer);
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.answers.pop_front().unwrap_or_default())
    }

    fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
        match self.mouse.with(|m| (m.away, m.events.pop_front())) {
            (true, _) => Err(HidError::Unplugged),
            (false, Some(report)) => Ok(report),
            (false, None) => {
                std::thread::sleep(wait.min(Duration::from_millis(2)));
                Ok(Vec::new())
            }
        }
    }
}

fn interface() -> Interface {
    Interface {
        model: find(0x046D, 0xC548).unwrap(),
        ids: (0x046D, 0xC548),
        name: None,
        identity: b"made up".to_vec(),
        node: "hidraw9".to_owned(),
        layout: None,
    }
}

fn by_bluetooth(n: u8) -> Interface {
    Interface {
        model: find(0x046D, 0xB034).unwrap(),
        ids: (0x046D, 0xB034),
        name: None,
        identity: vec![n],
        node: format!("0005:{n}"),
        layout: None,
    }
}

impl InputBus for Fake {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if self.with(|m| m.two_by_bluetooth) {
            return Ok(vec![by_bluetooth(1), by_bluetooth(2)]);
        }
        Ok(vec![interface()])
    }

    fn open(&self, which: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.with(|m| *m.opened.entry(which.identity.clone()).or_default() += 1);
        Ok(Box::new(Link {
            mouse: self.clone(),
            answers: VecDeque::new(),
        }))
    }
}

fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

const KEY: [u8; 32] = [7; 32];

fn service(mouse: &Fake, dir: Option<&std::path::Path>) -> InputDevices {
    let devices = InputDevices::on(
        Box::new(mouse.clone()),
        KEY,
        Clock::system(),
        Arc::new(|| {}),
        true,
    )
    .unwrap();
    devices.listen_on(Some(Box::new(mouse.clone())));
    if let Some(dir) = dir {
        devices.own_buttons(dir);
    }
    devices
}

fn the_mouse(devices: &InputDevices) -> DeviceId {
    wait_for("the mouse is on", || {
        let list = devices.snapshots();
        let on = list
            .iter()
            .find(|s| s.state == crate::input_devices::InputState::On)?;
        Some(on.peripheral.id)
    })
}

fn wanted(id: DeviceId) -> Wanted {
    BTreeMap::from([(id, BTreeMap::from([(0x52, false), (0xC3, true)]))])
}

fn taken(devices: &InputDevices, id: DeviceId, count: usize) {
    wait_for("the buttons are taken", || {
        devices
            .button_states()
            .get(&id)
            .filter(|s| s.taken.len() == count)
            .map(|_| ())
    });
}

fn presses(devices: &InputDevices) -> Vec<ButtonPressed> {
    wait_for("a press", || {
        Some(devices.take_button_presses()).filter(|p| !p.is_empty())
    })
}

#[test]
fn buttons_are_taken_heard_and_given_back() {
    let mouse = Fake::new(3);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
    assert_eq!((mouse.reporting(0x52), mouse.reporting(0xC3)), (0x01, 0x11));
    let state = devices.button_states().remove(&id).unwrap();
    let names: Vec<&str> = state.buttons.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Middle button", "Thumb button"]);

    mouse.push(0x00, &[0, 0x52]);
    let press = presses(&devices);
    assert_eq!((press[0].button, press[0].way), (0x52, ButtonMove::Press));
    mouse.push(0x00, &[]);
    mouse.push(0x00, &[0, 0xC3]);
    mouse.push(0x10, &[0, 200, 0, 10]);
    mouse.push(0x00, &[]);
    let press = presses(&devices);
    assert_eq!((press[0].button, press[0].way), (0xC3, ButtonMove::Right));

    // Nothing wanted: they go back.
    devices.watch_buttons(Wanted::new());
    wait_for("they are given back", || {
        (mouse.reporting(0x52) == 0 && mouse.reporting(0xC3) == 0).then_some(())
    });
    // Nothing that stays in the mouse was ever sent.
    let persistent = mouse.with(|m| {
        m.sent
            .iter()
            .any(|r| r[2] == 9 && r[3] >> 4 == 3 && r[6] & 0x0C != 0)
    });
    assert!(!persistent);
}

#[test]
fn closing_the_app_gives_every_button_back() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Fake::new(3);
    let devices = service(&mouse, Some(dir.path()));
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
    assert!(!note::read(dir.path()).is_empty());
    drop(devices);
    assert_eq!((mouse.reporting(0x52), mouse.reporting(0xC3)), (0, 0));
    assert!(!dir.path().join(note::FILE).exists());
}

#[test]
fn after_a_crash_the_noted_buttons_go_back_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Fake::new(3);
    // What a program that died left: diverted in the mouse and noted on the disk.
    mouse.with(|m| {
        m.reporting.insert(0x52, 0x01);
        m.reporting.insert(0xC3, 0x11);
    });
    let id = crate::input_devices::known::device_of(&KEY, &interface(), 1);
    note::write(dir.path(), &wanted(id));
    let devices = service(&mouse, Some(dir.path()));
    wait_for("they are given back", || {
        (mouse.reporting(0x52) == 0 && mouse.reporting(0xC3) == 0).then_some(())
    });
    wait_for("the note is gone", || {
        (!dir.path().join(note::FILE).exists()).then_some(())
    });
    drop(devices);
}

#[test]
fn the_guard_gives_back_when_the_app_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Fake::new(3);
    mouse.with(|m| {
        m.reporting.insert(0x52, 0x01);
    });
    let id = crate::input_devices::known::device_of(&KEY, &interface(), 1);
    note::write(
        dir.path(),
        &BTreeMap::from([(id, BTreeMap::from([(0x52, false)]))]),
    );
    give_back_noted(&mouse, KEY, dir.path());
    assert_eq!(mouse.reporting(0x52), 0);
    assert!(!dir.path().join(note::FILE).exists());
}

#[test]
fn a_mouse_that_comes_back_is_taken_again() {
    let mouse = Fake::new(3);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
    // Switched off and on: its buttons are its own again, and it says that it is back.
    mouse.with(|m| m.reporting.clear());
    // The made-up mouse has no feature for that: the look every half minute is what finds it. Its report of a
    // lost link is the other way.
    mouse.with(|m| m.away = true);
    wait_for("the loss is seen", || {
        devices
            .button_states()
            .get(&id)
            .filter(|s| s.taken.is_empty())
            .map(|_| ())
    });
    mouse.with(|m| m.away = false);
    taken(&devices, id, 2);
    assert_eq!(mouse.reporting(0x52), 0x01);
}

#[test]
fn a_keyboard_is_never_taken() {
    let keyboard = Fake::new(0);
    let devices = service(&keyboard, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    devices.list_buttons(id);
    std::thread::sleep(Duration::from_millis(1500));
    let about_buttons = keyboard.with(|m| m.sent.iter().filter(|r| r[2] == 9).count());
    assert_eq!(about_buttons, 0);
    assert!(devices.button_states().is_empty());
}

#[test]
fn listing_changes_nothing() {
    let mouse = Fake::new(3);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.list_buttons(id);
    let state = wait_for("the buttons are named", || {
        devices
            .button_states()
            .remove(&id)
            .filter(|s| !s.buttons.is_empty())
    });
    assert!(state.taken.is_empty() && mouse.with(|m| m.reporting.is_empty()));
    assert!(state.buttons[1].movement);
}

/// The service as `dcx` and the app start it: with the data folder, before anybody says who owns the buttons.
fn started_in(mouse: &Fake, dir: &std::path::Path) -> InputDevices {
    let begin = crate::input_devices::Begin {
        open: true,
        dialogs: crate::input_devices::settings::Dialogs::REAL,
        recorded: true,
        data_dir: Some(dir),
    };
    let devices = InputDevices::begin(
        Box::new(mouse.clone()),
        KEY,
        Clock::system(),
        Arc::new(|| {}),
        &begin,
    )
    .unwrap();
    devices.listen_on(Some(Box::new(mouse.clone())));
    devices
}

#[test]
fn a_program_beside_the_app_never_gives_back_what_the_app_took() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Fake::new(3);
    mouse.with(|m| {
        m.reporting.insert(0x52, 0x01);
    });
    let id = crate::input_devices::known::device_of(&KEY, &interface(), 1);
    let noted = BTreeMap::from([(id, BTreeMap::from([(0x52, false)]))]);
    note::write(dir.path(), &noted);
    // `dcx input buttons list` while the app runs.
    let dcx = started_in(&mouse, dir.path());
    the_mouse(&dcx);
    dcx.list_buttons(id);
    wait_for("the buttons are named", || {
        dcx.button_states()
            .remove(&id)
            .filter(|s| !s.buttons.is_empty())
    });
    drop(dcx);
    assert_eq!(
        mouse.reporting(0x52),
        0x01,
        "the app's button was given back"
    );
    assert_eq!(note::read(dir.path()), noted, "the app's note was changed");
}

#[test]
fn one_unanswered_change_does_not_leave_a_button_dead() {
    let mouse = Fake::new(3);
    mouse.with(|m| m.deaf = 1);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
}

#[test]
fn a_button_that_is_never_confirmed_goes_back() {
    let mouse = Fake::new(3);
    mouse.with(|m| m.never_says = true);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(BTreeMap::from([(id, BTreeMap::from([(0x52, false)]))]));
    wait_for("it was diverted", || {
        (mouse.reporting(0x52) == 1).then_some(())
    });
    wait_for("it is given back", || {
        (mouse.reporting(0x52) == 0).then_some(())
    });
    wait_for("it is said", || {
        devices
            .button_states()
            .get(&id)
            .and_then(|s| s.problem.clone())
    });
}

#[test]
fn talking_with_one_bluetooth_mouse_leaves_the_listening_to_the_other() {
    let mouse = Fake::new(3);
    mouse.with(|m| m.two_by_bluetooth = true);
    let devices = service(&mouse, None);
    let ids = wait_for("both are on", || {
        let list = devices.snapshots();
        let on: Vec<DeviceId> = list
            .iter()
            .filter(|s| s.state == crate::input_devices::InputState::On)
            .map(|s| s.peripheral.id)
            .collect();
        (on.len() == 2).then_some(on)
    });
    let first = crate::input_devices::known::device_of(&KEY, &by_bluetooth(1), 0);
    let other = *ids.iter().find(|i| **i != first).unwrap();
    devices.watch_buttons(wanted(first));
    taken(&devices, first, 2);
    let before = mouse.with(|m| m.opened[&vec![1]]);
    let _ = devices.read_settings(other).wait();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(mouse.with(|m| m.opened[&vec![1]]), before);
}

#[cfg(unix)]
#[test]
fn the_guard_is_started_for_a_left_over_note_and_again_when_it_dies() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Fake::new(3);
    let id = crate::input_devices::known::device_of(&KEY, &interface(), 1);
    // Of a mouse that is not here: it stays noted.
    let away = DeviceId::from_bytes([9; 16]);
    let noted = BTreeMap::from([(away, BTreeMap::from([(0x52, false)]))]);
    note::write(dir.path(), &noted);
    let log = dir.path().join("started");
    let devices = InputDevices::on(
        Box::new(mouse.clone()),
        KEY,
        Clock::system(),
        Arc::new(|| {}),
        true,
    )
    .unwrap();
    *devices.shared.buttons.guard.lock().unwrap() = Some((
        "sh".into(),
        vec!["-c".to_owned(), format!("echo x >> {}", log.display())],
    ));
    devices.listen_on(Some(Box::new(mouse.clone())));
    devices.own_buttons(dir.path());
    wait_for("it is started, and again", || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        (text.lines().count() >= 2).then_some(())
    });
    let _ = id;
}

#[test]
fn a_mouse_that_does_not_answer_the_battery_question_is_still_heard() {
    let mouse = Fake::new(3);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
    mouse.with(|m| m.silent = true);
    devices.refresh();
    wait_for("the mouse is not on", || {
        let list = devices.snapshots();
        let known = list.iter().find(|s| s.peripheral.id == id)?;
        (known.state != crate::input_devices::InputState::On).then_some(())
    });
    // Its button still reports to the app, so it must still do what was chosen.
    mouse.push(0x00, &[0, 0x52]);
    let press = presses(&devices);
    assert_eq!(press[0].button, 0x52);
}

// It was off during the 30 second look, and says that it is connected again when it wakes.
#[test]
fn a_mouse_that_woke_gets_its_actions_back_at_once() {
    let mouse = Fake::new(3);
    let devices = service(&mouse, None);
    let id = the_mouse(&devices);
    devices.list_buttons(id);
    devices.watch_buttons(wanted(id));
    taken(&devices, id, 2);
    devices.watch_buttons(Wanted::new());
    taken(&devices, id, 0);
    mouse.with(|m| m.silent = true);
    devices.watch_buttons(wanted(id));
    wait_for("it is given up for now", || {
        let states = devices.button_states();
        states
            .get(&id)?
            .problem
            .as_ref()
            .filter(|p| p.contains("given back"))
            .map(|_| ())
    });
    mouse.with(|m| {
        m.silent = false;
        let mut notice = vec![0x11, 1, 4, 0, 1];
        notice.resize(20, 0);
        m.events.push_back(notice);
    });
    // Well within the half minute until the next try.
    taken(&devices, id, 2);
}
