// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Sport series.

use super::{Body, HEAD, Personal, SINGLE_DOUBLE_LONG, age_and_hear_id, blank, flag, shown};
use crate::soundcore::eq::EqFormat;
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
};

/// Sport X20. The noise control cycle byte has one set for both earbuds in its low half and one for a single
/// earbud in its high half.
pub(in super::super) const SPORT_X20: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SportX20,
    name: "Sport X20",
    upstream_name: "Soundcore Sport X20",
    series: Series::A,
    code: [0x39, 0x68],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 143,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(60);
            [age, curves, time, custom, blank(131, 12, 0xff)]
        }),
        case_battery: Some(37),
        dual_enabled: Some(126),
        flags: &[
            flag(Flag::SurroundSound, 124, [0x02, 0x86]),
            flag(Flag::TouchTone, 127, [0x01, 0x83]),
        ],
        auto_power_off: Some(128),
        ambient_cycle: Some(116),
        cycle_by_link: true,
        sound_modes: Some((117, &ModesFormat::THREE_LEVELS)),
        buttons: Some((110, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(38, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};
