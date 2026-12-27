//! Live lighting of the Aerox 3 Wireless Gen 2 (rivalcfg 77200c92, `aerox3_wireless_gen2_{wired,wireless}.py`,
//! and `OpenRGB` 67a81f21, `SteelSeriesAeroxWirelessController.cpp`). See the hardware report in `docs/input-id-audit.md`.
//! Changes of the first Aerox 3 Wireless, Aerox 5 Wireless and Prime Wireless, which no question reads back, and the command that keeps
//! what a mouse has ([`crate::input::unread`]).
//!
//! | Bytes by cable; by receiver with the bit `40` | What |
//! |---|---|
//! | `21 01 z r g b` | one live colour on zone 0, 1 or 2 (Gen 2 only) |
//! | `22 FF` | return all zones to rainbow (Gen 2 only) |
//! | `2B r` | report rate: 0 to 3 are 1000, 500, 250, 125 Hz |
//! | `2D 1 0 s` | one DPI stage, with its sensor value |
//! | `29` and milliseconds (24 bits, low byte first) | time until it sleeps, 0 is never |
//! | `23 0F 01 0 0` and milliseconds | full brightness, no smart mode, time until the lights get dark, 0 is never |
//! | `11 0`, `51 0` by a receiver that passes it on; `09` on a Rival 3 Wireless | keep what it has now |
//!
//! No source is official: steelmc says that it checked every command of a model against its firmware (`firmware_checked` names the
//! version), but not where in it. So each product has two places of its own ([`MODELS`], [`KEEPS`]). steelmc names its models and fields
//! as rivalcfg does; what counts from it is that check. The receiver of the Dragon Lore Edition (1878) has none, so nothing is sent to it.

use super::settings::sensor_value;
use super::{Proof, Purpose, Sent, packet};
use crate::input::unread::{LiveLights, LiveZone, Unread, UnreadOffer};
use crate::input::{Family, Model, Plug};
use dc_core::input::Dpi;

/// The bit for a mouse behind its receiver.
const BY_RECEIVER: u8 = 0x40;
const RGB: u8 = 0x21;
const RAINBOW: u8 = 0x22;
const RATE: u8 = 0x2B;
const STAGES: u8 = 0x2D;
const SLEEP: u8 = 0x29;
const LIGHT: u8 = 0x23;
const KEEP: u8 = 0x11;
const KEEP_OLD: u8 = 0x09;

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

/// A product, whether it is a receiver, and where two sources name the commands of its settings.
type Settings = (u16, bool, [Proof; 2]);

/// The mice whose settings are sent.
#[rustfmt::skip]
static MODELS: &[Settings] = &[
    (0x1838, true, [seen(gort!("#L41-L108")), code(rivalcfg!("aerox3_wireless_wireless.py#L24-L38"))]),
    // OpenMouse says what a real 183A did with them.
    (0x183A, false, [seen(openmouse!("aerox3-wireless.ts#L4-L23")), code(steelmc!("mice.json#L335"))]),
    (0x187A, false, [code(rivalcfg!("aerox3_wireless_wired.py#L17-L112")), code(steelmc!("mice.json#L335"))]),
    (0x1852, true, [code(rivalcfg!("aerox5_wireless_wireless.py#L21-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x185C, true, [code(rivalcfg!("aerox5_wireless_wireless.py#L28-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x1860, true, [code(rivalcfg!("aerox5_wireless_wireless.py#L34-L44")), code(steelmc!("mice.json#L2110"))]),
    (0x1854, false, [code(rivalcfg!("aerox5_wireless_wired.py#L10-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x185E, false, [code(rivalcfg!("aerox5_wireless_wired.py#L16-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x1862, false, [code(rivalcfg!("aerox5_wireless_wired.py#L22-L118")), code(steelmc!("mice.json#L1650"))]),
    (0x1840, true, [code(rivalcfg!("prime_wireless_wireless.py#L21-L38")), code(steelmc!("mice.json#L4387"))]),
    (0x1842, false, [code(rivalcfg!("prime_wireless_wired.py#L10-L113")), code(steelmc!("mice.json#L4001"))]),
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
];

const GG_RIVAL_3: &str = "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/rival-3-v2.ts#L89-L90";
const GG_PRIME_MINI: &str = "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/prime-mini.ts#L69-L70";

fn settings(product: u16) -> Option<&'static Settings> {
    MODELS.iter().find(|m| m.0 == product)
}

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

// The Gen 2 profile, tested by ccoenen on both connections (rivalcfg issue 276).
macro_rules! gen2 {
    ($at:literal) => {
        seen(concat!(
            "https://github.com/flozz/rivalcfg/blob/77200c925cbaab04ebc53e0551535b3b8d9aa71b/rivalcfg/devices/aerox3_wireless_gen2_",
            $at
        ))
    };
}

const COLOUR_SOURCE: &str = "https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/67a81f219d9b16767cfaf26f60bb8ed706296140/Controllers/SteelSeriesController/SteelSeriesAeroxWirelessController/SteelSeriesAeroxWirelessController.cpp#L159-184";
const RAINBOW_SOURCE: &str = "https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/67a81f219d9b16767cfaf26f60bb8ed706296140/Controllers/SteelSeriesController/SteelSeriesAeroxWirelessController/SteelSeriesAeroxWirelessController.cpp#L149-157";
const VIA_RADIO: Proof = gen2!("wireless.py#L3-L32");

/// Every command here, with the places for an Aerox 3 Wireless or the model in the name; those of each product are in [`MODELS`] and
/// [`KEEPS`]. By cable a real 183A took them, by receiver a real 1838.
pub(in crate::input) static SENT: &[Sent] = &[
    listed(
        RGB,
        "live colour, Aerox 3 Wireless Gen 2 by cable",
        COLOUR_SOURCE,
        gen2!("wired.py#L44-L70"),
    ),
    listed(
        RGB | BY_RECEIVER,
        "live colour, Aerox 3 Wireless Gen 2 by receiver",
        COLOUR_SOURCE,
        VIA_RADIO,
    ),
    listed(
        RAINBOW,
        "rainbow, Aerox 3 Wireless Gen 2 by cable",
        RAINBOW_SOURCE,
        gen2!("wired.py#L132-L139"),
    ),
    listed(
        RAINBOW | BY_RECEIVER,
        "rainbow, Aerox 3 Wireless Gen 2 by receiver",
        RAINBOW_SOURCE,
        VIA_RADIO,
    ),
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
        KEEP_OLD,
        "keep what it has now, Rival 3 Wireless",
        steelmc!("mice.json#L6398"),
        code(rivalcfg!("rival3_wireless.py#L78-L81")),
    ),
];

/// What can be sent to the mouse with this product id.
pub(in crate::input) fn offers(product: u16) -> &'static [UnreadOffer] {
    settings(product).map_or(&[], |_| OFFERS)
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
    if settings(model.product).is_some_and(|m| m.1)
        && let Some(command) = bytes.first_mut()
    {
        *command |= BY_RECEIVER;
    }
    Some(packet(&bytes))
}

/// Only the Gen 2 takes these commands here. Keep them separate from the older mice's numeric offers and save command.
pub(in crate::input) fn light_route(model: &Model) -> Option<u8> {
    match (model.family, model.vendor, model.product, model.plug) {
        (Family::SteelSeries, 0x1038, 0x1890, Plug::Receiver) => Some(BY_RECEIVER),
        (Family::SteelSeries, 0x1038, 0x1892, Plug::Cable) => Some(0),
        _ => None,
    }
}

/// Each zone is a separate report. Nothing touches sensitivity, smart lighting, timers or saved profiles.
pub(in crate::input) fn lights(model: &Model, request: LiveLights) -> Option<Vec<Vec<u8>>> {
    let route = light_route(model)?;
    let LiveLights::Colour { zone, colour } = request else {
        return Some(vec![packet(&[RAINBOW | route, 0xFF])]);
    };
    let zones: &[u8] = match zone {
        LiveZone::All => &[0, 1, 2],
        LiveZone::Top => &[0],
        LiveZone::Middle => &[1],
        LiveZone::Bottom => &[2],
    };
    let one = |z: &u8| packet(&[RGB | route, 1, *z, colour.r, colour.g, colour.b]);
    Some(zones.iter().map(one).collect())
}

fn is_live_light(model: &Model, bytes: &[u8]) -> bool {
    let Some(route) = light_route(model) else {
        return false;
    };
    if bytes.len() != super::REPORT + 1 {
        return false;
    }
    match bytes {
        [0, op, 1, 0..=2, _, _, _, rest @ ..] if *op == RGB | route => rest.iter().all(|b| *b == 0),
        [0, op, 0xFF, rest @ ..] if *op == RAINBOW | route => rest.iter().all(|b| *b == 0),
        _ => false,
    }
}

/// The command of `bytes`, when it is exactly one of the reports for `model`.
pub(in crate::input) fn command_of(model: &Model, bytes: &[u8]) -> Option<u8> {
    let of_offer = |o: &UnreadOffer| {
        let mut all = o.values.iter().filter_map(|v| report(model, o.what, *v));
        all.any(|r| r == bytes)
    };
    let known = is_live_light(model, bytes)
        || offers(model.product).iter().any(of_offer)
        || keeps(model.product) && keep(model.product) == bytes;
    known.then(|| bytes.get(1).copied())?
}

/// The products and their places, for the test that none is without.
#[cfg(test)]
pub(in crate::input) fn places() -> Vec<(u16, [Proof; 2])> {
    let settings = MODELS.iter().map(|m| (m.0, m.2));
    settings.chain(KEEPS.iter().map(|k| (k.0, k.2))).collect()
}
