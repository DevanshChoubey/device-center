//! The models whose state an owner posted, or keeps in the tests of a program of their own, and whose layout `OpenSCQ30` has: two sources.
//! The expected values are the bytes of the capture, read by hand in `OpenSCQ30`'s field order.

use super::super::eq::{EqPreset, EqState};
use super::super::messages::{Message, SoundcoreAutoPowerOff, State, decode};
use super::super::models::{Feature, Flag, SoundcoreModel, SoundcoreModelId};
use super::states::{model_of, state, state_frame};

/// The captures here, with the last five hex digits of the vendor UUID of the model.
const CAPTURES: [(u128, &str, &str); 13] = [
    (0xb_3944, "Life P2 Mini", include_str!("a3944_02.27.txt")),
    (0xb_3948, "A20i", include_str!("a3948_24.56.txt")),
    (
        0xb_3949,
        "P20i / P25i / R50i",
        include_str!("a3949_08.30.txt"),
    ),
    (
        0xb_3949,
        "P20i / P25i / R50i",
        include_str!("a3949_19.43.txt"),
    ),
    (0xb_3939, "Life P3", include_str!("a3939_12.14.txt")),
    (0xb_3876, "V20i", include_str!("a3876_03.15.txt")),
    (0xd_1101, "C50i", include_str!("d1101_01.28.txt")),
    (0xd_1202, "P31i", include_str!("d1202_01.83.txt")),
    (0x1_202c, "R60i NC", include_str!("d1202c_04.89.txt")),
    (0xd_1301, "Sleep A30", include_str!("d1301_01.88.txt")),
    (0xb_3005, "Q11i", include_str!("a3005_01.21.txt")),
    (0xb_3035, "Space One", include_str!("a3035_06.90.txt")),
    (0xb_3040, "Space Q45", include_str!("a3040_06.34.txt")),
];

/// The model with these last digits of its vendor UUID; the R60i NC has a 1 where the others have the letter of a series.
fn row(suffix: u128) -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e70_0000 | suffix).expect("recognised")
}

/// Every model here, once.
pub(super) fn models_of_owners() -> Vec<&'static SoundcoreModel> {
    let mut rows: Vec<_> = CAPTURES.iter().map(|(s, ..)| row(*s)).collect();
    rows.dedup_by_key(|m| m.id);
    rows
}

fn read(name: &str) -> State {
    let (suffix, _, capture) = CAPTURES.iter().find(|(_, n, _)| *n == name).unwrap();
    state(row(*suffix), capture)
}

fn preset(s: &State) -> Option<EqState> {
    s.equalizer.as_ref().map(|e| e.state().unwrap())
}

// observed, second hand. Every state is read at its own length and at no other (rule A1), and names its model.
#[test]
fn each_state_is_read_at_its_own_length() {
    for (suffix, name, capture) in CAPTURES {
        let model = row(suffix);
        assert_eq!(model.name, name);
        let mut frame = state_frame(capture);
        assert_eq!(frame.body.len(), model.layout.body_len, "{name}");
        assert!(matches!(decode(&frame, model), Ok(Message::State(_))));
        frame.body.push(0);
        let len = frame.body.len();
        let refused = Ok(Message::StateLayoutNotPorted { len });
        assert_eq!(decode(&frame, model), refused, "{name}");
        // no recording holds anything of the owner's serial number after the code
        let (at, _) = model.layout.serial.unwrap();
        assert_eq!(&frame.body[at + 4..at + 16], b"FICTION00001", "{name}");
    }
}

// observed, second hand: the issue names the firmware, or the program that keeps the state does; it is also in the bytes.
#[test]
fn the_battery_and_the_firmware_of_each() {
    // left, right, case; left charging; left and right firmware
    let expected = [
        (5, Some(255), None, Some(0), "02.27", "02.27"),
        (5, Some(5), None, Some(0), "24.56", "24.56"),
        (5, Some(5), None, Some(0), "08.30", "08.30"),
        (3, Some(3), None, Some(0), "19.43", "19.43"),
        (4, Some(4), None, Some(0), "12.14", "12.14"),
        (255, Some(5), None, None, "", "03.15"),
        (9, Some(0), None, None, "01.28", ""),
        (9, Some(9), Some(3), Some(0), "01.83", "01.83"),
        (9, Some(9), Some(9), Some(0), "04.89", "04.89"),
        (4, Some(4), None, None, "01.88", "01.88"),
        (7, None, None, Some(0), "01.21", ""),
        (4, None, None, Some(255), "06.90", ""),
        (3, None, None, Some(255), "06.34", ""),
    ];
    for ((suffix, name, capture), want) in CAPTURES.into_iter().zip(expected) {
        let model = row(suffix);
        let s = state(model, capture);
        let text = |f: &Result<String, _>| f.clone().unwrap_or_default();
        let (left, right) = (text(&s.firmware_left), text(&s.firmware_right));
        assert_eq!(
            (s.left, s.right, s.case, s.left_charging),
            (want.0, want.1, want.2, want.3),
            "{name}"
        );
        assert_eq!((left.as_str(), right.as_str()), (want.4, want.5), "{name}");
        // every level of an earbud that is there is on the scale of the row
        let (l, r) = s.earbuds();
        for (level, there) in [(Some(s.left), l), (s.right, r)] {
            if there == super::super::messages::EarbudPresence::Present
                && let Some(level) = level
            {
                assert!(level + model.battery_offset <= model.battery_max, "{name}");
            }
        }
    }
}

// derived-upstream: OpenSCQ30 a3944.rs, a3948.rs, a3949.rs, a3933.rs, a3876.rs, d1101.rs, d1202.rs, d1301.rs, a3005.rs, a3035.rs and a3040.rs
// (the scale of the levels and the times), b9d2bab.
#[test]
fn the_scales_and_the_times() {
    use SoundcoreModelId as M;
    for m in models_of_owners() {
        let ten = [M::V20i, M::C50i, M::P31i, M::R60iNc, M::SleepA30, M::Q11i].contains(&m.id);
        let scale = if ten { (1, 10) } else { (0, 5) };
        assert_eq!((m.battery_offset, m.battery_max), scale, "{}", m.name);
        let minutes: &[u16] = if [M::V20i, M::P31i, M::R60iNc].contains(&m.id) {
            &[10, 20, 30, 60]
        } else if [M::C50i, M::Q11i, M::SpaceOne, M::SpaceQ45].contains(&m.id) {
            &[30, 60, 90, 120]
        } else {
            &[]
        };
        assert_eq!(m.auto_power_off_minutes, minutes, "{}", m.name);
        assert_eq!(m.low_battery_firmware, None);
    }
}

#[test]
fn the_switches_and_the_automatic_power_off() {
    let minutes = |m| Some(SoundcoreAutoPowerOff::Minutes(m));
    for (name, flags, off, dual, ldac) in [
        ("Life P2 Mini", vec![(Flag::TouchTone, 1)], None, None, None),
        ("A20i", vec![(Flag::TouchTone, 1)], None, None, None),
        (
            "P20i / P25i / R50i",
            vec![(Flag::GamingMode, 0), (Flag::TouchTone, 1)],
            None,
            None,
            None,
        ),
        (
            "Life P3",
            vec![(Flag::TouchTone, 0), (Flag::GamingMode, 0)],
            None,
            None,
            None,
        ),
        (
            "V20i",
            vec![(Flag::GamingMode, 0)],
            minutes(30),
            Some(1),
            None,
        ),
        (
            "C50i",
            vec![(Flag::LowBatteryPrompt, 1)],
            minutes(30),
            Some(1),
            Some(0),
        ),
        (
            "P31i",
            vec![(Flag::TouchTone, 1), (Flag::LowBatteryPrompt, 1)],
            minutes(30),
            Some(1),
            Some(0),
        ),
        (
            "R60i NC",
            vec![(Flag::TouchTone, 1), (Flag::LowBatteryPrompt, 1)],
            minutes(60),
            Some(1),
            Some(0),
        ),
        ("Sleep A30", vec![], None, None, None),
        ("Q11i", vec![], minutes(60), Some(1), None),
        (
            "Space One",
            vec![(Flag::AutoPlayPause, 1)],
            minutes(30),
            Some(0),
            Some(1),
        ),
        ("Space Q45", vec![], minutes(60), Some(1), Some(0)),
    ] {
        let s = read(name);
        assert_eq!(s.flags, flags, "{name}");
        assert_eq!(
            (s.auto_power_off, s.dual_enabled, s.ldac),
            (off, dual, ldac),
            "{name}"
        );
    }
}

/// The actions of [`the_touch_controls`], in the order of the row.
const TOUCHES: [(&str, &str); 12] = [
    (
        "Life P2 Mini",
        "NoAction NoAction PlayPause PlayPause Previous Next",
    ),
    (
        "A20i",
        "PlayPause Next NoAction Previous VolumeDown VolumeUp",
    ),
    (
        "P20i / P25i / R50i",
        "NoAction NoAction VoiceAssistant PlayPause Previous Next",
    ),
    // left double, left long, right double, right long, left single, right single: the last two are off
    (
        "Life P3",
        "Next NoiseControl PlayPause NoiseControl NoAction NoAction",
    ),
    // one earbud is in use: the high half
    (
        "V20i",
        "NoAction NoAction NoAction PlayPause NoAction NoAction NoAction NoAction",
    ),
    (
        "C50i",
        "PlayPause NoAction Next NoAction NoAction NoAction NoAction NoAction",
    ),
    (
        "P31i",
        "NoAction NoAction Next PlayPause NoAction NoAction NoiseControl NoiseControl",
    ),
    (
        "R60i NC",
        "VolumeDown VolumeUp PlayPause PlayPause NoiseControl NoiseControl Previous Next",
    ),
    // 13 is the change of the listening mode, which the app has no name for
    ("Sleep A30", "PlayPause Unknown(13) VolumeDown VolumeUp"),
    ("Q11i", ""),
    ("Space One", ""),
    ("Space Q45", ""),
];

#[test]
fn the_touch_controls() {
    for (name, expected) in TOUCHES {
        let s = read(name);
        let actions = s.gestures.iter().map(|(_, g)| format!("{:?}", g.action));
        assert_eq!(actions.collect::<Vec<_>>().join(" "), expected, "{name}");
    }
}

#[test]
fn the_noise_control() {
    for (name, cycle, raw, mode) in [
        (
            "Life P3",
            Some(5),
            vec![2, 1, 0, 0],
            "Normal Some(Outdoor) None",
        ),
        (
            "P31i",
            Some(0x33),
            vec![0, 0x50, 0, 0, 0, 0, 0, 0],
            "NoiseCancelling Some(Manual) Some(5)",
        ),
        (
            "R60i NC",
            Some(0x33),
            vec![0, 0x41, 1, 0, 1, 0, 0, 0],
            "NoiseCancelling Some(Manual) Some(4)",
        ),
        (
            "Space One",
            Some(3),
            vec![0, 0x50, 0, 0, 1, 5],
            "NoiseCancelling Some(Manual) Some(5)",
        ),
        (
            "Space Q45",
            Some(7),
            vec![0, 0x50, 1, 0, 0, 5],
            "NoiseCancelling Some(Manual) Some(5)",
        ),
    ] {
        let s = read(name);
        let modes = s.sound_modes.unwrap();
        assert_eq!(s.cycle, cycle, "{name}");
        assert_eq!(&modes.raw[..modes.format.len], raw, "{name}");
        let said = format!(
            "{:?} {:?} {:?}",
            modes.ambient, modes.nc_mode, modes.manual_level
        );
        assert_eq!(said, mode, "{name}");
        // it goes back as it came
        assert_eq!(modes.encode().unwrap(), raw, "{name}");
    }
    for name in [
        "Life P2 Mini",
        "A20i",
        "P20i / P25i / R50i",
        "V20i",
        "C50i",
        "Sleep A30",
        "Q11i",
    ] {
        assert!(read(name).sound_modes.is_none(), "{name}");
    }
}

#[test]
fn the_equalizer() {
    let named = |p| Some(EqState::Preset(p));
    for (name, expected) in [
        ("Life P2 Mini", named(EqPreset::SoundcoreSignature)),
        ("A20i", named(EqPreset::BassBooster)),
        ("P20i / P25i / R50i", named(EqPreset::Piano)),
        (
            "Life P3",
            Some(EqState::Custom([1, 23, 41, 57, 42, 57, 41, 7])),
        ),
        ("V20i", None),
        ("C50i", named(EqPreset::BassBooster)),
        ("P31i", named(EqPreset::SoundcoreSignature)),
        (
            "R60i NC",
            Some(EqState::Custom([11, 20, 16, 8, 1, 3, 16, 31])),
        ),
        ("Sleep A30", None),
        ("Q11i", named(EqPreset::SoundcoreSignature)),
        ("Space One", named(EqPreset::Piano)),
        ("Space Q45", named(EqPreset::SoundcoreSignature)),
    ] {
        assert_eq!(preset(&read(name)), expected, "{name}");
    }
    assert!(row(0xb_3876).unported(Feature::Equalizer).is_some());
}

// observed, second hand: issue 386 of OpenSCQ30 has a Life P2 Mini whose state is 44 bytes long and begins otherwise. Nothing of it is read.
#[test]
fn another_life_p2_mini_is_not_read() {
    let mut frame = state_frame(CAPTURES[0].2);
    frame.body.truncate(44);
    let refused = Ok(Message::StateLayoutNotPorted { len: 44 });
    assert_eq!(decode(&frame, row(0xb_3944)), refused);
}

// observed, second hand: the serial numbers of both R60i NC whose states were posted start with 1202, not with the digits of the code.
#[test]
fn the_r60i_nc_is_named_by_1202() {
    let mut frame = state_frame(CAPTURES[8].2);
    let model = row(0x1_202c);
    assert!(model.is_named_by_serial(&frame.body));
    frame.body[16..20].copy_from_slice(b"202c");
    assert_eq!(decode(&frame, model), Ok(Message::StateOfAnotherModel));
}
