// How hard the sensor works, how far it is turned, and the long range.
use dc_core::input::{SensorMode, rotation_number};
use dc_core::more::More;

use super::*;

const MODES: InputField = InputField::SensorMode;
const TURN: InputField = InputField::Rotation;
const FAR: InputField = InputField::More(More::LongRange);

fn mode(mode: SensorMode) -> InputSetting {
    InputSetting::SensorMode(mode)
}

fn far(on: bool) -> InputSetting {
    InputSetting::More(More::LongRange, on.into())
}

/// The F1 Pro Max (2,37), whose owner tried all three: `OpenMouse` `ef29e64d`, `docs/atk-testing.md` L100-L142. The row of the angle is its own, 30
/// degrees to the other side and off.
fn f1() -> First {
    let mut mouse = First::with([2, 37], &X1_PRO_MAX);
    mouse.memory[0xB5..0xBB].copy_from_slice(&hex("00 55 06 4f 01 54"));
    mouse.memory[0xBD..0xC1].copy_from_slice(&hex("e2 73 00 55"));
    mouse.before.clone_from(&mouse.memory);
    mouse.firmware = Some([3, 1]);
    mouse.range = Some(0);
    mouse
}

fn numbers(modes: &[SensorMode]) -> Limits {
    Limits::Choices(modes.iter().map(|m| m.number()).collect())
}

// `docs/atk-testing.md` L170-L181 and L240-L247 of the same: the mode is the third pair, and the two before it stay.
#[test]
fn the_mode_of_the_sensor_is_written_with_its_sleep_as_it_was() {
    let mut mouse = f1();
    let known = mouse.read(RECEIVER);
    assert_eq!(value(&known, MODES), Some(mode(SensorMode::Competitive)));
    assert_eq!(limits(&known, MODES), Some(numbers(&SensorMode::OF_ATK)));
    for (wanted, row) in [
        (SensorMode::Basic, "00 55 06 4f 00 55"),
        (SensorMode::CompetitiveMax, "00 55 06 4f 02 53"),
    ] {
        let after = mouse.change(RECEIVER, &known, &mode(wanted));
        assert_eq!(value(&after, MODES), Some(mode(wanted)));
        assert_eq!(mouse.written.pop(), Some((0xB5, hex(row))));
    }
    assert!(!known.not_tried.contains(&MODES));
}

#[test]
fn the_fastest_mode_is_there_only_where_somebody_chose_it() {
    let mut mouse = First::r1();
    let known = mouse.read(CABLE);
    let two = [SensorMode::Basic, SensorMode::Competitive];
    assert_eq!(limits(&known, MODES), Some(numbers(&two)));
    let max = mode(SensorMode::CompetitiveMax);
    assert!(settings::change(listed(CABLE), 0, &known, &max).is_none());
    // It is on already: then it can also come back.
    mouse.memory[0xB9..0xBB].copy_from_slice(&hex("02 53"));
    let known = mouse.read(CABLE);
    assert_eq!(limits(&known, MODES), Some(numbers(&SensorMode::OF_ATK)));
    // MAX 13K, one with a wrong check byte, a sleep that is not whole, and a mouse without the row.
    for row in [
        "00 55 06 4f 03 52",
        "00 55 06 4f 01 55",
        "ff ff 06 4f 01 54",
        "ff ff ff ff ff ff",
    ] {
        mouse.memory[0xB5..0xBB].copy_from_slice(&hex(row));
        let known = mouse.read(CABLE);
        assert_eq!(limits(&known, MODES), None, "{row}");
    }
}

// The angle and whether it is on, each with its check byte; a negative one as two's complement: the same L108-L131 and L292-L295.
#[test]
fn the_sensor_is_turned_and_an_angle_that_is_off_turns_nothing() {
    let mut mouse = f1();
    let known = mouse.read(RECEIVER);
    let turned = InputSetting::Rotation;
    assert_eq!(value(&known, TURN), Some(turned(0)));
    let (min, max) = (rotation_number(-30), rotation_number(30));
    let range = Limits::Range { min, max, step: 1 };
    assert_eq!(limits(&known, TURN), Some(range));
    for (degrees, row) in [(7, "07 4e 01 54"), (-5, "fb 5a 01 54"), (0, "00 55 00 55")] {
        let after = mouse.change(RECEIVER, &known, &turned(degrees));
        assert_eq!(value(&after, TURN), Some(turned(degrees)));
        assert_eq!(mouse.written.pop(), Some((0xBD, hex(row))));
    }
    for wrong in [31, -31] {
        let change = settings::change(listed(RECEIVER), 0, &known, &turned(wrong));
        assert!(change.is_none());
    }
}

#[test]
fn a_mouse_or_firmware_without_an_angle_has_none() {
    let has = |mouse: &mut First| limits(&mouse.read(RECEIVER), TURN).is_some();
    let mut mouse = f1();
    assert!(has(&mut mouse));
    // Older than the maker's app asks for, or it does not say; everything else is there all the same.
    for firmware in [Some([2, 0x99]), Some([3, 0xAA]), None] {
        mouse.firmware = firmware;
        assert!(!has(&mut mouse), "{firmware:?}");
        assert!(limits(&mouse.read(RECEIVER), MODES).is_some());
    }
    mouse.firmware = Some([3, 0]);
    assert!(has(&mut mouse));
    // Never written, and further than it goes.
    for row in ["ff ff ff ff", "1f 36 01 54"] {
        let mut mouse = f1();
        mouse.memory[0xBD..0xC1].copy_from_slice(&hex(row));
        assert!(!has(&mut mouse), "{row}");
    }
    // The app has no angle for a U2 Pro Max; of an A9 Ultimate it asks for no firmware, and neither do we.
    let mut other = f1();
    other.numbers = [2, 128];
    assert!(!has(&mut other));
    other.numbers = [1, 3];
    other.firmware = None;
    assert!(has(&mut other));
}

// `atk-control` a976598a, `docs/audit/ultra-long-range-hardware.md` and `docs/PROTOCOL.md` L118-L122: the frames of a MAD R+.
#[test]
fn long_range_is_a_command_of_its_own_behind_the_receiver() {
    let mut mouse = f1();
    let known = mouse.read(RECEIVER);
    assert_eq!(value(&known, FAR), Some(far(false)));
    let after = mouse.change(RECEIVER, &known, &far(true));
    assert_eq!(value(&after, FAR), Some(far(true)));
    assert_eq!(mouse.written, [(0, vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0])]);
    let ask = |ask: talk::Ask| ask.bytes();
    let asked = "08 17 00 00 00 00 00 00 00 00 00 00 00 00 00 00 36";
    assert_eq!(ask(talk::Ask::Range), hex(asked));
    let on = "08 16 00 00 00 0a 01 00 00 00 00 00 00 00 00 00 2c";
    assert_eq!(ask(talk::Ask::SetRange { on: true }), hex(on));
    // Anything but on or off in it is not sent.
    let mut wrong = hex(on);
    (wrong[6], wrong[16]) = (2, 0x2B);
    assert!(Frame::new(Family::Atk, wrong).is_err());

    // By its cable, where the maker's app says that it has none, and where it says nothing or something else.
    let has = |mouse: &mut First, ids| limits(&mouse.read(ids), FAR).is_some();
    assert!(has(&mut mouse, RECEIVER) && !has(&mut mouse, CABLE));
    mouse.numbers = [2, 83];
    assert!(!has(&mut mouse, RECEIVER));
    for range in [None, Some(2)] {
        let mut mouse = f1();
        mouse.range = range;
        assert!(!has(&mut mouse, RECEIVER), "{range:?}");
        assert!(limits(&mouse.read(RECEIVER), MODES).is_some());
    }
}

#[test]
fn a_change_that_the_mouse_does_not_keep_is_not_done() {
    let mut mouse = f1();
    let known = mouse.read(RECEIVER);
    mouse.stubborn = true;
    for (field, wanted) in [
        (MODES, mode(SensorMode::Basic)),
        (TURN, InputSetting::Rotation(7)),
    ] {
        let after = mouse.change(RECEIVER, &known, &wanted);
        assert_ne!(value(&after, field), Some(wanted));
        assert_eq!(mouse.written.len(), 1, "it is sent once");
        mouse.written.clear();
    }
    // One of another maker, or of the second protocol, is asked for none of the three.
    let known = Second::nk().read(NK_RECEIVER);
    for field in [MODES, TURN, FAR] {
        assert_eq!(limits(&known, field), None);
    }
}
