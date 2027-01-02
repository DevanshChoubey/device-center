// derived-upstream (facts only, no code): OpenSCQ30 (https://github.com/Oppzippy/OpenSCQ30),
// lib/src/devices/soundcore/: for the rows with a layout, a3388.rs, a3909.rs, a3936.rs, a3952.rs, a3953.rs,
// a3955.rs, a3957.rs, a3959.rs, a3968.rs, and of the headphones a3004.rs, a3028.rs,
// a3062.rs and d1402.rs; the state parser in the folder of each, and the
// structures they name in common/ (the link bytes: common/structures/tws_status.rs:12-58), commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.
// The names and codes of the other rows: README.md:18-58, same commit.
// derived-upstream (facts only, no code): PairFree (https://github.com/Omega-Destroyer/PairFree),
// data/soundcore/reports/A3004_05.08.txt and docs/soundcore/PROTOCOL.md section 12, commit
// 46e760b52cf5f172083491f3366afd7da3ee820b, GPL-3.0: the Q20i.
// The vendor UUID of the Space 2: tools/soundcore-device-faker/devices/d1402.toml:3, same commit.
// The vendor UUIDs of the P31i, the R60i NC and the Sleep A30: d1202.toml:3, d1202c.toml:3 and d1301.toml:3 in the same folder, same commit.
// derived-private: PN-SC-1 to PN-SC-6, PN-SC-8 and PN-SC-9.

//! The rows read from `OpenSCQ30`'s model descriptions, one per model code, in one file per series.
//!
//! `OpenSCQ30` describes a state as a list of fields read one after the other; an offset here is the
//! sum of the lengths before the field. Each row with a layout is checked against a state of a real
//! device (`soundcore/captures/`). A new row is sent nothing until `guard::MODEL_SENDS` lists it.
//!
//! A model with no published capture is only [`recognised`]: its row has a name and a UUID. Where
//! `OpenSCQ30` looks for its values is in `docs/soundcore-id-audit.md`, and becomes a layout when a
//! capture can check it.

mod d_series;
mod headphones;
mod liberty;
mod life;
mod open_ear;
mod p_series;
mod space;
mod sport;

pub(super) use d_series::{P31I, R60I_NC, SLEEP_A30};
pub(super) use headphones::{
    LIFE_2_NEO, LIFE_Q20_PLUS, LIFE_Q30, LIFE_Q35, LIFE_TUNE, LIFE_TUNE_PRO, Q11I, Q20I, SPACE_2,
    SPACE_ONE, SPACE_ONE_PRO, SPACE_Q45, VORTEX,
};
pub(super) use liberty::{
    LIBERTY_2_PRO, LIBERTY_2_PRO_PLUS, LIBERTY_3_PRO, LIBERTY_4, LIBERTY_4_PRO, LIBERTY_5,
    LIBERTY_AIR_2_PRO,
};
pub(super) use life::{
    LIFE_A2_NC, LIFE_DOT_2_NC, LIFE_DOT_2S, LIFE_NOTE_3, LIFE_NOTE_3S, LIFE_NOTE_C, LIFE_P2_MINI,
    LIFE_P3,
};
pub(super) use open_ear::{AEROCLIP, C30I, C50I, V20I};
pub(super) use p_series::{A20I, A30I, P20I, P30I, P40I, R50I_VI};
pub(super) use space::SPACE_A40;
pub(super) use sport::SPORT_X20;

use super::{
    Body, Button, Feature, Flag, FlagSlot, Personal, PersonalRange, Press, Series, Side,
    SoundcoreModel, SoundcoreModelId, StateLayout, TIMING, Unported, blank, button,
};
use crate::soundcore::eq::{EqFormat, EqLayout, HearingWrite};

const SOUND_MODES: Unported = Unported {
    feature: Feature::SoundModes,
    reason: "this app cannot read this part of the noise control of this model yet",
};

/// A switch that a recording changes on the model, and that this app has no reading for there.
const fn not_yet(flag: Flag) -> Unported {
    Unported {
        feature: Feature::Flag(flag),
        reason: "this app does not read or change this setting on this model yet",
    }
}

const fn flag(flag: Flag, offset: usize, command: [u8; 2]) -> FlagSlot {
    FlagSlot {
        flag,
        offset,
        command,
    }
}

/// What every state starts with: the two link bytes, the batteries, the firmware of each earbud and
/// the serial number. The rest is absent until a row says where it is. Until a row says where the personal
/// data is, a recording keeps only the bytes that the row reads.
const HEAD: StateLayout = StateLayout {
    body_len: 32,
    other_lens: &[],
    marker: None,
    earbud_link: Some(0),
    battery: 2,
    charging: Some(4),
    case_battery: None,
    case_battery_none: None,
    case_battery_offset: None,
    sound_modes: None,
    firmware_left: Some((6, 5)),
    firmware_right: Some((11, 5)),
    serial: Some((16, 16)),
    code_in_serial: true,
    personal: Personal::NotMapped,
    dual_enabled: None,
    flags: &[],
    auto_power_off: None,
    immersive: None,
    limit_volume: None,
    buttons: None,
    ambient_cycle: None,
    cycle_by_link: false,
    equalizer: None,
    ldac: None,
    spatial_audio: None,
};

/// The age and then the personal part of `HearID` with two channels of ten bands, after the equalizer: the curves, the
/// time and the custom curves (`OpenSCQ30` `common/structures/custom_hear_id.rs:81-120`). Its switch, its type and the
/// genre are readings. `at` is the age; on some models the byte says whether there is a hearing test.
const fn age_and_hear_id(at: usize) -> [PersonalRange; 4] {
    [
        blank(at, 1, 0xff),
        blank(at.saturating_add(2), 20, 0),
        blank(at.saturating_add(22), 4, 0),
        blank(at.saturating_add(27), 20, 0),
    ]
}

/// An equalizer that is shown and not changed.
const fn shown(at: usize, format: &'static EqFormat) -> (usize, EqLayout) {
    (at, EqLayout::Shown(format))
}

/// An equalizer whose write carries the hearing test back.
const fn carrying(
    at: usize,
    format: &'static EqFormat,
    write: &'static HearingWrite,
) -> (usize, EqLayout) {
    (at, EqLayout::ShownWithHearing(format, write))
}

const SINGLE_DOUBLE_LONG: &[Button] = &[
    button(Press::Single, Side::Left),
    button(Press::Single, Side::Right),
    button(Press::Double, Side::Left),
    button(Press::Double, Side::Right),
    button(Press::Long, Side::Left),
    button(Press::Long, Side::Right),
];

const SINGLE_DOUBLE_TRIPLE_LONG: &[Button] = &[
    button(Press::Single, Side::Left),
    button(Press::Single, Side::Right),
    button(Press::Double, Side::Left),
    button(Press::Double, Side::Right),
    button(Press::Triple, Side::Left),
    button(Press::Triple, Side::Right),
    button(Press::Long, Side::Left),
    button(Press::Long, Side::Right),
];

/// A model that is recognised and nothing more: no published capture checks a layout for it, so none
/// is claimed. `guard::nothing_sent` gives the reason every reading shows.
const fn recognised(
    id: SoundcoreModelId,
    name: &'static str,
    upstream_name: &'static str,
    series: Series,
    code: [u8; 2],
) -> SoundcoreModel {
    SoundcoreModel {
        id,
        name,
        upstream_name,
        series,
        code,
        body: Body::Earbuds,
        battery_offset: 0,
        battery_max: 0,
        case_battery_max: 0,
        // no state has this length, so none is ever read
        layout: StateLayout {
            body_len: 0,
            ..HEAD
        },
        auto_power_off_minutes: &[],
        eq_bands: None,
        eq_range_db: None,
        ldac: false,
        dual_connection: false,
        button_order: &[],
        unported: &[],
        low_battery_firmware: None,
        silence_check: false,
        tried: None,
        timing: TIMING,
    }
}
