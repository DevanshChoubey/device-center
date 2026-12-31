//! An Apex Pro Gen 3 through the whole service, with the real conversations. The keyboard is synthetic: it does what the source says of its firmware
//! (`dc-protocol`, `input/steelseries/analog.rs`).

use dc_core::Timestamp;
use dc_core::input_keys::{KeyStroke, PressDepth};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const A: KeyPosition = KeyPosition(0x04);
const CAPS: KeyPosition = KeyPosition(0x39);

/// What a key does and how it reacts when the keyboard gets power: five bytes, then where it is pressed and let go, its mode and its distance. Then
/// what its second press does, where that starts and ends, whether it is guarded and by how much.
fn first(key: u8) -> [u8; 18] {
    [
        0x51, key, 0, 0, 0, 50, 46, 0, 2, 0, 0, 0, 0, 0, 255, 255, 0, 20,
    ]
}

fn plugged_in() -> Vec<[u8; 18]> {
    (0..=u8::MAX).map(first).collect()
}

struct State {
    keys: Vec<[u8; 18]>,
    lasts: [u8; 4],
    /// Whether it knows the second press and the guard.
    deeper: bool,
    firmware: Option<u16>,
    asked: usize,
    /// What its lights were told: a colour for each key, or nothing for its own.
    lights: std::collections::BTreeMap<u8, [u8; 3]>,
}

#[derive(Clone)]
struct Keyboard(Arc<Mutex<State>>);

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        self.asked = self.asked.saturating_add(1);
        let command = frame[1];
        if command == 0x3A {
            for key in frame[3..].chunks(4).take(frame[2].into()) {
                self.lights.insert(key[0], key[1..].try_into().unwrap());
            }
            return Vec::new();
        }
        if command == 0x3B {
            self.lights.clear();
            return Vec::new();
        }
        let second = matches!(command & 0x7F, 0x63 | 0x33) && frame[2] == 2;
        if !self.deeper && (second || matches!(command & 0x7F, 0x35..=0x37)) {
            return Vec::new();
        }
        if command & 0x7F == 0x37 {
            let mut answer = vec![0];
            if command & 0x80 == 0 {
                self.lasts.copy_from_slice(&frame[2..6]);
            }
            answer.extend_from_slice(&self.lasts);
            answer.resize(65, 0);
            return answer;
        }
        let (rest, each, at): (_, usize, usize) = match command & 0x7F {
            0x63 if second => (&frame[3..], 5, 9),
            0x33 if second => (&frame[3..], 2, 14),
            0x35 => (&frame[2..], 1, 16),
            0x36 => (&frame[2..], 1, 17),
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
        lasts: 500_u32.to_le_bytes(),
        deeper: true,
        firmware,
        asked: 0,
        lights: std::collections::BTreeMap::new(),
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

#[test]
fn a_second_press_and_a_guard_are_changed_and_the_copy_has_them() {
    let (keyboard, service, clock, id, _dir) = rig(Some(0x0416));
    service.read_keys(id).wait().unwrap();
    let now = keys(&service);
    let of = |keys: &InputKeys, key| *keys.deeper.as_ref().unwrap().of(key).unwrap();
    assert_eq!(of(&now, A).second, SecondPress::Bottom);
    assert_eq!(now.deeper_before, None, "nothing was changed yet");
    // The keys as they are on the keyboard are not counted twice.
    assert!(now.physical().all(|o| !o.name.starts_with("Layer")));
    let second = |tenths: u16| DeeperChange::Second(Some(PressDepth(tenths * 10)));
    let refused = |end: Result<WriteOutcome, ApiError>, why: &str| {
        assert!(
            matches!(&end, Err(ApiError::Refused { reason }) if reason.contains(why)),
            "{end:?}"
        );
    };
    // The first press is at 1.9 mm.
    refused(service.set_deeper(id, A, second(19)).wait(), "further down");
    let done = Ok(WriteOutcome::Confirmed);
    for change in [
        second(30),
        DeeperChange::Guard(true),
        DeeperChange::By(PressDepth(150)),
        DeeperChange::Lasts(250),
    ] {
        clock.advance(2_000);
        assert_eq!(service.set_deeper(id, A, change).wait(), done, "{change:?}");
    }
    let now = keys(&service);
    let a = of(&now, A);
    assert_eq!(
        (a.second, a.guarded, a.by),
        (
            SecondPress::At(PressDepth(300)),
            true,
            Some(PressDepth(150))
        )
    );
    assert_eq!(now.deeper.as_ref().unwrap().lasts, 250);
    let before = now.deeper_before.as_ref().unwrap();
    assert_eq!(
        (before.of(A).unwrap().second, before.lasts),
        (SecondPress::Bottom, 500)
    );
    // The first press, of one key or several, does not go below the second without a word.
    let deep = DepthChange::To(PressDepth(300));
    refused(service.set_depth(id, A, deep).wait(), "second press");
    let both = KeySet::of([A, CAPS]).unwrap();
    refused(
        service.set_depths(id, both, deep).wait(),
        "A: a second press",
    );
    assert_eq!(keyboard.0.lock().unwrap().keys[4][5], 50);
    // What the second press does.
    clock.advance(2_000);
    let place = KeyPosition::in_layer(1, 0x04);
    let esc = KeyChange::Key(KeyStroke::new(0, 0x29).unwrap());
    assert_eq!(service.set_key(id, place, esc).wait(), done);
    assert_eq!(keys(&service).changed[0].position, place);
    clock.advance(2_000);
    assert_eq!(service.restore_keys(id).wait(), done);
    let state = keyboard.0.lock().unwrap();
    assert_eq!(
        (&state.keys, state.lasts),
        (&plugged_in(), 500_u32.to_le_bytes())
    );
}

#[test]
fn a_keyboard_that_does_not_know_a_second_press_has_the_rest() {
    let (keyboard, service, _clock, id, _dir) = rig(Some(0x0416));
    keyboard.0.lock().unwrap().deeper = false;
    service.read_keys(id).wait().unwrap();
    assert_eq!(keys(&service).deeper, None);
    let end = service.set_deeper(id, A, DeeperChange::Guard(true)).wait();
    assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    let deeper = DepthChange::To(PressDepth(80));
    assert_eq!(
        service.set_depth(id, A, deeper).wait(),
        Ok(WriteOutcome::Confirmed)
    );
}

#[test]
fn its_lights_are_told_and_it_shows_its_own_again() {
    let (keyboard, service, _clock, id, _dir) = rig(Some(0x0416));
    let told = |service: &InputDevices| service.snapshots()[0].told_lights;
    assert_eq!(told(&service), ToldLights::NotLooked);
    // It has no settings to show; the firmware is looked at all the same, and nothing is asked for that.
    let read = service.read_settings(id).wait();
    assert!(
        matches!(read, Err(ApiError::NotSupported { .. })),
        "{read:?}"
    );
    assert_eq!(told(&service), ToldLights::Can { own_tried: true });
    assert_eq!(keyboard.0.lock().unwrap().asked, 0);

    let wanted = Colour { r: 255, g: 0, b: 0 };
    service.tell_lights(id, Lights::One(wanted)).wait().unwrap();
    let lights = keyboard.0.lock().unwrap().lights.clone();
    assert_eq!(lights.len(), 113);
    assert!(lights.values().all(|c| *c == [255, 0, 0]));
    assert_eq!(service.snapshots()[0].settings, None, "nothing is claimed");
    service.tell_lights(id, Lights::Own).wait().unwrap();
    let state = keyboard.0.lock().unwrap();
    assert!(state.lights.is_empty());
    assert_eq!(state.asked, 9, "eight reports for all keys, and one");
}

#[test]
fn with_another_firmware_its_lights_are_told_nothing() {
    let (keyboard, service, _clock, id, _dir) = rig(Some(0x0408));
    let _ = service.read_settings(id).wait();
    let told = service.snapshots()[0].told_lights;
    assert!(matches!(told, ToldLights::Cannot(why) if why.contains("4.16.8")));
    let end = service.tell_lights(id, Lights::Own).wait();
    assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    assert_eq!(keyboard.0.lock().unwrap().asked, 0);
}

#[test]
fn a_ready_set_goes_on_and_every_byte_goes_back() {
    let (keyboard, service, clock, id, _dir) = rig(Some(0x0416));
    keyboard.0.lock().unwrap().keys[0x1A][5..9].copy_from_slice(&[70, 60, 0, 5]);
    let before = keyboard.0.lock().unwrap().keys.clone();
    let _time = super::tests_ready::Ticking::with(&clock);
    let done = Ok(WriteOutcome::Confirmed);
    for set in ReadySet::ALL {
        assert_eq!(service.use_ready_set(id, set).wait(), done, "{set:?}");
        let state = keys(&service).ready.unwrap();
        assert!(state.whole && state.missing.is_empty());
        assert_eq!(service.leave_ready_set(id).wait(), done, "{set:?}");
        assert!(keyboard.0.lock().unwrap().keys == before, "{set:?}");
    }
}

#[test]
fn a_ready_set_that_was_forgotten_without_power_is_not_in_use() {
    let (keyboard, service, clock, id, _dir) = rig(Some(0x0416));
    let _time = super::tests_ready::Ticking::with(&clock);
    let done = Ok(WriteOutcome::Confirmed);
    let set = ReadySet::QuickSteps;
    assert_eq!(service.use_ready_set(id, set).wait(), done);
    keyboard.0.lock().unwrap().keys = plugged_in();
    // One of its keys gets something else after that.
    let by_hand = DepthChange::To(PressDepth(120));
    // The memory has rested; how fast the thread above ticks depends on the computer.
    clock.advance(10_000);
    assert_eq!(service.set_depth(id, A, by_hand).wait(), done);
    assert_eq!(keys(&service).ready, None);
    let back = service.leave_ready_set(id).wait();
    assert!(matches!(back, Err(ApiError::Refused { .. })), "{back:?}");
    // A set after it saves what the keys have now, and not what they had before the first.
    let before = keyboard.0.lock().unwrap().keys.clone();
    assert_eq!(service.use_ready_set(id, set).wait(), done);
    assert_eq!(service.leave_ready_set(id).wait(), done);
    assert_eq!(keyboard.0.lock().unwrap().keys, before);
}
