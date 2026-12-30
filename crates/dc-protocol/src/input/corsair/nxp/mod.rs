//! Corsair's older wired mice ("NXP"): no battery, and settings that change without a mode switch.
//!
//! Feature reports of 64 bytes on the vendor interface: `0E field ..` reads and is answered with its first four
//! bytes, `07 field ..` writes and is not answered. Byte 3 is 0: the settings in use, which are lost when the
//! mouse is unplugged. The stored profiles (byte 3 = 1) are never touched, nor is the mode.
//!
//! A read answers a resolution high byte first and a write takes it low byte first, on the firmware that was
//! seen. Another firmware may differ, so settings are only read from the firmware named per model.
//!
//! Layout and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use crate::input::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use crate::input::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

mod dialog;

pub use dialog::{change, read};

/// The length of the report.
pub const REPORT: usize = 64;

const GET: u8 = 0x0E;
const SET: u8 = 0x07;
const IDENT: u8 = 0x01;
const MOUSE: u8 = 0x13;
/// Which stage is used.
const CURRENT: u8 = 0x02;
/// Which stages are on, one bit each.
const MASK: u8 = 0x05;
/// Angle snapping, 0 or 1.
const SNAP: u8 = 0x04;
/// The stages: this and the number. Stage 0 is the button held to aim, which is left alone.
const STAGE: u8 = 0xD0;

/// How long a mouse needs before its answer can be read.
const SETTLE: Duration = Duration::from_millis(20);

/// What is known of one model.
#[derive(Debug, Clone, Copy)]
struct Known {
    /// Whether somebody was seen to change how many stages it has.
    counts_seen: bool,
    product: u16,
    /// The firmware its settings were seen on.
    firmware: u16,
    /// The resolutions it takes.
    dpi: (u16, u16),
}

const KNOWN: &[Known] = &[
    Known {
        counts_seen: true,
        product: 0x1B5D,
        firmware: 0x0324,
        dpi: (200, 18_000),
    },
    Known {
        counts_seen: false,
        product: 0x1B5C,
        firmware: 0x0341,
        dpi: (100, 18_000),
    },
];

fn known(model: &Model) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.product == model.product)
}

/// `stages`: how many stages besides the held one keep a resolution.
const fn mouse(product: u16, name: &'static str, stages: u8) -> Model {
    Model {
        vendor: 0x1B1C,
        product,
        maker: "Corsair",
        name,
        kind: Kind::Mouse,
        plug: Plug::Cable,
        family: Family::CorsairNxp,
        interface: 1,
        usage: (0xFFC2, 0x0004),
        channel: Channel::Feature(REPORT),
        variant: stages,
        charging: false,
        wait: SETTLE,
    }
}

/// The mice that are known.
pub static MODELS: &[Model] = &[
    mouse(0x1B5D, "Ironclaw RGB", 3),
    mouse(0x1B5C, "Nightsword RGB", 5),
];

macro_rules! mouse_protocol {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/",
            $at
        )
    };
}
macro_rules! ckb {
    ($at:literal) => {
        concat!(
            "https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/src/daemon/",
            $at
        )
    };
}

/// The number of a command: its field and, for the mouse's, the part of it. A read has bit 7 of the field set;
/// all stages have one number.
const fn number(command: u8, field: u8, part: u8) -> u16 {
    let field = if command == GET { field | 0x80 } else { field };
    let part = if part >= STAGE { STAGE } else { part };
    u16::from_be_bytes([field, part])
}

const fn sent(command: u16, name: &'static str, purpose: Purpose, proofs: [Proof; 2]) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs,
    }
}

const fn seen(url: &'static str) -> Proof {
    Proof { url, real: true }
}

const fn also(url: &'static str) -> Proof {
    Proof { url, real: false }
}

const ASKED: &str = mouse_protocol!("corsair-ironclaw-rgb/README.md?plain=1#L11-L23");
const SNAP_SEEN: &str = mouse_protocol!("corsair-nightsword/write-probe.txt#L14-L17");
const WRITTEN: &str = mouse_protocol!("corsair-ironclaw-rgb/README.md?plain=1#L25-L29");

const fn ask(part: u8, name: &'static str, second: &'static str) -> Sent {
    sent(
        number(GET, MOUSE, part),
        name,
        Purpose::Ask,
        [seen(ASKED), also(second)],
    )
}

const fn write(part: u8, name: &'static str, second: &'static str) -> Sent {
    let read_back = number(GET, MOUSE, part);
    sent(
        number(SET, MOUSE, part),
        name,
        Purpose::Change { read_back },
        [seen(WRITTEN), also(second)],
    )
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    sent(
        number(GET, IDENT, 0),
        "identification",
        Purpose::Ask,
        [seen(ASKED), also(ckb!("nxp_proto.h#L11"))],
    ),
    ask(CURRENT, "stage in use", ckb!("dpi.c#L253-L256")),
    ask(MASK, "stages that are on", ckb!("dpi.c#L253-L256")),
    ask(STAGE, "stage", ckb!("dpi.c#L280")),
    sent(
        number(GET, MOUSE, SNAP),
        "angle snapping",
        Purpose::Ask,
        [seen(SNAP_SEEN), also(ckb!("dpi.c#L256"))],
    ),
    write(CURRENT, "use a stage", ckb!("dpi.c#L164")),
    write(MASK, "switch stages on and off", ckb!("dpi.c#L200")),
    write(
        STAGE,
        "resolution and colour of a stage",
        ckb!("dpi.c#L177-L195"),
    ),
    // ckb-next for every mouse of this kind; OpenLinkHub for both of these (`ironclaw.go`, `nightswordrgb.go`).
    sent(
        number(SET, MOUSE, SNAP),
        "angle snapping",
        Purpose::Change {
            read_back: number(GET, MOUSE, SNAP),
        },
        [
            seen(SNAP_SEEN),
            also(
                "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/nightswordrgb/nightswordrgb.go#L139",
            ),
        ],
    ),
];

const fn never(field: u8, part: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: u16::from_be_bytes([field, part]),
        name,
        why,
    }
}

const FIRMWARE: &str = "it can leave the mouse unusable";
const MODE: &str = "it changes how the buttons work";
const STORED: &str = "it writes the mouse's stored profiles";
const UNNEEDED: &str = "nothing here shows it";

/// Only [`SENT`] is let through; this names the commands that would do harm.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x02, 0, "reset and bootloader", FIRMWARE),
    never(0x0C, 0, "start a firmware update", FIRMWARE),
    never(0x0D, 0, "firmware update data", FIRMWARE),
    never(0x04, 0, "special function mode", MODE),
    never(0x05, 0, "who controls the lights", MODE),
    never(0x40, 0, "what keys and buttons send", MODE),
    never(0x15, 0, "profile id", STORED),
    never(0x16, 0, "profile name", STORED),
    never(0x17, 0, "stored lights", STORED),
    never(0x7F, 0, "write a stream", STORED),
    never(
        0x0A,
        0,
        "report rate",
        "the mouse starts again, and nothing confirms it",
    ),
    never(0x22, 0, "light colours", UNNEEDED),
];

/// A report that starts with `start`.
fn packet(start: &[u8]) -> Vec<u8> {
    let mut report = start.to_vec();
    report.resize(REPORT, 0);
    report
}

fn read_packet(field: u8, part: u8) -> Vec<u8> {
    packet(&[GET, field, part])
}

/// A stage as the mouse keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stage {
    x: u16,
    y: u16,
    colour: [u8; 3],
}

fn stage_packet(number: u8, stage: Stage) -> Vec<u8> {
    let [x_low, x_high] = stage.x.to_le_bytes();
    let [y_low, y_high] = stage.y.to_le_bytes();
    let [r, g, b] = stage.colour;
    let apart = u8::from(stage.x != stage.y);
    packet(&[
        SET,
        MOUSE,
        STAGE | number,
        0,
        apart,
        x_low,
        x_high,
        y_low,
        y_high,
        r,
        g,
        b,
    ])
}

/// The highest stage number any model has.
const STAGES: u8 = 5;

/// The command of `bytes`, when it is exactly a report we build, with its values inside their limits.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let &[command, field, part, 0] = bytes.first_chunk::<4>()? else {
        return None;
    };
    let stage = |part: u8| part.checked_sub(STAGE).filter(|n| (1..=STAGES).contains(n));
    let built = match (command, field, part) {
        (GET, IDENT, 0) => read_packet(IDENT, 0),
        (GET, MOUSE, CURRENT | MASK | SNAP) => read_packet(MOUSE, part),
        (GET, MOUSE, _) if stage(part).is_some() => read_packet(MOUSE, part),
        (SET, MOUSE, CURRENT) => {
            let used = *bytes.get(4).filter(|n| (1..=STAGES).contains(*n))?;
            packet(&[SET, MOUSE, CURRENT, 0, used])
        }
        (SET, MOUSE, SNAP) => {
            let on = *bytes.get(4).filter(|n| **n <= 1)?;
            packet(&[SET, MOUSE, SNAP, 0, on])
        }
        (SET, MOUSE, MASK) => {
            // Some stage besides the held one stays on.
            let mask = *bytes
                .get(4)
                .filter(|m| (2..1 << (STAGES + 1)).contains(*m))?;
            packet(&[SET, MOUSE, MASK, 0, mask])
        }
        (SET, MOUSE, _) => {
            let &[_, xl, xh, yl, yh, red, green, blue] = bytes.get(4..12)?.first_chunk::<8>()?;
            let fits = |v: u16| (100..=18_000).contains(&v);
            let (x, y) = (u16::from_le_bytes([xl, xh]), u16::from_le_bytes([yl, yh]));
            let colour = [red, green, blue];
            let number = stage(part).filter(|_| fits(x) && fits(y))?;
            stage_packet(number, Stage { x, y, colour })
        }
        _ => return None,
    };
    (bytes == built).then_some(number(command, field, part))
}

/// Whether `report` answers the read `asked`: it starts with the same four bytes.
fn answers(report: &[u8], asked: &[u8]) -> bool {
    report.len() == REPORT && report.first_chunk::<4>() == asked.first_chunk::<4>()
}

/// What the identification says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ident {
    firmware: u16,
    /// Milliseconds between two reports.
    interval: u8,
}

/// Reads an identification of `model`; `None` when it is not one.
fn ident(report: &[u8], model: &Model) -> Option<Ident> {
    let bytes = report.first_chunk::<17>()?;
    let [vl, vh] = model.vendor.to_le_bytes();
    let [pl, ph] = model.product.to_le_bytes();
    let ours = bytes.get(12..16) == Some(&[vl, vh, pl, ph]);
    (answers(report, &read_packet(IDENT, 0)) && ours).then(|| Ident {
        firmware: u16::from_le_bytes([bytes[8], bytes[9]]),
        interval: bytes[16],
    })
}

/// How often a question is sent, and how often its answer is read each time.
const SENDS: u8 = 2;
const READS: u8 = 3;

/// Asks whether the mouse is there. It has no battery.
#[derive(Debug)]
pub struct Present {
    model: &'static Model,
    sends: u8,
    reads: u8,
    on: bool,
}

impl Present {
    pub(crate) fn new(model: &'static Model) -> Self {
        Self {
            model,
            sends: 0,
            reads: 0,
            on: false,
        }
    }
}

impl Conversation for Present {
    fn next(&mut self) -> Option<Exchange> {
        let again = self.reads > 0 && self.reads < READS;
        if self.on || (!again && self.sends >= SENDS) {
            return None;
        }
        let frame = if again {
            None
        } else {
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            Some(Frame::new(Family::CorsairNxp, read_packet(IDENT, 0)).ok()?)
        };
        Some(Exchange {
            frame,
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        self.on = ident(report, self.model).is_some();
        self.reads = self.reads.saturating_add(1);
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: None,
            presence: if self.on {
                Presence::On
            } else {
                Presence::NoAnswer
            },
            percent: None,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
