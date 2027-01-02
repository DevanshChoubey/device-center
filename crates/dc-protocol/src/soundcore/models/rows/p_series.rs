// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The P series, with the A and R models that share its code or its protocol.

use super::{
    Body, HEAD, Personal, SINGLE_DOUBLE_LONG, SINGLE_DOUBLE_TRIPLE_LONG, age_and_hear_id, blank,
    flag, shown,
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
        // PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L1051: the byte after the auto power off bytes.
        immersive: Some(141),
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
    tried: None,
    timing: TIMING,
};

/// P30i and R50i NC. The state has no case level. Gaming mode and the low battery prompt need a certain firmware
/// (`FLAG_FIRMWARE`). Their bytes: `OpenSCQ30`, and `PairFree`'s reading of the vendor's parser class for this model
/// (`data/soundcore/devices.json:3950-3994`, 0ebba78).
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
            flag(Flag::GamingMode, 78, [0x01, 0x87]),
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
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// A30i: `A3958AnalysisService` and `A3958CmdService`, the classes the app builds the P30i with (`PairFree` 67877f47
/// `data/soundcore/devices.json` `A3958`). No real one was recorded.
pub(in super::super) const A30I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::A30i,
    name: "A30i",
    upstream_name: "Soundcore A30i",
    code: [0x39, 0x58],
    ..P30I
};

/// P20i, P25i and R50i. The state has no case level.
pub(in super::super) const P20I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P20i,
    name: "P20i / P25i / R50i",
    upstream_name: "Soundcore P20i / P25i / R50i",
    series: Series::A,
    code: [0x39, 0x49],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 88,
        flags: &[
            flag(Flag::GamingMode, 71, [0x01, 0x87]),
            flag(Flag::TouchTone, 72, [0x01, 0x83]),
        ],
        buttons: Some((55, &ButtonFormat::A20I)),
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

/// R50i VI: the maker's app builds it with the classes and the data source of the P20i (`PairFree` docs/soundcore/PROTOCOL.md:642,
/// 67877f4). Not tried on the earbuds.
pub(in super::super) const R50I_VI: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::R50iVi,
    name: "R50i VI",
    upstream_name: "Soundcore R50i VI",
    code: [0x39, 0x69],
    ..P20I
};

/// A20i. The state has no case level.
pub(in super::super) const A20I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::A20i,
    name: "A20i",
    upstream_name: "Soundcore A20i",
    series: Series::A,
    code: [0x39, 0x48],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 88,
        flags: &[flag(Flag::TouchTone, 72, [0x01, 0x83])],
        buttons: Some((55, &ButtonFormat::A20I)),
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
