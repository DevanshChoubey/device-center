// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Liberty series.

use super::{
    EQUALIZER, GESTURES, HEAD, SINGLE_DOUBLE_LONG, SINGLE_DOUBLE_TRIPLE_LONG, SOUND_MODES, flag,
    recognised,
};
use crate::soundcore::models::{
    Feature, Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
    Unported, button,
};

/// Liberty 3 Pro. Its wearing detection has the command and meaning of `auto-play-pause`.
pub(in super::super) const LIBERTY_3_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty3Pro,
    name: "Liberty 3 Pro",
    upstream_name: "Soundcore Liberty 3 Pro",
    series: Series::A,
    code: [0x39, 0x52],
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 153,
        case_battery: Some(130),
        flags: &[
            flag(Flag::TouchTone, 127, [0x01, 0x83]),
            flag(Flag::AutoPlayPause, 128, [0x01, 0x81]),
            flag(Flag::WearingTone, 136, [0x01, 0x8C]),
        ],
        auto_power_off: Some(138),
        ambient_cycle: Some(120),
        ldac: Some(133),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: false,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[SOUND_MODES, EQUALIZER, GESTURES],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

const NO_SCALE: &str = "the scale of this model's battery levels is not known";

/// Liberty 4. The levels are not read: `OpenSCQ30` takes 5 as full, and says that it has seen only 5. Byte 103
/// is the length of the block after it, and the offsets hold for 18. Long presses are left out, as there:
/// setting one has no effect.
pub(in super::super) const LIBERTY_4: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty4,
    name: "Liberty 4",
    upstream_name: "Soundcore Liberty 4",
    series: Series::A,
    code: [0x39, 0x53],
    battery_offset: 0,
    // not used while the scale is not known
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 158,
        marker: Some((103, 18)),
        dual_enabled: Some(139),
        flags: &[
            flag(Flag::AutoPlayPause, 133, [0x01, 0x81]),
            flag(Flag::WearingTone, 143, [0x01, 0x8C]),
            flag(Flag::LowBatteryPrompt, 144, [0x10, 0x82]),
        ],
        auto_power_off: Some(140),
        ambient_cycle: Some(120),
        ldac: Some(138),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
        button(Press::Double, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Triple, Side::Left),
        button(Press::Triple, Side::Right),
    ],
    unported: &[
        Unported {
            feature: Feature::EarbudBattery,
            reason: NO_SCALE,
        },
        Unported {
            feature: Feature::CaseBattery,
            reason: NO_SCALE,
        },
        SOUND_MODES,
        EQUALIZER,
        GESTURES,
    ],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

/// Liberty 5. A level of 0 is one step of ten, and 9 is full.
pub(in super::super) const LIBERTY_5: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty5,
    name: "Liberty 5",
    upstream_name: "Soundcore Liberty 5",
    series: Series::A,
    code: [0x39, 0x57],
    battery_offset: 1,
    battery_max: 10,
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 154,
        case_battery: Some(37),
        dual_enabled: Some(130),
        flags: &[
            flag(Flag::WearingTone, 127, [0x01, 0x8C]),
            flag(Flag::LowBatteryPrompt, 128, [0x10, 0x82]),
            flag(Flag::SoundLeakCompensation, 143, [0x10, 0x86]),
            flag(Flag::AutoPlayPause, 144, [0x01, 0x81]),
            flag(Flag::TouchTone, 145, [0x01, 0x83]),
            flag(Flag::GamingMode, 146, [0x10, 0x85]),
        ],
        auto_power_off: Some(131),
        limit_volume: Some(133),
        ambient_cycle: Some(118),
        ldac: Some(129),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[SOUND_MODES, EQUALIZER, GESTURES],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

/// Liberty 4 Pro.
pub(in super::super) const LIBERTY_4_PRO: SoundcoreModel = recognised(
    SoundcoreModelId::Liberty4Pro,
    "Liberty 4 Pro",
    "Soundcore Liberty 4 Pro",
    Series::A,
    [0x39, 0x54],
);
