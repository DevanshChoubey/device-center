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
//! Four mice with a cable, whose rates are 1 to 4 for 1000, 500, 250 and 125 Hz:
//!
//! | Bytes | Mouse |
//! |---|---|
//! | `2B r`; `2D 1 1 s`; `11 0` | Aerox 3 |
//! | `2B r`; `2D 1 0 s`; `11 0` | Aerox 5 |
//! | `2D 1 0` and five times `s`: the maker's description has all five in every report; `11 0` | Rival 5. It tells its rate |
//! | `04 0 r`; `0B 0 1 1 s`; `09 0` | Rival 3 |
//!
//! An Apex Pro Gen 3, Apex Pro and Apex Pro TKL never say which colours their keys have: [`analog::lights`].
//!
//! For the mice no source is official: steelmc says that it checked every command of a model against its firmware (`firmware_checked` names the
//! version), but not where in it. So each product has two places of its own ([`MODELS`], [`KEEPS`]). steelmc names its models and fields
//! as rivalcfg does; what counts from it is that check. The receiver of the Dragon Lore Edition (1878) has none, so nothing is sent to it.

use super::settings::{core_value, sensor_value};
use super::{Proof, Purpose, Sent, analog, packet};
use crate::input::Model;
use crate::input::unread::{Unread, UnreadOffer};
use dc_core::input::Dpi;

/// The bit for a mouse behind its receiver.
const BY_RECEIVER: u8 = 0x40;
const RATE: u8 = 0x2B;
const STAGES: u8 = 0x2D;
const SLEEP: u8 = 0x29;
const LIGHT: u8 = 0x23;
const COLOUR: u8 = 0x21;
const KEEP: u8 = 0x11;
const KEEP_OLD: u8 = 0x09;
const OLD_RATE: u8 = 0x04;
const OLD_STAGES: u8 = 0x0B;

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
macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/a83006e23eaefc21c0abdbcbaaff031ecf49bd90/src/steelseries/",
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

macro_rules! rival_5 {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/steelseries/rival-5.ts",
            $at
        )
    };
}
macro_rules! steelmc_wired {
    ($at:literal) => {
        concat!(
            "https://github.com/milescoviello/steelmc/blob/c3555bcfa24f039136770b75db4152e506a8bef7/devices/families/mice.json",
            $at
        )
    };
}

macro_rules! apex_pro {
    ($at:literal) => {
        concat!(
            "https://github.com/milescoviello/steelmc/blob/c3555bcfa24f039136770b75db4152e506a8bef7/apex-analog/src/commands.rs",
            $at
        )
    };
}
/// The colours on a real Apex Pro Gen 3; L26 has an Apex Pro TKL and L21 an Apex Pro.
const EXPERIMENTS: &str = "https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/.claude/rules/experimental-protocol.md?plain=1#L28";
/// The commands that the author saw work on a real Apex Pro Gen 3.
const SEEN_WORKING: &str = "https://github.com/milescoviello/steelmc/blob/c3555bcfa24f039136770b75db4152e506a8bef7/apex-analog/src/keyboard.rs#L48";

/// How a mouse takes its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// One without a cable, through its receiver.
    Receiver,
    /// The same by its cable.
    Cable,
    /// An Aerox 3.
    Core,
    /// An Aerox 5.
    Air,
    /// A Rival 5.
    Five,
    /// A Rival 3.
    Old,
}

/// A product, how it takes its settings, and where two sources name the commands of them.
type Settings = (u16, Way, [Proof; 2]);

/// The mice whose settings are sent.
#[rustfmt::skip]
static MODELS: &[Settings] = &[
    (0x1838, Way::Receiver, [seen(gort!("#L41-L108")), code(rivalcfg!("aerox3_wireless_wireless.py#L24-L38"))]),
    // OpenMouse says what a real 183A did with them.
    (0x183A, Way::Cable, [seen(openmouse!("aerox3-wireless.ts#L4-L23")), code(steelmc!("mice.json#L335"))]),
    (0x187A, Way::Cable, [code(rivalcfg!("aerox3_wireless_wired.py#L17-L112")), code(steelmc!("mice.json#L335"))]),
    (0x1852, Way::Receiver, [code(rivalcfg!("aerox5_wireless_wireless.py#L21-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x185C, Way::Receiver, [code(rivalcfg!("aerox5_wireless_wireless.py#L28-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x1860, Way::Receiver, [code(rivalcfg!("aerox5_wireless_wireless.py#L34-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x1854, Way::Cable, [code(rivalcfg!("aerox5_wireless_wired.py#L10-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x185E, Way::Cable, [code(rivalcfg!("aerox5_wireless_wired.py#L16-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x1862, Way::Cable, [code(rivalcfg!("aerox5_wireless_wired.py#L22-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x1840, Way::Receiver, [code(rivalcfg!("prime_wireless_wireless.py#L21-L38")), code(steelmc!("mice.json#L4387"))]),
    (0x1842, Way::Cable, [code(rivalcfg!("prime_wireless_wired.py#L10-L113")), code(steelmc!("mice.json#L4001"))]),
    (0x1836, Way::Core, [code(rivalcfg!("aerox3.py#L16-L43")), code(steelmc_wired!("#L8-L320"))]),
    (0x1850, Way::Air, [code(rivalcfg!("aerox5.py#L16-L43")), code(steelmc_wired!("#L1198-L1620"))]),
    (0x183C, Way::Five, [code(rival_5!("#L105-L129")), code(steelmc_wired!("#L6761-L6957"))]),
    (0x183E, Way::Five, [code(rival_5!("#L105-L129")), code(steelmc_wired!("#L6761-L6957"))]),
    (0x1824, Way::Old, [code(rivalcfg!("rival3.py#L22-L49")), code(steelmc_wired!("#L5156-L5286"))]),
    (0x184C, Way::Old, [code(rivalcfg!("rival3.py#L22-L49")), code(steelmc_wired!("#L5156-L5286"))]),
];

/// The mice that can keep what they have: the command, and where two sources name it for this very product. Not an Aerox 3 Wireless Gen 2
/// behind its receiver (1890): steelmc has `11 00` there, `OpenMouse` and the rivalcfg in dms-aerox3-battery-widget 49cfdc4b have `51 00`. Not a
/// Rival 3 Wireless Gen 2: a wrong write made one unusable.
#[rustfmt::skip]
static KEEPS: &[(u16, u8, [Proof; 2])] = &[
    (0x1838, KEEP | BY_RECEIVER, [seen(gort!("#L73")), code(rivalcfg!("aerox3_wireless_wireless.py#L40"))]),
    (0x183A, KEEP, [seen(openmouse!("aerox3-wireless.ts#L19-L23")), code(steelmc!("mice.json#L335"))]),
    (0x187A, KEEP, [code(rivalcfg!("aerox3_wireless_wired.py#L172-L175")), code(steelmc!("mice.json#L335"))]),
    (0x1852, KEEP | BY_RECEIVER, [code(rivalcfg!("aerox5_wireless_wireless.py#L46")), code(steelmc!("mice.json#L2110"))]),
    (0x185C, KEEP | BY_RECEIVER, [code(rivalcfg!("aerox5_wireless_wireless.py#L46")), code(steelmc!("mice.json#L2110"))]),
    (0x1860, KEEP | BY_RECEIVER, [code(rivalcfg!("aerox5_wireless_wireless.py#L46")), code(steelmc!("mice.json#L2110"))]),
    (0x1854, KEEP, [code(rivalcfg!("aerox5_wireless_wired.py#L181-L184")), code(steelmc!("mice.json#L1650"))]),
    (0x185E, KEEP, [code(rivalcfg!("aerox5_wireless_wired.py#L181-L184")), code(steelmc!("mice.json#L1650"))]),
    (0x1862, KEEP, [code(rivalcfg!("aerox5_wireless_wired.py#L181-L184")), code(steelmc!("mice.json#L1650"))]),
    (0x1840, KEEP | BY_RECEIVER, [code(rivalcfg!("prime_wireless_wireless.py#L40")), code(steelmc!("mice.json#L4387"))]),
    (0x1842, KEEP, [code(rivalcfg!("prime_wireless_wired.py#L135-L138")), code(steelmc!("mice.json#L4001"))]),
    (0x1858, KEEP | BY_RECEIVER, [code(rivalcfg!("aerox9_wireless_wireless.py#L40")), code(steelmc!("mice.json#L2962"))]),
    (0x185A, KEEP, [code(rivalcfg!("aerox9_wireless_wired.py#L144-L147")), code(steelmc!("mice.json#L2582"))]),
    (0x1876, KEEP, [code(rivalcfg!("aerox9_wireless_wired.py#L144-L147")), code(steelmc!("mice.json#L2582"))]),
    // SteelSeries GG's own files, as OpenMouse names them ([`crate::sources`]).
    (0x1870, KEEP, [code(GG_RIVAL_3), code(rivalcfg!("rival3_gen2.py#L161-L164"))]),
    (0x184D, KEEP, [code(GG_PRIME_MINI), code(rivalcfg!("prime_mini.py#L95-L98"))]),
    (0x1892, KEEP, [code(openmouse!("aerox-3-wireless-gen2.ts#L250-L253")), code(steelmc!("extras.json#L1735"))]),
    (0x1830, KEEP_OLD, [code(rivalcfg!("rival3_wireless.py#L78-L81")), code(steelmc!("mice.json#L6398"))]),
    (0x1836, KEEP, [code(rivalcfg!("aerox3.py#L155-L158")), code(steelmc_wired!("#L15"))]),
    (0x1850, KEEP, [code(rivalcfg!("aerox5.py#L158-L161")), code(steelmc_wired!("#L1205"))]),
    (0x183C, KEEP, [code(rival_5!("#L73-L74")), code(steelmc_wired!("#L6773"))]),
    (0x183E, KEEP, [code(rival_5!("#L73-L74")), code(steelmc_wired!("#L6773"))]),
    (0x1824, KEEP_OLD, [code(rivalcfg!("rival3.py#L144-L147")), code(steelmc_wired!("#L5168"))]),
    (0x184C, KEEP_OLD, [code(rivalcfg!("rival3.py#L144-L147")), code(steelmc_wired!("#L5168"))]),
];

const GG_RIVAL_3: &str = "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/rival-3-v2.ts#L89-L90";
const GG_PRIME_MINI: &str = "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/prime-mini.ts#L69-L70";

fn settings(product: u16) -> Option<&'static Settings> {
    MODELS.iter().find(|m| m.0 == product)
}

const RATES: [(u16, u8); 4] = [(125, 3), (250, 2), (500, 1), (1000, 0)];
/// Those of the older mice with a cable.
const WIRED_RATES: [(u16, u8); 4] = [(125, 4), (250, 3), (500, 2), (1000, 1)];
const DPIS: &[u16] = &[400, 800, 1200, 1600, 2400, 3200];
const MINUTES: &[u16] = &[0, 1, 5, 10, 20];
const DIMS: &[u16] = &[0, 30, 60, 300];
/// The numbers of [`crate::input::unread::LIGHT_COLOURS`].
const COLOURS: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

const RATE_OFFER: UnreadOffer = UnreadOffer {
    what: Unread::PollingRate,
    values: &[125, 250, 500, 1000],
};
const DPI_OFFER: UnreadOffer = UnreadOffer {
    what: Unread::Dpi,
    values: DPIS,
};
const OFFERS: &[UnreadOffer] = &[
    RATE_OFFER,
    DPI_OFFER,
    UnreadOffer {
        what: Unread::SleepAfter,
        values: MINUTES,
    },
    UnreadOffer {
        what: Unread::DimAfter,
        values: DIMS,
    },
];

/// The lights of an Aerox 3 Wireless: its strip has three.
const LIT: &[UnreadOffer] = &[
    RATE_OFFER,
    DPI_OFFER,
    UnreadOffer {
        what: Unread::SleepAfter,
        values: MINUTES,
    },
    UnreadOffer {
        what: Unread::DimAfter,
        values: DIMS,
    },
    UnreadOffer {
        what: Unread::TopLight,
        values: COLOURS,
    },
    UnreadOffer {
        what: Unread::MiddleLight,
        values: COLOURS,
    },
    UnreadOffer {
        what: Unread::BottomLight,
        values: COLOURS,
    },
];

/// The Aerox 3 Wireless whose strip two sources describe. The Dragon Lore by its receiver gets nothing.
const LIT_MICE: [u16; 3] = [0x1838, 0x183A, 0x187A];

const fn listed(command: u8, name: &'static str, checked: &'static str, other: Proof) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Unread,
        proofs: [
            Proof {
                url: checked,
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

/// Every command here, with the places for an Aerox 3 Wireless or the model in the name; those of each product are in [`MODELS`] and
/// [`KEEPS`]. By cable a real 183A took them, by receiver a real 1838.
pub(in crate::input) static SENT: &[Sent] = &[
    super::screen::TKL_IMAGE,
    super::screen::TKL_RELEASE,
    super::screen::GEN_3_IMAGE,
    super::screen::GEN_3_RELEASE,
    listed(
        RATE,
        "send the report rate, by cable",
        steelmc!("mice.json#L335"),
        seen(openmouse!("aerox3-wireless.ts#L4-L23")),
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
        seen(openmouse!("aerox3-wireless.ts#L4-L23")),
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
        seen(openmouse!("aerox3-wireless.ts#L4-L23")),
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
        seen(openmouse!("aerox3-wireless.ts#L4-L23")),
    ),
    listed(
        LIGHT | BY_RECEIVER,
        "send brightness and dimming, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L88-L96")),
    ),
    listed(
        COLOUR,
        "send the colour of a light, by cable",
        steelmc!("mice.json#L335"),
        code(rivalcfg!("aerox3_wireless_wired.py#L53-L79")),
    ),
    listed(
        COLOUR | BY_RECEIVER,
        "send the colour of a light, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L17-L23")),
    ),
    listed(
        KEEP,
        "keep what it has now",
        steelmc!("mice.json#L335"),
        seen(openmouse!("aerox3-wireless.ts#L19-L23")),
    ),
    listed(
        KEEP | BY_RECEIVER,
        "keep what it has now, by receiver",
        steelmc!("mice.json#L775"),
        seen(gort!("#L73")),
    ),
    listed(
        OLD_RATE,
        "send the report rate, Rival 3",
        steelmc_wired!("#L5270"),
        code(rivalcfg!("rival3.py#L35-L49")),
    ),
    listed(
        OLD_STAGES,
        "send one DPI stage, Rival 3",
        steelmc_wired!("#L5286"),
        code(rivalcfg!("rival3.py#L22-L34")),
    ),
    listed(
        KEEP_OLD,
        "keep what it has now, Rival 3 Wireless and Rival 3",
        steelmc!("mice.json#L6398"),
        code(rivalcfg!("rival3_wireless.py#L78-L81")),
    ),
    Sent {
        command: analog::lights::LIGHTS[0],
        name: "light every key in one colour, Apex Pro Gen 3, Apex Pro and Apex Pro TKL",
        purpose: Purpose::Unread,
        proofs: [seen(apex_pro!("#L31")), seen(EXPERIMENTS)],
    },
    Sent {
        command: analog::lights::LIGHTS[1],
        name: "show its own lights again, Apex Pro Gen 3, Apex Pro and Apex Pro TKL",
        purpose: Purpose::Unread,
        proofs: [seen(apex_pro!("#L32")), seen(SEEN_WORKING)],
    },
];

/// What can be sent to the mouse with this product id.
pub(in crate::input) fn offers(product: u16) -> &'static [UnreadOffer] {
    if LIT_MICE.contains(&product) {
        return LIT;
    }
    settings(product).map_or(&[], |m| match m.1 {
        Way::Receiver | Way::Cable => OFFERS,
        Way::Core | Way::Air | Way::Old => &[RATE_OFFER, DPI_OFFER],
        // It says its rate.
        Way::Five => &[DPI_OFFER],
    })
}

/// Whether the mouse with this product id can be told to keep what it has.
pub(in crate::input) fn keeps(product: u16) -> bool {
    keep_command(product).is_some()
}

fn keep_command(product: u16) -> Option<u8> {
    let found = KEEPS.iter().find(|(id, ..)| *id == product);
    found.map(|(_, command, _)| *command)
}

/// The report that makes this mouse keep what it has.
pub(in crate::input) fn keep(product: u16) -> Vec<u8> {
    keep_command(product).map_or_else(Vec::new, |command| packet(&[command, 0]))
}

/// The report that sends `value`; `None` when it is not offered.
pub(in crate::input) fn report(model: &Model, what: Unread, value: u16) -> Option<Vec<u8>> {
    let offered = |o: &UnreadOffer| o.what == what && o.values.contains(&value);
    offers(model.product).iter().find(|o| offered(o))?;
    let way = settings(model.product)?.1;
    mouse_report(way, what, value).map(|bytes| packet(&bytes))
}

/// `21 01 zone red green blue`: the colour of one of the three lights.
fn colour(zone: u8, value: u16) -> Option<Vec<u8>> {
    let (_, [r, g, b]) = crate::input::unread::LIGHT_COLOURS.get(usize::from(value))?;
    Some(vec![COLOUR, 1, zone, *r, *g, *b])
}

fn mouse_report(way: Way, what: Unread, value: u16) -> Option<Vec<u8>> {
    let time = |unit: u32| {
        let [a, b, c, _] = u32::from(value).checked_mul(unit)?.to_le_bytes();
        Some([a, b, c])
    };
    let of = |rates: [(u16, u8); 4]| rates.iter().find(|r| r.0 == value).map(|r| r.1);
    let air = || sensor_value(Dpi { x: value, y: value });
    let mut bytes = match (what, way) {
        (Unread::PollingRate, Way::Receiver | Way::Cable) => vec![RATE, of(RATES)?],
        (Unread::PollingRate, Way::Core | Way::Air) => vec![RATE, of(WIRED_RATES)?],
        (Unread::PollingRate, Way::Old) => vec![OLD_RATE, 0, of(WIRED_RATES)?],
        (Unread::Dpi, Way::Receiver | Way::Cable | Way::Air) => vec![STAGES, 1, 0, air()?],
        (Unread::Dpi, Way::Five) => [&[STAGES, 1, 0][..], &[air()?; 5]].concat(),
        (Unread::Dpi, Way::Core) => vec![STAGES, 1, 1, core_value(value)?],
        (Unread::Dpi, Way::Old) => vec![OLD_STAGES, 0, 1, 1, core_value(value)?],
        (Unread::SleepAfter, Way::Receiver | Way::Cable) => [&[SLEEP][..], &time(60_000)?].concat(),
        (Unread::DimAfter, Way::Receiver | Way::Cable) => {
            [&[LIGHT, 0x0F, 1, 0, 0][..], &time(1000)?].concat()
        }
        (Unread::TopLight, Way::Receiver | Way::Cable) => colour(0, value)?,
        (Unread::MiddleLight, Way::Receiver | Way::Cable) => colour(1, value)?,
        (Unread::BottomLight, Way::Receiver | Way::Cable) => colour(2, value)?,
        (Unread::PollingRate, Way::Five)
        | (
            Unread::SleepAfter
            | Unread::DimAfter
            | Unread::TopLight
            | Unread::MiddleLight
            | Unread::BottomLight,
            Way::Core | Way::Air | Way::Five | Way::Old,
        ) => {
            return None;
        }
    };
    if way == Way::Receiver
        && let Some(command) = bytes.first_mut()
    {
        *command |= BY_RECEIVER;
    }
    Some(bytes)
}

/// The command of `bytes`, when it is exactly one of the reports for `model`.
pub(in crate::input) fn command_of(model: &Model, bytes: &[u8]) -> Option<u16> {
    let of_offer = |o: &UnreadOffer| {
        let mut all = o.values.iter().filter_map(|v| report(model, o.what, *v));
        all.any(|r| r == bytes)
    };
    let known = offers(model.product).iter().any(of_offer)
        || keeps(model.product) && keep(model.product) == bytes;
    if known {
        return bytes.get(1).copied().map(u16::from);
    }
    // The same bytes mean something else to a mouse, so these have numbers of their own.
    analog::of(model.product).and_then(|_| analog::lights::command_of(bytes))
}

/// The products and their places, for the test that none is without.
#[cfg(test)]
pub(in crate::input) fn places() -> Vec<(u16, [Proof; 2])> {
    let settings = MODELS.iter().map(|m| (m.0, m.2));
    settings.chain(KEEPS.iter().map(|k| (k.0, k.2))).collect()
}
