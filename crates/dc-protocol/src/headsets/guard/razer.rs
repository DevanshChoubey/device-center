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

/// Noise control: the mode and the level.
pub const NOISE: u8 = 0x12;
/// The balance of game and chat.
pub const BALANCE: u8 = 0x5C;
/// What the game does during a call.
pub const CALL_SOUND: u8 = 0x5D;
/// What the function key does.
pub const FUNCTION_KEY: u8 = 0x6A;
/// The first of the three frames that wake a `BlackShark` V3.
const WAKE: u8 = 0x02;
/// The modes of noise control: off, noise cancelling, ambient sound.
pub const NOISE_MODES: [u8; 3] = [0x00, 0x01, 0x50];
/// Its strongest level.
pub const NOISE_LEVELS: u8 = 4;

/// The loudest sidetone.
pub const SIDETONE_MAX: u8 = 15;
/// The loudest that Razer Synapse offers on a `BlackShark` V2 `HyperSpeed`, although the headset takes [`SIDETONE_MAX`]:
/// `justik13/razer-blackshark-v2-hyperspeed-webhid` aeb0d90, `README.md` L144. We go no further.
pub const HYPERSPEED_SIDETONE_MAX: u8 = 10;
/// The power-off times, in minutes; 0 is never.
pub const MINUTES: &[u8] = &[0, 15, 30, 45, 60];

/// A question, or a change to one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ask {
    /// What it is about: the number that reads it.
    pub id: u8,
    /// The value to write; `None` to read.
    pub set: Option<Value>,
}

/// What is written: one byte, or both of noise control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    /// One value.
    One(u8),
    /// The mode and the level of noise control.
    Noise(u8, u8),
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
            set: Some(Value::One(value)),
        }
    }

    /// A change of noise control, which is one block: its mode and its level.
    #[must_use]
    pub const fn noise(mode: u8, level: u8) -> Self {
        Self {
            id: NOISE,
            set: Some(Value::Noise(mode, level)),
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
    /// The values that may be written; empty when it is only read, and for noise control, which has two.
    pub values: &'static [u8],
    /// What a question carries: nothing, or for the battery of a `BlackShark` V3 Pro one 0.
    pub asked_with: &'static [u8],
    /// What it rests on.
    pub basis: Basis,
}

const ON_OFF: &[u8] = &[0, 1];
/// Up to [`HYPERSPEED_SIDETONE_MAX`].
const SYNAPSE_LEVELS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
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
        asked_with: &[],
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
        SYNAPSE_LEVELS,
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

/// openrazer pull request 2794 (GPL-2.0-or-later, facts only): captures of Razer Synapse 4 with a real V3 and V3 Pro.
macro_rules! synapse {
    ($id:expr, $name:literal, $file:literal) => {
        Basis::Official {
            app: "Razer Synapse 4",
            place: "USB captures with a BlackShark V3 and V3 Pro",
            read_in: at!(
                "openrazer/openrazer",
                "3d48ab3d1101f9b65f824ac2d2376d78449427c3",
                $file,
                $id,
                $name
            ),
        }
    };
}
/// The same work, seen on a real one and not in a capture.
macro_rules! openrazer {
    ($id:expr, $name:literal, $file:literal) => {
        Basis::Seen(at!(
            "openrazer/openrazer",
            "3d48ab3d1101f9b65f824ac2d2376d78449427c3",
            $file,
            $id,
            $name
        ))
    };
}
const BALANCES: &[u8] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
];
const V3_CHARGING: Sent = sent(
    CHARGING,
    "charging",
    &[],
    synapse!(
        CHARGING,
        "charging",
        "driver/razerkraken_driver.c#L2448-L2451"
    ),
);
const V3_SIDETONE: Sent = sent(
    SIDETONE,
    "sidetone level",
    LEVELS,
    synapse!(
        SIDETONE,
        "sidetone",
        "driver/razerkraken_driver.c#L1968-L1990"
    ),
);
const V3_SLEEP: Sent = sent(
    SLEEP,
    "power-off timer",
    MINUTES,
    synapse!(
        SLEEP,
        "idle time",
        "driver/razerkraken_driver.c#L2562-L2571"
    ),
);
const V3_CALL: Sent = sent(
    CALL_SOUND,
    "game sound during a call",
    &[0, 1, 2],
    synapse!(
        CALL_SOUND,
        "sound in a call",
        "driver/razerkraken_driver.c#L2139-L2161"
    ),
);
const V3_KEY: Sent = sent(
    FUNCTION_KEY,
    "function key",
    &[0, 1, 2, 3],
    openrazer!(
        FUNCTION_KEY,
        "function key",
        "driver/razerkraken_driver.h#L59-L90"
    ),
);
/// Two of the frames that wake it: without them it drops questions.
const V3_WAKE: Sent = of_receiver(sent(
    WAKE,
    "wake",
    &[],
    synapse!(WAKE, "wake", "driver/razerkraken_driver.c#L1642-L1688"),
));
const V3_WAKE_CHARGING: Sent = of_receiver(sent(
    CHARGING,
    "wake",
    &[],
    synapse!(CHARGING, "wake", "driver/razerkraken_driver.c#L1642-L1688"),
));

/// The `BlackShark` V3 Pro, 1532:0577.
static V3_PRO: &[Sent] = &[
    Sent {
        asked_with: &[0],
        ..sent(
            BATTERY,
            "battery",
            &[],
            synapse!(
                BATTERY,
                "battery",
                "driver/razerkraken_driver.c#L1705-L1719"
            ),
        )
    },
    V3_CHARGING,
    V3_SIDETONE,
    V3_SLEEP,
    sent(
        NOISE,
        "noise control",
        &[],
        synapse!(
            NOISE,
            "noise control",
            "driver/razerkraken_driver.c#L2034-L2070"
        ),
    ),
    sent(
        BALANCE,
        "balance of game and chat",
        BALANCES,
        synapse!(
            BALANCE,
            "game and chat",
            "driver/razerkraken_driver.c#L2108-L2131"
        ),
    ),
    V3_CALL,
    // Read only: the four values were tried on a V3, and nobody says so of this one (`driver/razerkraken_driver.h` L90 there).
    Sent {
        values: &[],
        ..V3_KEY
    },
    V3_WAKE,
    V3_WAKE_CHARGING,
];

/// The `BlackShark` V3, 1532:057A. How its balance is written is not proven.
static V3: &[Sent] = &[
    sent(
        BATTERY,
        "battery",
        &[],
        openrazer!(
            BATTERY,
            "battery",
            "driver/razerkraken_driver.c#L1865-L1867"
        ),
    ),
    V3_CHARGING,
    V3_SIDETONE,
    V3_SLEEP,
    V3_CALL,
    V3_KEY,
    V3_WAKE,
    V3_WAKE_CHARGING,
];

/// Every number we send, by the product id of the receiver.
pub static LISTS: &[(u16, &[Sent])] = &[
    (0x0565, HYPERSPEED),
    (0x0574, CHROMA),
    (0x0568, KRAKEN),
    (0x0577, V3_PRO),
    (0x057A, V3),
];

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

/// Whether `model` is asked for what its function key does and not told another: nobody is known to have tried it there.
pub(super) fn is_key_only_shown(model: &Model) -> bool {
    let mut keys = list(model).iter().filter(|s| s.id == FUNCTION_KEY);
    keys.any(|s| s.values.is_empty())
}

/// Makes the whole report for `ask`.
fn build(receiver: bool, ask: Ask, asked_with: &[u8], counter: u8) -> Vec<u8> {
    let target = if receiver { RECEIVER } else { HEADSET };
    let values = match ask.set {
        Some(Value::One(value)) => vec![value],
        Some(Value::Noise(mode, level)) => vec![mode, level],
        None => asked_with.to_vec(),
    };
    // Two at most.
    let count = u8::try_from(values.len()).unwrap_or(0);
    let head = [
        REPORT,
        0,
        COUNTER | (counter & 0x1F),
        0,
        0,
        0,
        count.saturating_add(4),
        0,
        0,
        target,
        ask.number(),
        0,
        count,
    ];
    let mut out = head.to_vec();
    out.extend(values);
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
        asked if number & WRITE == 0 => asked == sent.asked_with,
        [value] => sent.values.contains(value),
        // A level of 0 is only that of a headset with noise control off.
        [mode, level] if sent.id == NOISE => {
            NOISE_MODES.contains(mode) && *level <= NOISE_LEVELS && (*mode == 0 || *level > 0)
        }
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the report for `ask`; `counter` comes back in the answer.
///
/// # Errors
/// [`Refusal`] for another model, or what is not on the list of this one.
pub fn encode(model: &Model, ask: Ask, counter: u8) -> Result<Frame, Refusal> {
    if !matches!(model.family, Family::Razer | Family::RazerListening) {
        return Err(Refusal::NotOnModel("it is not such a Razer headset"));
    }
    let number = u32::from(ask.number());
    let sent = list(model)
        .iter()
        .find(|s| s.id == ask.id)
        .ok_or(Refusal::NotListed(number))?;
    let bytes = build(sent.receiver, ask, sent.asked_with, counter);
    check(model, &bytes)?;
    Ok(Frame { bytes })
}

/// The three frames that a `BlackShark` V3 needs before the first question.
///
/// # Errors
/// [`Refusal`] for another model.
pub fn wake(model: &Model) -> Result<[Frame; 3], Refusal> {
    if model.family != Family::RazerListening {
        return Err(Refusal::NotOnModel("this model needs no waking"));
    }
    let make = |receiver, id| {
        let bytes = build(receiver, Ask::read(id), &[], 0);
        check(model, &bytes).map(|()| Frame { bytes })
    };
    Ok([
        make(true, WAKE)?,
        make(true, CHARGING)?,
        make(false, CHARGING)?,
    ])
}

#[cfg(test)]
mod tests;
