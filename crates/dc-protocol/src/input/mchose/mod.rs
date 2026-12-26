//! MCHOSE mice, by their cable or their receiver. Four protocols, told apart by [`Model::variant`]:
//!
//! - [`hub`]: L7, M7, A7, A7 V2, K7 and A5 V3, numbered feature reports.
//! - [`g3`]: G3 V2 and A7e, output and input reports without a number.
//! - [`v3`]: the V3 family, output and input report 0x4D.
//! - [`a5`]: the first A5 and AX5, a feature report without a number.
//!
//! What is sent rests on published readings of the maker's own programs ([`crate::sources`]). Models, sources and what stays
//! closed: `docs/input-id-audit.md`, "MCHOSE".

pub mod a5;
mod battery;
pub(super) mod buttons;
pub mod g3;
pub mod hub;
mod models;
pub mod settings;
mod talk;
pub mod v3;

pub use battery::Battery;
pub use models::{MODELS, RECEIVERS};

use models::{linux, openmouse, wang};

use super::Model;
use super::guard::{NeverSent, Proof, Purpose, Sent};

/// [`Model::variant`] of [`hub`].
pub const HUB: u8 = 0;
/// [`Model::variant`] of [`g3`].
pub const G3: u8 = 1;
/// [`Model::variant`] of [`v3`].
pub const V3: u8 = 2;
/// [`Model::variant`] of [`a5`].
pub const A5: u8 = 3;

/// Why the settings of `model` are not read, when a sister has them; `None` when they are.
#[must_use]
pub fn left_out(model: &Model) -> Option<&'static str> {
    (model.variant == G3 && model.plug == super::Plug::Receiver).then_some(
        "Its settings are read and changed with the cable only: the receiver keeps a copy of its own, and a change there did \
         not reach the mouse",
    )
}

/// Whether no source shows that the interface of `model` has nothing that is typed beside the settings.
#[must_use]
pub fn keys_not_known(model: &Model) -> bool {
    models::keys_not_known(model)
}

/// Whether `bytes` are a report of the protocol of `model`, one that is built here.
#[must_use]
pub fn speaks(model: &Model, bytes: &[u8]) -> bool {
    match model.variant {
        HUB => hub::command_of(bytes),
        G3 => g3::command_of(bytes),
        V3 => v3::command_of(bytes),
        _ => a5::command_of(bytes),
    }
    .is_some()
}

/// Whether `report` answers the question `asked`, both as they go over the cable ([`Model::channel`]). A report of one protocol
/// is never a question of another, so what was asked says which it is. A G3 V2 numbers no reports and is not asked this way.
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    hub::is_answer(asked, report) || v3::is_answer(asked, report) || a5::is_answer(asked, report)
}

/// Whether on Linux the helper program asks `model`.
#[must_use]
pub fn through_helper(model: &Model) -> bool {
    models::through_helper(model)
}

macro_rules! l7 {
    ($line:literal) => {
        concat!(
            "https://github.com/Bagareal/myL7PRO/blob/3e825fd85e3e933c938569eb5e17d2cb54d16af5/PROTOCOL.md#",
            $line
        )
    };
}
macro_rules! tray {
    ($line:literal) => {
        concat!(
            "https://github.com/michalzembron/MCHOSE-Tray/blob/3391b566ac0699c4bb032e49ef56c2110b5a2d11/docs/PROTOCOL.md#",
            $line
        )
    };
}
/// A command with its two sources. `true`: somebody sent it to a real mouse there.
const fn sent(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    first: (&'static str, bool),
    second: (&'static str, bool),
) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: first.0,
                real: first.1,
            },
            Proof {
                url: second.0,
                real: second.1,
            },
        ],
    }
}

const fn change(read_back: u16) -> Purpose {
    Purpose::Change { read_back }
}

/// What is sent. The first source of each is a reading of the maker's program, or a recording of it.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    sent(hub::BATTERY, "battery", Purpose::Ask, (tray!("L37"), true), (linux!("PROTOCOL.md#L62"), true)),
    sent(hub::CONFIG, "configuration", Purpose::Ask, (tray!("L41"), true), (linux!("PROTOCOL.md#L64"), true)),
    sent(hub::SLEEP, "sleep time", change(hub::CONFIG), (tray!("L88"), true), (l7!("L376"), true)),
    sent(hub::RATE, "polling rate", change(hub::CONFIG), (tray!("L89"), true), (l7!("L314"), true)),
    sent(hub::SENSOR, "sensor", change(hub::CONFIG), (tray!("L90"), true), (l7!("L362"), true)),
    sent(hub::DEBOUNCE, "button delay", change(hub::CONFIG), (tray!("L87"), true), (l7!("L372"), true)),
    sent(hub::DPI, "resolutions", change(hub::CONFIG), (tray!("L91"), true), (l7!("L310"), true)),
    sent(hub::BUTTON, "one button", change(hub::CONFIG), (l7!("L388"), true), (openmouse!("docs/mchose-protocol.md#L80"), true)),
    sent(g3::BATTERY, "G3 battery", Purpose::Ask, (linux!("PROTOCOL.md#L224"), true), (linux!("src/g3.rs#L115"), true)),
    sent(g3::LINK, "G3 link", Purpose::Ask, (linux!("PROTOCOL.md#L225"), true), (linux!("src/g3.rs#L125"), true)),
    sent(g3::CONFIG, "G3 configuration", Purpose::Ask, (linux!("PROTOCOL.md#L222"), true), (linux!("src/g3.rs#L134"), true)),
    sent(g3::WRITE, "G3 settings", change(g3::CONFIG), (linux!("PROTOCOL.md#L253"), true), (linux!("src/g3.rs#L234"), true)),
    sent(v3::INFO, "V3 battery", Purpose::Ask, (linux!("PROTOCOL.md#L321"), false), (openmouse!("docs/mchose-protocol.md#L640"), true)),
    sent(v3::SETTINGS, "V3 settings", Purpose::Ask, (linux!("PROTOCOL.md#L324"), false), (openmouse!("docs/mchose-protocol.md#L641"), true)),
    sent(v3::DPI, "V3 resolutions", Purpose::Ask, (linux!("PROTOCOL.md#L325"), false), (openmouse!("docs/mchose-protocol.md#L642"), true)),
    sent(v3::SET_SETTINGS, "write V3 settings", change(v3::SETTINGS), (linux!("PROTOCOL.md#L324"), false), (openmouse!("docs/mchose-protocol.md#L796"), false)),
    sent(v3::SET_DPI, "write V3 resolutions", change(v3::DPI), (linux!("PROTOCOL.md#L325"), false), (openmouse!("docs/mchose-protocol.md#L797"), false)),
    sent(a5::FIRMWARE, "A5 firmware", Purpose::Ask, (wang!("PROTOCOL.md#L61"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L108"), true)),
    sent(a5::BATTERY, "A5 battery", Purpose::Ask, (wang!("PROTOCOL.md#L62"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L109"), true)),
    sent(a5::PROFILE, "A5 profile", Purpose::Ask, (wang!("PROTOCOL.md#L63"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L110"), true)),
    sent(a5::SLEEP, "A5 sleep time", Purpose::Ask, (wang!("PROTOCOL.md#L64"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L114"), true)),
    sent(a5::DEBOUNCE, "A5 button delay", Purpose::Ask, (wang!("PROTOCOL.md#L65"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L115"), true)),
    sent(a5::RATE, "A5 polling rate", Purpose::Ask, (wang!("PROTOCOL.md#L72"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L112"), true)),
    sent(a5::DPI, "A5 resolutions", Purpose::Ask, (wang!("PROTOCOL.md#L73"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L102"), true)),
    sent(a5::ACTIVE, "A5 stage", Purpose::Ask, (wang!("PROTOCOL.md#L74"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L103"), true)),
    sent(a5::STRAIGHT, "A5 straight lines", Purpose::Ask, (wang!("PROTOCOL.md#L75"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L118"), true)),
    sent(a5::LIFT, "A5 height", Purpose::Ask, (wang!("PROTOCOL.md#L76"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L116"), true)),
    sent(a5::SET_SLEEP, "set A5 sleep time", change(a5::SLEEP), (wang!("PROTOCOL.md#L64"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L229"), false)),
    sent(a5::SET_DEBOUNCE, "set A5 button delay", change(a5::DEBOUNCE), (wang!("PROTOCOL.md#L65"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L235"), false)),
    sent(a5::SET_RATE, "set A5 polling rate", change(a5::RATE), (wang!("PROTOCOL.md#L72"), true), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L173"), true)),
    sent(a5::SET_DPI, "set A5 resolutions", change(a5::DPI), (wang!("PROTOCOL.md#L73"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L212"), true)),
    sent(a5::SET_ACTIVE, "set A5 stage", change(a5::ACTIVE), (wang!("PROTOCOL.md#L74"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L213"), true)),
    sent(a5::SET_STRAIGHT, "set A5 straight lines", change(a5::STRAIGHT), (wang!("PROTOCOL.md#L75"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L243"), false)),
    sent(a5::SET_LIFT, "set A5 height", change(a5::LIFT), (wang!("PROTOCOL.md#L76"), false), (openmouse!("src/drivers/mchose/a5-gen1-hid.ts#L239"), false)),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent.
#[rustfmt::skip]
pub const NEVER_SENT: &[NeverSent] = &[
    never(0x1102, "game mode", "no source says what it does to the mouse"),
    never(0x110B, "reset", "it restores the factory settings"),
    never(0x1158, "profile switch", "the maker's app switches it; not offered"),
    never(0x1253, "macro name", "macros are left alone"),
    never(0x1255, "macro", "macros are left alone"),
    never(0x1257, "whole configuration", "it has the left and right button in it"),
    never(0x1259, "profile name", "renaming"),
    never(0x5509, "G3 buttons", "it writes the left and right button too, and the mouse drops its link"),
    never(0x550D, "G3 macro", "macros are left alone"),
    never(0x5510, "end of a G3 macro", "macros are left alone"),
    never(0x0101, "V3 buttons", "it writes the left and right button too"),
    never(0x0105, "V3 reset", "it restores the factory settings"),
    never(0x0906, "V3 profile switch", "not offered"),
    never(0xA0C0, "A5 reset", "it restores the factory settings"),
    never(0xA10D, "A5 profile reset", "it restores the factory settings"),
    never(0xA005, "A5 profile switch", "not offered"),
    never(0xA300, "A5 button", "nobody tried it, and no source has all its bytes"),
];

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    hub::command_of(bytes)
        .or_else(|| g3::command_of(bytes))
        .or_else(|| v3::command_of(bytes))
        .or_else(|| a5::command_of(bytes))
}

#[cfg(test)]
mod tests;
