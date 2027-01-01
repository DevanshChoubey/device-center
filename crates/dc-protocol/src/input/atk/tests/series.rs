// The first mice of Lamzu and Pulsar. The bytes of the Lamzu are those of a real Maya (`OpenMouse-Project/mouse-protocol` `ef29e64d`,
// `captures/lamzu-maya/receiver-4k-read.json` and `docs/lamzu-maya-testing.md`: firmware 1.24, Windows 10, 2026-12-01).
// Those of the Pulsar are made up from the places in `docs/pulsar-x2h-mini-testing.md` and `nordic.py`.
use super::*;
use crate::input::keys;
use dc_core::Timestamp;
use dc_core::input_keys::{KeyChange, MouseButton, MouseFunction};

const MAYA_CABLE: (u16, u16) = (0x3554, 0xF50F);
const MAYA_RECEIVER: (u16, u16) = (0x3554, 0xF510);
const X2H_CABLE: (u16, u16) = (0x3554, 0xF507);
const X2H_RECEIVER: (u16, u16) = (0x3554, 0xF509);

fn maya() -> First {
    First::with(
        [11, 4],
        &[
            (0x00, "20 35 01 54 00 55"),
            (
                0x0A,
                "01 54 1f 1f 00 17 0f 0f 00 37 07 07 00 47 3f 3f 00 d7",
            ),
            // Debounce, motion sync, sleep, straight lines, ripple control; then the performance mode and its time.
            (0xA9, "04 51 01 54 06 4f 00 55 00 55"),
            (0xB5, "00 55 06 4f"),
        ],
    )
}

fn x2h() -> First {
    First::with(
        [6, 0x0D],
        &[
            (0x00, "01 54 04 51 01 54"),
            (
                0x0A,
                "01 54 07 07 00 47 0f 0f 00 37 1f 1f 00 17 3f 3f 00 d7",
            ),
            (0xA9, "03 52 01 54 06 4f 00 55 00 55"),
            (0xB5, "00 55 0c 49"),
        ],
    )
}

fn all(known: &Settings) -> Vec<InputSetting> {
    let values = known.values.iter();
    values.filter_map(|v| v.1.clone().ok()).collect()
}

#[test]
fn a_real_maya_is_asked_who_it_is_as_its_makers_program_does() {
    let mut asked = hex("08 01 00 00 00 08 4f 4d 53 01 00 00 00 00 00 00 54");
    // The recording leaves out the number of the report, which the check byte counts, too.
    asked[16] = 0x54;
    assert_eq!(talk::Ask::Handshake.bytes(), asked);
    let answer = hex("08 01 00 00 00 08 a7 f1 fa 53 0b 04 01 00 00 00 4f");
    assert!(is_answer(&asked, &answer));
    for ids in [MAYA_CABLE, MAYA_RECEIVER] {
        let mut mouse = maya();
        let found = battery_of(ids, |f| match f[1] {
            HANDSHAKE => answer.clone(),
            BATTERY_V1 => hex("08 04 00 00 00 02 64 00 10 5d 00 00 00 00 00 00 76"),
            _ => mouse.reply(f),
        });
        assert_eq!(found.name.as_deref(), Some("Lamzu Maya"));
        assert_eq!(found.presence, Presence::On);
        assert_eq!((found.percent, found.charging), (Some(100), Some(false)));
    }
}

#[test]
fn a_real_maya_is_read_as_its_makers_program_showed_it() {
    let known = maya().read(MAYA_RECEIVER);
    let same = |rate| {
        [
            // It says 0 to the question which profile it uses (`lamzu-atlantis-testing.md`, `0x0e`).
            InputSetting::Profile(0),
            stages(&[1600], 0),
            InputSetting::PollingRate(rate),
            InputSetting::LiftOff(LiftOff::Low),
            InputSetting::SleepAfter(60),
            InputSetting::Debounce(4),
            InputSetting::StraightLines(false),
            InputSetting::MotionSync(true),
            InputSetting::RippleControl(false),
        ]
    };
    assert_eq!(all(&known), same(4000));
    assert!(!known.stage_by_button);
    // By its cable the same byte is the 1000 Hz that the maker's program shows, and no more is offered.
    let known = maya().read(MAYA_CABLE);
    assert_eq!(all(&known), same(1000));
    let rates = Limits::Choices(vec![125, 250, 500, 1000]);
    assert_eq!(limits(&known, InputField::PollingRate), Some(rates));
    // Its owner changed all but these three.
    let new = [
        InputField::Profile,
        InputField::SleepAfter,
        InputField::StraightLines,
        InputField::RippleControl,
    ];
    assert_eq!(known.not_tried, new);
}

#[test]
fn a_change_of_a_maya_writes_that_byte_and_its_check_byte() {
    let on = InputSetting::RippleControl(true);
    for (setting, address, data) in [
        (InputSetting::PollingRate(500), 0x00, "02 53"),
        (InputSetting::LiftOff(LiftOff::High), 0x0A, "02 53"),
        (InputSetting::Debounce(8), 0xA9, "08 4d"),
        (InputSetting::MotionSync(false), 0xAB, "00 55"),
        (InputSetting::SleepAfter(10), 0xAD, "01 54"),
        (InputSetting::StraightLines(true), 0xAF, "01 54"),
        (on, 0xB1, "01 54"),
        (stages(&[800], 0), 0x0C, "0f 0f 00 37"),
    ] {
        let mut mouse = maya();
        let known = mouse.read(MAYA_RECEIVER);
        let done = mouse.change(MAYA_RECEIVER, &known, &setting);
        assert_eq!(done.values, [(setting.field(), Ok(setting.clone()))]);
        assert_eq!(mouse.written, [(address, hex(data))], "{setting:?}");
    }
    // Another stage: its resolution, then how many there are.
    let mut mouse = maya();
    let known = mouse.read(MAYA_RECEIVER);
    let two = stages(&[1600, 800], 0);
    let done = mouse.change(MAYA_RECEIVER, &known, &two);
    assert_eq!(value(&done, InputField::DpiStages), Some(two));
    let written = [(0x10, hex("0f 0f 00 37")), (0x02, hex("02 53 00 55"))];
    assert_eq!(mouse.written, written);
    // One that keeps its old value is not shown as changed, and is not told twice.
    let mut mouse = maya();
    let known = mouse.read(MAYA_RECEIVER);
    mouse.stubborn = true;
    let done = mouse.change(MAYA_RECEIVER, &known, &InputSetting::Debounce(8));
    assert_eq!(
        value(&done, InputField::Debounce),
        Some(InputSetting::Debounce(4))
    );
    assert_eq!(mouse.written.len(), 1);
}

#[test]
fn a_pulsar_sleeps_by_another_place_and_changes_its_stage_only_by_its_button() {
    for ids in [X2H_CABLE, X2H_RECEIVER] {
        let mut mouse = x2h();
        let known = mouse.read(ids);
        let expected = [
            InputSetting::Profile(0),
            stages(&[400, 800, 1600, 3200], 1),
            InputSetting::PollingRate(1000),
            InputSetting::LiftOff(LiftOff::Low),
            InputSetting::SleepAfter(120),
            InputSetting::Debounce(3),
            InputSetting::StraightLines(false),
            InputSetting::MotionSync(true),
            InputSetting::RippleControl(false),
        ];
        assert_eq!(all(&known), expected);
        assert_eq!(
            known.not_tried,
            [InputField::Profile, InputField::SleepAfter]
        );
        assert!(known.stage_by_button);
        assert!(known.moves_stage(&stages(&[400, 800, 1600, 3200], 2)));
        let fixed = Limits::Dpi {
            min: 100,
            max: 26_000,
            step: 50,
            stages: 4,
            fewest: 4,
        };
        assert_eq!(limits(&known, InputField::DpiStages), Some(fixed));
        let sleep = InputSetting::SleepAfter(600);
        let done = mouse.change(ids, &known, &sleep);
        assert_eq!(value(&done, InputField::SleepAfter), Some(sleep));
        assert_eq!(mouse.written, [(0xB7, hex("3c 19"))]);
    }
}

// derived-upstream: `ladishash/m933-configurator` `a9fa26b2`, `configurator/dumps/00-base.bin`, the memory of a real one by its cable.
fn m933() -> First {
    First::with(
        [23, 47],
        &[
            (0x00, "20 35 04 51 02 53 00 55 00 55 01 54"),
            (0x0C, "27 27 00 07 4f 4f 00 b7 9f 9f 00 17 3f 3f 44 93"),
            (0xA9, "04 51 01 54 12 43 00 55 00 55 00 55 00 55 5a fb"),
        ],
    )
}

#[test]
fn a_real_redragon_m933_is_read_and_changed_by_cable_and_receiver() {
    let receiver = (0x3554, 0xFB35);
    for (ids, rate) in [(receiver, 4000), ((0x3554, 0xFB36), 1000)] {
        let mut mouse = m933();
        // By its cable it refuses to say which it is.
        let mut reply = |f: &[u8]| {
            let mut said = mouse.reply(f);
            if f[1] == HANDSHAKE && ids != receiver {
                said = v1(HANDSHAKE, 0, &[]);
                said[2] = 1;
                said[16] = said[16].wrapping_sub(1);
            }
            said
        };
        let found = battery_of(ids, &mut reply);
        assert_eq!(found.name.as_deref(), Some("Redragon M933-ULT"));
        assert_eq!((found.percent, found.charging), (Some(20), Some(false)));
        let mut talk = settings::read(listed(ids), 0).expect("has settings");
        let known = talk_with(talk.as_mut(), &mut reply);
        let expected = [
            stages(&[400, 800, 1600, 3200], 2),
            InputSetting::PollingRate(rate),
            InputSetting::LiftOff(LiftOff::Low),
            InputSetting::SleepAfter(180),
            InputSetting::Debounce(4),
            InputSetting::StraightLines(false),
            InputSetting::MotionSync(true),
            InputSetting::RippleControl(false),
        ];
        assert_eq!(all(&known), expected);
        assert_eq!((known.not_tried.len(), known.stage_by_button), (0, true));
    }
    // What was written to a real one: `OpenMouse` `ef29e64d`, `docs/redragon-m933-ult.md`.
    let mut mouse = m933();
    let known = mouse.read(receiver);
    for (dpi, sent) in [(10_000, "e7 e7 cc bb"), (100, "09 09 00 43")] {
        let wanted = stages(&[400, 800, 1600, dpi], 2);
        let done = mouse.change(receiver, &known, &wanted);
        assert_eq!(value(&done, InputField::DpiStages), Some(wanted));
        assert_eq!(mouse.written.pop(), Some((0x18, hex(sent))));
        mouse = m933();
    }
}

// The same source.
#[test]
fn a_resolution_of_an_om76_is_written_as_it_was_to_a_real_one() {
    for (value, bytes) in [
        (3200, "3f 3f 44 93"),
        (10_100, "65 65 22 69"),
        (15_000, "96 96 22 07"),
        (26_000, "04 04 66 e7"),
        (30_000, "2c 2c 66 97"),
        (30_200, "97 97 33 f4"),
        (32_000, "a0 a0 33 e2"),
        (45_000, "e1 e1 33 60"),
    ] {
        let both = Dpi { x: value, y: value };
        assert_eq!(dpi::encode(Sensor::Om76, both), Some(hex(bytes)), "{value}");
        assert_eq!(
            dpi::decode(Sensor::Om76, &hex(bytes)),
            Some(both),
            "{value}"
        );
    }
}

#[test]
fn a_mouse_that_does_not_say_which_it_is_has_the_name_of_its_series_and_nobody_tried_it() {
    let refuses = |f: &[u8]| {
        let mut report = v1(f[1], 0, &[]);
        report[2] = 1;
        report[16] = report[16].wrapping_sub(1);
        report
    };
    for (ids, mut mouse, name) in [
        (MAYA_CABLE, maya(), "Lamzu Atlantis series"),
        (X2H_CABLE, x2h(), "Pulsar wireless mouse"),
    ] {
        let mut reply = |f: &[u8]| match f[1] {
            HANDSHAKE => refuses(f),
            _ => mouse.reply(f),
        };
        let found = battery_of(ids, &mut reply);
        assert_eq!(found.name.as_deref(), Some(name));
        assert_eq!((found.presence, found.percent), (Presence::On, Some(20)));
        let mut talk = settings::read(listed(ids), 0).expect("has settings");
        let known = talk_with(talk.as_mut(), &mut reply);
        assert_eq!(known.offers.len(), 9);
        assert_eq!(known.not_tried.len(), 9);
    }
    // One of the maker's that no list has.
    let mut mouse = maya();
    mouse.numbers = [11, 77];
    let found = battery_of(MAYA_RECEIVER, |f| mouse.reply(f));
    assert_eq!(found.name.as_deref(), Some("Lamzu Atlantis series"));
}

#[test]
fn a_mouse_of_another_maker_behind_these_ids_has_no_settings() {
    for numbers in [[6, 13], [2, 39], [87, 3]] {
        let mut mouse = maya();
        mouse.numbers = numbers;
        assert_eq!(mouse.read(MAYA_RECEIVER).offers.len(), 0, "{numbers:?}");
        let found = battery_of(MAYA_RECEIVER, |f| mouse.reply(f));
        assert_eq!(found.name, None);
    }
}

#[test]
fn one_that_is_off_asleep_or_unplugged_has_no_level_and_no_settings() {
    for ids in [MAYA_RECEIVER, X2H_RECEIVER] {
        let mut mouse = maya();
        mouse.online = false;
        let found = battery_of(ids, |f| mouse.reply(f));
        assert_eq!((found.presence, found.percent), (Presence::Off, None));
        assert_eq!(mouse.read(ids).offers.len(), 0);
        let found = battery_of(ids, |_| Vec::new());
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
        // It fell asleep after the receiver had said that it is there.
        let mut mouse = maya();
        let found = battery_of(ids, |f| match f[1] {
            ONLINE => mouse.reply(f),
            _ => Vec::new(),
        });
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    }
}

#[test]
fn a_setting_whose_check_byte_is_wrong_is_not_offered() {
    let mut mouse = x2h();
    mouse.memory[0xB8] ^= 1;
    mouse.memory[0xB2] ^= 1;
    let known = mouse.read(X2H_RECEIVER);
    let fields: Vec<_> = known.offers.iter().map(|o| o.field).collect();
    assert_eq!(fields.len(), 7);
    assert!(!fields.contains(&InputField::SleepAfter));
    assert!(!fields.contains(&InputField::RippleControl));
}

#[test]
fn their_buttons_are_read_and_the_interface_is_not_opened_beside_keys() {
    for ids in [MAYA_CABLE, MAYA_RECEIVER, X2H_CABLE, X2H_RECEIVER] {
        assert!(crate::input::keys::read(listed(ids), 0, ids).is_some());
        assert!(is_shared(listed(ids)));
        assert!(has_buttons(listed(ids)));
    }
    // Of the Redragon only one source says what is on the buttons.
    assert!(!has_buttons(listed((0x3554, 0xFB36))));
    assert!(has_buttons(listed(CABLE)));
}

// A setting that a mouse does not have is `FF FF` in its memory (`atk-control` and `OpenMouse`, of other rows).
#[test]
fn an_atk_mouse_without_them_does_not_show_them() {
    let mut mouse = First::r1();
    mouse.memory[0xAB..0xAD].fill(0xFF);
    mouse.memory[0xB1..0xB3].fill(0xFF);
    let known = mouse.read((0x3554, 0xF58A));
    let fields: Vec<_> = known.offers.iter().map(|o| o.field).collect();
    assert!(!fields.contains(&InputField::MotionSync));
    assert!(!fields.contains(&InputField::RippleControl));
    assert!(fields.contains(&InputField::StraightLines));
}

#[test]
fn every_name_of_a_series_is_listed_once_and_in_order() {
    let keys: Vec<_> = super::super::series::ROWS
        .iter()
        .map(|r| (r.1, r.2))
        .collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]));
    assert!(
        super::super::series::ROWS
            .iter()
            .all(|r| !r.0 && !r.3.is_empty())
    );
}

/// The six buttons of an Atlantis as `lamzu-cfg` `51c08791` reads them: left, right, wheel, back, forward, and the DPI button on
/// its bottom; `derived-upstream`, `src/atlantis.rs`, `action_from_raw`.
const BUTTONS: &str = "01 01 00 53 01 02 00 52 01 04 00 50 01 08 00 4c 01 10 00 44 02 01 00 52";

fn with_buttons(mut mouse: First) -> First {
    let row = hex(BUTTONS);
    mouse.memory[0x60..0x60 + row.len()].copy_from_slice(&row);
    mouse.before = mouse.memory.clone();
    mouse
}

fn dialog(mouse: &mut First, mut talk: Box<dyn keys::KeyDialog>) -> keys::KeyOutcome {
    let mut said = Vec::new();
    for _ in 0..500 {
        let Some(next) = talk.next() else {
            return talk.outcome();
        };
        if let Some(frame) = next.frame {
            said = mouse.reply(frame.bytes());
        }
        if next.read {
            talk.answer(&std::mem::take(&mut said));
        }
    }
    panic!("it never ends");
}

fn buttons_of(mouse: &mut First, ids: (u16, u16)) -> keys::KeyReading {
    let talk = keys::read(listed(ids), 0, ids).expect("has buttons");
    let keys::KeyOutcome::Read(reading) = dialog(mouse, talk) else {
        panic!("not read");
    };
    reading
}

fn change_one(
    mouse: &mut First,
    ids: (u16, u16),
    backup: &mut keys::KeyBackup,
    place: u8,
    to: KeyChange,
) -> Result<keys::KeyOutcome, keys::NotChanged> {
    let now = Timestamp::from_millis(0);
    let talk = keys::change(listed(ids), 0, backup, place.into(), to, now)?;
    Ok(dialog(mouse, talk))
}

#[test]
fn an_atlantis_has_six_buttons_and_changes_one_of_them() {
    let mut mouse = with_buttons(maya());
    let reading = buttons_of(&mut mouse, MAYA_RECEIVER);
    assert_eq!(reading.offers.len(), 6);
    assert!(reading.offers[0].read_only.is_some());
    assert!(reading.offers[1].read_only.is_some());
    assert!(reading.functions.contains(&MouseFunction::ScrollLeft));
    let mut backup = keys::back_up(&reading).expect("whole");
    let to = KeyChange::Mouse(MouseButton::Middle);
    let outcome = change_one(&mut mouse, MAYA_RECEIVER, &mut backup, 4, to).unwrap();
    assert!(
        matches!(outcome, keys::KeyOutcome::Confirmed(_)),
        "{outcome:?}"
    );
    assert_eq!(mouse.written, [(0x70, hex("01 04 00 50"))]);
}

#[test]
fn the_main_buttons_of_an_atlantis_cannot_be_asked_for() {
    let mut mouse = with_buttons(maya());
    let mut backup = keys::back_up(&buttons_of(&mut mouse, MAYA_RECEIVER)).expect("whole");
    for place in [0, 1] {
        let to = KeyChange::Mouse(MouseButton::Middle);
        let refused = change_one(&mut mouse, MAYA_RECEIVER, &mut backup, place, to);
        assert!(matches!(refused, Err(keys::NotChanged::ReadOnly(_))));
    }
    assert_eq!(mouse.written, []);
}

#[test]
fn a_pulsar_has_five_buttons_and_none_of_them_scrolls() {
    let mut mouse = with_buttons(x2h());
    let reading = buttons_of(&mut mouse, X2H_RECEIVER);
    assert_eq!(reading.offers.len(), 5);
    assert!(!reading.functions.contains(&MouseFunction::ScrollLeft));
    let mut backup = keys::back_up(&reading).expect("whole");
    for to in [
        KeyChange::Mouse(MouseButton::WheelUp),
        KeyChange::Function(MouseFunction::ScrollRight),
    ] {
        let refused = change_one(&mut mouse, X2H_RECEIVER, &mut backup, 3, to);
        assert!(
            matches!(refused, Err(keys::NotChanged::NotPossible)),
            "{to:?}"
        );
    }
    let to = KeyChange::Function(MouseFunction::DpiUp);
    let outcome = change_one(&mut mouse, X2H_RECEIVER, &mut backup, 3, to).unwrap();
    assert!(
        matches!(outcome, keys::KeyOutcome::Confirmed(_)),
        "{outcome:?}"
    );
    assert_eq!(mouse.written, [(0x6C, hex("02 02 00 51"))]);
}

#[test]
fn the_profile_of_an_atlantis_is_chosen_and_read_back() {
    let mut mouse = maya();
    let known = mouse.read(MAYA_RECEIVER);
    let choices = Limits::Choices(vec![0, 1, 2, 3]);
    assert_eq!(limits(&known, InputField::Profile), Some(choices));
    let done = mouse.change(MAYA_RECEIVER, &known, &InputSetting::Profile(2));
    assert_eq!(
        value(&done, InputField::Profile),
        Some(InputSetting::Profile(2))
    );
    assert_eq!(mouse.profile, 2);
}
