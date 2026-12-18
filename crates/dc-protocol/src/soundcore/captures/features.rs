//! The settings with more than one format, read from a capture of each model: the noise control block and the
//! touch controls.
//! The expected values are what `OpenSCQ30` asserts for the same packet, else the user's bytes in its
//! field order.

use super::super::messages::{
    ButtonFormat, Gesture, GestureAction, NcMode, SoundModes, TransportMode,
};
use super::super::models::{Button, SoundcoreModel};
use super::states::{model_of, state};

/// A capture, with the last five hex digits of the vendor UUID of its model.
const CAPTURES: [(u128, &str); 18] = [
    (0xb_3936, include_str!("a3936_05.33.txt")),
    (0xb_3952, include_str!("a3952_04.96.txt")),
    (0xb_3953, include_str!("a3953_03.23.txt")),
    (0xb_3955, include_str!("a3955_01.61.txt")),
    (0xb_3955, include_str!("a3955_01.72_one_earbud.txt")),
    (0xb_3957, include_str!("a3957_03.90.txt")),
    (0xb_3959, include_str!("a3959_01.64.txt")),
    (0xb_3968, include_str!("a3968_01.65.txt")),
    (0xb_3028, include_str!("a3028_04.33.txt")),
    (0xb_3028, include_str!("a3028_05.19.txt")),
    (0xb_3004, include_str!("a3004_05.08.txt")),
    (0xb_3062, include_str!("a3062_03.37.txt")),
    (0xd_1402, include_str!("d1402_01.59.txt")),
    (0xd_1402, include_str!("d1402_02.59.txt")),
    (0xb_3388, include_str!("a3388_01.49.txt")),
    (0xb_3388, include_str!("a3388_01.49_out_of_case.txt")),
    (0xb_3909, include_str!("a3909_01.28.txt")),
    (0xb_3947, super::CAPTURE),
];

fn row(suffix: u128) -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e70_0000 | suffix).expect("recognised")
}

/// The decoded state of capture `index` with its model.
fn captured(index: usize) -> (&'static SoundcoreModel, super::super::messages::State) {
    let (suffix, text) = CAPTURES[index];
    let model = row(suffix);
    (model, state(model, text))
}

/// What a block says: ambient, type, manual level, adaptive level, transparency, wind noise,
/// environment detection, transport; `-` for a field the model's block does not have.
fn said(m: &SoundModes) -> String {
    fn word<T: std::fmt::Debug>(value: Option<T>) -> String {
        value.map_or_else(|| "-".to_owned(), |v| format!("{v:?}"))
    }
    [
        word(Some(m.ambient)),
        word(m.nc_mode),
        word(m.manual_level),
        word(m.adaptive_level),
        word(m.transparency),
        word(m.wind_noise),
        word(m.environment_detection),
        word(m.transport),
    ]
    .join(" ")
}

// observed, second hand: the captures. The values OpenSCQ30 asserts for these packets, b9d2bab: a3952.rs:323-328,
// a3953.rs:188-189, a3955.rs:186-195, a3957.rs:196-205, a3959.rs:172-180, a3968.rs:170-177, a3062.rs:113-118,
// d1402.rs:132-133 and :158-159. The bytes of the A3936, A3028 (both) and A3004 packets and of the one-earbud A3955 have no assertion there: the user's
// bytes, in the order of a3936/structures.rs, common/structures/sound_modes.rs and PairFree PROTOCOL.md section 12.
#[test]
fn the_noise_control_of_each_model() {
    let expected = [
        "Transparency Manual 3 0 Fully false - -",
        "Normal Manual 3 0 Fully true - -",
        "Normal - - - - true - -",
        "NoiseCancelling MultiScene 5 1 Vocal true - Outdoor",
        // bytes 119 to 125 of the user: 02 51 00 00 01 ff 00
        "Normal Manual 5 1 Fully true - Transport",
        "NoiseCancelling Manual 5 0 Fully false - Plane",
        "NoiseCancelling Manual 5 5 - true - Outdoor",
        "NoiseCancelling Manual 3 2 Vocal false - -",
        "NoiseCancelling Transportation 0 - Fully - - -",
        // bytes 35 to 38 of the user: 01 01 00 00
        "Transparency Outdoor 0 - Fully - - -",
        "Transparency - - - - true - -",
        "Transparency Adaptive 5 0 - false - -",
        "NoiseCancelling - 5 - - - - -",
        "NoiseCancelling - 5 - - - - -",
    ];
    for (i, expected) in expected.into_iter().enumerate() {
        let (model, state) = captured(i);
        let block = state.sound_modes.expect("sound modes");
        assert_eq!(said(&block), expected, "{} ({i})", model.name);
        // a block goes back as it came: every field has its place and the rest is carried
        let back = block.encode().unwrap();
        if model.name == "P30i / R50i NC" {
            // the vendor's app writes the sixth byte as 1 or 0: see `carried_switch`
            assert_eq!(back, [0, 0x55, 0, 0, 1, 0, 1]);
        } else {
            assert_eq!(back, &block.raw[..block.format.len], "{}", model.name);
        }
    }
    for i in [14, 15, 16] {
        let (model, state) = captured(i);
        assert_eq!(state.sound_modes, None, "{}", model.name);
    }
}

// derived-upstream: OpenSCQ30 a3936/structures.rs and common/structures/ambient_sound_mode.rs (the wind byte: bit 0 the
// setting, bit 1 heard), b9d2bab, and PairFree PROTOCOL.md section 12, 46e760b: `8D` on the Q20i is on.
#[test]
fn heard_wind_is_not_sent_back() {
    let (model, _) = captured(10);
    let (_, format) = model.layout.sound_modes.expect("a format");
    let block = SoundModes::decode(&[2, 0, 0, 0, 0x8d, 0xfc], format).expect("modes");
    assert_eq!(block.wind_noise, Some(true));
    assert_eq!(block.encode().unwrap(), [2, 0, 0, 0, 1, 0xfc]);
}

// our rule A1: a value the model's table does not have is unknown, and one the model does not have is refused.
#[test]
fn a_value_of_another_model_is_refused() {
    let format = |i: usize| captured(i).0.layout.sound_modes.expect("a format").1;
    // the Liberty 5 has plane and car only
    let block = SoundModes::decode(&[0, 0x51, 0, 2, 0, 0, 1], format(5)).expect("modes");
    assert_eq!(block.transport, Some(TransportMode::Unknown(1)));
    assert!(block.encode().is_err());
    // the Space A40 has no multi scene mode, three levels and no way of travelling
    let block = SoundModes::decode(&[0, 0x30, 1, 0, 1, 0], format(0)).expect("modes");
    for refused in [
        SoundModes {
            nc_mode: Some(NcMode::MultiScene),
            ..block
        },
        SoundModes {
            manual_level: Some(4),
            ..block
        },
        SoundModes {
            transport: Some(TransportMode::Plane),
            ..block
        },
    ] {
        assert!(refused.encode().is_err(), "{refused:?}");
    }
    let weak = SoundModes {
        manual_level: Some(1),
        ..block
    };
    assert_eq!(weak.encode().unwrap(), [0, 0x10, 1, 0, 1, 0]);
}

/// Each gesture of a state as `press side: action`, in the order of the row.
fn gestures(index: usize) -> Vec<String> {
    let (_, state) = captured(index);
    let word = |(button, gesture): &(Button, Gesture)| {
        format!("{:?} {:?}: {:?}", button.press, button.side, gesture.action)
    };
    state.gestures.iter().map(word).collect()
}

// observed, second hand: the captures. The values OpenSCQ30 asserts for these packets, b9d2bab: a3952.rs:329-340,
// a3955.rs:196-207, a3957.rs:206-213, a3959.rs:178-187, a3968.rs:181-186, a3388.rs:169-172 and a3909.rs:185-188. For the A3936, the A3953,
// the one-earbud A3955 and the A3388 out of its case it asserts nothing about them: the user's bytes, read by hand with the formats of
// common/structures/button_configuration.rs (the bytes are in the comments).
#[test]
fn the_touch_controls_of_each_model() {
    let expected: [(usize, &str); 11] = [
        // 00 11 00 00 11 63 11 66 11 44 11 44: a single tap is off although it has an action
        (
            0,
            "NoAction NoAction Next PlayPause NoiseControl NoiseControl",
        ),
        (
            1,
            "NoAction NoAction Next PlayPause NoiseControl NoiseControl",
        ),
        // 11 66 11 66 11 34 11 34 (11 24 11 24) 11 52 11 53
        (
            2,
            "PlayPause PlayPause NoiseControl NoiseControl Previous Next",
        ),
        (
            3,
            "NoAction NoAction Next PlayPause NoiseControl NoAction NoiseControl NoiseControl",
        ),
        // ff ff 63 66 ff ff 44 44, one earbud alone: the high halves
        (
            4,
            "NoAction NoAction PlayPause PlayPause NoAction NoAction NoiseControl NoiseControl",
        ),
        (
            5,
            "PlayPause PlayPause Previous Next NoAction NoAction NoiseControl NoiseControl",
        ),
        (
            6,
            "VolumeDown VolumeUp PlayPause PlayPause Previous Next NoiseControl NoiseControl",
        ),
        (
            7,
            "VolumeDown PlayPause VolumeUp Next NoiseControl NoiseControl",
        ),
        (14, "PlayPause PlayPause Previous Next"),
        // 66 66 33 33
        (15, "PlayPause PlayPause Next Next"),
        (16, "Previous VolumeDown Next VolumeUp"),
    ];
    for (i, expected) in expected {
        let (model, state) = captured(i);
        let actions: Vec<_> = state
            .gestures
            .iter()
            .map(|(_, g)| format!("{:?}", g.action))
            .collect();
        assert_eq!(actions.join(" "), expected, "{} ({i})", model.name);
        let order: Vec<_> = state.gestures.iter().map(|(b, _)| *b).collect();
        assert_eq!(order, model.button_order, "{}", model.name);
    }
    // the order of a row is the order of the bytes: one model in full
    assert_eq!(
        gestures(16),
        [
            "Double Left: Previous",
            "Long Left: VolumeDown",
            "Double Right: Next",
            "Long Right: VolumeUp"
        ]
    );
}

// derived-upstream: OpenSCQ30 a3936.rs:103-124 and :193-199 (gaming mode is action 9, for a double or a long press), b9d2bab; the byte
// is not in the capture. The Liberty 4 NC has no such action. Our rule A1: an on byte that is neither is not "on".
#[test]
fn a_gesture_byte_means_what_the_model_says() {
    let read =
        |format: &ButtonFormat, bytes: [u8; 2], alone| format.decode(&bytes, alone).unwrap().action;
    let a40 = ButtonFormat::SPACE_A40;
    assert_eq!(read(&a40, [0x11, 0x69], false), GestureAction::GamingMode);
    assert_eq!(read(&a40, [0x11, 0x69], true), GestureAction::PlayPause);
    assert_eq!(read(&a40, [0x10, 0x69], false), GestureAction::NoAction);
    assert_eq!(read(&a40, [0x12, 0x69], false), GestureAction::Unknown(2));
    let liberty = ButtonFormat::LIBERTY_4_NC;
    assert_eq!(
        read(&liberty, [0x00, 0x09], false),
        GestureAction::Unknown(9)
    );
    assert_eq!(read(&liberty, [0x00, 0x63], true), GestureAction::Next);
    assert_eq!(
        read(&ButtonFormat::LIBERTY_2_PRO, [0x11, 0], false),
        GestureAction::Unknown(0x11)
    );
}
