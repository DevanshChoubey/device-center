// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Liberty series.

use super::{EQUALIZER, GESTURES, HEAD, SINGLE_DOUBLE_LONG, SOUND_MODES, flag};
use crate::soundcore::models::{
    Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
};

/// Liberty 3 Pro. Its wearing detection has the command and meaning of `auto-play-pause`.
pub(in super::super) const LIBERTY_3_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty3Pro,
    name: "Liberty 3 Pro",
    upstream_name: "Soundcore Liberty 3 Pro",
    series: Series::A,
    code: [0x39, 0x52],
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
