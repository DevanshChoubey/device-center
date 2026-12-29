//! What the USB receiver of a Sony INZONE headset may be sent: a list of its own, beside [`super::SENT`], because its
//! frames are of another kind (Sony's packets in HID report 2).
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`SENT`] and [`NEVER_SENT`].
//! The sources are in `docs/headset-id-audit.md`, "Sony INZONE".

use super::{Frame, Refusal};
use crate::headsets::models::{Family, Model};
use crate::wire::{Basis, Source};

/// The report the packets go out in, and come back in.
pub const REPORT: u8 = 0x02;
/// From the computer to the headset, and to the receiver itself.
const HEADSET: u8 = 0x41;
const RECEIVER: u8 = 0x21;
/// The kinds of question.
const READ: u8 = 0x01;
const WRITE: u8 = 0x02;

/// The numbers of what is asked for.
pub(crate) const LINK: u8 = 0x01;
pub(crate) const BATTERY: u8 = 0x04;
pub(crate) const BALANCE: u8 = 0x22;
pub(crate) const SIDETONE: u8 = 0x23;
pub(crate) const NOISE: u8 = 0x41;
pub(crate) const START_NOISE: u8 = 0x43;
pub(crate) const START_BLUETOOTH: u8 = 0x63;
pub(crate) const SLEEP: u8 = 0x81;
pub(crate) const LANGUAGE: u8 = 0x83;
pub(crate) const PROMPTS: u8 = 0x84;

/// The loudest sidetone.
pub const SIDETONE_MAX: u8 = 10;
/// The power-off times of an H9 II, in minutes; 0 is never.
pub const MINUTES: &[u8] = &[0, 5, 10, 15, 30, 60, 180];
/// Those of the Buds.
pub const BUDS_MINUTES: &[u8] = &[0, 15];

/// The four bytes of noise control. The third is kept as the headset has it: always `FF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    /// 0 off, 1 noise cancelling, 2 ambient sound.
    pub mode: u8,
    /// How much ambient sound, 1 to 20.
    pub level: u8,
    /// Whether voices come through more.
    pub voices: bool,
}

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Whether the receiver has a headset. The only question to the receiver.
    Link,
    /// The battery, or the three of the Buds.
    Battery,
    /// The balance of game and chat.
    Balance,
    /// The sidetone level.
    Sidetone,
    /// Noise control, all of it.
    Noise,
    /// Noise control when it is switched on.
    StartNoise,
    /// Bluetooth when it is switched on.
    StartBluetooth,
    /// The power-off timer.
    Sleep,
    /// Voice prompts.
    Prompts,
    /// The language of the spoken messages.
    Language,
    /// Sets the balance, 0 (all game) to 100 (all chat).
    SetBalance(u8),
    /// Sets the sidetone level, 0 to [`SIDETONE_MAX`].
    SetSidetone(u8),
    /// Sets noise control: read it first and change one thing.
    SetNoise(Noise),
    /// Sets noise control when switched on: 0 off, 1 noise cancelling, 2 ambient, 3 as it was.
    SetStartNoise(u8),
    /// Sets Bluetooth when switched on: 0 off, 1 on, 2 as it was.
    SetStartBluetooth(u8),
    /// Sets the power-off timer, in minutes; 0 is never.
    SetSleep(u8),
    /// Switches the voice prompts.
    SetPrompts(bool),
    /// Sets their language: 0 English, 1 Japanese, 2 Chinese.
    SetLanguage(u8),
}

impl Ask {
    /// The number it is about, and whether it is a change.
    #[must_use]
    pub const fn id(self) -> (u8, bool) {
        match self {
            Self::Link => (LINK, false),
            Self::Battery => (BATTERY, false),
            Self::Balance => (BALANCE, false),
            Self::Sidetone => (SIDETONE, false),
            Self::Noise => (NOISE, false),
            Self::StartNoise => (START_NOISE, false),
            Self::StartBluetooth => (START_BLUETOOTH, false),
            Self::Sleep => (SLEEP, false),
            Self::Prompts => (PROMPTS, false),
            Self::Language => (LANGUAGE, false),
            Self::SetBalance(_) => (BALANCE, true),
            Self::SetSidetone(_) => (SIDETONE, true),
            Self::SetNoise(_) => (NOISE, true),
            Self::SetStartNoise(_) => (START_NOISE, true),
            Self::SetStartBluetooth(_) => (START_BLUETOOTH, true),
            Self::SetSleep(_) => (SLEEP, true),
            Self::SetPrompts(_) => (PROMPTS, true),
            Self::SetLanguage(_) => (LANGUAGE, true),
        }
    }
}

/// What may follow a number when it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// It is only read.
    Never,
    /// One byte up to this, in steps, then `FF` when the flag is set.
    UpTo(u8, u8, bool),
    /// The four bytes of noise control.
    Noise,
    /// The minutes, twice on an H9 II and once on the Buds.
    Sleep,
}

/// A number we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The number.
    pub id: u8,
    /// Who is asked: the headset or the receiver.
    pub address: u8,
    /// What it is.
    pub name: &'static str,
    /// What may be written to it.
    pub values: Values,
    /// Whether the Buds have it, too. Every model here has what is only read for its battery.
    pub buds: bool,
    /// What it rests on.
    pub basis: Basis,
}

/// `penguinwokrs/openinzone` 4dccfde, GPL-3.0: a published reading of Sony's INZONE Hub (`INZONEHub.dll`) by class, facts only.
/// The first H9 and the Buds were real ones; `slauzinho/inzone-settings` 3806a2a did each change on a real H9 II and
/// read it back (`PROTOCOL.md` L164-L175).
const fn hub(name: &'static str, id: u8, url: &'static str) -> Basis {
    Basis::Official {
        app: "Sony INZONE Hub",
        place: "INZONEHub.dll, the classes and enums named in the reading, L603-L615",
        read_in: Source::Command {
            name,
            id: id as u16,
            url,
            date: "2026-12-26",
        },
    }
}

macro_rules! openinzone {
    ($line:literal) => {
        concat!(
            "https://github.com/penguinwokrs/openinzone/blob/4dccfdef99755c51b9f7cce109565da622625169/docs/PROTOCOL.md?plain=1#",
            $line
        )
    };
}

const fn sent(id: u8, name: &'static str, values: Values, buds: bool, url: &'static str) -> Sent {
    Sent {
        id,
        address: HEADSET,
        name,
        values,
        buds,
        basis: hub(name, id, url),
    }
}

/// Every number we send.
pub static SENT: &[Sent] = &[
    Sent {
        address: RECEIVER,
        ..sent(
            LINK,
            "is a headset linked",
            Values::Never,
            true,
            openinzone!("L100-L170"),
        )
    },
    sent(
        BATTERY,
        "battery",
        Values::Never,
        true,
        openinzone!("L430-L486"),
    ),
    sent(
        BALANCE,
        "balance of game and chat",
        Values::UpTo(100, 10, false),
        true,
        openinzone!("L314-L430"),
    ),
    sent(
        SIDETONE,
        "sidetone",
        Values::UpTo(SIDETONE_MAX, 1, true),
        true,
        openinzone!("L314-L430"),
    ),
    sent(
        NOISE,
        "noise control",
        Values::Noise,
        true,
        openinzone!("L314-L430"),
    ),
    sent(
        START_NOISE,
        "noise control when switched on",
        Values::UpTo(3, 1, false),
        false,
        openinzone!("L603-L615"),
    ),
    sent(
        START_BLUETOOTH,
        "Bluetooth when switched on",
        Values::UpTo(2, 1, false),
        false,
        openinzone!("L603-L615"),
    ),
    sent(
        SLEEP,
        "power-off timer",
        Values::Sleep,
        true,
        openinzone!("L314-L430"),
    ),
    sent(
        PROMPTS,
        "voice prompts",
        Values::UpTo(1, 1, false),
        true,
        openinzone!("L314-L430"),
    ),
    sent(
        LANGUAGE,
        "language of the voice prompts",
        Values::UpTo(2, 1, false),
        true,
        openinzone!("L374-L386"),
    ),
];

/// A number that must never be sent.
#[derive(Debug, Clone, Copy)]
pub struct NeverSent {
    /// The number.
    pub id: u8,
    /// Why not.
    pub why: &'static str,
}

const fn never(id: u8, why: &'static str) -> NeverSent {
    NeverSent { id, why }
}

/// Numbers we know and must never send, also not to read.
pub static NEVER_SENT: &[NeverSent] = &[
    // `patyhank/linzone-hub` d12fe23, `docs/INZONE_Hub_Technical_Reference.md` L750.
    never(0xA0, "firmware update"),
    // `slauzinho/inzone-settings` 3806a2a, `PROTOCOL.md` L215-L221.
    never(0x02, "it gives out serial numbers"),
    // The same, L121.
    never(0x05, "what it does is not known"),
    // `penguinwokrs/openinzone` 4dccfde, `docs/PROTOCOL.md` L314-L430.
    never(0x8B, "what its bytes mean is not known"),
    never(0x21, "the volume of the headset"),
];

/// Makes the packet for `ask`, with the transaction number `tid`.
fn build(model: &Model, ask: Ask, tid: u16) -> Option<Vec<u8>> {
    let (id, change) = ask.id();
    let address = if ask == Ask::Link { RECEIVER } else { HEADSET };
    let values: Vec<u8> = match ask {
        Ask::SetBalance(v)
        | Ask::SetStartNoise(v)
        | Ask::SetStartBluetooth(v)
        | Ask::SetLanguage(v) => vec![v],
        Ask::SetPrompts(on) => vec![u8::from(on)],
        Ask::SetSidetone(v) => vec![v, 0xFF],
        Ask::SetNoise(Noise {
            mode,
            level,
            voices,
        }) => vec![mode, level, 0xFF, u8::from(voices)],
        // `slauzinho/inzone-settings` 3806a2a and TomoriLab/inzone-linux 0ab38fa send the time twice to an H9 II.
        Ask::SetSleep(m) if model.family == Family::Inzone => vec![m, m],
        Ask::SetSleep(m) => vec![m],
        Ask::Link
        | Ask::Battery
        | Ask::Balance
        | Ask::Sidetone
        | Ask::Noise
        | Ask::StartNoise
        | Ask::StartBluetooth
        | Ask::Sleep
        | Ask::Language
        | Ask::Prompts => vec![],
    };
    let [low, high] = tid.to_le_bytes();
    let mut packet = vec![
        0x96,
        0xC3,
        address,
        id,
        if change { WRITE } else { READ },
        low,
        high,
    ];
    packet.extend(values);
    packet.push(sum(&packet));
    let length = u8::try_from(packet.len()).ok()?;
    let mut out = vec![REPORT, length.checked_add(4)?, 0x01, 0x00, 0xFC, length];
    out.extend(packet);
    Some(out)
}

/// The low byte of the plain sum.
pub(crate) fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

/// Whether the finished bytes are a listed question with a listed value.
fn check(model: &Model, bytes: &[u8]) -> Result<(), Refusal> {
    let [REPORT, whole, 0x01, 0x00, 0xFC, length, packet @ ..] = bytes else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let [0x96, 0xC3, address, id, kind, _, _, values @ .., end] = packet else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let number = u32::from(*id);
    if usize::from(*length) != packet.len()
        || usize::from(*whole) != packet.len().saturating_add(4)
        || packet
            .split_last()
            .is_none_or(|(_, summed)| sum(summed) != *end)
    {
        return Err(Refusal::NotListed(number));
    }
    if let Some(n) = NEVER_SENT.iter().find(|n| n.id == *id) {
        return Err(Refusal::NeverSent(n.why));
    }
    let buds = model.family == Family::InzoneBuds;
    let sent = SENT
        .iter()
        .find(|s| s.id == *id && s.address == *address && (s.buds || !buds))
        .ok_or(Refusal::NotListed(number))?;
    if *kind == READ {
        return values
            .is_empty()
            .then_some(())
            .ok_or(Refusal::Value(number));
    }
    if *kind != WRITE {
        return Err(Refusal::NotListed(number));
    }
    let fits = match (sent.values, values) {
        (Values::UpTo(most, step, false), [v]) | (Values::UpTo(most, step, true), [v, 0xFF]) => {
            *v <= most && v.checked_rem(step) == Some(0)
        }
        (Values::Noise, [mode, level, 0xFF, voices]) => {
            *mode <= 2 && (1..=20).contains(level) && *voices <= 1
        }
        (Values::Sleep, [m]) => buds && BUDS_MINUTES.contains(m),
        (Values::Sleep, [m, again]) => !buds && m == again && MINUTES.contains(m),
        (Values::Never | Values::UpTo(..) | Values::Noise | Values::Sleep, _) => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(number))
}

/// Makes the report for `ask` to the receiver of an INZONE headset.
///
/// # Errors
/// [`Refusal`] for another model, a setting the model does not have, or a value that is not on the list.
pub fn encode(model: &Model, ask: Ask, tid: u16) -> Result<Frame, Refusal> {
    if !matches!(model.family, Family::Inzone | Family::InzoneBuds) {
        return Err(Refusal::NotOnModel("it is not a Sony INZONE headset"));
    }
    // An H5 is only asked for its battery: the ranges of its settings are guesses in the one source that has them.
    if !matches!(ask, Ask::Link | Ask::Battery) && !model.sidetone.is_change() {
        return Err(Refusal::NotOnModel(
            "only the battery of this model is read",
        ));
    }
    let bytes = build(model, ask, tid).ok_or(Refusal::Value(u32::MAX))?;
    check(model, &bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
