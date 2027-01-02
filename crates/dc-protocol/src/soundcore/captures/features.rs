//! The settings with more than one format, read from a capture of each model: the noise control block, the
//! touch controls and the equalizer.
//! The expected values are what `OpenSCQ30` asserts for the same packet, else the user's bytes in its
//! field order.

use super::super::eq::{EqError, EqPreset, EqState, HearIdKind};
use super::super::messages::{
    AmbientMode, ButtonFormat, Gesture, GestureAction, Message, NcMode, SoundModes, TransportMode,
    decode,
};
use super::super::models::{Button, Feature, SOUNDCORE_MODELS, SoundcoreModel};
use super::states::{model_of, state};

/// A capture, with the last five hex digits of the vendor UUID of its model.
const CAPTURES: [(u128, &str); 21] = [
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
    (0xb_3029, include_str!("a3029_03.50.txt")),
    // the service these headphones list
    (0xb_302a, include_str!("a3028_05.24.txt")),
    (0xb_3954, include_str!("a3954_04.29.txt")),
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
            // the sixth byte is ff in the state and 00 in the recorded writes: see `unset_as_zero`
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

// our rules A1 and H2: a state is read only when its serial number starts with the code of the row. Each capture is read as it is. The
// Liberty 4 NC keeps the behaviour it was released with, and the state of the Liberty 2 Pro has no serial number (a3909.rs, b9d2bab).
#[test]
fn a_state_that_names_another_model_is_not_read() {
    let unchecked = [
        (0xb_3947, include_str!("liberty_4_nc_08.61.txt")),
        (0xb_3909, include_str!("a3909_01.28.txt")),
    ];
    for (suffix, text) in CAPTURES.into_iter().chain(unchecked) {
        let model = row(suffix);
        let mut frame = super::states::state_frame(text);
        assert!(matches!(decode(&frame, model), Ok(Message::State(_))));
        if let Some((at, _)) = model.layout.serial {
            // no model has this code
            frame.body[at..at + 4].copy_from_slice(b"9999");
        }
        let read = matches!(decode(&frame, model), Ok(Message::State(_)));
        let kept = unchecked.iter().any(|(code, _)| *code == suffix);
        assert_eq!(read, kept, "{}", model.name);
    }
}

// The codes are those of the captures above, of `issues.rs` and of the R50i VI, which has the layout of the P20i (docs/soundcore-id-audit.md, "Not settled"): each row has a place for the serial number, or
// its state could never be read.
#[test]
fn thirty_five_models_must_be_named_by_their_state() {
    let mut checked: Vec<_> = SOUNDCORE_MODELS
        .iter()
        .filter(|m| m.layout.body_len > 0 && m.layout.code_in_serial)
        .map(|m| (m.code, m.layout.serial.is_some()))
        .collect();
    checked.sort_unstable();
    let codes = [
        [0x11, 0x01],
        [0x12, 0x02],
        [0x13, 0x01],
        [0x14, 0x02],
        [0x20, 0x2c],
        [0x30, 0x04],
        [0x30, 0x05],
        [0x30, 0x27],
        [0x30, 0x28],
        [0x30, 0x29],
        [0x30, 0x30],
        [0x30, 0x33],
        [0x30, 0x35],
        [0x30, 0x40],
        [0x30, 0x45],
        [0x30, 0x62],
        [0x33, 0x88],
        [0x38, 0x76],
        [0x39, 0x33],
        [0x39, 0x36],
        [0x39, 0x39],
        [0x39, 0x43],
        [0x39, 0x44],
        [0x39, 0x45],
        [0x39, 0x48],
        [0x39, 0x49],
        [0x39, 0x52],
        [0x39, 0x53],
        [0x39, 0x54],
        [0x39, 0x55],
        [0x39, 0x57],
        [0x39, 0x58],
        [0x39, 0x59],
        [0x39, 0x68],
        [0x39, 0x69],
    ];
    assert_eq!(checked, codes.map(|code| (code, true)));
}

// observed, second hand: captures/a3954_04.29.txt, with the values that SoundcoreNext's core/data/a3954-state.json expects of it (c1bf3e6): noise
// cancelling at place 11, wind noise reduction on, a custom curve of 18 and 8 tenths of a decibel, then flat. 13 is what the same earbuds
// reported in airplane mode (README.md:39): no place on the scale, so the mode next to it is not one either.
#[test]
fn the_noise_control_and_the_equalizer_of_the_liberty_4_pro() {
    let (model, state) = captured(20);
    assert_eq!(model.name, "Liberty 4 Pro");
    let block = state.sound_modes.expect("sound modes");
    assert_eq!(said(&block), "NoiseCancelling - - - - true - -");
    assert_eq!((block.raw[1], block.unknown_position()), (11, None));
    assert_eq!(block.encode().unwrap(), [0, 11, 0, 1, 0xff]);
    assert_eq!(
        state.equalizer.unwrap().state(),
        Ok(EqState::Custom([18, 8, 0, 0, 0, 0, 0, 0]))
    );
    for (place, unknown) in [
        (0, Some(0)),
        (1, None),
        (11, None),
        (12, Some(12)),
        (13, Some(13)),
    ] {
        let block = SoundModes::decode(&[0, place, 1, 1, 0xff], block.format).unwrap();
        assert_eq!(block.unknown_position(), unknown, "{place}");
    }
}

// observed, second hand: captures/a3029_03.50.txt, bytes 35 to 38: 00 00 01 00. PairFree reads the same in them (PROTOCOL.md:417, 0ebba78):
// noise cancelling, transport. The equalizer is the user's bytes 2 to 11: preset 0, flat.
#[test]
fn the_noise_control_and_the_equalizer_of_the_life_tune() {
    let (model, state) = captured(18);
    assert_eq!(model.name, "Life Tune");
    let block = state.sound_modes.expect("sound modes");
    assert_eq!(
        said(&block),
        "NoiseCancelling Transportation 0 - Vocal - - -"
    );
    assert_eq!(
        state.equalizer.unwrap().state(),
        Ok(EqState::Preset(EqPreset::SoundcoreSignature))
    );
}

// observed, second hand: captures/a3028_05.24.txt: bytes 35 to 38 are 00 02 00 00, and bytes 2 to 11 fe fe 9d 93 94 9f aa 8d 8f 78: a custom curve, in
// tenths of a dB above 120. The bytes in the order of OpenSCQ30 a3028/packets/state_update_packet.rs:56-67, b9d2bab.
#[test]
fn the_noise_control_and_the_equalizer_of_a_life_q30_with_firmware_05_24() {
    let (model, state) = captured(19);
    assert_eq!(model.name, "Life Q30 / Q30");
    assert_eq!(
        said(&state.sound_modes.expect("sound modes")),
        "NoiseCancelling Indoor 0 - Fully - - -"
    );
    assert_eq!(
        state.equalizer.unwrap().state(),
        Ok(EqState::Custom([37, 27, 28, 39, 50, 21, 23, 0]))
    );
}

// our rule A1: a byte this app does not change goes back as the device reported it. derived-upstream: bit 0 is the setting and bit 1 says
// that wind is heard, and OpenSCQ30 sends the second one back (common/structures/wind_noise.rs:29-31, b9d2bab). 03 and ff are in no recording
// of these two models. The other bytes are those of a recorded state (a3936_05.33.txt, a3959_01.64.txt), the sixth of the P30i as
// `unset_as_zero` has it. The mode changes to 2, normal.
#[test]
fn the_wind_byte_goes_back_as_reported() {
    for reported in [0x00, 0x01, 0x03, 0xff] {
        for (i, before) in [
            (0, vec![1, 0x30, 0, 0, reported, 0]),
            (6, vec![0, 0x55, 0, 0, reported, 0, 1]),
        ] {
            let (model, _) = captured(i);
            let (_, format) = model.layout.sound_modes.expect("a format");
            let block = SoundModes::decode(&before, format).expect("modes");
            let mut mode = block;
            mode.ambient = AmbientMode::Normal;
            let mut after = before.clone();
            after[0] = 2;
            assert_eq!(mode.encode().unwrap(), after, "{}", model.name);
            // a change of the setting itself changes bit 0 and nothing else
            let mut wind = block;
            wind.wind_noise = Some(reported & 1 == 0);
            let mut after = before;
            after[4] = reported ^ 1;
            assert_eq!(wind.encode().unwrap(), after, "{}", model.name);
        }
    }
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

// observed, second hand: the captures. The values OpenSCQ30 asserts for these packets, b9d2bab: a3955.rs:186-210 (Electronic),
// a3957.rs:196-217, a3968.rs:170-194 (a custom curve), a3062.rs:113-123 (Podcast), d1402.rs:129-170 (Acoustic for 02.59). The others are
// the user's bytes, read by hand: the preset id, low byte first, then a byte of tenths of a dB plus 120 for each band.
#[test]
fn the_equalizer_of_each_model() {
    use EqPreset::{Acoustic, Electronic, Piano, Podcast, Rock, SoundcoreSignature};
    let expected = [
        (0, EqState::Preset(SoundcoreSignature)),
        (1, EqState::Preset(SoundcoreSignature)),
        (2, EqState::Preset(SoundcoreSignature)),
        (3, EqState::Preset(Electronic)),
        (4, EqState::Preset(SoundcoreSignature)),
        (5, EqState::Preset(SoundcoreSignature)),
        // fe fe 65 78 a1 ab ab 98 90 b3
        (6, EqState::Custom([-19, 0, 41, 51, 51, 32, 24, 59])),
        (7, EqState::Custom([0; 8])),
        (8, EqState::Preset(Piano)),
        (9, EqState::Preset(SoundcoreSignature)),
        (10, EqState::Preset(Rock)),
        (11, EqState::Preset(Podcast)),
        (12, EqState::Preset(SoundcoreSignature)),
        (13, EqState::Preset(Acoustic)),
        (14, EqState::Preset(SoundcoreSignature)),
        // 1e 00: a preset with no name in the sources
        (15, EqState::Preset(EqPreset::Unknown(30))),
    ];
    for (i, expected) in expected {
        let (model, state) = captured(i);
        assert_eq!(
            state.equalizer.unwrap().state(),
            Ok(expected),
            "{} ({i})",
            model.name
        );
        assert_eq!(model.unported(Feature::Equalizer), None);
    }
    // the Liberty 2 Pro reports a preset that does not follow the earbuds
    let (model, state) = captured(16);
    assert!(state.equalizer.is_none() && model.unported(Feature::Equalizer).is_some());
}

/// What the equalizer of capture `index` says when the byte at each place of its block has this value.
fn changed(index: usize, bytes: &[(usize, u8)]) -> Result<EqState, EqError> {
    let (suffix, text) = CAPTURES[index];
    let model = row(suffix);
    let mut frame = super::states::state_frame(text);
    let (start, _) = model.layout.equalizer.unwrap();
    for (at, value) in bytes {
        *frame.body[start..].get_mut(*at).unwrap() = *value;
    }
    let Message::State(state) = decode(&frame, model).unwrap() else {
        panic!("not a state");
    };
    state.equalizer.unwrap().state()
}

// derived-upstream: OpenSCQ30 common/structures/custom_hear_id.rs:81-120 and basic_hear_id.rs:31-60 (the switch, the curves, the time, the
// type, the custom curves, the genre), b9d2bab, after the equalizer and the age. PairFree eq_presets.json a3005, a3035 and
// a3062, 46e760b: Bass Booster is 7e7e there. Our rule A1: while the hearing curve is on the preset is not what plays,
// and a switch that is neither 0 nor 1 says nothing.
#[test]
fn the_hearing_curve_comes_before_the_preset() {
    let hearing = |kind, genre| Ok(EqState::HearId { kind, genre });
    for i in [0, 1, 2, 3, 5, 7] {
        let on = changed(i, &[(23, 1), (48, 2), (69, 5)]);
        assert_eq!(on, hearing(HearIdKind::Genre, Some(5)), "{i}");
        let unknown = changed(i, &[(23, 7)]);
        assert_eq!(unknown, Err(EqError::HearIdSwitch(7)), "{i}");
    }
    for i in [11, 13] {
        let on = changed(i, &[(14, 1), (29, 1), (40, 3)]);
        assert_eq!(on, hearing(HearIdKind::Custom, Some(3)), "{i}");
    }
    assert_eq!(changed(8, &[(12, 1)]), hearing(HearIdKind::Initial, None));
    for i in [10, 11, 13] {
        let booster = changed(i, &[(0, 0x7e), (1, 0x7e)]);
        assert_eq!(booster, Ok(EqState::Preset(EqPreset::BassBooster)), "{i}");
    }
    let other = changed(6, &[(0, 0x7e), (1, 0x7e)]);
    assert_eq!(other, Ok(EqState::Preset(EqPreset::Unknown(0x7e7e))));
}
