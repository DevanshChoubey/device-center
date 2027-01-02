//! The Glorious Model O 3 Wireless and Model D 3 Wireless, by their cable or their receiver. The older ones are in [`super::lamzu`].
//!
//! Feature report 3 of 64 bytes: who is meant (the mouse or the receiver), a command, how much goes with it, and that. The answer is fetched in
//! the same way about a tenth of a second later and repeats the first three. The keys that buttons press come through another interface.
//!
//! derived-upstream, facts only: `Virel0/glorious-linux` `821955be` (GPL-3.0), which reads Glorious CORE 2.1.23 (`ModelV3DeviceHandler`) and was tried
//! on a Model D 3 and a Model O 3; `andrewandneil/glorious-model-o3-tools` `518282c7` (MIT), made from recordings of Glorious CORE with a Model O 3 and
//! tried on Linux, macOS and Windows. What is open and what is not: `docs/input-id-audit.md`, "Glorious".

mod battery;
pub(super) mod buttons;
mod models;
mod report;
pub mod settings;
mod talk;

pub use battery::Battery;
pub use models::MODELS;
pub use report::command_of;

use super::guard::{NeverSent, Proof, Purpose, Sent};

/// The mouse, in the high byte of a command here.
const MOUSE: u16 = 0xBB00;
/// The two batteries.
pub const BATTERY: u16 = MOUSE | 0x82;
/// The name of the model.
pub const NAME: u16 = MOUSE | 0x99;
/// How long until it sleeps.
pub const SLEEP: u16 = MOUSE | 0x84;
/// The height.
pub const LIFT: u16 = MOUSE | 0x89;
/// How often it reports by its cable.
pub const RATE_BY_CABLE: u16 = MOUSE | 0x8D;
/// And through its receiver.
pub const RATE_THROUGH_AIR: u16 = MOUSE | 0x8E;
/// One of the six stages.
pub const DPI: u16 = MOUSE | 0x8F;
/// Which stage is used.
pub const STAGE: u16 = MOUSE | 0x90;
/// What one button does.
pub const BUTTON: u16 = MOUSE | 0x98;
/// Motion sync.
pub const SYNC: u16 = MOUSE | 0x95;
/// The firmware of the receiver: whether it answers for itself while its mouse does not.
pub const RECEIVER: u16 = 0xAA80;
/// The bit that makes a command a question.
const ASKS: u16 = 0x80;

macro_rules! core {
    ($line:literal) => {
        concat!("https://github.com/Virel0/glorious-linux/blob/821955bec7d73ec390348aae7fd3c82057083594/src/v3.rs#", $line)
    };
}
macro_rules! o3 {
    ($line:literal) => {
        concat!("https://github.com/andrewandneil/glorious-model-o3-tools/blob/518282c761e181ecde4e7ff4af2370fd84896c41/o3.py#", $line)
    };
}

const fn asks(command: u16, name: &'static str, core: &'static str, o3: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: core,
                real: true,
            },
            Proof {
                url: o3,
                real: true,
            },
        ],
    }
}

const fn sets(question: u16, name: &'static str, core: &'static str, o3: &'static str) -> Sent {
    Sent {
        command: question ^ ASKS,
        purpose: Purpose::Change {
            read_back: question,
        },
        ..asks(question, name, core, o3)
    }
}

/// What is sent. Beside each are the reading of Glorious CORE and the recordings of it, each tried on a mouse.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    asks(BATTERY, "batteries", core!("L42"), o3!("L33")),
    asks(NAME, "name of the model", core!("L45"), o3!("L32")),
    asks(RECEIVER, "whether the receiver answers", core!("L46"), o3!("L32")),
    asks(SLEEP, "sleep time", core!("L43"), o3!("L31")),
    asks(LIFT, "height", core!("L32"), o3!("L20")),
    asks(RATE_BY_CABLE, "polling rate by cable", core!("L33"), o3!("L13")),
    asks(RATE_THROUGH_AIR, "polling rate through the receiver", core!("L34"), o3!("L14")),
    asks(DPI, "a stage", core!("L35"), o3!("L15")),
    asks(STAGE, "stage in use", core!("L36"), o3!("L16")),
    asks(SYNC, "motion sync", core!("L38"), o3!("L25")),
    asks(BUTTON, "button", core!("L366"), o3!("L64")),
    sets(BUTTON, "set a button", core!("L449"), o3!("L64")),
    sets(SLEEP, "set the sleep time", core!("L29"), o3!("L31")),
    sets(LIFT, "set the height", core!("L32"), o3!("L20")),
    sets(RATE_BY_CABLE, "set the polling rate by cable", core!("L33"), o3!("L13")),
    sets(RATE_THROUGH_AIR, "set the polling rate through the receiver", core!("L34"), o3!("L14")),
    sets(DPI, "set a stage", core!("L35"), o3!("L15")),
    sets(SYNC, "turn motion sync on or off", core!("L38"), o3!("L25")),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent. The numbers are in `Virel0/glorious-linux` `821955be`, `src/v3.rs` 28-47 and `src/firmware.rs` 216.
pub const NEVER_SENT: &[NeverSent] = &[
    never(0xBB72, "firmware of the mouse", "firmware"),
    never(0xAA70, "firmware of the receiver", "firmware"),
    never(
        0xBB81,
        "serial number",
        "it can tell one mouse from every other",
    ),
    never(
        0xBB10,
        "stage to begin with",
        "it cannot be read back: the answer is the stage in use",
    ),
];

#[cfg(test)]
mod tests;
