//! An ATK, VXE or VGN mouse in the service. The bytes are those of a real VXE R1 Pro, `derived-upstream`:
//! `OpenMouse-Project/mouse-protocol` `da38edb5`, `captures/vxe-r1-pro/receiver-atk-hub.txt` (the maker's app, recorded).

use dc_core::{Freshness, LinkState, Percent, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink, Layout};

use super::*;
use crate::peripherals::Charge;

const RECEIVER: (u16, u16) = (0x3554, 0xF58A);
const FORWARD: KeyPosition = KeyPosition(4);

/// The rows of its memory, with the places they are at.
const ROWS: [(usize, &[u8]); 8] = [
    (
        0x2C,
        &[
            0xFF, 0, 0, 0x56, 0, 0xFF, 0, 0x56, 0xFF, 0, 0xFF, 0x57, 0x5C, 0xFF, 0x7C, 0x7E,
        ],
    ),
    (
        0x00,
        &[
            1, 0x54, 4, 0x51, 3, 0x52, 0, 0x55, 0, 0x55, 1, 0x54, 7, 7, 0, 0x47, 0x0F, 0x0F, 0,
            0x37,
        ],
    ),
    (
        0x14,
        &[
            0x3F, 0x3F, 0, 0xD7, 0x17, 0x17, 0, 0x27, 0x17, 0x17, 0, 0x27, 0x27, 0x27, 0, 7, 0x3F,
            0x3F, 0, 0xD7, 0x3F, 0x3F, 0, 0xD7,
        ],
    ),
    (0x4C, &[2, 0x53, 0x80, 0xD5, 5, 0x50, 0, 0x55]),
    (
        0x60,
        &[
            1, 1, 0, 0x53, 1, 2, 0, 0x52, 1, 4, 0, 0x50, 1, 8, 0, 0x4C, 1, 0x10, 0, 0x44, 2, 1, 0,
            0x52,
        ],
    ),
    (0xA9, &[4, 0x51, 0, 0x55, 6, 0x4F, 0, 0x55, 0, 0x55]),
    (0xB5, &[0, 0x55, 6, 0x4F, 1, 0x54]),
    (0x160, &[2, 0x82, 0x92, 1, 0x42, 0x92, 1, 0x69, 0, 0]),
];

/// What it is reached through.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Open,
    /// It is not there, or not allowed to start.
    Denied,
    /// It ends with the next change, after the mouse got it.
    Ends,
}

struct State {
    memory: Vec<u8>,
    /// What it says it is: CID and MID.
    numbers: [u8; 2],
    awake: bool,
    unplugged: bool,
    way: Way,
    writes: usize,
    profile: u8,
    /// The profiles it was told to use, and after how many of them it says nothing any more.
    turns: Vec<u8>,
    dies_after: usize,
    /// The receiver is pulled then, and not only the mouse is silent.
    is_pulled: bool,
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(numbers: [u8; 2]) -> Self {
        let mut memory = vec![0xFF; 0x200];
        for (at, row) in ROWS {
            memory[at..][..row.len()].copy_from_slice(row);
        }
        Self(Arc::new(Mutex::new(State {
            memory,
            numbers,
            awake: true,
            unplugged: false,
            way: Way::Open,
            writes: 0,
            profile: 0,
            turns: Vec::new(),
            dies_after: usize::MAX,
            is_pulled: false,
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

/// A report of these mice: all 17 bytes sum to 0x55.
fn sealed(command: u8, address: [u8; 2], data: &[u8]) -> Vec<u8> {
    let mut out = vec![8, command, 0, address[0], address[1]];
    out.push(data.len().try_into().unwrap());
    out.extend(data);
    out.resize(16, 0);
    out.push(out.iter().fold(0x55, |a: u8, b| a.wrapping_sub(*b)));
    out
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let place = [frame[3], frame[4]];
        let at = usize::from(u16::from_be_bytes(place));
        let length = usize::from(frame[5]);
        match frame[1] {
            3 => sealed(3, [0; 2], &[self.awake.into(), 0, 0, 0]),
            _ if !self.awake => Vec::new(),
            4 => sealed(4, [0; 2], &[80, 0, 0x0F, 0xA0]),
            0x0E => sealed(0x0E, [0; 2], &[self.profile]),
            0x0F => {
                self.profile = frame[6];
                self.turns.push(self.profile);
                if self.turns.len() == self.dies_after {
                    self.awake = self.is_pulled;
                    self.unplugged = self.is_pulled;
                }
                frame.to_vec()
            }
            // Not in the captures: a firmware and a long range that is off.
            0x12 => sealed(0x12, [0; 2], &[1, 0]),
            0x17 => sealed(0x17, [0; 2], &[0; 10]),
            0x10 => sealed(0x10, [0; 2], &[self.numbers[0], self.numbers[1], 0]),
            8 => sealed(8, place, &self.memory[at..][..length]),
            7 => {
                self.writes = self.writes.saturating_add(1);
                self.memory[at..][..length].copy_from_slice(&frame[6..][..length]);
                frame.to_vec()
            }
            other => panic!("{other:02x} is not sent"),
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
            layout: Some(Layout {
                number: 1,
                collections: vec![(0x0C, 1), (0xFF02, 2)],
            }),
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        match self.with(|m| (m.unplugged, m.way == Way::Denied)) {
            (true, _) => Err(HidError::Unplugged),
            (false, true) => Err(HidError::PermissionDenied),
            (false, false) => Ok(Box::new(Link(self.clone(), Vec::new()))),
        }
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        if self.0.with(|m| m.way == Way::Ends && m.writes > 0) {
            return Err(HidError::Os("the helper program ended".to_owned()));
        }
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if self.0.with(|m| m.unplugged) {
            return Err(HidError::Unplugged);
        }
        Ok(std::mem::take(&mut self.1))
    }
}

struct Rig {
    mouse: Mouse,
    clock: Clock,
    service: InputDevices,
    dir: tempfile::TempDir,
}

fn rig(mouse: Mouse) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    started(mouse, clock, tempfile::tempdir().unwrap())
}

fn started(mouse: Mouse, clock: Clock, dir: tempfile::TempDir) -> Rig {
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    Rig {
        mouse,
        clock,
        service,
        dir,
    }
}

impl Rig {
    fn one(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set(self.one().peripheral.id, setting).wait()
    }

    fn set_key(&self, to: KeyChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        let id = self.one().peripheral.id;
        self.service.set_key(id, FORWARD, to).wait()
    }
}

#[test]
fn a_real_r1_pro_is_shown_changed_and_put_back() {
    let rig = rig(Mouse::new([2, 8]));
    let one = rig.one();
    assert_eq!(one.state, InputState::On);
    assert_eq!(one.peripheral.name.as_deref(), Some("VXE R1 PRO"));
    let level = one.battery().and_then(Reading::value).unwrap();
    assert_eq!(level.charge, Charge::Percent(Percent::new(80).unwrap()));
    assert!(one.left_alone().is_none());
    let old = rig.mouse.with(|m| m.memory.clone());

    assert_eq!(
        rig.set(InputSetting::PollingRate(500)),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(rig.mouse.with(|m| m.memory[..2].to_vec()), [2, 0x53]);
    assert_eq!(
        rig.set(InputSetting::PollingRate(1000)),
        Ok(WriteOutcome::Confirmed)
    );
    let Some(Reading::Value { value, .. }) = rig
        .one()
        .settings
        .unwrap()
        .values
        .remove(&InputField::StageColours)
    else {
        panic!("it has colours");
    };
    let InputSetting::StageColours(before) = value.shown().clone() else {
        panic!("another setting");
    };
    let mut colours = before.clone();
    *colours.last_mut().unwrap() = Colour { r: 1, g: 2, b: 3 };
    for colours in [colours, before] {
        let set = rig.set(InputSetting::StageColours(colours));
        assert_eq!(set, Ok(WriteOutcome::Confirmed));
    }
    assert_eq!(rig.mouse.with(|m| m.memory.clone()), old);
    let stroke = KeyChange::Key(KeyStroke::new(0, 4).unwrap());
    assert_eq!(rig.set_key(stroke), Ok(WriteOutcome::Confirmed));
    assert_ne!(rig.mouse.with(|m| m.memory.clone()), old);
    let back = rig.service.restore_keys(rig.one().peripheral.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    // The buttons are as they were; bytes of a key that no button plays may stay.
    assert_eq!(rig.mouse.with(|m| m.memory[..0x100].to_vec()), old[..0x100]);
}

#[test]
fn a_sleeping_mouse_and_an_unplugged_receiver_show_nothing_as_current() {
    let rig = rig(Mouse::new([2, 8]));
    rig.mouse.with(|m| m.awake = false);
    rig.clock.advance(61_000);
    let wrote = rig.set(InputSetting::PollingRate(500));
    assert!(wrote.is_err(), "{wrote:?}");
    assert_eq!(rig.mouse.with(|m| m.writes), 0);
    rig.service.refresh();
    tests::settle(&rig.service);
    let one = rig.one();
    assert_eq!(one.state, InputState::Off);
    assert!(!matches!(one.peripheral.link, LinkState::Connected { .. }));

    rig.mouse.with(|m| m.unplugged = true);
    rig.service.refresh();
    tests::settle(&rig.service);
    assert!(rig.set(InputSetting::PollingRate(500)).is_err());
    assert_eq!(rig.mouse.with(|m| m.writes), 0);
}

#[test]
fn a_mouse_the_makers_list_does_not_name_shows_its_battery_and_takes_nothing() {
    let rig = rig(Mouse::new([9, 200]));
    let one = rig.one();
    assert!(one.battery().and_then(Reading::value).is_some());
    assert!(one.settings.is_none_or(|s| s.offers.is_empty()));
    assert!(rig.set(InputSetting::PollingRate(500)).is_err());
    assert!(rig.set_key(KeyChange::Off).is_err());
    assert_eq!(rig.mouse.with(|m| m.writes), 0);
}

// The program that asks the mouse ends, is refused or does not start: that is no answer of the mouse.
#[test]
fn a_change_on_the_way_when_the_helper_ends_is_neither_done_nor_not_done() {
    let rig = rig(Mouse::new([2, 8]));
    let id = rig.one().peripheral.id;
    rig.service.read_settings(id).wait().unwrap();
    rig.mouse.with(|m| m.way = Way::Ends);
    let outcome = rig.set(InputSetting::PollingRate(500));
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.mouse.with(|m| m.writes), 1, "sent once");
    // The old value is still known, and is not shown as what the mouse has now.
    let settings = rig.one().settings.unwrap();
    let rate = settings.values.get(&InputField::PollingRate).unwrap();
    let Reading::Value { value, freshness } = rate else {
        panic!("{rate:?}");
    };
    assert_eq!(value.shown(), &InputSetting::PollingRate(1000));
    assert!(matches!(freshness, Freshness::Stale { .. }));
    // It does not start at all: nothing was sent, and the reason is said.
    rig.mouse.with(|m| m.way = Way::Denied);
    assert!(rig.set(InputSetting::PollingRate(250)).is_err());
    assert_eq!(rig.mouse.with(|m| m.writes), 1);
}

// Linux and macOS: `sends_keys_too`.
#[cfg(not(windows))]
#[test]
fn a_mouse_that_is_left_alone_says_why_and_what_is_on_its_interface() {
    let mouse = Mouse::new([2, 8]);
    mouse.with(|m| m.way = Way::Denied);
    let rig = rig(mouse);
    let one = rig.one();
    assert_eq!(one.left_alone(), Some(SENDS_KEYS_TOO));
    let reason = SENDS_KEYS_TOO.to_owned();
    assert_eq!(one.battery(), Some(&Reading::Unsupported { reason }));
    let refused = rig.set(InputSetting::PollingRate(500));
    assert_eq!(
        refused,
        Err(ApiError::Refused {
            reason: SENDS_KEYS_TOO
        })
    );
    let report = rig.service.check(one.peripheral.id).wait().unwrap();
    assert!(
        report.text.contains("interface 1 has 000c:0001, ff02:0002"),
        "{}",
        report.text
    );
    assert!(report.first_line.starts_with(SENDS_KEYS_TOO));
    // No rule file would help, so none is named.
    assert!(!report.text.contains("rule"));
}

fn rate(hertz: u16) -> InputSetting {
    InputSetting::PollingRate(hertz)
}

impl Rig {
    fn keep(&self) -> Result<SentNote, ApiError> {
        let id = self.one().peripheral.id;
        self.service.send_unread(id, Sending::Keep).wait()
    }

    fn can_keep(&self) -> bool {
        self.service.can_keep(self.one().peripheral.id)
    }

    /// The program is started again, with the same mouse and folder.
    fn again(self) -> Self {
        let Self {
            mouse,
            clock,
            service,
            dir,
        } = self;
        drop(service);
        started(mouse, clock, dir)
    }
}

#[test]
fn a_change_is_kept_by_another_profile_and_back_and_only_when_asked() {
    let rig = rig(Mouse::new([2, 8]));
    rig.mouse.with(|m| m.profile = 2);
    assert!(!rig.can_keep() && rig.keep().is_err());
    assert_eq!(rig.set(rate(500)), Ok(WriteOutcome::Confirmed));
    assert!(rig.can_keep());
    assert_eq!(rig.mouse.with(|m| m.turns.clone()), [] as [u8; 0]);
    let before = rig.mouse.with(|m| m.memory.clone());
    assert_eq!(rig.keep().unwrap().what, Sending::Keep);
    assert_eq!(
        rig.mouse.with(|m| (m.turns.clone(), m.profile)),
        (vec![0, 2], 2)
    );
    assert_eq!(rig.mouse.with(|m| m.memory.clone()), before);
    assert_eq!(turning::left_in(rig.dir.path()), 0);
    // Until the next change there is nothing to keep.
    assert!(!rig.can_keep());
}

#[test]
fn a_mouse_that_does_not_need_it_or_does_not_say_its_profile_has_no_button() {
    // An F1 Pro Max keeps its changes by itself.
    for (numbers, profile) in [([2, 37], 0), ([2, 8], 7)] {
        let rig = rig(Mouse::new(numbers));
        rig.mouse.with(|m| m.profile = profile);
        assert_eq!(rig.set(rate(500)), Ok(WriteOutcome::Confirmed));
        assert!(!rig.can_keep() && rig.keep().is_err(), "{numbers:?}");
        assert_eq!(rig.mouse.with(|m| m.turns.clone()), [] as [u8; 0]);
    }
}

// It is written down before it is sent, and put right when the mouse is there again: by the same program, or by the next one.
#[test]
fn a_mouse_that_was_cut_off_in_between_gets_its_profile_back() {
    let rig = rig(Mouse::new([2, 8]));
    assert_eq!(rig.set(rate(500)), Ok(WriteOutcome::Confirmed));
    rig.mouse.with(|m| m.dies_after = 1);
    let end = rig.keep();
    let Err(ApiError::Refused { reason }) = &end else {
        panic!("{end:?}");
    };
    assert!(reason.contains("can still use another profile"), "{reason}");
    assert_eq!(turning::left_in(rig.dir.path()), 1);
    rig.mouse.with(|m| m.awake = true);
    assert_eq!(rig.mouse.with(|m| m.profile), 1);
    let rig = rig.again();
    rig.service.refresh();
    tests::settle(&rig.service);
    assert_eq!(rig.mouse.with(|m| m.profile), 0);
    assert_eq!(turning::left_in(rig.dir.path()), 0);
}

// The link drops between the two changes of the profile, and the mouse comes back after a minute, to the same program.
#[test]
fn a_receiver_that_was_pulled_in_between_is_put_right_when_it_is_back() {
    let rig = rig(Mouse::new([2, 8]));
    assert_eq!(rig.set(rate(500)), Ok(WriteOutcome::Confirmed));
    rig.mouse.with(|m| (m.dies_after, m.is_pulled) = (1, true));
    let id = rig.one().peripheral.id;
    let end = rig.service.send_unread(id, Sending::Keep).wait();
    let Err(ApiError::Refused { reason }) = &end else {
        panic!("{end:?}");
    };
    assert!(reason.starts_with("not confirmed: "), "{reason}");
    // It is never told as done.
    assert_eq!(rig.service.last_sent(id), None);
    assert_eq!(turning::left_in(rig.dir.path()), 1);
    rig.service.refresh();
    tests::settle(&rig.service);
    assert_eq!(rig.mouse.with(|m| (m.profile, m.turns.len())), (1, 1));

    rig.clock.advance(60_000);
    rig.mouse.with(|m| m.unplugged = false);
    rig.service.refresh();
    tests::settle(&rig.service);
    rig.service.listed().wait().unwrap();
    assert_eq!(rig.mouse.with(|m| (m.profile, m.turns.len())), (0, 2));
    assert_eq!(turning::left_in(rig.dir.path()), 0);
}

#[test]
fn a_profile_that_the_person_chose_meanwhile_stays() {
    let rig = rig(Mouse::new([2, 8]));
    assert_eq!(rig.set(rate(500)), Ok(WriteOutcome::Confirmed));
    rig.mouse.with(|m| m.dies_after = 1);
    assert!(rig.keep().is_err());
    rig.mouse.with(|m| (m.awake, m.profile) = (true, 3));
    let rig = rig.again();
    rig.service.refresh();
    tests::settle(&rig.service);
    assert_eq!(rig.mouse.with(|m| (m.profile, m.turns.len())), (3, 1));
    assert_eq!(turning::left_in(rig.dir.path()), 0);
}

#[test]
fn without_a_place_to_write_it_down_nothing_is_sent() {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let mouse = Mouse::new([2, 8]);
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots().remove(0).peripheral.id;
    clock.advance(2_000);
    let _ = service.set(id, rate(500)).wait();
    assert!(!service.can_keep(id));
    assert!(service.send_unread(id, Sending::Keep).wait().is_err());
    assert_eq!(mouse.with(|m| m.turns.clone()), [] as [u8; 0]);
}
