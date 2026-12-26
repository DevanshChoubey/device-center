//! What the USB receiver of a newer Razer headset may be sent: a list for each model, because one number does different
//! things on different ones (`66` is the light of one receiver and the voice prompts of another).
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`LISTS`] and [`NEVER_SENT`].
//! The sources are in `docs/headset-id-audit.md`, "Razer".

use super::{Frame, Refusal};
use crate::headsets::models::{Family, Model};
use crate::wire::{Basis, Source};

/// The report the questions go out in, and the answers come in.
pub const REPORT: u8 = 0x02;
/// The whole report, with its number.
pub const LENGTH: usize = 64;
/// Who is asked: the headset, through the receiver, or the receiver itself.
const HEADSET: u8 = 0x80;
const RECEIVER: u8 = 0x00;
/// The number that writes a setting is the one that reads it and this.
const WRITE: u8 = 0x80;
/// The upper bits of the counter, which has five.
const COUNTER: u8 = 0x60;

/// The equalizer preset.
pub const PRESET: u8 = 0x13;
/// Whether sidetone is on.
pub const SIDETONE_ON: u8 = 0x18;
/// The sidetone level.
pub const SIDETONE: u8 = 0x19;
/// Whether the receiver has its headset.
pub const LINK: u8 = 0x20;
/// The battery, in percent.
pub const BATTERY: u8 = 0x21;
/// Whether calls over Bluetooth are kept out.
pub const BLOCK_CALLS: u8 = 0x27;
/// Whether it charges.
pub const CHARGING: u8 = 0x2A;
/// The power-off timer, in minutes.
pub const SLEEP: u8 = 0x2C;
/// What the light of the receiver shows.
pub const LIGHT: u8 = 0x66;

/// The loudest sidetone.
pub const SIDETONE_MAX: u8 = 15;
/// The power-off times, in minutes; 0 is never.
pub const MINUTES: &[u8] = &[0, 15, 30, 45, 60];

/// A question, or a change to one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ask {
    /// What it is about: the number that reads it.
    pub id: u8,
    /// The value to write; `None` to read.
    pub set: Option<u8>,
}

impl Ask {
    /// A question.
    #[must_use]
    pub const fn read(id: u8) -> Self {
        Self { id, set: None }
    }

    /// A change.
    #[must_use]
    pub const fn write(id: u8, value: u8) -> Self {
        Self {
            id,
            set: Some(value),
        }
    }

    /// The number on the wire.
    #[must_use]
    pub const fn number(self) -> u8 {
        if self.set.is_some() {
            self.id | WRITE
        } else {
            self.id
        }
    }
}

/// A number a model is asked.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The number that reads it.
    pub id: u8,
    /// Whether the receiver itself is asked, not the headset.
    pub receiver: bool,
    /// What it is.
    pub name: &'static str,
    /// The values that may be written; empty when it is only read.
    pub values: &'static [u8],
    /// What it rests on.
    pub basis: Basis,
}

const ON_OFF: &[u8] = &[0, 1];
const LEVELS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

macro_rules! at {
    ($repository:literal, $commit:literal, $file:literal, $id:expr, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id as u16,
            url: concat!(
                "https://github.com/",
                $repository,
                "/blob/",
                $commit,
                "/",
                $file
            ),
            date: "2026-12-26",
        }
    };
}
/// `bbesli/Synapse-for-Linux`, MIT: every setting written and read back on a real `1532:0565` (`docs/PROTOCOL.md` L79-L115).
macro_rules! hyperspeed {
    ($id:expr, $name:literal, $file:literal) => {
        Basis::Seen(at!(
            "bbesli/Synapse-for-Linux",
            "89fac49edb0a9086f941e5d5107453e1b7e3f127",
            $file,
            $id,
            $name
        ))
    };
}
/// `tochtlani/synapseless`: a real `1532:0574`, firmware 1.0.9 (`PROTOCOL.md` L3, L34-L68).
macro_rules! chroma {
    ($id:expr, $name:literal, $file:literal) => {
        Basis::Seen(at!(
            "tochtlani/synapseless",
            "47c5b5b682b9e3301e7d330bff90665e23afe94b",
            $file,
            $id,
            $name
        ))
    };
}
/// `Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux`, MIT: a capture of Razer Synapse with a real `1532:0568`.
macro_rules! kraken {
    ($id:expr, $name:literal, $file:literal) => {
        Basis::Official {
            app: "Razer Synapse",
            place: "USB capture with a Kraken V4 Pro",
            read_in: at!(
                "Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux",
                "02a9c8ca2e0de79b42512d3747e0affd1946d042",
                $file,
                $id,
                $name
            ),
        }
    };
}

const fn sent(id: u8, name: &'static str, values: &'static [u8], basis: Basis) -> Sent {
    Sent {
        id,
        receiver: false,
        name,
        values,
        basis,
    }
}

const fn of_receiver(sent: Sent) -> Sent {
    Sent {
        receiver: true,
        ..sent
    }
}

/// The `BlackShark` V2 `HyperSpeed`, 1532:0565.
static HYPERSPEED: &[Sent] = &[
    of_receiver(sent(
        LINK,
        "is a headset linked",
        &[],
        hyperspeed!(LINK, "link", "docs/PROTOCOL.md?plain=1#L92"),
    )),
    sent(
        BATTERY,
        "battery",
        &[],
        hyperspeed!(BATTERY, "battery", "docs/PROTOCOL.md?plain=1#L93"),
    ),
    sent(
        CHARGING,
        "charging",
        &[],
        hyperspeed!(CHARGING, "charging", "docs/PROTOCOL.md?plain=1#L95"),
    ),
    sent(
        PRESET,
        "equalizer preset",
        &[0, 7, 8, 9, 0xFF],
        hyperspeed!(PRESET, "preset", "docs/PROTOCOL.md?plain=1#L79-L115"),
    ),
    sent(
        SIDETONE_ON,
        "sidetone on",
        ON_OFF,
        hyperspeed!(
            SIDETONE_ON,
            "sidetone on",
            "docs/PROTOCOL.md?plain=1#L79-L115"
        ),
    ),
    sent(
        SIDETONE,
        "sidetone level",
        LEVELS,
        hyperspeed!(
            SIDETONE,
            "sidetone level",
            "docs/PROTOCOL.md?plain=1#L79-L115"
        ),
    ),
    sent(
        BLOCK_CALLS,
        "block Bluetooth calls",
        ON_OFF,
        hyperspeed!(
            BLOCK_CALLS,
            "block calls",
            "docs/PROTOCOL.md?plain=1#L79-L115"
        ),
    ),
    sent(
        SLEEP,
        "power-off timer",
        MINUTES,
        hyperspeed!(SLEEP, "idle time", "docs/PROTOCOL.md?plain=1#L79-L115"),
    ),
    of_receiver(sent(
        LIGHT,
        "light of the receiver",
        &[0, 1, 2, 3],
        hyperspeed!(LIGHT, "receiver light", "docs/PROTOCOL.md?plain=1#L79-L115"),
    )),
];

/// The Barracuda X Chroma, 1532:0574.
static CHROMA: &[Sent] = &[
    of_receiver(sent(
        LINK,
        "is a headset linked",
        &[],
        chroma!(LINK, "link", "PROTOCOL.md?plain=1#L46-L49"),
    )),
    sent(
        BATTERY,
        "battery",
        &[],
        chroma!(BATTERY, "battery", "PROTOCOL.md?plain=1#L46-L49"),
    ),
    sent(
        CHARGING,
        "charging",
        &[],
        chroma!(CHARGING, "charging", "PROTOCOL.md?plain=1#L46-L49"),
    ),
    sent(
        PRESET,
        "equalizer preset",
        &[7, 8, 9, 0xFF],
        chroma!(PRESET, "preset", "PROTOCOL.md?plain=1#L34-L68"),
    ),
    sent(
        SIDETONE_ON,
        "sidetone on",
        ON_OFF,
        chroma!(SIDETONE_ON, "sidetone on", "PROTOCOL.md?plain=1#L34-L68"),
    ),
    sent(
        SIDETONE,
        "sidetone level",
        LEVELS,
        chroma!(SIDETONE, "sidetone level", "PROTOCOL.md?plain=1#L34-L68"),
    ),
    sent(
        BLOCK_CALLS,
        "do not disturb",
        ON_OFF,
        chroma!(BLOCK_CALLS, "do not disturb", "PROTOCOL.md?plain=1#L34-L68"),
    ),
    sent(
        SLEEP,
        "power-off timer",
        MINUTES,
        chroma!(SLEEP, "idle time", "PROTOCOL.md?plain=1#L34-L68"),
    ),
];

/// The base of a Kraken V4 Pro, 1532:0568.
static KRAKEN: &[Sent] = &[
    sent(
        BATTERY,
        "battery",
        &[],
        kraken!(BATTERY, "battery", "README.md?plain=1#L61-L82"),
    ),
    sent(
        CHARGING,
        "charging",
        &[],
        kraken!(CHARGING, "charging", "README.md?plain=1#L71-L75"),
    ),
    sent(
        PRESET,
        "equalizer preset",
        &[7, 8, 9, 0xFF],
        kraken!(PRESET, "preset", "README.md?plain=1#L127-L166"),
    ),
];

/// Every number we send, by the product id of the receiver.
pub static LISTS: &[(u16, &[Sent])] = &[(0x0565, HYPERSPEED), (0x0574, CHROMA), (0x0568, KRAKEN)];

/// A number that must never be sent.
#[derive(Debug, Clone, Copy)]
pub struct NeverSent {
    /// The number on the wire.
    pub number: u8,
    /// Why not.
    pub why: &'static str,
}

/// Numbers we know and must never send. The chip maker's service channel is on reports 6 and 7, which no frame here has.
pub static NEVER_SENT: &[NeverSent] = &[
    // openrazer pull request 2794, 3d48ab3, `driver/razerkraken_driver.h` L60, L130.
    NeverSent {
        number: 0x9E,
        why: "the same number asks and writes",
    },
    // The same, `driver/razerkraken_driver.c` L2080-L2100.
    NeverSent {
        number: 0xDF,
        why: "it restarts the radio link",
    },
];

/// Every byte of `bytes` combined by exclusive or.
pub(crate) fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, b| sum ^ b)
}

/// The list of a model.
fn list(model: &Model) -> &'static [Sent] {
    LISTS
        .iter()
        .find(|(product, _)| model.products.contains(product))
        .map_or(&[], |(_, list)| list)
}

/// Whether `model` is asked for `id`.
#[must_use]
pub fn has(model: &Model, id: u8) -> bool {
    list(model).iter().any(|s| s.id == id)
}

/// Makes the whole report for `ask`.
fn build(receiver: bool, ask: Ask, counter: u8) -> Vec<u8> {
    let target = if receiver { RECEIVER } else { HEADSET };
    let values = u8::from(ask.set.is_some());
    let head = [
        REPORT,
        0,
        COUNTER | (counter & 0x1F),
        0,
        0,
        0,
        values.saturating_add(4),
        0,
        0,
        target,
        ask.number(),
        0,
        values,
    ];
    let mut out = head.to_vec();
    out.extend(ask.set);
    out.resize(LENGTH.saturating_sub(2), 0);
    out.push(xor(&out));
    out.push(0);
    out
}

/// Whether the finished bytes are a listed question or a listed change.
fn check(model: &Model, bytes: &[u8]) -> Result<(), Refusal> {
    let [
        REPORT,
        0,
        counter,
        0,
        0,
        0,
        length,
        0,
        0,
        target,
        number,
        0,
        count,
        rest @ ..,
    ] = bytes
    else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let id = u32::from(*number);
    let values = rest
        .get(..usize::from(*count))
        .ok_or(Refusal::NotListed(id))?;
    let tail = rest
        .get(usize::from(*count)..rest.len().saturating_sub(2))
        .ok_or(Refusal::NotListed(id))?;
    let summed = bytes
        .get(..LENGTH.saturating_sub(2))
        .ok_or(Refusal::NotListed(id))?;
    let sound = bytes.len() == LENGTH
        && counter & 0xE0 == COUNTER
        && *length == count.saturating_add(4)
        && tail.iter().all(|b| *b == 0)
        && bytes.ends_with(&[xor(summed), 0]);
    if !sound {
        return Err(Refusal::NotListed(id));
    }
    if let Some(n) = NEVER_SENT.iter().find(|n| n.number == *number) {
        return Err(Refusal::NeverSent(n.why));
    }
    let sent = list(model)
        .iter()
        .find(|s| s.id == number & !WRITE && (*target == RECEIVER) == s.receiver)
        .filter(|_| [RECEIVER, HEADSET].contains(target))
        .ok_or(Refusal::NotListed(id))?;
    let fits = match values {
        [] => number & WRITE == 0,
        [value] => number & WRITE != 0 && sent.values.contains(value),
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the report for `ask`; `counter` comes back in the answer.
///
/// # Errors
/// [`Refusal`] for another model, or what is not on the list of this one.
pub fn encode(model: &Model, ask: Ask, counter: u8) -> Result<Frame, Refusal> {
    if model.family != Family::Razer {
        return Err(Refusal::NotOnModel("it is not such a Razer headset"));
    }
    let number = u32::from(ask.number());
    let sent = list(model)
        .iter()
        .find(|s| s.id == ask.id)
        .ok_or(Refusal::NotListed(number))?;
    let bytes = build(sent.receiver, ask, counter);
    check(model, &bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
