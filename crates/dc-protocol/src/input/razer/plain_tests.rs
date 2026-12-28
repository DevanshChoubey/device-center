use dc_core::ReadError;
use dc_core::input::{
    InputField, InputSetting, LampShows, Limits, MOST_ROTATION, SensitivityCurve, WheelMode,
};

use super::offers::Polling;
use super::plain;
use super::settings::{self as wire, Command};
use super::settings_tests::{Mood, Mouse, known, model, read_from, talk};
use super::*;
use crate::input::settings::{Settings, change};

const VIPER_V3: u16 = 0x00C1;
const VIPER_V4: u16 = 0x00E6;
const NAGA: u16 = 0x00E8;
const SCREEN: u16 = 0x02B3;

fn of(said: &Settings, field: InputField) -> Option<&Result<InputSetting, ReadError>> {
    said.values.iter().find(|v| v.0 == field).map(|v| &v.1)
}

/// Changes a setting of a made-up mouse; what it said afterwards, and the last change it got.
fn changed(product: u16, wanted: &InputSetting) -> (Settings, u16) {
    let mut mouse = Mouse::new(Mood::Well, 1);
    let before = read_from(product, &mut mouse);
    let dialog = change(model(product), 0, &before, wanted).unwrap();
    let after = talk(dialog, &mut mouse);
    let mut changes = mouse.got.iter().filter(|id| *id & 0x80 == 0);
    (after, *changes.next_back().unwrap())
}

fn passes(id: u16, length: u8, arguments: &[u8]) -> bool {
    let bytes = report(0x1F, &Command::new(id, length, arguments.to_vec()));
    let frame = Frame::new(Family::Razer, bytes);
    frame.is_ok_and(|f| f.command().command == id)
}

// observed by others: MatthewSaintBull/freenapse 29577169, FEATURES.md L254, a real Viper V3 Pro: `01 00 f6` is off, with -10 degrees kept.
#[test]
fn a_rotation_that_is_off_is_none() {
    let off = wire::value(Polling::High, InputField::Rotation, &[1, 0, 0xF6]);
    assert_eq!(off, Ok(InputSetting::Rotation(0)));
    let on = wire::value(Polling::High, InputField::Rotation, &[1, 1, 0xF6]);
    assert_eq!(on, Ok(InputSetting::Rotation(-10)));
    let beyond = wire::value(Polling::High, InputField::Rotation, &[1, 1, 100]);
    assert!(beyond.is_err());
}

#[test]
fn each_is_changed_with_its_own_command_and_read_back() {
    let lamps = [
        LampShows::Battery,
        LampShows::DpiStage,
        LampShows::Connection,
    ];
    for (product, setting, id) in [
        (
            VIPER_V3,
            InputSetting::Rotation(-MOST_ROTATION),
            plain::SET_ROTATION,
        ),
        (VIPER_V4, InputSetting::Rotation(5), plain::SET_ROTATION),
        (
            VIPER_V4,
            InputSetting::DynamicSensitivity(true),
            plain::SET_DYNAMIC,
        ),
        (
            VIPER_V3,
            InputSetting::SensitivityCurve(SensitivityCurve::Jump),
            plain::SET_CURVE,
        ),
        (
            VIPER_V4,
            InputSetting::ReceiverLamps(lamps),
            plain::SET_LAMPS,
        ),
        (
            NAGA,
            InputSetting::Wheel(WheelMode::FineSteps),
            plain::SET_WHEEL_OF_THREE,
        ),
        (
            SCREEN,
            InputSetting::ScreenBrightness(40),
            plain::SET_SCREEN,
        ),
    ] {
        let (after, sent) = changed(product, &setting);
        assert_eq!(of(&after, setting.field()), Some(&Ok(setting.clone())));
        assert_eq!(sent, id, "{setting:?}");
    }
}

// derived-upstream: freenapse FEATURES.md L253-L254, L275; Couiz/rztray 6518c4db docs/protocol.md L342-L349, L481-L482; justinthevoid/uncoil 46055f5e
// docs/PROTOCOL.md L128 and L391.
#[test]
fn the_bytes_are_those_of_the_sources() {
    let set = |setting: InputSetting| {
        let has = has::of(NAGA).unwrap();
        has.set(&setting, 1, 1).unwrap().remove(0)
    };
    let is = |setting, id, length, bytes: &[u8]| {
        assert_eq!(set(setting), Command::new(id, length, bytes.to_vec()));
    };
    is(InputSetting::Rotation(-10), 0x0B14, 3, &[1, 1, 0xF6]);
    is(InputSetting::Rotation(0), 0x0B14, 3, &[1, 0, 0]);
    is(InputSetting::DynamicSensitivity(true), 0x0B10, 2, &[1, 1]);
    let natural = InputSetting::SensitivityCurve(SensitivityCurve::Natural);
    is(natural, 0x0B11, 2, &[1, 1]);
    is(
        InputSetting::Wheel(WheelMode::FineSteps),
        0x0230,
        2,
        &[1, 2],
    );
    let lamp = InputSetting::ReceiverLamp(LampShows::Battery);
    is(lamp, 0x0710, 1, &[2]);
    let lamps = [
        LampShows::Nothing,
        LampShows::PollingRate,
        LampShows::DpiStage,
    ];
    is(InputSetting::ReceiverLamps(lamps), 0x0715, 3, &[0, 3, 4]);
    is(InputSetting::ScreenBrightness(100), 0x1703, 1, &[100]);
}

#[test]
fn the_receiver_is_asked_by_its_own_number() {
    let lamp = Command::new(plain::LAMP, 1, Vec::new());
    assert_eq!(has::of(VIPER_V3).unwrap().id_for(&lamp), 0xFF);
    let rate = Command::new(wire::HIGH_POLLING, 1, Vec::new());
    assert_eq!(has::of(VIPER_V3).unwrap().id_for(&rate), 0x1F);
}

#[test]
fn only_the_models_of_the_sources_have_them() {
    let new = [
        (InputField::Rotation, &[0x00C0, 0x00C1, 0x00E5, 0x00E6][..]),
        (
            InputField::DynamicSensitivity,
            &[0x00C0, 0x00C1, 0x00E5, 0x00E6],
        ),
        (
            InputField::SensitivityCurve,
            &[0x00C0, 0x00C1, 0x00E5, 0x00E6],
        ),
        (InputField::ReceiverLamp, &[]),
        (InputField::ReceiverLamps, &[0x00E6]),
        (InputField::ScreenBrightness, &[0x02B3]),
    ];
    for (field, products) in new {
        let mut have: Vec<u16> = has::all()
            .filter(|h| h.fields().contains(&field))
            .flat_map(|h| h.products.iter().copied())
            .collect();
        have.sort_unstable();
        assert_eq!(have, products, "{field:?}");
    }
    let three = has::all().filter(|h| h.ways().wheel_of_three);
    let three: Vec<u16> = three.flat_map(|h| h.products.iter().copied()).collect();
    assert_eq!(three, [0x00E7, 0x00E8]);
    // A wheel with two modes takes no third.
    let said = known(0x0099);
    let fine = InputSetting::Wheel(WheelMode::FineSteps);
    assert!(change(model(0x0099), 0, &said, &fine).is_none());
    let naga = known(NAGA);
    let mut offers = naga.offers.iter();
    let wheel = offers.find(|o| o.field == InputField::Wheel).unwrap();
    assert_eq!(wheel.limits, Limits::Choices(vec![0, 1, 2]));
}

#[test]
fn nothing_beyond_their_limits_passes_the_guard() {
    assert!(passes(0x0B14, 3, &[1, 1, 44]) && passes(0x0B14, 3, &[1, 0, 0]));
    for wrong in [
        &[1, 1, 45][..],
        &[1, 0, 5],
        &[1, 1, 0],
        &[0, 1, 5],
        &[2, 1, 5],
        &[1, 1, 5, 1],
    ] {
        assert!(!passes(0x0B14, 3, wrong), "{wrong:?}");
    }
    // A curve of one's own is another command, and is not chosen either.
    assert!(!passes(0x0B11, 2, &[1, 3]) && !passes(0x0B13, 0x25, &[1, 3]));
    assert!(!passes(0x0B10, 2, &[1, 2]) && !passes(0x0B10, 2, &[2, 1]));
    assert!(!passes(0x0230, 2, &[1, 3]) && !passes(0x0230, 2, &[2, 1]));
    assert!(!passes(0x0710, 1, &[0]) && !passes(0x0710, 1, &[4]));
    assert!(!passes(0x0715, 3, &[0, 0, 5]) && !passes(0x0715, 3, &[0, 0, 0, 1]));
    assert!(!passes(0x1703, 1, &[101]) && !passes(0x1700, 4, &[1, 0, 1, 6]));
}

// The list of a keyboard says how many profiles there are, and not how many there can be.
#[test]
fn the_profiles_of_a_keyboard_can_have_a_gap() {
    assert_eq!(wire::profiles(&[2, 1, 3, 0]), Ok(vec![1, 3]));
    assert!(wire::profiles(&[2, 1, 6, 0]).is_err());
    assert!(wire::profiles(&[3, 1, 5, 0]).is_err());
}

#[test]
fn the_profile_of_four_keyboards_is_chosen() {
    for product in [0x025A, 0x025C, 0x0266, 0x026C] {
        let mut keyboard = Mouse::new(Mood::Well, 1);
        keyboard.has = vec![1, 3];
        let before = read_from(product, &mut keyboard);
        let third = InputSetting::Profile(2);
        let dialog = change(model(product), 0, &before, &third).unwrap();
        let after = talk(dialog, &mut keyboard);
        assert_eq!(of(&after, InputField::Profile), Some(&Ok(third)));
        assert_eq!(keyboard.used, 3, "{product:04X}");
    }
}
