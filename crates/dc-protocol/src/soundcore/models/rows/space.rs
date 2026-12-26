// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Space series.

use super::{Body, HEAD, Personal, SINGLE_DOUBLE_LONG, age_and_hear_id, blank, flag, not_yet};
use crate::soundcore::eq::{EqFormat, EqLayout, HearingWrite};
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
};

/// Space A40. The case level is a percentage (`PairFree` `docs/soundcore/PROTOCOL.md:207`, 46e760b): `OpenSCQ30` takes it as
/// 0 to 10, and the captured states have 85 and 15 there. A recording changes surround sound (`02 86`), and no source says which byte
/// of the state holds it.
pub(in super::super) const SPACE_A40: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceA40,
    name: "Space A40",
    upstream_name: "Soundcore Space A40",
    series: Series::A,
    code: [0x39, 0x36],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 100,
    layout: StateLayout {
        body_len: 143,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(54);
            [age, curves, time, custom, blank(131, 12, 0xff)]
        }),
        case_battery: Some(124),
        case_battery_none: Some(0xff),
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
        equalizer: Some((
            32,
            EqLayout::ShownWithHearing(&EqFormat::TWO_CHANNELS, &HearingWrite::SPACE_A40),
        )),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[not_yet(Flag::SurroundSound)],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};
