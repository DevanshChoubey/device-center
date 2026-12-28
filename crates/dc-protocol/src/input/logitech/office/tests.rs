//! Every report here is synthetic, laid out as `docs/input-id-audit.md` describes (derived-upstream, 2026-12-24: Solaar
//! e7304c4c `lib/logitech_receiver/settings_templates.py`, logiops d3a6685e, `OpenLogi` 7e4aa67d, Linux 204d9a62). None was
//! captured from a device.

use proptest::prelude::*;

use super::*;
use crate::input::logitech::ROOT;
use crate::input::logitech::wire::{CROWN, DEVICE_NAME, DISABLE_KEYS, HAPTICS, MULTI_PLATFORM};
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
    /// The version of each feature.
    version: u8,
    /// Whether the force of its wheel can be chosen.
    force: bool,
    /// What it says its performance mode is changed by.
    switch: u8,
    /// The parts of the ways its keys can work.
    ways: Vec<[u8; 8]>,
    written: Vec<(u16, Vec<u8>)>,
}

fn fake(features: &[(u16, &[u8])]) -> Fake {
    let own = features.iter().map(|(f, v)| (*f, v.to_vec()));
    Fake {
        features: own.collect(),
        obeys: true,
        version: 0,
        force: false,
        switch: 0,
        ways: Vec::new(),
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
                _ => vec![
                    at.map_or(0, |i| u8::try_from(i.saturating_add(1)).unwrap()),
                    0,
                    self.version,
                ],
            };
        }
        let (feature, held) = self.features[usize::from(index).saturating_sub(1)].clone();
        match (feature, function) {
            // What the wheel can do: turn round, and switch between steps and free.
            (HIRES_WHEEL, 0) => vec![15, 0x0C],
            // Whether its force can be chosen, then the usual speed, force and the most it can, in gram.
            (SMART_SHIFT_ENHANCED, 0) => vec![u8::from(self.force), 16, 50, 80],
            (MODE_STATUS, 2) => vec![0, self.switch],
            // Levels, the one it shines with, why, and its effect; then its usual times: 20 seconds each.
            (BACKLIGHT, 2) => vec![8, 5, 5, 0, 4, 0, 4, 0, 4, 0],
            // Which can be switched off, and which are.
            (DISABLE_KEYS, 0) => held[..1].to_vec(),
            (DISABLE_KEYS, 1) => held[1..].to_vec(),
            (MULTI_PLATFORM, 1) => self.ways[usize::from(p[0])].to_vec(),
            // Its name; the kind is a keyboard.
            (DEVICE_NAME, 0) => vec![u8::try_from(held.len()).unwrap()],
            (DEVICE_NAME, 2) => vec![0],
            (
                SMART_SHIFT | POINTER_SPEED | FN_KEYS | FN_KEYS_2 | HOSTS_INFO | BACKLIGHT
                | MODE_STATUS | MULTI_PLATFORM,
                0,
            )
            | (
                SMART_SHIFT_ENHANCED | HIRES_WHEEL | THUMB_WHEEL | DEVICE_NAME | HAPTICS | CROWN,
                1,
            ) => held,
            (FN_KEYS_HOSTS, 0) => {
                assert_eq!(p[0], THIS_HOST);
                held
            }
            _ => {
                let whole = feature == BACKLIGHT && !(1..=2).contains(&self.version);
                let length = if whole || feature == MODE_STATUS {
                    16
                } else {
                    3
                };
                self.written.push((feature, p[..length].to_vec()));
                if self.obeys {
                    self.write(feature, p);
                }
                vec![0]
            }
        }
    }

    fn write(&mut self, feature: u16, p: &[u8]) {
        let version = self.version;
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
            DISABLE_KEYS => held[1] = p[0],
            CROWN => {
                for (now, new) in held.iter_mut().zip(p).filter(|(_, new)| **new != 0) {
                    *now = *new;
                }
            }
            MULTI_PLATFORM => {
                assert_eq!(p[0], held[5]);
                held[6] = p[1];
            }
            // What it says of its levels stays.
            HAPTICS => held[..2].copy_from_slice(&p[..2]),
            POINTER_SPEED => *held = p[..2].to_vec(),
            // The bits that the third byte names.
            MODE_STATUS => held[0] = held[0] & !p[2] | p[0] & p[2],
            BACKLIGHT if (1..=2).contains(&version) => held[..2].copy_from_slice(&p[..2]),
            // What it can, and its effects, stay.
            BACKLIGHT => *held = [&p[..2], &held[2..5], &p[3..10]].concat(),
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

// derived-upstream: AprilNEA/OpenLogi de4fc413, fixtures/devices/mx-keys-s-001/cases/backlight-state.json L22: a real
// MX Keys S, set to level 0 by a program.
const DARK: [u8; 12] = [1, 0x1D, 0x3D, 3, 0, 0, 3, 0, 6, 0, 0x3C, 0];

/// The same, with these options and this level.
fn lit(options: u8, level: u8) -> [u8; 12] {
    let mut held = DARK;
    held[1] = options;
    held[5] = level;
    held
}

fn key_light(light: KeyLight) -> InputSetting {
    InputSetting::KeyLight(light)
}

#[test]
fn the_light_of_the_keys_says_who_decides_on_it() {
    let light = |held: [u8; 12]| {
        let settings = read_of(KEYS, &mut fake(&[(BACKLIGHT, &held)]));
        value(&settings, InputField::KeyLight)
    };
    assert_eq!(light(DARK), Some(key_light(KeyLight::Level(0))));
    assert_eq!(light(lit(0x1D, 4)), Some(key_light(KeyLight::Level(4))));
    assert_eq!(light(lit(0x0D, 0)), Some(key_light(KeyLight::Automatic)));
    // The level that its own keys set is in the other answer.
    assert_eq!(light(lit(0x15, 0)), Some(key_light(KeyLight::ByHand(5))));
}

// The layout: Logitech's paper on 1982, version 3, table 2; Solaar e7304c4c `hidpp20.py` L1156-L1161; and what
// ByYay/peripheral-studio a7a746b sends to a real MX Keys Mini (`hardware/runtime.py` L674-L677).
#[test]
fn a_level_and_the_way_back_to_automatic() {
    let kept = [3, 0, 6, 0, 0x3C, 0, 0, 0, 0, 0, 0, 0];
    let sent = |options, level| [&[1, options, 0xFF, level][..], &kept].concat();
    for product in [KEYS, BOLT] {
        let mut keys = fake(&[(BACKLIGHT, &lit(0x0D, 0))]);
        let level = key_light(KeyLight::Level(7));
        let after = set(product, &mut keys, &level).unwrap();
        assert_eq!(value(&after, InputField::KeyLight), Some(level));
        let back = key_light(KeyLight::Automatic);
        let after = set(product, &mut keys, &back).unwrap();
        assert_eq!(value(&after, InputField::KeyLight), Some(back));
        assert_eq!(
            keys.written,
            [(BACKLIGHT, sent(0x1D, 7)), (BACKLIGHT, sent(0x0D, 0))]
        );
        assert_eq!(*keys.held(BACKLIGHT), lit(0x0D, 0));
    }
}

#[test]
fn a_keyboard_that_keeps_its_light_says_so() {
    let mut keys = fake(&[(BACKLIGHT, &lit(0x0D, 0))]);
    keys.obeys = false;
    let after = set(KEYS, &mut keys, &key_light(KeyLight::Level(3))).unwrap();
    assert_eq!(keys.written.len(), 1);
    let kept = Some(key_light(KeyLight::Automatic));
    assert_eq!(value(&after, InputField::KeyLight), kept);
}

#[test]
fn what_could_not_be_put_back_is_not_changed() {
    // Switched off altogether.
    let mut off = lit(0x0D, 0);
    off[0] = 0;
    let mut keys = fake(&[(BACKLIGHT, &off)]);
    let settings = read_of(KEYS, &mut keys);
    let now = value(&settings, InputField::KeyLight);
    assert_eq!(now, Some(key_light(KeyLight::SwitchedOff)));
    let why = settings.offers[0].read_only.as_deref();
    assert_eq!(why, Some(SWITCHED_OFF));
    assert_eq!(set(KEYS, &mut keys, &key_light(KeyLight::Level(3))), None);
    let mut usual = fake(&[(BACKLIGHT, &DARK)]);
    for wrong in [
        KeyLight::Level(8),
        KeyLight::ByHand(3),
        KeyLight::SwitchedOff,
    ] {
        assert_eq!(set(KEYS, &mut usual, &key_light(wrong)), None);
    }
    assert_eq!((keys.written, usual.written), (vec![], vec![]));
}

#[test]
fn a_light_the_sources_do_not_know_is_not_offered() {
    let mut odd: Vec<Vec<u8>> = Vec::new();
    // An MX Keys for Mac: no level that a program can choose (the same project, mx-keys-mac-001, L28).
    odd.push(vec![1, 5, 5, 0]);
    // A bit nobody names, no mode, no time, too long a time, a fourth time.
    for (at, byte) in [(1, 0x3D), (1, 5), (6, 0), (7, 6)] {
        let mut held = DARK.to_vec();
        held[at] = byte;
        odd.push(held);
    }
    odd.push([&DARK[..], &[1]].concat());
    for held in odd {
        let settings = read_of(KEYS, &mut fake(&[(BACKLIGHT, &held)]));
        assert_eq!(settings.offers, [], "{held:?}");
    }
    // One without a sensor has no automatic.
    let mut plain = lit(0x1D, 2);
    plain[2] = 0x35;
    let settings = read_of(KEYS, &mut fake(&[(BACKLIGHT, &plain)]));
    let levels = Limits::Choices((0..8).collect());
    assert_eq!(settings.offers[0].limits, levels);
}

#[test]
fn the_keyboards_somebody_tried_are_known_by_their_name() {
    let untried = |product, name: &str| {
        let mut keys = fake(&[(DEVICE_NAME, name.as_bytes()), (BACKLIGHT, &DARK)]);
        let not_tried = read_of(product, &mut keys).not_tried;
        // How long the light stays on is a setting of its own, which nobody is known to have changed.
        let (times, rest): (Vec<_>, Vec<_>) = not_tried
            .into_iter()
            .partition(|f| matches!(f, InputField::LitFor(_)));
        assert_eq!(times.len(), 3);
        !rest.is_empty()
    };
    assert!(!untried(BOLT, "MX KEYS S"));
    assert!(!untried(BOLT, "MX Keys Mini"));
    assert!(untried(BOLT, "MX Keys S B"));
    // Both were seen at a receiver.
    assert!(untried(KEYS, "MX Keys S"));
}

#[test]
fn only_a_light_that_can_be_put_back_is_a_report_of_ours() {
    use crate::input::Frame;
    use crate::input::logitech::wire::long;
    let good = [1, 0x1D, 0xFF, 7, 3, 0, 6, 0, 0x3C, 0, 0, 0, 0, 0, 0, 0];
    let allowed = |params: &[u8]| Frame::logitech(BACKLIGHT, long(1, 9, 1, params)).is_ok();
    assert!(allowed(&good));
    // Off altogether; no mode, by hand, a bit without a name; an effect; a level too many; a level with automatic; no
    // time, too long a time; a byte behind them.
    for (at, byte) in [
        (0, 0),
        (1, 5),
        (1, 0x15),
        (1, 0x3D),
        (2, 0),
        (3, 8),
        (1, 0x0D),
        (4, 0),
        (5, 6),
        (10, 1),
    ] {
        let mut wrong = good;
        wrong[at] = byte;
        assert!(!allowed(&wrong), "{at} {byte}");
    }
    // Its effect for a while.
    let effect = crate::input::logitech::wire::short(1, 9, 3, [0, 0, 0]);
    assert!(Frame::logitech(BACKLIGHT, effect).is_err());
}

/// A mouse whose wheel can hold more or less strongly, now in this mode and with this force.
fn holding(mode: u8, force: u8) -> Fake {
    let mut mouse = fake(&[(SMART_SHIFT_ENHANCED, &[mode, 16, force])]);
    mouse.force = true;
    mouse
}

// derived-doc: Logitech, x2111 "SmartShift tunable torque" version 0, tables 1 to 3 (in mevdschee/logirgb 210216e,
// `research/drive-download.zip`). That the mode has to go with it on an MX Master 4: Solaar e7304c4c
// `settings_templates.py` L762-L764.
#[test]
fn the_force_of_the_wheel_is_changed_and_nothing_else() {
    for (product, mode) in [(MOUSE, 2), (BOLT, 1)] {
        let mut mouse = holding(mode, 50);
        let settings = read_of(product, &mut mouse);
        let offer = settings.offers.iter();
        let offer = offer.clone().find(|o| o.field == InputField::WheelForce);
        let limits = Limits::Range {
            min: 1,
            max: 100,
            step: 1,
        };
        assert_eq!(offer.unwrap().limits, limits);
        assert!(settings.not_tried.contains(&InputField::WheelForce));
        let after = set(product, &mut mouse, &InputSetting::WheelForce(75)).unwrap();
        let now = value(&after, InputField::WheelForce);
        assert_eq!(now, Some(InputSetting::WheelForce(75)));
        assert_eq!(mouse.written, [(SMART_SHIFT_ENHANCED, vec![mode, 0, 75])]);
        assert_eq!(*mouse.held(SMART_SHIFT_ENHANCED), [mode, 16, 75]);
        for wrong in [0, 101, 255] {
            let wrong = InputSetting::WheelForce(wrong);
            assert_eq!(set(product, &mut mouse, &wrong), None);
        }
    }
}

#[test]
fn a_force_that_is_not_known_is_not_offered() {
    let offered = |mut mouse: Fake| {
        let settings = read_of(MOUSE, &mut mouse);
        settings
            .offers
            .iter()
            .any(|o| o.field == InputField::WheelForce)
    };
    assert!(offered(holding(2, 100)));
    // No force, more than all of it, no mode; one that says it cannot be chosen.
    for odd in [holding(2, 0), holding(2, 101), holding(3, 50)] {
        assert!(!offered(odd));
    }
    let mut fixed = holding(2, 50);
    fixed.force = false;
    assert!(!offered(fixed));
    let mut stubborn = holding(2, 50);
    stubborn.obeys = false;
    let after = set(MOUSE, &mut stubborn, &InputSetting::WheelForce(75)).unwrap();
    let now = value(&after, InputField::WheelForce);
    assert_eq!(now, Some(InputSetting::WheelForce(50)));
}

/// A keyboard whose light has no level a program can choose.
fn lit_keys(version: u8, held: &[u8]) -> Fake {
    let mut keys = fake(&[(BACKLIGHT, held)]);
    keys.version = version;
    keys
}

// derived-doc: Logitech, x1982 "Backlight" version 2, tables 1 and 2 (the same file). What they hold: AprilNEA/OpenLogi
// de4fc413, fixtures of a real MX Keys (version 1) and MX Mechanical Mini (version 2), `backlight-state.json`.
#[test]
fn the_light_of_the_keys_goes_off_and_on() {
    for (version, held) in [(1, [1, 5, 5, 0]), (2, [1, 5, 5, 0x7F])] {
        for product in [KEYS, BOLT] {
            let mut keys = lit_keys(version, &held);
            let settings = read_of(product, &mut keys);
            let fields: Vec<_> = settings.offers.iter().map(|o| o.field).collect();
            assert_eq!(fields, [InputField::KeysLit]);
            assert_eq!(settings.not_tried, fields);
            for on in [false, true] {
                let after = set(product, &mut keys, &InputSetting::KeysLit(on)).unwrap();
                let now = value(&after, InputField::KeysLit);
                assert_eq!(now, Some(InputSetting::KeysLit(on)));
            }
            let sent = |on| (BACKLIGHT, vec![on, 5, 0xFF]);
            assert_eq!(keys.written, [sent(0), sent(1)]);
            assert_eq!(*keys.held(BACKLIGHT), held);
        }
    }
}

#[test]
fn a_light_with_bits_nobody_names_is_not_switched() {
    // An older version, a newer one, a value that is neither on nor off, and bits without a name.
    for (version, held) in [
        (0, [1, 5, 5, 0]),
        (3, [1, 5, 5, 0]),
        (2, [2, 5, 5, 0]),
        (2, [1, 0x0D, 5, 0]),
        (2, [1, 5, 0x0D, 0]),
    ] {
        let settings = read_of(KEYS, &mut lit_keys(version, &held));
        assert_eq!(settings.offers, [], "{version} {held:?}");
    }
}

/// A mouse with this performance mode, in this version of the feature, changed by these switches.
fn quick(version: u8, held: [u8; 2], switch: u8) -> Fake {
    let mut mouse = fake(&[(MODE_STATUS, &held)]);
    (mouse.version, mouse.switch) = (version, switch);
    mouse
}

// derived-doc: Logitech, x8090 "Mode Status" version 1, tables 1 to 3 (the same file).
#[test]
fn performance_mode_is_switched_and_no_other_bit() {
    for switch in [2, 3] {
        let mut mouse = quick(1, [0, 0], switch);
        for on in [true, false] {
            let after = set(BOLT, &mut mouse, &InputSetting::PerformanceMode(on)).unwrap();
            let now = value(&after, InputField::PerformanceMode);
            assert_eq!(now, Some(InputSetting::PerformanceMode(on)));
            assert_eq!(after.not_tried, [InputField::PerformanceMode]);
        }
        let sent = |on: u8| {
            let mut params = vec![on, 0, 1];
            params.resize(16, 0);
            (MODE_STATUS, params)
        };
        assert_eq!(mouse.written, [sent(1), sent(0)]);
    }
}

#[test]
fn another_mode_status_is_left_alone() {
    // Newer versions have other bits (OpenMouse da38edb5 `mode-status.ts` L7-L20), version 0 cannot be changed; a bit
    // nobody names; one that only a switch on the mouse changes.
    for (version, held, switch) in [
        (0, [1, 0], 2),
        (2, [1, 0], 2),
        (3, [1, 0], 2),
        (1, [2, 0], 2),
        (1, [1, 1], 2),
        (1, [1, 0], 1),
        (1, [1, 0], 0),
    ] {
        let settings = read_of(BOLT, &mut quick(version, held, switch));
        assert_eq!(settings.offers, [], "{version} {held:?} {switch}");
    }
}

#[test]
fn only_these_bytes_of_the_three_are_reports_of_ours() {
    use crate::input::Frame;
    use crate::input::logitech::wire::{long, short};
    let brief = |feature, function, p| Frame::logitech(feature, short(1, 9, function, p)).is_ok();
    assert!(brief(SMART_SHIFT_ENHANCED, 2, [2, 0, 1]));
    // No mode, a speed with it, too much; the older feature has no force.
    for p in [[0, 0, 50], [2, 16, 50], [2, 0, 101], [3, 0, 50]] {
        assert!(!brief(SMART_SHIFT_ENHANCED, 2, p), "{p:?}");
    }
    assert!(!brief(SMART_SHIFT, 1, [2, 0, 50]));
    assert!(brief(BACKLIGHT, 1, [0, 5, 0xFF]));
    for p in [[2, 5, 0xFF], [1, 0x0D, 0xFF], [1, 5, 0]] {
        assert!(!brief(BACKLIGHT, 1, p), "{p:?}");
    }
    let mode = |p: &[u8]| Frame::logitech(MODE_STATUS, long(1, 9, 1, p)).is_ok();
    assert!(mode(&[1, 0, 1, 0]));
    // Another bit, the second byte, no mask, a byte behind them.
    for p in [
        [2, 0, 1, 0, 0],
        [1, 1, 1, 0, 0],
        [1, 0, 0, 0, 0],
        [1, 0, 3, 0, 0],
        [1, 0, 1, 1, 0],
        [1, 0, 1, 0, 1],
    ] {
        assert!(!mode(&p), "{p:?}");
    }
}

mod more;
