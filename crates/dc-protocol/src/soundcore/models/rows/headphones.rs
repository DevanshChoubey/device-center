// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The headphones. Each has one battery and one firmware version, and no case or link bytes.

use super::{
    Body, HEAD, Personal, SOUND_MODES, Unported, blank, carrying, flag, recognised, shown,
};
use crate::soundcore::eq::{EqFormat, HearingWrite};
use crate::soundcore::messages::ModesFormat;
use crate::soundcore::models::{
    Feature, Flag, Series, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
};

/// Headphones that are only [`recognised`].
const fn headphones(
    id: SoundcoreModelId,
    name: &'static str,
    upstream_name: &'static str,
    series: Series,
    code: [u8; 2],
) -> SoundcoreModel {
    SoundcoreModel {
        body: Body::Headband,
        ..recognised(id, name, upstream_name, series, code)
    }
}

/// What the state of the newer headphones starts with: the level, the charging byte, the firmware and the serial
/// number. The rest is absent until a row says where it is.
const HEADBAND: StateLayout = StateLayout {
    body_len: 23,
    earbud_link: None,
    battery: 0,
    charging: Some(1),
    firmware_left: Some((2, 5)),
    firmware_right: None,
    serial: Some((7, 16)),
    ..HEAD
};

/// Life Q30 and Q30. The firmware and the serial number come after the equalizer, the hearing test and the noise
/// control. Firmware 05.19 and 05.24 have three more bytes at the end than 04.33, and 03.50 ends after the serial number. `OpenSCQ30` also finds a touch control switch
/// (byte 61) and dual connection (62) there, but does not show them, so they are left out.
pub(in super::super) const LIFE_Q30: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeQ30,
    name: "Life Q30 / Q30",
    upstream_name: "Soundcore Life Q30 / Q30",
    series: Series::A,
    code: [0x30, 0x28],
    body: Body::Headband,
    battery_offset: 0,
    battery_max: 5,
    // not used: headphones have no case
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 67,
        other_lens: &[60, 70],
        firmware_left: Some((39, 5)),
        serial: Some((44, 16)),
        // the gender, the age, and HearID with two channels of eight bands and its time
        personal: Personal::At(&[blank(12, 2, 0), blank(15, 20, 0)]),
        auto_power_off: Some(63),
        sound_modes: Some((35, &ModesFormat::LIFE_Q30)),
        equalizer: Some(shown(2, &EqFormat::LIFE_Q30)),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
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
};

/// Life Tune. `OpenSCQ30` reads it as the Life Q30 (`device_model.rs:98`, b9d2bab). The one recorded state ends after the serial number,
/// where the Life Q30's has the automatic power off, so nothing there says what that is set to.
pub(in super::super) const LIFE_TUNE: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeTune,
    name: "Life Tune",
    upstream_name: "Soundcore Life Tune",
    code: [0x30, 0x29],
    layout: StateLayout {
        body_len: 60,
        other_lens: &[],
        auto_power_off: None,
        ..LIFE_Q30.layout
    },
    auto_power_off_minutes: &[],
    unported: &[Unported {
        feature: Feature::AutoPowerOff,
        reason: "the status of this model does not say what its automatic power off is set to",
    }],
    ..LIFE_Q30
};

/// Life Q35 and Life Tune Pro share the A3027 state layout. `OpenSCQ30`'s
/// A3027 parser and the vendor app's A3951-family layout (PairFree
/// `docs/soundcore/PROTOCOL.md`, section 12) agree on the fields. The last
/// byte is an optional touch-function switch; its semantics are not shown.
const fn q35(
    id: SoundcoreModelId,
    name: &'static str,
    upstream_name: &'static str,
    code: [u8; 2],
) -> SoundcoreModel {
    SoundcoreModel {
        id,
        name,
        upstream_name,
        code,
        layout: StateLayout {
            body_len: 61,
            other_lens: &[62],
            auto_power_off: None,
            sound_modes: Some((35, &ModesFormat::A3951_SCENES)),
            ..LIFE_Q30.layout
        },
        auto_power_off_minutes: &[],
        ..LIFE_Q30
    }
}

/// Life Q35.
pub(in super::super) const LIFE_Q35: SoundcoreModel = q35(
    SoundcoreModelId::LifeQ35,
    "Life Q35",
    "Soundcore Life Q35",
    [0x30, 0x27],
);

/// Life Tune Pro.
pub(in super::super) const LIFE_TUNE_PRO: SoundcoreModel = q35(
    SoundcoreModelId::LifeTunePro,
    "Life Tune Pro",
    "Soundcore Life Tune Pro",
    [0x30, 0x30],
);

/// Life 2 Neo: Soundcore 2.9.9's A3951 manager and `OpenSCQ30`'s A3033 state layout.
pub(in super::super) const LIFE_2_NEO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Life2Neo,
    name: "Life 2 Neo",
    upstream_name: "Soundcore Life 2 Neo",
    series: Series::A,
    code: [0x30, 0x33],
    body: Body::Headband,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 34,
        firmware_left: Some((12, 5)),
        serial: Some((17, 16)),
        personal: Personal::At(&[]),
        flags: &[flag(Flag::AutoPlayPause, 33, [0x01, 0x81])],
        equalizer: Some(shown(
            2,
            &EqFormat {
                hear_id: None,
                ..EqFormat::LIFE_Q30
            },
        )),
        ..HEADBAND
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
};

/// Vortex. `OpenSCQ30` reads its state as that of two earbuds, with two levels, although these are headphones: a
/// capture has to show what the second level is.
pub(in super::super) const VORTEX: SoundcoreModel = headphones(
    SoundcoreModelId::Vortex,
    "Vortex",
    "Soundcore Vortex",
    Series::A,
    [0x30, 0x31],
);

/// Q20i. `OpenSCQ30` describes the first 39 bytes of its state, and `PairFree` adds two bytes of noise control after them. A
/// real state has 61, and no source says what the rest holds, so a recording keeps only what is read here.
pub(in super::super) const Q20I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Q20i,
    name: "Q20i",
    upstream_name: "Soundcore Q20i",
    series: Series::A,
    code: [0x30, 0x04],
    body: Body::Headband,
    battery_offset: 0,
    battery_max: 5,
    // not used: headphones have no case
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 61,
        personal: Personal::NotMapped,
        sound_modes: Some((35, &ModesFormat::Q20I)),
        equalizer: Some(shown(23, &EqFormat::Q20I)),
        ..HEADBAND
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[],
    unported: &[SOUND_MODES],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Q11i. A level of 0 is one step of ten.
pub(in super::super) const Q11I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Q11i,
    name: "Q11i",
    upstream_name: "Soundcore Q11i",
    series: Series::A,
    code: [0x30, 0x05],
    body: Body::Headband,
    battery_offset: 1,
    battery_max: 10,
    // not used: headphones have no case
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 55,
        dual_enabled: Some(41),
        auto_power_off: Some(46),
        equalizer: Some(shown(23, &EqFormat::Q20I)),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: true,
    button_order: &[],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Space One. Its state also has the double press of the button (byte 67), the noise control voice prompt (90) and the low battery prompt (91),
/// which has another command than on the other models. The app reads none of these.
pub(in super::super) const SPACE_ONE: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceOne,
    name: "Space One",
    upstream_name: "Soundcore Space One",
    series: Series::A,
    code: [0x30, 0x35],
    body: Body::Headband,
    battery_offset: 0,
    battery_max: 5,
    // not used: headphones have no case
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 95,
        // an unknown byte that looks like an age, another one, and HearID with one channel of ten bands
        personal: Personal::At(&[blank(35, 2, 0xff), blank(38, 14, 0), blank(53, 10, 0)]),
        ambient_cycle: Some(68),
        flags: &[flag(Flag::AutoPlayPause, 76, [0x01, 0x81])],
        ldac: Some(81),
        dual_enabled: Some(82),
        auto_power_off: Some(85),
        limit_volume: Some(87),
        sound_modes: Some((69, &ModesFormat::SPACE_ONE)),
        equalizer: Some(carrying(
            23,
            &EqFormat::ONE_CHANNEL_HEAR_ID,
            &HearingWrite::SPACE_ONE,
        )),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Space Q45. Its state also has the double press of the button (byte 47), the voice prompt (70) and the low battery prompt (71), which has
/// another command than on the other models. The app reads none of these.
pub(in super::super) const SPACE_Q45: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceQ45,
    name: "Space Q45",
    upstream_name: "Soundcore Space Q45",
    series: Series::A,
    code: [0x30, 0x40],
    body: Body::Headband,
    battery_offset: 0,
    battery_max: 5,
    // not used: headphones have no case
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 142,
        // five unknown bytes, of which one looks like an age; then HearID with two channels of ten bands, its time, the custom curves and
        // their compressed copy
        personal: Personal::At(&[blank(72, 5, 0), blank(78, 24, 0), blank(103, 30, 0)]),
        ambient_cycle: Some(48),
        ldac: Some(61),
        dual_enabled: Some(62),
        auto_power_off: Some(65),
        limit_volume: Some(67),
        sound_modes: Some((49, &ModesFormat::SPACE_ONE_PRO)),
        equalizer: Some(shown(23, &EqFormat::SPACE_Q45)),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Space One Pro. A level of 0 is one step of ten. Its state also has Dolby Audio (byte 77), side tone (85) and the
/// noise control voice prompt (86), which the app has no reading for.
pub(in super::super) const SPACE_ONE_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceOnePro,
    name: "Space One Pro",
    upstream_name: "Soundcore Space One Pro",
    series: Series::A,
    code: [0x30, 0x62],
    body: Body::Headband,
    battery_offset: 1,
    battery_max: 10,
    // not used: headphones have no case
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 95,
        // the age in the Space 2's state, which starts the same; then HearID with one channel of ten bands
        personal: Personal::At(&[blank(36, 1, 0xff), blank(38, 14, 0), blank(53, 10, 0)]),
        ambient_cycle: Some(68),
        flags: &[flag(Flag::LowBatteryPrompt, 76, [0x10, 0x82])],
        ldac: Some(78),
        dual_enabled: Some(79),
        auto_power_off: Some(80),
        limit_volume: Some(82),
        sound_modes: Some((69, &ModesFormat::SPACE_ONE_PRO)),
        equalizer: Some(carrying(
            23,
            &EqFormat::ONE_CHANNEL_HEAR_ID,
            &HearingWrite::SPACE_ONE_PRO,
        )),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Space 2. A level of 0 is one step of ten. Its state also has the long press of the button (byte 70), the noise control
/// voice prompt (81) and the wake word (94), which the app has no reading for.
pub(in super::super) const SPACE_2: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Space2,
    name: "Space 2",
    upstream_name: "Soundcore Space 2",
    series: Series::D,
    code: [0x14, 0x02],
    body: Body::Headband,
    battery_offset: 1,
    battery_max: 10,
    // not used: headphones have no case
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 103,
        // the age, HearID with one channel of ten bands, and five last bytes that are not known but are ff in both
        // captures, like an age that is not set
        personal: Personal::At(&[
            blank(36, 1, 0xff),
            blank(38, 14, 0),
            blank(53, 10, 0),
            blank(98, 5, 0xff),
        ]),
        ambient_cycle: Some(69),
        flags: &[
            flag(Flag::SurroundSound, 78, [0x02, 0x86]),
            flag(Flag::LowBatteryPrompt, 82, [0x10, 0x82]),
            flag(Flag::AutoPlayPause, 93, [0x01, 0x81]),
        ],
        ldac: Some(83),
        dual_enabled: Some(84),
        auto_power_off: Some(85),
        limit_volume: Some(87),
        sound_modes: Some((71, &ModesFormat::SPACE_2)),
        equalizer: Some(shown(23, &EqFormat::ONE_CHANNEL_HEAR_ID)),
        ..HEADBAND
    },
    auto_power_off_minutes: &[30, 60, 180, 300],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[],
    unported: &[SOUND_MODES],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Life Q20+: the app builds it with the manager of the Life Q30 family, with the same state and sound mode reads
/// (`PairFree` 67877f47 `data/soundcore/devices.json` `A3045`). No real one was recorded.
pub(in super::super) const LIFE_Q20_PLUS: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LifeQ20Plus,
    name: "Life Q20+",
    upstream_name: "Soundcore Life Q20+",
    code: [0x30, 0x45],
    // 70 bytes were seen on a real Life Q30 alone; the sources give the A3045 67 or 60.
    layout: StateLayout {
        other_lens: &[60],
        ..LIFE_Q30.layout
    },
    ..LIFE_Q30
};
