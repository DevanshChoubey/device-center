//! The Ironclaw RGB Wireless on its own cable, 1B4C: the one Corsair mouse that takes a change, in a short visit in Corsair's special mode.
//!
//! It is asked as the device behind a receiver is ([`super`]), by the address `08`. Read in its own mode: the report rate, the brightness, the
//! resolution now, the stage in use and which stages are on. Changed only by [`crate::corsair_visit`]: the brightness and the stage in use.
//!
//! **Not read:** the battery. By cable this mouse is reported to say 100 percent whatever its charge (HeyOkay/HaloBattery ee15d11b
//! `docs/protocols.md` L633).
//!
//! **What else its interface sends is in no source.** `OpenLinkHub` 4bf0a06 `src/devices/devices.go` L868 has the number, 1, and the length, 64 bytes; the
//! descriptors of its receiver and of a sister on its cable, the Scimitar Elite Wireless SE, have nothing but the maker's page there (`OpenMouse`
//! mouse-protocol ef29e64, `captures/`), and its own was not captured. So no rule for Linux comes with Device Center, and Linux and macOS open it
//! only once its descriptor shows the maker's page alone ([`crate::input::keys_not_known`]).

use std::time::Duration;

use super::dialog::{BRIGHTNESS, DPI_X, DPI_Y, POLLING, STAGE, STAGES};
use super::{
    GET, LIMIT, PAUSE, PRODUCT, Proof, Purpose, READS, RECEIVER, REPORT, Reply, SETTLE, Sent,
    number, packet_to, reply,
};
use crate::corsair_visit::{Device, device};
use crate::input::{
    Channel, Conversation, Exchange, Family, Found, Frame, Kind, Model, Plug, Presence,
};

/// Its product id.
const ID: u16 = 0x1B4C;
/// The address of the device at the end of the cable: the one a receiver has.
const HERE: u8 = RECEIVER;
/// How often it is asked which it is.
const ASKS: u8 = 3;

/// Why its battery is not shown.
pub const NO_BATTERY: &str = "The battery can't be read by cable";

pub(super) const MODEL: Model = Model {
    vendor: 0x1B1C,
    product: ID,
    maker: "Corsair",
    name: "Ironclaw RGB Wireless",
    kind: Kind::Mouse,
    plug: Plug::Cable,
    family: Family::Corsair,
    interface: 1,
    usage: (0xFF42, 0x0001),
    channel: Channel::Interrupt {
        reports: &[(0, REPORT)],
        limit: LIMIT,
    },
    variant: 0,
    charging: false,
    wait: SETTLE,
};

/// Whether `model` is this mouse on its cable.
#[must_use]
pub fn is(model: &Model) -> bool {
    device(model.vendor, model.product) == Some(Device::Ironclaw)
}

const SET: u8 = 0x01;

macro_rules! mode {
    () => {
        [
            Proof {
                url: ironclaw!(),
                real: true,
            },
            Proof {
                url: ckb!("src/daemon/bragi_proto.h#L21"),
                real: false,
            },
        ]
    };
}
macro_rules! brightness {
    () => {
        [
            Proof {
                url: ironclaw!(),
                real: true,
            },
            Proof {
                url: ckb!("src/daemon/bragi_proto.h#L18"),
                real: false,
            },
        ]
    };
}
/// One project alone has the number of the stage in use, from two real mice.
macro_rules! stage {
    () => {
        [
            Proof {
                url: ironclaw!(),
                real: true,
            },
            Proof {
                url: "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/captures/corsair-scimitar-elite-wireless-se/README.md?plain=1#L43",
                real: true,
            },
        ]
    };
}

const fn visit(
    command: u8,
    property: u8,
    name: &'static str,
    purpose: Purpose,
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        command: u16::from_be_bytes([command, property]),
        name,
        purpose,
        proofs,
    }
}
const fn change(property: u8) -> Purpose {
    Purpose::Change {
        read_back: number(property),
    }
}

const MODE: u8 = 0x03;

/// The reports of a visit. Each rests on what [`crate::corsair_visit::SENT`] says of it, which is a real mouse of this very model; they are on no
/// list that [`Frame::new`] looks at.
pub static VISITED: &[Sent] = &[
    visit(GET, MODE, "mode", Purpose::Ask, mode!()),
    visit(SET, MODE, "mode", change(MODE), mode!()),
    visit(GET, BRIGHTNESS, "brightness", Purpose::Ask, brightness!()),
    visit(
        SET,
        BRIGHTNESS,
        "brightness",
        change(BRIGHTNESS),
        brightness!(),
    ),
    visit(GET, STAGE, "DPI stage in use", Purpose::Ask, stage!()),
    visit(SET, STAGE, "DPI stage in use", change(STAGE), stage!()),
    visit(
        GET,
        STAGES,
        "DPI stages that are on",
        Purpose::Ask,
        [
            Proof {
                url: "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/captures/corsair-ironclaw-rgb-wireless/wired-dpi-save.hex",
                real: true,
            },
            Proof {
                url: ckb!("src/daemon/bragi_proto.h#L26"),
                real: false,
            },
        ],
    ),
];

/// The entry of a report of the visit to this mouse; `None` for the one to the headset.
pub(in crate::input) fn visited(bytes: &[u8]) -> Option<&'static Sent> {
    let [0, HERE, command, property, ..] = *bytes else {
        return None;
    };
    let command = u16::from_be_bytes([command, property]);
    VISITED.iter().find(|s| s.command == command)
}

/// The report that reads `property` of the mouse at the end of the cable.
pub(super) fn packet(property: u8) -> Vec<u8> {
    packet_to(HERE, property)
}

/// Whether `bytes` are exactly a question to this mouse that needs no visit.
pub(super) fn is_question(bytes: &[u8]) -> bool {
    let all = [POLLING, DPI_X, DPI_Y, PRODUCT];
    all.iter().any(|property| bytes == packet(*property))
}

/// What an input report of this mouse says.
pub(super) fn answer(report: &[u8]) -> Option<Reply> {
    reply(report, HERE)
}

/// Asks whether the mouse is there: it says its own product id. Nothing else is asked.
#[derive(Debug, Default)]
pub struct Present {
    asks: u8,
    reads: u8,
    waiting: bool,
    pause: bool,
    /// How it ended.
    end: Option<Presence>,
}

impl Present {
    pub(in crate::input) fn new() -> Self {
        Self::default()
    }

    fn again(&mut self) {
        (self.waiting, self.pause) = (false, true);
        if self.asks >= ASKS {
            self.end = Some(Presence::NoAnswer);
        }
    }
}

impl Conversation for Present {
    fn next(&mut self) -> Option<Exchange> {
        if self.end.is_some() {
            return None;
        }
        if self.pause {
            self.pause = false;
            return Some(Exchange {
                frame: None,
                wait: PAUSE,
                read: false,
            });
        }
        let (frame, wait) = if self.waiting {
            (None, Duration::ZERO)
        } else {
            (self.asks, self.reads) = (self.asks.saturating_add(1), 0);
            self.waiting = true;
            (
                Some(Frame::new(Family::Corsair, packet(PRODUCT)).ok()?),
                MODEL.wait,
            )
        };
        Some(Exchange {
            frame,
            wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if !self.waiting {
            return;
        }
        // Silence is not asked again: it wakes nothing, and the next look comes soon.
        if report.is_empty() {
            self.end = Some(Presence::NoAnswer);
            return;
        }
        match answer(report) {
            Some(Reply::Value(ID)) => self.end = Some(Presence::On),
            // The answer to a question of another program, or no value.
            Some(Reply::Value(_) | Reply::Refused) => self.again(),
            None => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.end = Some(Presence::NoAnswer);
                }
            }
        }
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: Kind::Mouse,
            name: None,
            presence: self.end.unwrap_or(Presence::NoAnswer),
            percent: None,
            charging: None,
        }]
    }
}
