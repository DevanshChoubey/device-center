//! MCHOSE mice, by their cable or their receiver. Three protocols, told apart by [`Model::variant`]:
//!
//! - [`hub`]: the L7 and A7 V2 families, numbered feature reports.
//! - [`g3`]: the G3 V2, output and input reports without a number.
//! - [`v3`]: the V3 family, output and input report 0x4D. Only its battery is asked for.
//!
//! Every reading is of the maker's own web driver, as named in [`basis`]. Sources and models:
//! `docs/input-id-audit.md`.

mod battery;
pub mod g3;
pub mod hub;
mod models;
pub mod settings;
pub mod v3;

pub use battery::Battery;
pub use models::MODELS;

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{Model, Plug};
use crate::wire::{Basis, Source};

/// [`Model::variant`] of the L7 and A7 V2 families.
pub const HUB: u8 = 0;
/// [`Model::variant`] of the G3 V2.
pub const G3: u8 = 1;
/// [`Model::variant`] of the V3 family.
pub const V3: u8 = 2;

/// The maker's own vendor ids. MCHOSE keyboards are said to use Apple's id: none is here.
pub const VENDORS: [u16; 2] = [0x3837, 0x5253];

macro_rules! linux {
    ($path:literal) => {
        concat!(
            "https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/",
            $path
        )
    };
}
macro_rules! openmouse {
    ($path:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/",
            $path
        )
    };
}

/// The date the sources were read.
const DATE: &str = "2026-12-25";

const fn reading(name: &'static str, id: u16, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: DATE,
    }
}

const fn hub_basis(id: u16, place: &'static str, url: &'static str) -> Basis {
    Basis::Official {
        app: "MCHOSE M HUB web driver (mchose.com.cn), chunk purify.es-Dc-oxOSy.js",
        place,
        read_in: reading("alexfrih/mchose-linux", id, url),
    }
}

/// What the command `id` rests on; `None` for one that is not sent.
#[must_use]
pub fn basis(id: u16) -> Option<Basis> {
    let gmouse = |place, url| Basis::Official {
        app: "MCHOSE gmouse web driver (mchose.com.cn/gmouse), page.pretty.js",
        place,
        read_in: reading("alexfrih/mchose-linux", id, url),
    };
    Some(match id {
        hub::BATTERY => hub_basis(id, "read table X3", linux!("PROTOCOL.md#L62")),
        hub::CONFIG => hub_basis(id, "read table X3", linux!("PROTOCOL.md#L64")),
        hub::WRITE => hub_basis(id, "write table Rat", linux!("PROTOCOL.md#L110")),
        g3::BATTERY => gmouse("protocol class, battery", linux!("PROTOCOL.md#L224")),
        g3::LINK => gmouse("protocol class, link", linux!("src/g3.rs#L106")),
        g3::CONFIG => gmouse("protocol class, config read", linux!("PROTOCOL.md#L222")),
        g3::WRITE => gmouse("protocol class, config write", linux!("src/g3.rs#L247")),
        v3::INFO => Basis::Official {
            app: "MCHOSE M HUB web driver, app-chunk.js",
            place: "read command 0x0900",
            read_in: reading("alexfrih/mchose-linux", id, linux!("PROTOCOL.md#L321")),
        },
        _ => return None,
    })
}

macro_rules! sent {
    ($id:expr, $name:literal, $purpose:expr, $first:expr, $second:expr) => {
        Sent {
            command: $id,
            name: $name,
            purpose: $purpose,
            proofs: [
                Proof {
                    url: $first,
                    real: true,
                },
                Proof {
                    url: $second,
                    real: true,
                },
            ],
        }
    };
}

/// What is sent. Where only one project has read the command ([`one_reading`]), both proofs are its own.
pub const SENT: &[Sent] = &[
    sent!(
        hub::BATTERY,
        "battery",
        Purpose::Ask,
        linux!("PROTOCOL.md#L62"),
        openmouse!("src/mchose/index.ts#L66")
    ),
    sent!(
        hub::CONFIG,
        "configuration",
        Purpose::Ask,
        linux!("PROTOCOL.md#L64"),
        openmouse!("src/mchose/index.ts#L68")
    ),
    sent!(
        hub::WRITE,
        "write configuration",
        Purpose::Change {
            read_back: hub::CONFIG
        },
        linux!("PROTOCOL.md#L110"),
        openmouse!("src/mchose/index.ts#L70")
    ),
    sent!(
        g3::BATTERY,
        "G3 battery",
        Purpose::Ask,
        linux!("PROTOCOL.md#L224"),
        linux!("src/g3.rs#L115")
    ),
    sent!(
        g3::LINK,
        "G3 link",
        Purpose::Ask,
        linux!("src/g3.rs#L106"),
        linux!("src/g3.rs#L126")
    ),
    sent!(
        g3::CONFIG,
        "G3 configuration",
        Purpose::Ask,
        linux!("PROTOCOL.md#L222"),
        linux!("src/g3.rs#L135")
    ),
    sent!(
        g3::WRITE,
        "G3 write configuration",
        Purpose::Change {
            read_back: g3::CONFIG
        },
        linux!("src/g3.rs#L247"),
        linux!("src/g3.rs#L304")
    ),
    sent!(
        v3::INFO,
        "V3 information",
        Purpose::Ask,
        linux!("PROTOCOL.md#L321"),
        openmouse!("src/mchose/v3.ts#L86")
    ),
];

/// Whether only one project has read the maker's driver for the command: the G3 V2's.
#[must_use]
pub fn one_reading(id: u16) -> bool {
    matches!(id, g3::BATTERY | g3::LINK | g3::CONFIG | g3::WRITE)
}

macro_rules! never {
    ($id:expr, $name:literal, $why:literal) => {
        NeverSent {
            command: $id,
            name: $name,
            why: $why,
        }
    };
}

/// What must never be sent.
pub const NEVER_SENT: &[NeverSent] = &[
    never!(0x1102, "game mode", "it changes what the buttons do"),
    never!(
        0x1152,
        "button assignment",
        "left and right click are never written"
    ),
    never!(0x1158, "profile switch", "not offered"),
    never!(
        0x0101,
        "V3 button assignment",
        "left and right click are never written"
    ),
    never!(0x0105, "V3 reset", "it restores the factory settings"),
];

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    hub::command_of(bytes)
        .or_else(|| g3::command_of(bytes))
        .or_else(|| v3::command_of(bytes))
}

/// Whether the model is one of the families whose battery and settings come through a receiver.
pub(super) fn wireless(model: &Model) -> bool {
    model.plug != Plug::Cable
}

#[cfg(test)]
mod tests;
