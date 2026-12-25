//! ATK, VXE and VGN wireless mice, by their cable or their own receiver.
//!
//! They speak one of two protocols, both on report 8 of a collection of the maker's own usage page on interface 1:
//! - the first ("Compx"): 16 bytes after the number, on usage page FF02; settings are bytes of the mouse's memory;
//! - the second ("Bitmouse"): 63 bytes after the number, on usage page FF05.
//!
//! Which mouse is there, also behind a receiver, only its answer to a question for two numbers (CID and MID) says.
//! Nothing but [`SENT`] is built: no pairing, reset, firmware or button command.
//!
//! Every mouse here also types media keys on some interfaces. Linux and macOS give input reports only of an
//! interface that carries nothing that is typed or moved, so there a mouse whose interface is shared is not opened.
//!
//! Sources: `docs/input-id-audit.md`, "ATK, VXE and VGN".

use std::time::Duration;

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{Channel, Family, Kind, Model, Plug};

mod battery;
mod dpi;
mod identities;
mod products;
pub mod settings;
mod talk;
#[cfg(test)]
mod tests;

pub use battery::Battery;
pub use products::MODELS;
pub(crate) use talk::command_of;

/// The first protocol, as in [`Model::variant`].
const V1: u8 = 0;
/// The second.
const V2: u8 = 1;
/// The number of the report of both.
const REPORT: u8 = 8;
/// The length of the first protocol's report, with its number.
const V1_LENGTH: usize = 17;
/// The length of the second's.
const V2_LENGTH: usize = 64;
/// What every byte of a report of the first protocol adds up to.
const V1_SUM: u8 = 0x55;
/// The second byte of every report of the second protocol.
const V2_CLASS: u8 = 0x72;
/// The longest wait for one answer.
const LIMIT: Duration = Duration::from_millis(500);

const ONLINE: u8 = 0x03;
const BATTERY_V1: u8 = 0x04;
const WRITE: u8 = 0x07;
const READ: u8 = 0x08;
const IDENTITY_V1: u8 = 0x10;

const SET_RATE: u8 = 0x01;
const SET_STAGE: u8 = 0x02;
const BATTERY_V2: u8 = 0x07;
const CONFIG: u8 = 0x09;
const CHARGING: u8 = 0x0F;
const SET_SLEEP: u8 = 0x15;
const SET_DEBOUNCE: u8 = 0x16;
const MEMORY: u8 = 0x17;
const IDENTITY_V2: u8 = 0x4A;
const LINK: u8 = 0x81;

/// Where the first protocol keeps each setting.
const AT_RATE: u16 = 0x00;
const AT_ACTIVE: u16 = 0x04;
const AT_STAGES: u16 = 0x0C;
const AT_DEBOUNCE: u16 = 0xA9;
const AT_SLEEP: u16 = 0xAD;
/// The stages there is room for.
const STAGES: u8 = 8;
/// Where the second protocol keeps its stages, how many bytes, and how many of them one question reads.
const V2_TABLE: u16 = 1;
const V2_TABLE_LENGTH: u16 = 70;
const V2_PIECE: u8 = 10;

/// The sensor, which says how a resolution is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sensor {
    P3395,
    P3950,
    Core26k,
    /// PAW3950Ultra.
    Ultra,
    /// PAW3395SE, PAW3955 and the older stepped sensors: the readings of how they write a resolution disagree, so it
    /// is not read.
    Se,
    P3955,
    Stepped,
    Unknown,
}

/// Which mouse the answer named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    cid: u8,
    mid: u32,
}

impl Identity {
    /// Its name and sensor; `None` for one the maker's app does not list for this vendor and protocol.
    fn row(self, model: &Model) -> Option<&'static identities::Row> {
        let key = (model.vendor, protocol(model) == V2, self.cid, self.mid);
        let found = identities::ROWS.binary_search_by_key(&key, |r| (r.0, r.1, r.2, r.3));
        found.ok().and_then(|at| identities::ROWS.get(at))
    }

    fn name(self, model: &Model) -> Option<&'static str> {
        self.row(model).map(|r| r.4).filter(|name| !name.is_empty())
    }

    fn sensor(self, model: &Model) -> Sensor {
        self.row(model).map_or(Sensor::Unknown, |r| r.5)
    }
}

fn protocol(model: &Model) -> u8 {
    model.variant & 1
}

/// The highest rate the link to `model` is listed with, in Hz.
fn ceiling(model: &Model) -> u16 {
    1000 << (model.variant >> 1)
}

const V1_REPORTS: &[(u8, usize)] = &[(REPORT, V1_LENGTH - 1)];
const V2_REPORTS: &[(u8, usize)] = &[(REPORT, V2_LENGTH - 1)];

const fn model(
    vendor: u16,
    product: u16,
    maker: &'static str,
    name: &'static str,
    plug: Plug,
    variant: u8,
) -> Model {
    let (usage, reports) = if variant & 1 == V1 {
        ((0xFF02, 0x02), V1_REPORTS)
    } else {
        ((0xFF05, 0x01), V2_REPORTS)
    };
    Model {
        vendor,
        product,
        maker,
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Atk,
        interface: 1,
        usage,
        channel: Channel::Interrupt {
            reports,
            limit: LIMIT,
        },
        variant,
        charging: true,
        wait: Duration::ZERO,
    }
}

const fn cable(
    vendor: u16,
    product: u16,
    maker: &'static str,
    name: &'static str,
    protocol: u8,
) -> Model {
    model(vendor, product, maker, name, Plug::Cable, protocol)
}

const fn receiver(
    vendor: u16,
    product: u16,
    maker: &'static str,
    name: &'static str,
    protocol: u8,
    ceiling: u16,
) -> Model {
    let step = match ceiling {
        8000 => 3,
        4000 => 2,
        2000 => 1,
        _ => 0,
    };
    model(
        vendor,
        product,
        maker,
        name,
        Plug::Receiver,
        protocol | step << 1,
    )
}

macro_rules! at {
    ($repository:literal, $at:literal) => {
        concat!("https://github.com/", $repository, "/blob/", $at)
    };
}
/// `NasirA1991/atk-control`: owners tried seven variants of the first and second protocol.
const CONTROL: Proof = Proof {
    url: at!(
        "NasirA1991/atk-control",
        "b4959f86501fa215a7a22f12ca70e8a107e2c009/atk_control/protocol.py"
    ),
    real: true,
};
/// `cobanov/atkctl`: an A9 Plus NK and its receiver, replies recorded.
const ATKCTL: Proof = Proof {
    url: at!(
        "cobanov/atkctl",
        "1755d85106630cacc2f6c77a843b5819c4e07c37/docs/PROTOCOL.md"
    ),
    real: true,
};
/// `OpenMouse-Project/mouse-protocol`: an X1 Pro Max and an A9 Plus, traces kept.
const OPENMOUSE: Proof = Proof {
    url: at!(
        "OpenMouse-Project/mouse-protocol",
        "da38edb512abda0cabde626f6f60c0aab914e8ae/docs/atk-testing.md"
    ),
    real: true,
};
/// `randalthor17/hw-re-docs`: a VXE R1 NK, written and read back.
const HW_RE: Proof = Proof {
    url: at!("randalthor17/hw-re-docs", "main/atk-vxe-r1-nk/PROTOCOL.md"),
    real: true,
};

/// The number of a command in [`Sent::command`]: the second protocol has its own.
const fn number(protocol: u8, command: u8) -> u16 {
    (protocol as u16) << 8 | command as u16
}

const fn asks(protocol: u8, command: u8, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        command: number(protocol, command),
        name,
        purpose: Purpose::Ask,
        proofs,
    }
}

const fn changes(
    protocol: u8,
    command: u8,
    read_back: u8,
    name: &'static str,
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        purpose: Purpose::Change {
            read_back: number(protocol, read_back),
        },
        ..asks(protocol, command, name, proofs)
    }
}

const FIRST: [Proof; 2] = [OPENMOUSE, CONTROL];
const SECOND: [Proof; 2] = [ATKCTL, HW_RE];

/// Every command we send.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    asks(V1, ONLINE, "whether the receiver reaches its mouse", FIRST),
    asks(V1, BATTERY_V1, "battery", FIRST),
    asks(V1, IDENTITY_V1, "which mouse it is", FIRST),
    asks(V1, READ, "a setting in the mouse's memory", FIRST),
    changes(V1, WRITE, READ, "set a setting in the mouse's memory", FIRST),
    asks(V2, LINK, "whether the receiver reaches its mouse", SECOND),
    asks(V2, IDENTITY_V2, "which mouse it is", SECOND),
    asks(V2, BATTERY_V2, "battery", SECOND),
    asks(V2, CHARGING, "charging", SECOND),
    asks(V2, CONFIG, "current settings", SECOND),
    asks(V2, MEMORY, "DPI stages", SECOND),
    changes(V2, SET_RATE, CONFIG, "set the polling rate", SECOND),
    changes(V2, SET_STAGE, MEMORY, "set a DPI stage", SECOND),
    changes(V2, SET_SLEEP, CONFIG, "set the sleep time", SECOND),
    changes(V2, SET_DEBOUNCE, CONFIG, "set the debounce time", SECOND),
];

const fn never(protocol: u8, command: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: number(protocol, command),
        name,
        why,
    }
}

const PAIRS: &str = "it can cut the mouse off from its receiver";
const ERASES: &str = "it erases what the person set";
const FIRMWARE: &str = "it changes the firmware";

/// What must never be sent. Only [`SENT`] is let through; this names the commands that would do harm.
pub static NEVER_SENT: &[NeverSent] = &[
    never(V1, 0x05, "pair", PAIRS),
    never(V1, 0x06, "pairing state", PAIRS),
    never(V1, 0x09, "factory reset", ERASES),
    never(V1, 0x0D, "enter the upgrade mode", FIRMWARE),
    never(V1, 0x13, "leave pairing", PAIRS),
    never(V1, 0x5A, "upgrade", FIRMWARE),
    never(V1, 0x5B, "upgrade", FIRMWARE),
    never(V2, 0x13, "reset", ERASES),
    never(
        V2,
        0x18,
        "write the memory",
        "it can write anything, buttons too",
    ),
    never(V2, 0x82, "start pairing", PAIRS),
    never(V2, 0x83, "forget the pairing", PAIRS),
];
