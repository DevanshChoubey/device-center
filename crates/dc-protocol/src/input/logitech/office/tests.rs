//! Every report here is synthetic, laid out as `docs/input-id-audit.md` describes (derived-upstream, 2026-12-24: Solaar
//! e7304c4c `lib/logitech_receiver/settings_templates.py`, logiops d3a6685e, `OpenLogi` 7e4aa67d, Linux 204d9a62). None was
//! captured from a device.

use proptest::prelude::*;

use super::*;
use crate::input::logitech::ROOT;
use crate::input::settings::{self, Dialog};
use crate::input::{Family, Model, find, guard};

/// An MX Master 3S on Bluetooth, a Bolt receiver, and an MX Keys S on Bluetooth.
const MOUSE: u16 = 0xB034;
const BOLT: u16 = 0xC548;
const KEYS: u16 = 0xB378;

/// A device with these features and what each of them holds: the bytes its question gives.
#[derive(Debug, Clone)]
struct Fake {
    features: Vec<(u16, Vec<u8>)>,
    /// Whether it takes what is written.
    obeys: bool,
    written: Vec<(u16, Vec<u8>)>,
}

fn fake(features: &[(u16, &[u8])]) -> Fake {
    let own = features.iter().map(|(f, v)| (*f, v.to_vec()));
    Fake {
        features: own.collect(),
        obeys: true,
        written: Vec::new(),
    }
}

impl Fake {
    fn held(&mut self, feature: u16) -> &mut Vec<u8> {
        let all = &mut self.features;
        &mut all.iter_mut().find(|(f, _)| *f == feature).unwrap().1
    }

    fn params(&mut self, index: u8, function: u8, p: &[u8]) -> Vec<u8> {
        if index == ROOT {
            let wanted = u16::from_be_bytes([p[0], p[1]]);
            let at = self.features.iter().position(|(f, _)| *f == wanted);
            return match function {
                1 => vec![4, 5, p[2]],
                _ => vec![at.map_or(0, |i| u8::try_from(i.saturating_add(1)).unwrap())],
            };
        }
        let (feature, held) = self.features[usize::from(index).saturating_sub(1)].clone();
        match (feature, function) {
            // What the wheel can do: turn round, and switch between steps and free.
            (HIRES_WHEEL, 0) => vec![15, 0x0C],
            (SMART_SHIFT | POINTER_SPEED | FN_KEYS | FN_KEYS_2 | HOSTS_INFO, 0)
            | (SMART_SHIFT_ENHANCED | HIRES_WHEEL | THUMB_WHEEL, 1) => held,
            (FN_KEYS_HOSTS, 0) => {
                assert_eq!(p[0], THIS_HOST);
                held
            }
            _ => {
                self.written.push((feature, p[..3].to_vec()));
                if self.obeys {
                    self.write(feature, p);
                }
                vec![0]
            }
        }
    }

    fn write(&mut self, feature: u16, p: &[u8]) {
        let held = self.held(feature);
        match feature {
            // 0 leaves a value as it is.
            SMART_SHIFT | SMART_SHIFT_ENHANCED => {
                for (now, new) in held.iter_mut().zip(p).filter(|(_, new)| **new != 0) {
                    *now = *new;
                }
            }
            // Which computer, then the state. A number for "this one" is the one it has.
            FN_KEYS_HOSTS if p[0] == held[0] || p[0] == THIS_HOST => held[1] = p[1],
            FN_KEYS_HOSTS => {}
            POINTER_SPEED => *held = p[..2].to_vec(),
            _ => {
                let length = held.len();
                held.copy_from_slice(&p[..length]);
            }
        }
    }

    /// The answer to a report, in the length it has on that way.
    fn answer(&mut self, q: &[u8]) -> Vec<u8> {
        let params = self.params(q[2], q[3] >> 4, &q[4..]);
        let mut report = vec![0x11, q[1], q[2], q[3]];
        report.extend(params);
        report.resize(20, 0);
        report
    }
}

fn model(product: u16) -> &'static Model {
    find(0x046D, product).unwrap()
}

fn run(mut talk: Box<dyn Dialog>, product: u16, fake: &mut Fake) -> Settings {
    let mut answer = Vec::new();
    for _ in 0..200 {
        let Some(next) = talk.next() else {
            return talk.settings();
        };
        if let Some(frame) = next.frame {
            assert!(guard::allowed(Family::Logitech, frame.bytes()));
            assert!(model(product).channel.kind_of(frame.bytes()).is_some());
            answer = fake.answer(frame.bytes());
        }
        talk.answer(&answer);
    }
    panic!("never ends");
}

fn slot(product: u16) -> u8 {
    if product == BOLT { 2 } else { 0 }
}

fn read_of(product: u16, fake: &mut Fake) -> Settings {
    run(
        settings::read(model(product), slot(product)).unwrap(),
        product,
        fake,
    )
}

/// Asks for a change, as the service does: after reading.
fn set(product: u16, fake: &mut Fake, setting: &InputSetting) -> Option<Settings> {
    let known = read_of(product, fake);
    let change = settings::change(model(product), slot(product), &known, setting)?;
    Some(run(change, product, fake))
}

fn value(settings: &Settings, field: InputField) -> Option<InputSetting> {
    let mut all = settings.values.iter();
    all.find(|(f, _)| *f == field)
        .and_then(|(_, v)| v.clone().ok())
}

fn mouse() -> Fake {
    fake(&[
        (SMART_SHIFT, &[2, 16, 16]),
        (HIRES_WHEEL, &[2, 0, 0]),
        (THUMB_WHEEL, &[0, 0]),
    ])
}

#[test]
fn a_mouse_says_all_it_has_and_nothing_it_has_not() {
    let settings = read_of(MOUSE, &mut mouse());
    let now: Vec<_> = settings
        .values
        .iter()
        .map(|(_, v)| v.clone().unwrap())
        .collect();
    assert_eq!(
        now,
        [
            InputSetting::Wheel(dc_core::input::WheelMode::Steps),
            InputSetting::WheelRelease(16),
            InputSetting::ScrollReversed(false),
            InputSetting::ThumbWheelReversed(false),
        ]
    );
    // Nobody was seen to change them this way.
    let fields: Vec<InputField> = settings.offers.iter().map(|o| o.field).collect();
    assert_eq!(settings.not_tried, fields);
    assert!(settings.offers.iter().all(|o| o.read_only.is_none()));
    let none = read_of(MOUSE, &mut fake(&[]));
    assert_eq!((none.offers.len(), none.values.len()), (0, 0));
}

// The bytes: Solaar `settings_templates.py` L471-L476, L526-L531, L698-L742; logiops `SmartShift.cpp`, `ThumbWheel.cpp`.
#[test]
fn a_change_of_a_wheel_writes_that_and_leaves_the_rest() {
    for (setting, feature, bytes) in [
        (InputSetting::WheelRelease(30), SMART_SHIFT, [0, 30, 0]),
        (
            InputSetting::WheelRelease(NEVER_FREED),
            SMART_SHIFT,
            [0, 255, 0],
        ),
        // It counts finely, and goes on doing so.
        (InputSetting::ScrollReversed(true), HIRES_WHEEL, [6, 0, 0]),
        (
            InputSetting::ThumbWheelReversed(true),
            THUMB_WHEEL,
            [0, 1, 0],
        ),
    ] {
        for product in [MOUSE, BOLT] {
            let mut fake = mouse();
            let after = set(product, &mut fake, &setting).unwrap();
            assert_eq!(fake.written, [(feature, bytes.to_vec())]);
            assert_eq!(value(&after, setting.field()), Some(setting.clone()));
        }
    }
    let mut enhanced = fake(&[(SMART_SHIFT_ENHANCED, &[1, 10, 50])]);
    set(MOUSE, &mut enhanced, &InputSetting::WheelRelease(9)).unwrap();
    assert_eq!(enhanced.written, [(SMART_SHIFT_ENHANCED, vec![0, 9, 0])]);
    assert_eq!(enhanced.held(SMART_SHIFT_ENHANCED), &[1, 9, 50]);
}

#[test]
fn a_device_that_keeps_its_value_says_so() {
    let mut fake = mouse();
    fake.obeys = false;
    let after = set(MOUSE, &mut fake, &InputSetting::WheelRelease(30)).unwrap();
    assert_eq!(fake.written.len(), 1);
    let kept = Some(InputSetting::WheelRelease(16));
    assert_eq!(value(&after, InputField::WheelRelease), kept);
}

#[test]
fn a_speed_the_sources_do_not_agree_on_is_read_and_not_offered() {
    let mut fake = fake(&[(SMART_SHIFT, &[2, 80, 16])]);
    let settings = read_of(MOUSE, &mut fake);
    assert_eq!(
        value(&settings, InputField::WheelRelease),
        Some(InputSetting::WheelRelease(80))
    );
    let last = settings.offers.last().unwrap();
    assert_eq!(last.read_only.as_deref(), Some(NO_WAY_BACK));
    // Not even a good one: the speed it has could not be put back.
    for wrong in [30, 80] {
        assert_eq!(
            set(MOUSE, &mut fake, &InputSetting::WheelRelease(wrong)),
            None
        );
    }
    assert_eq!(fake.written, []);
    let mut usual = mouse();
    for wrong in [0, 1, 50, 80, 254] {
        let setting = InputSetting::WheelRelease(wrong);
        assert_eq!(set(MOUSE, &mut usual, &setting), None, "{wrong}");
    }
    assert_eq!(usual.written, []);
}

#[test]
fn a_wheel_another_program_has_can_only_be_read() {
    for held in [[3, 0, 0], [2, 1, 0], [0x0A, 0, 0]] {
        let mut fake = fake(&[(HIRES_WHEEL, &held), (THUMB_WHEEL, &[1, 1])]);
        let settings = read_of(MOUSE, &mut fake);
        let why: Vec<_> = settings
            .offers
            .iter()
            .map(|o| o.read_only.as_deref())
            .collect();
        assert_eq!(why, [Some(TAKEN), Some(TAKEN)]);
        assert_eq!(
            set(MOUSE, &mut fake, &InputSetting::ScrollReversed(true)),
            None
        );
        assert_eq!(
            set(MOUSE, &mut fake, &InputSetting::ThumbWheelReversed(false)),
            None
        );
        assert_eq!(fake.written, []);
    }
}

// Solaar `settings_templates.py` L272-L297: the state is after the host; 1 is the special function first.
#[test]
fn the_f_keys_are_changed_for_the_computer_the_keyboard_is_with() {
    for product in [KEYS, BOLT] {
        let mut keys = fake(&[(HOSTS_INFO, &[1, 8, 3, 1]), (FN_KEYS_HOSTS, &[1, 1, 1, 1])]);
        let now = value(&read_of(product, &mut keys), InputField::FnKeysFirst);
        assert_eq!(now, Some(InputSetting::FnKeysFirst(false)));
        let after = set(product, &mut keys, &InputSetting::FnKeysFirst(true)).unwrap();
        assert_eq!(keys.written, [(FN_KEYS_HOSTS, vec![1, 0, 0])]);
        let wanted = Some(InputSetting::FnKeysFirst(true));
        assert_eq!(value(&after, InputField::FnKeysFirst), wanted);
    }
    for feature in [FN_KEYS, FN_KEYS_2] {
        let mut keys = fake(&[(feature, &[0, 1])]);
        set(BOLT, &mut keys, &InputSetting::FnKeysFirst(false)).unwrap();
        assert_eq!(keys.written, [(feature, vec![1, 0, 0])]);
    }
}

#[test]
fn a_keyboard_that_does_not_make_sense_offers_no_f_keys() {
    // The number of a computer it does not have; a state that is neither; the state for another computer.
    for (hosts, state) in [
        ([1, 8, 3, 3], [3, 1, 1]),
        ([1, 8, 3, 0], [0, 2, 1]),
        ([1, 8, 3, 0], [1, 1, 1]),
    ] {
        let mut keys = fake(&[(HOSTS_INFO, &hosts), (FN_KEYS_HOSTS, &state)]);
        assert_eq!(read_of(KEYS, &mut keys).offers, []);
    }
    // One that cannot say its computer is asked with the number for "this one", as both sources do.
    let mut keys = fake(&[(FN_KEYS_HOSTS, &[0, 1, 1])]);
    set(KEYS, &mut keys, &InputSetting::FnKeysFirst(true)).unwrap();
    assert_eq!(keys.written, [(FN_KEYS_HOSTS, vec![THIS_HOST, 0, 0])]);
}

// 268 is what an MX Ergo said (Solaar `docs/devices/MX Ergo Multi-Device Trackball 406F.txt` L44-L47): 1.046875 times.
#[test]
fn a_pointer_speed_is_a_percentage_of_the_usual_one() {
    let mut ergo = fake(&[(POINTER_SPEED, &[0x01, 0x0C])]);
    let now = value(&read_of(0xB01D, &mut ergo), InputField::PointerSpeed);
    assert_eq!(now, Some(InputSetting::PointerSpeed(105)));
    let after = set(0xB01D, &mut ergo, &InputSetting::PointerSpeed(150)).unwrap();
    assert_eq!(ergo.written, [(POINTER_SPEED, vec![0x01, 0x80, 0])]);
    let wanted = Some(InputSetting::PointerSpeed(150));
    assert_eq!(value(&after, InputField::PointerSpeed), wanted);
    let mut silent = fake(&[(POINTER_SPEED, &[0, 0])]);
    assert_eq!(read_of(0xB01D, &mut silent).offers, []);
}

#[test]
fn every_pointer_speed_that_is_offered_comes_back_as_it_was_asked_for() {
    let (min, max, step) = PERCENT;
    for wanted in (min..=max).step_by(step.into()) {
        assert_eq!(speed(wanted).and_then(percent), Some(wanted));
    }
}

#[test]
fn what_takes_a_wheel_over_is_never_a_report_of_ours() {
    use crate::input::Frame;
    use crate::input::logitech::wire::short;
    let refused = |feature, number, params| {
        let report = short(1, 9, number, params);
        assert!(
            Frame::logitech(feature, report).is_err(),
            "{feature:04x} {params:?}"
        );
    };
    // Its turns to a program; a bit no source agrees on; more than one byte.
    for mode in [[1, 0, 0], [5, 0, 0], [8, 0, 0], [4, 1, 0]] {
        refused(HIRES_WHEEL, 2, mode);
    }
    refused(THUMB_WHEEL, 2, [1, 0, 0]);
    // A mode and a speed in one; the force; a speed between.
    refused(SMART_SHIFT, 1, [1, 20, 0]);
    refused(SMART_SHIFT_ENHANCED, 2, [0, 0, 50]);
    refused(SMART_SHIFT, 1, [0, 50, 0]);
    // The names of the computers, and another one of them.
    refused(HOSTS_INFO, 1, [0, 0, 0]);
    refused(HOSTS_INFO, 3, [0, 0, 0]);
    refused(FN_KEYS_HOSTS, 0, [1, 0, 0]);
    refused(FN_KEYS_HOSTS, 1, [4, 0, 0]);
    refused(POINTER_SPEED, 1, [0, 0x20, 0]);
}

proptest! {
    #[test]
    fn any_answers_end_the_conversation_and_give_no_wrong_value(
        held in prop::collection::vec(any::<u8>(), 4..=4),
        enhanced in any::<bool>(),
    ) {
        let wheel = if enhanced { SMART_SHIFT_ENHANCED } else { SMART_SHIFT };
        let features = [wheel, HIRES_WHEEL, THUMB_WHEEL, POINTER_SPEED, HOSTS_INFO, FN_KEYS_HOSTS];
        let all: Vec<(u16, &[u8])> = features.iter().map(|f| (*f, &held[..])).collect();
        let settings = read_of(BOLT, &mut fake(&all));
        for (field, value) in &settings.values {
            match value {
                Ok(InputSetting::WheelRelease(speed)) => prop_assert_ne!(*speed, 0),
                Ok(InputSetting::PointerSpeed(percent)) => {
                    let raw = u32::from(u16::from_be_bytes([held[0], held[1]]));
                    let shown = u32::from(*percent).saturating_mul(256);
                    // Within half a percent of what the device said.
                    prop_assert!(shown.abs_diff(raw.saturating_mul(100)) <= 128);
                }
                Ok(other) => prop_assert_eq!(other.field(), *field),
                Err(_) => {}
            }
        }
    }
}
