// derived-upstream (facts only, no code): OpenSCQ30 (https://github.com/Oppzippy/OpenSCQ30),
// lib/src/devices/soundcore/ a3936.rs, a3936/packets/state_update_packet.rs, a3952.rs,
// a3952/packets/inbound/state_update.rs, a3955.rs, a3955/packets/inbound/state_update.rs and the
// structures they name in common/ (the link bytes: common/structures/tws_status.rs:12-58), commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.
// derived-private: PN-SC-1 to PN-SC-6.

//! The rows read from `OpenSCQ30`'s model descriptions, one per model code.
//!
//! `OpenSCQ30` describes a state as a list of fields read one after the other; an offset here is the
//! sum of the lengths before the field. Each row is checked against a state a user of that model
//! posted (`soundcore/captures/`). A new row is sent nothing until `guard::MODEL_SENDS` lists it.

use super::{
    Button, Feature, Flag, FlagSlot, Press, Side, SoundcoreModel, SoundcoreModelId, StateLayout,
    TIMING, Unported, button,
};

const SOUND_MODES: Unported = Unported {
    feature: Feature::SoundModes,
    reason: "this app cannot read the noise control of this model yet",
};
const EQUALIZER: Unported = Unported {
    feature: Feature::Equalizer,
    reason: "this app cannot read the equalizer of this model yet",
};
const GESTURES: Unported = Unported {
    feature: Feature::Gestures,
    reason: "this app cannot read the touch controls of this model yet",
};

const fn flag(flag: Flag, offset: usize, command: [u8; 2]) -> FlagSlot {
    FlagSlot {
        flag,
        offset,
        command,
    }
}

/// What every state starts with: the two link bytes, the batteries, the firmware of each earbud and
/// the serial number. The rest is absent until a row says where it is.
const HEAD: StateLayout = StateLayout {
    body_len: 32,
    earbud_link: Some(0),
    battery: 2,
    case_battery: None,
    sound_modes: None,
    firmware_left: (6, 5),
    firmware_right: (11, 5),
    serial: (16, 16),
    dual_enabled: None,
    flags: &[],
    auto_power_off: None,
    limit_volume: None,
    buttons: None,
    ambient_cycle: None,
    equalizer: None,
    ldac: None,
};

const SINGLE_DOUBLE_LONG: &[Button] = &[
    button(Press::Single, Side::Left),
    button(Press::Single, Side::Right),
    button(Press::Double, Side::Left),
    button(Press::Double, Side::Right),
    button(Press::Long, Side::Left),
    button(Press::Long, Side::Right),
];

/// Space A40. The case level is not read: `OpenSCQ30` takes it as 0 to 10, and the captured state
/// has 85 there.
pub(super) const SPACE_A40: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::SpaceA40,
    name: "Space A40",
    upstream_name: "Soundcore Space A40",
    code: [0x39, 0x36],
    battery_max: 5,
    // not used while the layout has no case battery
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 143,
        dual_enabled: Some(127),
        flags: &[
            flag(Flag::TouchTone, 123, [0x01, 0x83]),
            flag(Flag::GamingMode, 130, [0x01, 0x87]),
        ],
        auto_power_off: Some(128),
        ambient_cycle: Some(116),
        ldac: Some(126),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[
        Unported {
            feature: Feature::CaseBattery,
            reason: "the scale of this model's case battery level is not known",
        },
        SOUND_MODES,
        EQUALIZER,
        GESTURES,
    ],
    low_battery_firmware: None,
    silence_check: false,
    timing: TIMING,
};

/// P40i.
pub(super) const P40I: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::P40i,
    name: "P40i",
    upstream_name: "Soundcore P40i",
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

/// Liberty 3 Pro. Its wearing detection has the command and meaning of `auto-play-pause`.
pub(super) const LIBERTY_3_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty3Pro,
    name: "Liberty 3 Pro",
    upstream_name: "Soundcore Liberty 3 Pro",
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
