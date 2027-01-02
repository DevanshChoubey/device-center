// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Life series.

use super::{Body, HEAD, Personal, SINGLE_DOUBLE_LONG, age_and_hear_id, blank, flag, shown};
use crate::soundcore::eq::{EqFormat, HearIdAt};
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, button,
};

/// Life P2 Mini. The state has no case level. Another variant of these earbuds sends a state of another length (issue 386 of `OpenSCQ30`), which
/// is not read. A single tap has one action for both cases, so the action for one earbud alone is not read.
pub(in super::super) const LIFE_P2_MINI: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeP2Mini,
    name: "Life P2 Mini",
    upstream_name: "Soundcore Life P2 Mini",
    series: Series::A,
    code: [0x39, 0x44],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 88,
        flags: &[flag(Flag::TouchTone, 72, [0x01, 0x83])],
        buttons: Some((55, &ButtonFormat::LIBERTY_4_NC)),
        equalizer: Some(shown(32, &EqFormat::ONE_CHANNEL)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life Note C: the app builds it with the classes it builds the Life P2 Mini with (`PairFree` 67877f47
/// `data/soundcore/devices.json` `A3943`). No real one was recorded.
pub(in super::super) const LIFE_NOTE_C: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeNoteC,
    name: "Life Note C",
    upstream_name: "Soundcore Life Note C",
    code: [0x39, 0x43],
    ..LIFE_P2_MINI
};

/// Life Note 3S, read from the Soundcore 2.9.9 A3933 parser and `OpenSCQ30` a3945.
pub(in super::super) const LIFE_NOTE_3S: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeNote3s,
    name: "Life Note 3S",
    upstream_name: "Soundcore Life Note 3S",
    series: Series::A,
    code: [0x39, 0x45],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 72,
        personal: Personal::At(&[]),
        case_battery: Some(69),
        case_battery_none: Some(0xff),
        flags: &[
            flag(Flag::TouchTone, 66, [0x01, 0x83]),
            flag(Flag::AutoPlayPause, 67, [0x01, 0x81]),
            flag(Flag::GamingMode, 68, [0x01, 0x87]),
        ],
        buttons: Some((54, &ButtonFormat::LIFE_P3)),
        equalizer: Some(shown(
            32,
            &EqFormat {
                hear_id: None,
                ..EqFormat::TWO_CHANNELS
            },
        )),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: LIFE_P3.button_order,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life Note 3: the same state as the Life P3, including the shorter state without optional flags.
pub(in super::super) const LIFE_NOTE_3: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeNote3,
    name: "Life Note 3",
    upstream_name: "Soundcore Life Note 3",
    code: [0x39, 0x33],
    layout: StateLayout {
        body_len: 132,
        other_lens: &[122],
        case_battery: Some(125),
        case_battery_none: Some(0xff),
        flags: &[
            flag(Flag::TouchTone, 122, [0x01, 0x83]),
            flag(Flag::AutoPlayPause, 123, [0x01, 0x81]),
            flag(Flag::GamingMode, 124, [0x01, 0x87]),
        ],
        ..LIFE_P3.layout
    },
    ..LIFE_P3
};

/// Life P3. `OpenSCQ30` reads it as the Life Note 3 (`device_model.rs:116`, b9d2bab). Wearing detection (byte 123) and the case level (125)
/// are `ff` in the recorded state, so they are left out.
pub(in super::super) const LIFE_P3: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeP3,
    name: "Life P3",
    upstream_name: "Soundcore Life P3",
    series: Series::A,
    code: [0x39, 0x39],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 132,
        // the age and HearID as on the Life Note 3, which are ff in the recorded state
        personal: Personal::At(&age_and_hear_id(54)),
        flags: &[
            flag(Flag::TouchTone, 122, [0x01, 0x83]),
            flag(Flag::GamingMode, 124, [0x01, 0x87]),
        ],
        ambient_cycle: Some(115),
        sound_modes: Some((116, &ModesFormat::LIFE_P3)),
        buttons: Some((103, &ButtonFormat::LIFE_P3)),
        equalizer: Some(shown(32, &EqFormat::MAYBE_HEAR_ID)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
    ],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life Dot 2S: the vendor's 2.9.9 parser uses a four-step battery scale.
pub(in super::super) const LIFE_DOT_2S: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeDot2s,
    name: "Life Dot 2S",
    upstream_name: "Soundcore Life Dot 2S",
    series: Series::A,
    code: [0x39, 0x26],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 4,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 59,
        firmware_left: None,
        firmware_right: None,
        serial: None,
        code_in_serial: false,
        personal: Personal::At(&[blank(24, 2, 0xff), blank(27, 20, 0)]),
        buttons: Some((47, &ButtonFormat::LIFE_P3)),
        equalizer: Some(shown(
            6,
            &EqFormat {
                bands: 8,
                hear_id: Some(HearIdAt {
                    switch: 20,
                    kind_and_genre: None,
                    ff_is_none: false,
                }),
                ..EqFormat::TWO_CHANNELS
            },
        )),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: LIFE_P3.button_order,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

// PairFree data/soundcore/devices.json, A3931 and A3935 (Soundcore 2.9.9 A3951 parser),
// 67877f4, and OpenSCQ30 a3931, b9d2bab: two eight-band curves, no serial or firmware.
const DOT_2_NC_EQ: EqFormat = EqFormat {
    channels: 2,
    hear_id: None,
    ..EqFormat::LIFE_Q30
};

/// Life Dot 2 NC. The serial number is not in this state and cannot verify the model.
pub(in super::super) const LIFE_DOT_2_NC: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeDot2Nc,
    name: "Life Dot 2 NC",
    upstream_name: "Soundcore Life Dot 2 NC",
    series: Series::A,
    code: [0x39, 0x31],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 44,
        firmware_left: None,
        firmware_right: None,
        serial: None,
        code_in_serial: false,
        sound_modes: Some((36, &ModesFormat::LIFE_P3)),
        equalizer: Some(shown(6, &DOT_2_NC_EQ)),
        buttons: Some((24, &ButtonFormat::LIFE_P3)),
        flags: &[flag(Flag::TouchTone, 41, [0x01, 0x83])],
        auto_power_off: Some(42),
        ..HEAD
    },
    auto_power_off_minutes: &[5, 10, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
    ],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life A2 NC uses the same state as the Life Dot 2 NC.
pub(in super::super) const LIFE_A2_NC: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeA2Nc,
    name: "Life A2 NC",
    upstream_name: "Soundcore Life A2 NC",
    code: [0x39, 0x35],
    ..LIFE_DOT_2_NC
};

#[cfg(test)]
mod older_life_tests {
    use super::{LIFE_A2_NC, LIFE_DOT_2_NC};
    use crate::soundcore::frame::Frame;
    use crate::soundcore::messages::{AmbientMode, Message, NcMode, TransparencyMode, decode};

    #[test]
    fn dot_and_a2_read_the_a3951_family_state() {
        // Derived: PairFree devices.json A3931/A3935, Soundcore 2.9.9 A3951 parser.
        // Fictional values, arranged by that layout; this is not a device capture.
        let mut body = vec![0; 44];
        body[1] = 1;
        body[2] = 4;
        body[3] = 3;
        body[6..24].fill(120);
        body[36..40].copy_from_slice(&[0, 2, 1, 0]);
        body[41] = 1;
        for model in [&LIFE_DOT_2_NC, &LIFE_A2_NC] {
            let frame = Frame {
                command: 0x0101,
                body: body.clone(),
            };
            let Message::State(state) = decode(&frame, model).expect("state") else {
                panic!("state was not decoded");
            };
            assert_eq!((state.left, state.right), (4, Some(3)));
            let modes = state.sound_modes.expect("noise control");
            assert_eq!(modes.ambient, AmbientMode::NoiseCancelling);
            assert_eq!(modes.nc_mode, Some(NcMode::Indoor));
            assert_eq!(modes.transparency, Some(TransparencyMode::Vocal));
            assert!(state.equalizer.is_some());
            assert!(state.firmware_left.is_err());
        }
    }
}
