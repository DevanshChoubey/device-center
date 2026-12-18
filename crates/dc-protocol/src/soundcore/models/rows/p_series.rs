// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The P series, with the A and R models that share its code or its protocol.

use super::{
    Body, HEAD, Personal, SINGLE_DOUBLE_TRIPLE_LONG, age_and_hear_id, blank, flag, not_yet,
    recognised, shown,
};
use crate::soundcore::eq::EqFormat;
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
};

/// P40i.
pub(in super::super) const P40I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P40i,
    name: "P40i",
    upstream_name: "Soundcore P40i",
    series: Series::A,
    code: [0x39, 0x55],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 153,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(60);
            [
                age,
                curves,
                time,
                custom,
                blank(126, 6, 0),
                blank(143, 10, 0xff),
            ]
        }),
        case_battery: Some(37),
        dual_enabled: Some(135),
        flags: &[
            flag(Flag::TouchTone, 134, [0x01, 0x83]),
            flag(Flag::LowBatteryPrompt, 142, [0x10, 0x82]),
        ],
        auto_power_off: Some(139),
        limit_volume: Some(136),
        ambient_cycle: Some(118),
        sound_modes: Some((119, &ModesFormat::P40I)),
        buttons: Some((110, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(38, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

/// P30i and R50i NC. The state has no case level. `OpenSCQ30` also reads gaming mode (byte 78), from
/// firmware 01.60 on, and a recording changes it; a row cannot say that yet, so it is `unported`.
pub(in super::super) const P30I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P30i,
    name: "P30i / R50i NC",
    upstream_name: "Soundcore P30i / R50i NC",
    series: Series::A,
    code: [0x39, 0x59],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 10,
    // not used: the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 91,
        dual_enabled: Some(73),
        flags: &[
            flag(Flag::TouchTone, 72, [0x01, 0x83]),
            flag(Flag::SurroundSound, 74, [0x02, 0x86]),
            flag(Flag::LowBatteryPrompt, 77, [0x10, 0x82]),
        ],
        auto_power_off: Some(75),
        ambient_cycle: Some(63),
        sound_modes: Some((64, &ModesFormat::P30I)),
        buttons: Some((55, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(32, &EqFormat::ONE_CHANNEL)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[not_yet(Flag::GamingMode)],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

/// P20i, P25i and R50i.
pub(in super::super) const P20I: SoundcoreModel = recognised(
    SoundcoreModelId::P20i,
    "P20i / P25i / R50i",
    "Soundcore P20i / P25i / R50i",
    Series::A,
    [0x39, 0x49],
);

/// A20i.
pub(in super::super) const A20I: SoundcoreModel = recognised(
    SoundcoreModelId::A20i,
    "A20i",
    "Soundcore A20i",
    Series::A,
    [0x39, 0x48],
);
