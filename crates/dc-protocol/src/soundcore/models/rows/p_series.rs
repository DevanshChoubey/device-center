// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The P series.

use super::{EQUALIZER, GESTURES, HEAD, SOUND_MODES, flag};
use crate::soundcore::models::{
    Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, button,
};

/// P40i.
pub(in super::super) const P40I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P40i,
    name: "P40i",
    upstream_name: "Soundcore P40i",
    series: Series::A,
    code: [0x39, 0x55],
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 153,
        case_battery: Some(37),
        dual_enabled: Some(135),
        flags: &[
            flag(Flag::TouchTone, 134, [0x01, 0x83]),
            flag(Flag::LowBatteryPrompt, 142, [0x10, 0x82]),
        ],
        auto_power_off: Some(139),
        limit_volume: Some(136),
        ambient_cycle: Some(118),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: &[
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
        button(Press::Double, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Triple, Side::Left),
        button(Press::Triple, Side::Right),
        button(Press::Long, Side::Left),
        button(Press::Long, Side::Right),
    ],
    unported: &[SOUND_MODES, EQUALIZER, GESTURES],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};
