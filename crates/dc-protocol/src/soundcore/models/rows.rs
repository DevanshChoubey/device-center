// derived-upstream (facts only, no code): OpenSCQ30 (https://github.com/Oppzippy/OpenSCQ30),
// lib/src/devices/soundcore/ a3936.rs, a3936/packets/state_update_packet.rs, a3952.rs,
// a3952/packets/inbound/state_update.rs, a3955.rs, a3955/packets/inbound/state_update.rs and the
// structures they name in common/ (the link bytes: common/structures/tws_status.rs:12-58), commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0.
// derived-private: PN-SC-1 to PN-SC-6.

//! The rows read from `OpenSCQ30`'s model descriptions, one per model code, in one file per series.
//!
//! `OpenSCQ30` describes a state as a list of fields read one after the other; an offset here is the
//! sum of the lengths before the field. Each row is checked against a state a user of that model
//! posted (`soundcore/captures/`). A new row is sent nothing until `guard::MODEL_SENDS` lists it.

mod liberty;
mod p_series;
mod space;

pub(super) use liberty::LIBERTY_3_PRO;
pub(super) use p_series::P40I;
pub(super) use space::SPACE_A40;

use super::{Button, Feature, Flag, FlagSlot, Press, Side, StateLayout, Unported, button};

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
