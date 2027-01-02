// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The D series earbuds: the P31i, the R60i NC and the Sleep A30.
//!
//! The vendor UUIDs are from `OpenSCQ30`'s device simulator, and the states are of real ones (`captures/d1202_01.83.txt`,
//! `d1202c_04.89.txt`, `d1301_01.88.txt`; `docs/soundcore-id-audit.md`, "Vendor UUIDs of the D series").

use super::{
    Body, HEAD, Personal, SINGLE_DOUBLE_TRIPLE_LONG, age_and_hear_id, carrying, flag, shown,
};
use crate::soundcore::eq::{EqFormat, HearingWrite};
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, button,
};

/// P31i. derived-upstream: its vendor UUID ends in `d1202` (`OpenSCQ30` `tools/soundcore-device-faker/devices/d1202.toml:3`, b9d2bab). A level of
/// 0 is one step of ten. Its state also has spatial audio (bytes 137 and 138), which the app has no reading for.
pub(in super::super) const P31I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P31i,
    name: "P31i",
    upstream_name: "Soundcore P31i",
    series: Series::D,
    code: [0x12, 0x02],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 152,
        personal: Personal::At(&age_and_hear_id(60)),
        case_battery: Some(37),
        flags: &[
            flag(Flag::TouchTone, 128, [0x01, 0x83]),
            flag(Flag::LowBatteryPrompt, 129, [0x10, 0x82]),
        ],
        ldac: Some(130),
        dual_enabled: Some(131),
        auto_power_off: Some(132),
        limit_volume: Some(134),
        ambient_cycle: Some(118),
        sound_modes: Some((119, &ModesFormat::D1202_APP)),
        buttons: Some((110, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(38, &EqFormat::MAYBE_HEAR_ID)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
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

/// R60i NC. derived-upstream: its vendor UUID ends in `1202c`, with no `d` in front (`d1202c.toml:3`, same commit). That is
/// [`Series::NoLetter`] and the code bytes `20 2c`. Its state is the P31i's, and its serial number starts with `1202` too.
pub(in super::super) const R60I_NC: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::R60iNc,
    name: "R60i NC",
    upstream_name: "Soundcore R60i NC",
    series: Series::NoLetter,
    code: [0x20, 0x2c],
    layout: StateLayout {
        equalizer: Some(carrying(
            38,
            &EqFormat::MAYBE_HEAR_ID,
            &HearingWrite::R60I_NC,
        )),
        spatial_audio: Some(137),
        // r60i-control set the transparency kind on a real one, which the maker's app does not offer on the P31i.
        sound_modes: Some((119, &ModesFormat::D1202)),
        ..P31I.layout
    },
    ..P31I
};

/// Sleep A30. derived-upstream: its vendor UUID ends in `d1301` (`d1301.toml:3`, same commit). No charging bytes and no case level, and a level of 0
/// is one step of ten. Its alarms, its timer, its listening modes and its noise cancelling are its own, and the app has no reading for them.
pub(in super::super) const SLEEP_A30: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SleepA30,
    name: "Sleep A30",
    upstream_name: "Soundcore Sleep A30",
    series: Series::D,
    code: [0x13, 0x01],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    // not used: the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 150,
        // the state has the alarms and other times too, so nothing unread is kept
        personal: Personal::NotMapped,
        charging: None,
        firmware_left: Some((4, 5)),
        firmware_right: Some((9, 5)),
        serial: Some((14, 16)),
        buttons: Some((46, &ButtonFormat::ONE_BYTE)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Triple, Side::Left),
        button(Press::Triple, Side::Right),
    ],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};
