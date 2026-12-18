// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Space series.

use super::{Body, HEAD, Personal, SINGLE_DOUBLE_LONG, age_and_hear_id, blank, flag, shown};
use crate::soundcore::eq::EqFormat;
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Feature, Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, Unported,
};

/// Space A40. The case level is not read: `OpenSCQ30` takes it as 0 to 10, and the captured state
/// has 85 there.
pub(in super::super) const SPACE_A40: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceA40,
    name: "Space A40",
    upstream_name: "Soundcore Space A40",
    series: Series::A,
    code: [0x39, 0x36],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used while the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 143,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(54);
            [age, curves, time, custom, blank(131, 12, 0xff)]
        }),
        dual_enabled: Some(127),
        flags: &[
            flag(Flag::TouchTone, 123, [0x01, 0x83]),
            flag(Flag::GamingMode, 130, [0x01, 0x87]),
        ],
        auto_power_off: Some(128),
        ambient_cycle: Some(116),
        ldac: Some(126),
        sound_modes: Some((117, &ModesFormat::THREE_LEVELS)),
        buttons: Some((104, &ButtonFormat::SPACE_A40)),
        equalizer: Some(shown(32, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[Unported {
        feature: Feature::CaseBattery,
        reason: "the scale of this model's case battery level is not known",
    }],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};
