//! ATK, VXE and VGN wireless mice, and the ones of Lamzu, Pulsar and Redragon in `series.rs`, by their cable or their own receiver.
//!
//! They speak one of two protocols, both on report 8 of a collection of the maker's own usage page:
//! - the first ("Compx"): 16 bytes after the number, on usage page FF02 of interface 1; settings are bytes of the
//!   mouse's memory;
//! - the second ("Bitmouse"): 63 bytes after the number, on usage page FF05; settings have commands.
//!
//! Which mouse is there, also behind a receiver, only its answer to a question for two numbers (CID and MID) says:
//! nearly every receiver is shared by many mice, and vendor 3554 by many makers. Nothing but [`SENT`] is built: no
//! pairing, reset, firmware, profile change or macro.
//!
//! **Linux and macOS** hand over everything an interface sends, and the one with the settings nearly always also
//! carries the media keys and keys that the mouse's buttons press. There the app does not
//! open it ([`is_shared`]); on Linux a program of its own does, for one question at a time, and gives on nothing but the
//! answer (`dc-mouse-helper`). Windows makes a device of every collection, and the keys are another one.
//!
//! Sources: `docs/input-id-audit.md`, "ATK, VXE and VGN".

use std::time::Duration;

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{ANY_INTERFACE, Channel, Family, Kind, Model, Plug};

mod basis;
mod battery;
pub mod buttons;
mod dpi;
mod identities;
pub mod keep;
mod products;
mod series;
pub mod settings;
mod talk;
#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "small numbers of a made-up mouse"
)]
mod tests;

pub use battery::Battery;
pub use products::{MODELS, RECEIVERS};
pub(crate) use talk::command_of;
pub use talk::is_answer;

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

const HANDSHAKE: u8 = 0x01;
const ONLINE: u8 = 0x03;
const BATTERY_V1: u8 = 0x04;
const WRITE: u8 = 0x07;
const READ: u8 = 0x08;
const PROFILE_V1: u8 = 0x0E;
const SET_PROFILE: u8 = 0x0F;
const IDENTITY_V1: u8 = 0x10;
const FIRMWARE_V1: u8 = 0x12;
const SET_RANGE: u8 = 0x16;
const RANGE: u8 = 0x17;

/// How many stored profiles the mice of both protocols have.
const PROFILES: u8 = 4;

const SET_RATE: u8 = 0x01;
const SET_STAGE: u8 = 0x02;
const SET_LIFT: u8 = 0x03;
const SET_BUTTON: u8 = 0x05;
const BATTERY_V2: u8 = 0x07;
const CONFIG: u8 = 0x09;
const SET_STRAIGHT: u8 = 0x0B;
const SET_RIPPLE: u8 = 0x0C;
const SET_MOTION: u8 = 0x0D;
const CHARGING: u8 = 0x0F;
const SET_SLEEP: u8 = 0x15;
const SET_DEBOUNCE: u8 = 0x16;
const MEMORY: u8 = 0x17;
const IDENTITY_V2: u8 = 0x4A;
const LINK: u8 = 0x81;

/// Where the first protocol keeps each setting.
const AT_RATE: u16 = 0x00;
const AT_COUNT: u16 = 0x02;
const AT_ACTIVE: u16 = 0x04;
const AT_LIFT: u16 = 0x0A;
const AT_STAGES: u16 = 0x0C;
/// The colours of the stages: red, green, blue and a check byte for each.
const AT_COLOURS: u16 = 0x2C;
const AT_LIGHT: u16 = 0x4C;
const AT_BUTTONS: u16 = 0x60;
const AT_DEBOUNCE: u16 = 0xA9;
/// Whether the sensor sends a position with each report.
const AT_MOTION: u16 = 0xAB;
const AT_SLEEP: u16 = 0xAD;
const AT_STRAIGHT: u16 = 0xAF;
/// Whether it smooths the path.
const AT_RIPPLE: u16 = 0xB1;
/// Whether the sensor sleeps after a time of its own, that time, and how it samples.
const AT_SENSOR_SLEEP: u16 = 0xB5;
/// That time, in tens of seconds; of a Pulsar mouse the one after which it sleeps.
const AT_PULSAR_SLEEP: u16 = 0xB7;
/// After how many seconds the radio sleeps. ATK HUB names the place (`rfTxTime`, `vxe-ctl`, `ref/PROTOCOL.md`) and does not show it.
const AT_RADIO_SLEEP: u16 = 0xBB;
/// How far the sensor is turned, and whether it is.
const AT_ROTATION: u16 = 0xBD;
/// The keys that buttons press, 32 bytes for each.
const AT_SHORTCUTS: u16 = 0x100;
/// The stages of a PAW3955.
const AT_WIDE_STAGES: u16 = 0x1B00;
/// The stages there is room for.
const STAGES: u8 = 8;
/// Where the second protocol keeps its stages, how many bytes, and how many of them one question reads.
const V2_TABLE: u16 = 1;
const V2_TABLE_LENGTH: u16 = 70;
const V2_PIECE: u8 = 10;
/// Where it keeps what the six buttons do, five bytes for each.
const V2_BUTTONS: u16 = 82;

/// The sensor, which says how a resolution and the lift-off height are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sensor {
    P3395,
    P3395Ultra,
    /// PAW3950 and PAW3950DM.
    P3950,
    /// `PAW3950Ultra`.
    Ultra,
    /// PAW3395SE.
    Se,
    /// OM76, of a Redragon.
    Om76,
    /// PAW3955 Master.
    P3955,
    Core26k,
    P3311,
    P3315,
    /// The mouse is not listed, or two versions of the list disagree.
    Unknown,
}

/// Which mouse the answer named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    cid: u8,
    mid: u32,
}

impl Identity {
    /// What the maker's app lists for it in this protocol; `None` when it does not.
    fn row(self, model: &Model) -> Option<&'static identities::Row> {
        if let Some(series) = series::of(model) {
            return series.row(self);
        }
        let key = (protocol(model) == V2, self.cid, self.mid);
        let found = identities::ROWS.binary_search_by_key(&key, |r| (r.0, r.1, r.2));
        found.ok().and_then(|at| identities::ROWS.get(at))
    }

    fn name(self, model: &Model) -> Option<&'static str> {
        self.row(model).map(|r| r.3)
    }

    fn sensor(self, model: &Model) -> Sensor {
        self.row(model).map_or(Sensor::Unknown, |r| r.4)
    }

    /// Whether the maker's app says it does not have `what`, one of the bits in [`identities`].
    fn lacks(self, model: &Model, what: u8) -> bool {
        self.row(model).is_some_and(|r| r.5 & what != 0)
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

/// The one id whose report descriptor is published and shows the settings on an interface of their own: the VXE R1 NK
/// by its cable. Interface 1 has the maker's collections FFB1 and FF05 alone.
///
/// Source: `OpenMouse-Project/mouse-protocol` `da38edb5`, `captures/vxe-r1-nk/wired.json`, made on Linux from a real one;
/// `randalthor17/hw-re-docs` `22f71ede`, `atk-vxe-r1-nk/PROTOCOL.md`, "USB Interfaces".
const ALONE: (u16, u16) = (0x373B, 0x124C);

/// Whether what the buttons of `model` do can be read: not of the mice of Lamzu and Pulsar.
#[must_use]
pub(crate) fn has_buttons(model: &Model) -> bool {
    series::of(model).is_none()
}

/// Whether the interface with the settings of `model` also sends keys, or it is not known that it does not. Then it is
/// not opened on a system that hands over all of it.
#[must_use]
pub fn is_shared(model: &Model) -> bool {
    model.family == Family::Atk && (model.vendor, model.product) != ALONE
}

/// The interface of `model` that a Linux rule gives access to: only the one that [`is_shared`] is not said of.
#[must_use]
pub fn linux_interface(model: &Model) -> Option<u8> {
    (model.family == Family::Atk && !is_shared(model)).then_some(1)
}

const fn model(
    vendor: u16,
    product: u16,
    maker: &'static str,
    name: &'static str,
    plug: Plug,
    variant: u8,
) -> Model {
    // The second protocol was seen on interface 1 (R1 NK by cable) and 2 (receiver 1216): its usage page says which.
    let (interface, usage, reports) = if variant & 1 == V1 {
        (1, (0xFF02, 0x02), V1_REPORTS)
    } else {
        (ANY_INTERFACE, (0xFF05, 0x01), V2_REPORTS)
    };
    Model {
        vendor,
        product,
        maker,
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Atk,
        interface,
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
/// `NasirA1991/atk-control`: a MAD R+ and an R1 Pro written and read back by its author, others by their owners.
const CONTROL: Proof = Proof {
    url: at!(
        "NasirA1991/atk-control",
        "72a98010e2c90a35676a60a78c0e980cfaedf430/atk_control/protocol.py"
    ),
    real: true,
};
/// `cobanov/atkctl`, read from ATK Hub 3.2.27: an A9 Plus NK and its receiver, replies recorded.
const ATKCTL: Proof = Proof {
    url: at!(
        "cobanov/atkctl",
        "1755d85106630cacc2f6c77a843b5819c4e07c37/docs/PROTOCOL.md"
    ),
    real: true,
};
/// `OpenMouse-Project/mouse-protocol`: ATK HUB itself, recorded while it changed an R1 Pro.
const HUB_TRACE: Proof = Proof {
    url: at!(
        "OpenMouse-Project/mouse-protocol",
        "da38edb512abda0cabde626f6f60c0aab914e8ae/captures/vxe-r1-pro/receiver-atk-hub.txt"
    ),
    real: true,
};
/// `randalthor17/hw-re-docs`: a VXE R1 NK, written and read back.
const HW_RE: Proof = Proof {
    url: at!(
        "randalthor17/hw-re-docs",
        "22f71edeb091cfb566462ca6f1fad12a6fc49678/atk-vxe-r1-nk/PROTOCOL.md"
    ),
    real: true,
};

/// `NasirA1991/atk-control`: long range on a MAD R+, turned on, read back and turned off by its author.
const RANGE_CHECK: Proof = Proof {
    url: at!(
        "NasirA1991/atk-control",
        "a976598af2d13d278e64f6c38a1022a527a361e8/docs/audit/ultra-long-range-hardware.md"
    ),
    real: true,
};
/// `Konzumik/vxe-ctl`, read from ATK HUB 3.2.35: its commands by number.
const VXE_CTL: Proof = Proof {
    url: at!(
        "Konzumik/vxe-ctl",
        "a3aeeb6de3736f61e420ac7a820b20d277d21a47/ref/PROTOCOL.md"
    ),
    real: false,
};

/// The number of a command in [`Sent::command`]: the second protocol has its own.
const fn number(protocol: u8, command: u8) -> u16 {
    (protocol as u16) << 8 | command as u16
}

const fn asks(protocol: u8, command: u8, name: &'static str) -> Sent {
    Sent {
        command: number(protocol, command),
        name,
        purpose: Purpose::Ask,
        proofs: if protocol == V1 {
            [HUB_TRACE, CONTROL]
        } else {
            [ATKCTL, HW_RE]
        },
    }
}

const fn changes(protocol: u8, command: u8, read_back: u8, name: &'static str) -> Sent {
    Sent {
        purpose: Purpose::Change {
            read_back: number(protocol, read_back),
        },
        ..asks(protocol, command, name)
    }
}

/// A Lamzu Maya behind its receiver: the question and its answer, recorded.
const MAYA: Proof = Proof {
    url: at!(
        "OpenMouse-Project/mouse-protocol",
        "ef29e64d2cacd845c9a312715c67a10ecea59a43/captures/lamzu-maya/receiver-4k-handshake.json"
    ),
    real: true,
};
/// Pulsar Fusion itself, recorded while it asked an Xlite V3.
const FUSION: Proof = Proof {
    url: at!(
        "packerlschupfer/pulsar-mouse-linux",
        "7c7198d4b419eddbb7fef17ce00a9910d9a4998a/src/pulsar_mouse/drivers/nordic.py"
    ),
    real: true,
};

/// All four profiles of a VXE R1 chosen one after the other, and the first one again.
const PROFILE_CHECK: Proof = Proof {
    url: at!(
        "OpenMouse-Project/mouse-protocol",
        "ef29e64d2cacd845c9a312715c67a10ecea59a43/docs/atk-testing.md#L485-L496"
    ),
    real: true,
};
/// The same to keep a change, on two more mice: `keep.rs`.
const PROFILE_BOUNCE: Proof = Proof {
    url: at!(
        "NasirA1991/atk-control",
        "a976598af2d13d278e64f6c38a1022a527a361e8/docs/PROTOCOL.md#L91-L106"
    ),
    real: true,
};

/// Every command we send. What a change rests on for each setting: `basis.rs`.
pub static SENT: &[Sent] = &[
    Sent {
        proofs: [MAYA, FUSION],
        ..asks(V1, HANDSHAKE, "which Lamzu or Pulsar mouse it is")
    },
    asks(V1, ONLINE, "whether the receiver reaches its mouse"),
    asks(V1, BATTERY_V1, "battery"),
    asks(V1, IDENTITY_V1, "which mouse it is"),
    asks(V1, PROFILE_V1, "which of its profiles it uses"),
    Sent {
        proofs: [PROFILE_CHECK, PROFILE_BOUNCE],
        ..changes(
            V1,
            SET_PROFILE,
            PROFILE_V1,
            "use another profile and the first one again, which keeps it",
        )
    },
    asks(V1, READ, "a setting in the mouse's memory"),
    changes(V1, WRITE, READ, "set a setting in the mouse's memory"),
    asks(V1, FIRMWARE_V1, "which firmware it has"),
    Sent {
        proofs: [RANGE_CHECK, VXE_CTL],
        ..asks(V1, RANGE, "whether its radio reaches further")
    },
    Sent {
        proofs: [RANGE_CHECK, VXE_CTL],
        ..changes(V1, SET_RANGE, RANGE, "turn long range on or off")
    },
    asks(V2, LINK, "whether the receiver reaches its mouse"),
    asks(V2, IDENTITY_V2, "which mouse it is"),
    asks(V2, BATTERY_V2, "battery"),
    asks(V2, CHARGING, "charging"),
    asks(V2, CONFIG, "current settings"),
    asks(V2, MEMORY, "DPI stages and buttons"),
    changes(V2, SET_RATE, CONFIG, "set the polling rate"),
    changes(V2, SET_STAGE, MEMORY, "set a DPI stage"),
    changes(V2, SET_LIFT, CONFIG, "set the lift-off height"),
    Sent {
        // `atkctl` does not say how a button is set; `atk-control` does.
        proofs: [CONTROL, HW_RE],
        ..changes(V2, SET_BUTTON, MEMORY, "set what a button does")
    },
    changes(V2, SET_STRAIGHT, CONFIG, "turn straight lines on or off"),
    changes(V2, SET_RIPPLE, CONFIG, "turn ripple control on or off"),
    changes(V2, SET_MOTION, CONFIG, "turn motion sync on or off"),
    changes(V2, SET_SLEEP, CONFIG, "set the sleep time"),
    changes(V2, SET_DEBOUNCE, CONFIG, "set the debounce time"),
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
        "it can write anything, and nobody has published how",
    ),
    never(V2, 0x82, "start pairing", PAIRS),
    never(V2, 0x83, "forget the pairing", PAIRS),
];
