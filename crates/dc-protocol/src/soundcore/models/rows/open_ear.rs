// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The open earbuds: the `AeroClip` and the C and V series.

use super::{
    Body, HEAD, Personal, SINGLE_DOUBLE_TRIPLE_LONG, Unported, blank, flag, recognised, shown,
};
use crate::soundcore::eq::EqFormat;
use crate::soundcore::messages::ButtonFormat;
use crate::soundcore::models::{
    Button, Feature, Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout,
    TIMING, button,
};

const DOUBLE_TRIPLE: &[Button] = &[
    button(Press::Double, Side::Left),
    button(Press::Double, Side::Right),
    button(Press::Triple, Side::Left),
    button(Press::Triple, Side::Right),
];

/// `AeroClip`. Its state has no charging bytes, so everything after the levels is two bytes earlier than in the
/// other states. A level of 0 is one step of ten. The case level is `0xff` while the earbuds are out of it.
pub(in super::super) const AEROCLIP: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::AeroClip,
    name: "AeroClip",
    upstream_name: "Soundcore AeroClip",
    series: Series::A,
    code: [0x33, 0x88],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 66,
        // not known, and they change between reads; OpenSCQ30 reads no hearing test here
        personal: Personal::At(&[blank(30, 5, 0)]),
        charging: None,
        case_battery: Some(35),
        case_battery_none: Some(0xff),
        firmware_left: Some((4, 5)),
        firmware_right: Some((9, 5)),
        serial: Some((14, 16)),
        dual_enabled: Some(47),
        flags: &[
            flag(Flag::TouchTone, 45, [0x01, 0x83]),
            flag(Flag::LowBatteryPrompt, 46, [0x10, 0x82]),
        ],
        buttons: Some((37, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(50, &EqFormat::ONE_CHANNEL)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: DOUBLE_TRIPLE,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// C30i.
pub(in super::super) const C30I: SoundcoreModel = recognised(
    SoundcoreModelId::C30i,
    "C30i",
    "Soundcore C30i",
    Series::A,
    [0x33, 0x30],
);

/// V20i. No charging bytes and no case level, and a level of 0 is one step of ten. Its presets have other numbers than those of the other models
/// (`OpenSCQ30` `a3876.rs`), so they are not named. Its state also has the lights (bytes 67 to 73), the voice prompt (75) and the balance (80), which
/// the app has no reading for.
pub(in super::super) const V20I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::V20i,
    name: "V20i",
    upstream_name: "Soundcore V20i",
    series: Series::A,
    code: [0x38, 0x76],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    // not used: the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 94,
        charging: None,
        firmware_left: Some((4, 5)),
        firmware_right: Some((9, 5)),
        serial: Some((14, 16)),
        flags: &[flag(Flag::GamingMode, 79, [0x01, 0x87])],
        auto_power_off: Some(76),
        dual_enabled: Some(81),
        buttons: Some((59, &ButtonFormat::ONE_BYTE)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[Unported {
        feature: Feature::Equalizer,
        reason: "this app cannot read the equalizer of this model yet",
    }],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// C50i. derived-private: PN-SC-1 (its vendor UUID ends in `d1101`). No charging bytes and no case level, and a level of 0 is one step of ten. Byte
/// 54 turns every touch control off, which the app has no reading for.
pub(in super::super) const C50I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::C50i,
    name: "C50i",
    upstream_name: "Soundcore C50i",
    series: Series::D,
    code: [0x11, 0x01],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    // not used: the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 69,
        charging: None,
        firmware_left: Some((4, 5)),
        firmware_right: Some((9, 5)),
        serial: Some((14, 16)),
        flags: &[flag(Flag::LowBatteryPrompt, 52, [0x10, 0x82])],
        dual_enabled: Some(53),
        auto_power_off: Some(55),
        ldac: Some(57),
        buttons: Some((43, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(30, &EqFormat::ONE_CHANNEL)),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};
