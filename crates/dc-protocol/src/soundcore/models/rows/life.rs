// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Life series.

use super::{Body, HEAD, Personal, SINGLE_DOUBLE_LONG, age_and_hear_id, flag, recognised, shown};
use crate::soundcore::eq::EqFormat;
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, button,
};

/// Life P2 Mini. The state has no case level. Another variant of these earbuds sends a state of another length (issue 386 of `OpenSCQ30`), which
/// is not read. A single tap has one action for both cases, so the action for one earbud alone is not read.
pub(in super::super) const LIFE_P2_MINI: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeP2Mini,
    name: "Life P2 Mini",
    upstream_name: "Soundcore Life P2 Mini",
    series: Series::A,
    code: [0x39, 0x44],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 88,
        flags: &[flag(Flag::TouchTone, 72, [0x01, 0x83])],
        buttons: Some((55, &ButtonFormat::LIBERTY_4_NC)),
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

/// Life Note 3S.
pub(in super::super) const LIFE_NOTE_3S: SoundcoreModel = recognised(
    SoundcoreModelId::LifeNote3s,
    "Life Note 3S",
    "Soundcore Life Note 3S",
    Series::A,
    [0x39, 0x45],
);

/// Life Note 3.
pub(in super::super) const LIFE_NOTE_3: SoundcoreModel = recognised(
    SoundcoreModelId::LifeNote3,
    "Life Note 3",
    "Soundcore Life Note 3",
    Series::A,
    [0x39, 0x33],
);

/// Life P3. `OpenSCQ30` reads it as the Life Note 3 (`device_model.rs:116`, b9d2bab). Wearing detection (byte 123) and the case level (125)
/// are `ff` in the recorded state, so they are left out.
pub(in super::super) const LIFE_P3: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeP3,
    name: "Life P3",
    upstream_name: "Soundcore Life P3",
    series: Series::A,
    code: [0x39, 0x39],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 132,
        // the age and HearID as on the Life Note 3, which are ff in the recorded state
        personal: Personal::At(&age_and_hear_id(54)),
        flags: &[
            flag(Flag::TouchTone, 122, [0x01, 0x83]),
            flag(Flag::GamingMode, 124, [0x01, 0x87]),
        ],
        ambient_cycle: Some(115),
        sound_modes: Some((116, &ModesFormat::LIFE_P3)),
        buttons: Some((103, &ButtonFormat::LIFE_P3)),
        equalizer: Some(shown(32, &EqFormat::MAYBE_HEAR_ID)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
    ],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life Dot 2S.
pub(in super::super) const LIFE_DOT_2S: SoundcoreModel = recognised(
    SoundcoreModelId::LifeDot2s,
    "Life Dot 2S",
    "Soundcore Life Dot 2S",
    Series::A,
    [0x39, 0x26],
);

/// Life Dot 2 NC.
pub(in super::super) const LIFE_DOT_2_NC: SoundcoreModel = recognised(
    SoundcoreModelId::LifeDot2Nc,
    "Life Dot 2 NC",
    "Soundcore Life Dot 2 NC",
    Series::A,
    [0x39, 0x31],
);

/// Life A2 NC.
pub(in super::super) const LIFE_A2_NC: SoundcoreModel = recognised(
    SoundcoreModelId::LifeA2Nc,
    "Life A2 NC",
    "Soundcore Life A2 NC",
    Series::A,
    [0x39, 0x35],
);
