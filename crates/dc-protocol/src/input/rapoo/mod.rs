//! Rapoo mice, by their cable or their own receiver.
//!
//! One protocol in three dialects. A report goes out with the link (A5 by a receiver, FF by the cable), a command and, to read or write its
//! memory, a length and an address. The answer is fetched ([`super::fetched`]); it has a state in front and the bytes behind three zeros,
//! and does not say which question it answers. So everything is read twice, the second time backwards: an answer that came too late is
//! then not the same twice.
//!
//! derived-upstream, facts only: the list of models in Rapoo's web driver, as `hschraep/open-ahub` `5b87d097` (GPL-3.0) read it; `RapooDevice.dll`
//! of A HUB 1.0.19, as `nico2525nn/rapoo-control` `cc597229` (MIT) read it; `matheus-wallace/rapoo-vt7max-linux` `ab911c24` (MIT) and
//! `matheusgomes062/rvt` `e0454e07` (MIT), which tried a VT7 MAX; `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5` (Apache-2.0, its data CC0) and
//! `OpenMouse` `ef29e64d` (AGPL-3.0), which tried a VT2, a VT9 Pro and an MT760; `D3m0nZOnFire/mousectl` `8a8ddd77` (MIT), a VT3 Pro.
//! What is open and what is not: `docs/input-id-audit.md`, "Rapoo".

mod battery;
pub(super) mod buttons;
mod models;
mod report;
pub mod settings;
mod talk;

pub use battery::Battery;
pub use models::{MODELS, RECEIVERS, keys_not_known};
pub use report::{command_of, is_answer};

use models::{openmouse, rvt, vt2, vt7};

use super::guard::{NeverSent, Proof, Purpose, Sent};

/// The product id and the firmware of the mouse behind a receiver.
pub const INFO: u16 = 0x00A3;
/// The battery.
pub const BATTERY: u16 = 0x00AA;
/// Reading in a profile: this and the place in it. The numbers of these and the next are ours.
pub const READ: u16 = 0x4000;
/// Reading which profile is used.
pub const READ_PROFILE: u16 = 0x410C;
/// Writing in a profile: this and the place in it.
pub const WRITE: u16 = 0x5000;

/// The places in a profile, from its start: how often it reports.
pub(super) const RATE: u16 = 0x280;
/// The height, and whether the sensor reads in step with the reports.
pub(super) const SENSOR: u16 = 0x284;
/// The resolutions of the seven stages, left and right, and how many are used.
pub(super) const DPI_X: u16 = 0x288;
/// Which stage is used.
pub(super) const STAGE: u16 = 0x298;
/// The delays of the buttons, the time until it sleeps, and two corrections.
pub(super) const TIMES: u16 = 0x2C0;
/// The resolutions forward and back.
pub(super) const DPI_Y: u16 = 0x2C8;

const fn sent(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    first: &'static str,
    second: &'static str,
) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: first,
                real: true,
            },
            Proof {
                url: second,
                real: true,
            },
        ],
    }
}

const fn change(place: u16) -> Purpose {
    Purpose::Change {
        read_back: READ | place,
    }
}

/// What is sent. Beside each are two who sent it to a real mouse.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    sent(INFO, "which mouse it is", Purpose::Ask, rvt!("L100"), vt7!("L33")),
    sent(BATTERY, "battery", Purpose::Ask, vt7!("L34"), openmouse!("captures/rapoo-vt9-pro/sweep-2026-09-29.txt#L78")),
    sent(READ_PROFILE, "profile in use", Purpose::Ask, vt7!("L52"), rvt!("L293")),
    sent(READ | RATE, "polling rate", Purpose::Ask, vt7!("L61"), rvt!("L189")),
    sent(READ | SENSOR, "height and motion sync", Purpose::Ask, vt7!("L63"), rvt!("L191")),
    sent(READ | DPI_X, "resolutions", Purpose::Ask, vt7!("L65"), rvt!("L193")),
    sent(READ | STAGE, "stage in use", Purpose::Ask, vt7!("L67"), rvt!("L195")),
    sent(READ | TIMES, "sleep time", Purpose::Ask, vt7!("L71"), rvt!("L198")),
    sent(READ | DPI_Y, "resolutions forward and back", Purpose::Ask, vt7!("L75"), rvt!("L202")),
    sent(READ, "left button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x04, "wheel button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x08, "right button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x0C, "DPI up button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x10, "DPI down button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x14, "forward button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x18, "back button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(READ | 0x34, "bottom button", Purpose::Ask, vt7!("L84"), rvt!("L227")),
    sent(WRITE | 0x04, "set the wheel button", change(0x04), vt7!("L84"), rvt!("L431")),
    sent(WRITE | 0x0C, "set the DPI up button", change(0x0C), vt7!("L84"), rvt!("L431")),
    sent(WRITE | 0x10, "set the DPI down button", change(0x10), vt7!("L84"), rvt!("L431")),
    sent(WRITE | 0x14, "set the forward button", change(0x14), vt7!("L84"), rvt!("L431")),
    sent(WRITE | 0x18, "set the back button", change(0x18), vt7!("L84"), rvt!("L431")),
    sent(WRITE | 0x34, "set the bottom button", change(0x34), vt7!("L84"), rvt!("L431")),
    sent(WRITE | RATE, "set the polling rate", change(RATE), vt7!("L61"), vt2!("docs/protocol.md#L203")),
    sent(WRITE | SENSOR, "set height and motion sync", change(SENSOR), vt7!("L63"), vt2!("docs/protocol.md#L256")),
    sent(WRITE | DPI_X, "set a resolution", change(DPI_X), vt7!("L65"), vt2!("docs/protocol.md#L220")),
    sent(WRITE | STAGE, "use a stage", change(STAGE), vt7!("L67"), vt2!("docs/protocol.md#L218")),
    sent(WRITE | TIMES, "set the sleep time", change(TIMES), vt7!("L71"), openmouse!("docs/rapoo-vt2.md#L50")),
    sent(WRITE | DPI_Y, "set a resolution forward and back", change(DPI_Y), vt7!("L75"), openmouse!("docs/rapoo-vt2.md#L50")),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent. The first five numbers are commands, the others are places in the memory.
#[rustfmt::skip]
pub const NEVER_SENT: &[NeverSent] = &[
    never(0x00A0, "work mode", "pairing"),
    never(0x00A1, "pairing", "it makes the receiver forget its mouse"),
    never(0x00A7, "restart", "one source says that it restarts the mouse"),
    never(0x00A8, "firmware update", "firmware"),
    never(0x00AD, "factory reset", "it clears all profiles"),
    never(0x5000, "left button", "the left and right button are never changed"),
    never(0x5008, "right button", "the left and right button are never changed"),
    never(0x510C, "use a profile", "not offered yet"),
    never(0x53EC, "name of a profile", "an empty one resets the settings of the profile"),
];

#[cfg(test)]
mod tests;
