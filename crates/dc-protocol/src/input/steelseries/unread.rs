//! Changes of the first Aerox 3 Wireless, Aerox 5 Wireless and Prime Wireless, which no question reads back, and the command that keeps
//! what a mouse has ([`crate::input::unread`]).
//!
//! | Bytes by cable; by receiver with the bit `40` | What |
//! |---|---|
//! | `2B r` | report rate: 0 to 3 are 1000, 500, 250, 125 Hz |
//! | `2D 1 0 s` | one DPI stage, with its sensor value |
//! | `29` and milliseconds (24 bits, low byte first) | time until it sleeps, 0 is never |
//! | `23 0F 01 0 0` and milliseconds | full brightness, no smart mode, time until the lights get dark, 0 is never |
//! | `11 0`, `51 0` by a receiver that passes it on; `09` on a Rival 3 Wireless | keep what it has now |
//!
//! Official: the firmware of each model, as steelmc read it. Its `firmware_checked` names the version. The receiver of the Dragon Lore
//! Edition (1878) has none there, so nothing is sent to it.

use super::settings::sensor_value;
use super::{Proof, Purpose, Sent, packet};
use crate::input::Model;
use crate::input::unread::{Unread, UnreadOffer};
use dc_core::input::Dpi;

/// The bit for a mouse behind its receiver.
const BY_RECEIVER: u8 = 0x40;
const RATE: u8 = 0x2B;
const STAGES: u8 = 0x2D;
const SLEEP: u8 = 0x29;
const LIGHT: u8 = 0x23;
const KEEP: u8 = 0x11;
const KEEP_OLD: u8 = 0x09;

const RECEIVERS: [u16; 5] = [0x1838, 0x1852, 0x185C, 0x1860, 0x1840];
const CABLES: [u16; 6] = [0x183A, 0x187A, 0x1854, 0x185E, 0x1862, 0x1842];

/// Those that take [`KEEP`] with the bit for a receiver, and without it. An Aerox 3 Wireless Gen 2 takes it without, by both ways.
const KEEP_BY_RECEIVER: [u16; 6] = [0x1838, 0x1852, 0x185C, 0x1860, 0x1840, 0x1858];
const KEEP_BY_CABLE: [u16; 12] = [
    0x183A, 0x187A, 0x1854, 0x185E, 0x1862, 0x1842, 0x185A, 0x1876, 0x1870, 0x184D, 0x1890, 0x1892,
];
/// A Rival 3 Wireless. Not its Gen 2: a wrong write made one unusable.
const KEEP_AS_BEFORE: [u16; 1] = [0x1830];

const RATES: [(u16, u8); 4] = [(125, 3), (250, 2), (500, 1), (1000, 0)];
const DPIS: &[u16] = &[400, 800, 1200, 1600, 2400, 3200];
const MINUTES: &[u16] = &[0, 1, 5, 10, 20];
const DIMS: &[u16] = &[0, 30, 60, 300];

const OFFERS: &[UnreadOffer] = &[
    UnreadOffer {
        what: Unread::PollingRate,
        values: &[125, 250, 500, 1000],
    },
    UnreadOffer {
        what: Unread::Dpi,
        values: DPIS,
    },
    UnreadOffer {
        what: Unread::SleepAfter,
        values: MINUTES,
    },
    UnreadOffer {
        what: Unread::DimAfter,
        values: DIMS,
    },
];

macro_rules! steelmc {
    ($at:literal) => {
        concat!(
            "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/devices/families/",
            $at
        )
    };
}
macro_rules! rivalcfg {
    ($at:literal) => {
        concat!(
            "https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/",
            $at
        )
    };
}
macro_rules! gort {
    ($at:literal) => {
        concat!(
            "https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt",
            $at
        )
    };
}

const fn listed(command: u8, name: &'static str, official: &'static str, other: Proof) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Unread,
        proofs: [
            Proof {
                url: official,
                real: false,
            },
            other,
        ],
    }
}
const fn code(url: &'static str) -> Proof {
    Proof { url, real: false }
}
const fn seen(url: &'static str) -> Proof {
    Proof { url, real: true }
}

/// Every command here. The first source is the firmware. The second one saw it on a real Aerox 3 Wireless, or is program code.
pub(in crate::input) static SENT: &[Sent] = &[
    listed(
        RATE,
        "send the report rate, by cable",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L38-L52")),
    ),
    listed(
        RATE | BY_RECEIVER,
        "send the report rate, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L62-L67")),
    ),
    listed(
        STAGES,
        "send one DPI stage, by cable",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L24-L37")),
    ),
    listed(
        STAGES | BY_RECEIVER,
        "send one DPI stage, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L41-L58")),
    ),
    listed(
        SLEEP,
        "send the sleep time, by cable",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L89-L100")),
    ),
    listed(
        SLEEP | BY_RECEIVER,
        "send the sleep time, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L101-L108")),
    ),
    listed(
        LIGHT,
        "send brightness and dimming, by cable",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L101-L112")),
    ),
    listed(
        LIGHT | BY_RECEIVER,
        "send brightness and dimming, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L88-L96")),
    ),
    listed(
        KEEP,
        "keep what it has now",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L172-L175")),
    ),
    listed(
        KEEP | BY_RECEIVER,
        "keep what it has now, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L73")),
    ),
    listed(
        KEEP_OLD,
        "keep what it has now, Rival 3 Wireless",
        steelmc!("mice.json#L6398"),
        code(rivalcfg!("rival3_wireless.py#L78-L81")),
    ),
];

/// What can be sent to the mouse with this product id.
pub(in crate::input) fn offers(product: u16) -> &'static [UnreadOffer] {
    if RECEIVERS.contains(&product) || CABLES.contains(&product) {
        OFFERS
    } else {
        &[]
    }
}

/// Whether the mouse with this product id can be told to keep what it has.
pub(in crate::input) fn keeps(product: u16) -> bool {
    keep_command(product).is_some()
}

fn keep_command(product: u16) -> Option<u8> {
    if KEEP_BY_RECEIVER.contains(&product) {
        Some(KEEP | BY_RECEIVER)
    } else if KEEP_BY_CABLE.contains(&product) {
        Some(KEEP)
    } else if KEEP_AS_BEFORE.contains(&product) {
        Some(KEEP_OLD)
    } else {
        None
    }
}

/// The report that makes this mouse keep what it has.
pub(in crate::input) fn keep(product: u16) -> Vec<u8> {
    keep_command(product).map_or_else(Vec::new, |command| packet(&[command, 0]))
}

/// The report that sends `value`; `None` when it is not offered.
pub(in crate::input) fn report(model: &Model, what: Unread, value: u16) -> Option<Vec<u8>> {
    let offered = |o: &UnreadOffer| o.what == what && o.values.contains(&value);
    offers(model.product).iter().find(|o| offered(o))?;
    let time = |unit: u32| {
        let [a, b, c, _] = u32::from(value).checked_mul(unit)?.to_le_bytes();
        Some([a, b, c])
    };
    let mut bytes = match what {
        Unread::PollingRate => vec![RATE, RATES.iter().find(|r| r.0 == value)?.1],
        Unread::Dpi => vec![STAGES, 1, 0, sensor_value(Dpi { x: value, y: value })?],
        Unread::SleepAfter => [&[SLEEP][..], &time(60_000)?].concat(),
        Unread::DimAfter => [&[LIGHT, 0x0F, 1, 0, 0][..], &time(1000)?].concat(),
    };
    if RECEIVERS.contains(&model.product)
        && let Some(command) = bytes.first_mut()
    {
        *command |= BY_RECEIVER;
    }
    Some(packet(&bytes))
}

/// The command of `bytes`, when it is exactly one of the reports for `model`.
pub(in crate::input) fn command_of(model: &Model, bytes: &[u8]) -> Option<u8> {
    let of_offer = |o: &UnreadOffer| {
        let mut all = o.values.iter().filter_map(|v| report(model, o.what, *v));
        all.any(|r| r == bytes)
    };
    let known = offers(model.product).iter().any(of_offer)
        || keeps(model.product) && keep(model.product) == bytes;
    known.then(|| bytes.get(1).copied())?
}
