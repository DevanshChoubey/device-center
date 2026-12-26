//! What the USB receiver of a Razer Barracuda or a `BlackShark` V2 Pro of 2023 may be sent. The receiver passes a question on to
//! the headset only in "remote mode", which is switched on before the questions and off again after them.
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`LISTS`] and [`NEVER_SENT`].
//! The sources are in `docs/headset-id-audit.md`, "Razer with remote mode".

use super::{Frame, Refusal};
use crate::headsets::models::{Family, Model};
use crate::wire::{Basis, Source};

/// The whole report, with its number.
const LENGTH: usize = 64;
/// What every frame of ours starts with, after the head of the report.
const MARK: [u8; 2] = [0x50, 0x41];
/// The kind of report that carries such frames. Others restart the receiver or write its memory.
const CARRIES: u8 = 0x80;
/// The group of the receiver itself, and that of the headset.
const RECEIVER: u8 = 0x0E;
const HEADSET: u8 = 0x08;
/// The number that writes a setting is the one that reads it and this.
const WRITE: u8 = 0x80;
/// Remote mode, and whether the headset is there, in the group of the receiver.
const REMOTE: u8 = 0xE1;
const LINK: u8 = 0xE3;
/// The state of the receiver of a `BlackShark` V2 Pro for `PlayStation`; it has whether a headset is there.
const STATE: u8 = 0xE6;
/// Asks for the family of the equalizer preset, and sets it. Only a part of setting the preset of a `BlackShark` V2 Pro.
pub const FAMILY_ASKED: u8 = 0x1E;
/// See [`FAMILY_ASKED`].
pub const FAMILY: u8 = 0x1D;
/// The ordinary presets, not those for esports.
pub const ORDINARY: u8 = 1;

/// The battery, in percent.
pub const BATTERY: u8 = 0x21;
/// Whether it charges.
pub const CHARGING: u8 = 0x2A;
/// The equalizer preset.
pub const PRESET: u8 = 0x13;
/// Whether sidetone is on.
pub const SIDETONE_ON: u8 = 0x18;
/// The sidetone level.
pub const SIDETONE: u8 = 0x19;
/// Whether calls over Bluetooth are kept out.
pub const CALLS: u8 = 0x27;
/// The power-off timer, in minutes.
pub const SLEEP: u8 = 0x2C;

/// The loudest sidetone of a `BlackShark` V2 Pro.
pub const SIDETONE_MAX: u8 = 10;
/// That of a Barracuda with the receiver 0584.
pub const BARRACUDA_SIDETONE_MAX: u8 = 15;
/// The power-off times of a Barracuda X.
pub const X_MINUTES: &[u8] = &[0, 5, 15, 30, 45, 60];
/// Those of a `BlackShark` V2 Pro and a Barracuda with the receiver 0584.
pub const PRO_MINUTES: &[u8] = &[0, 15, 30, 45, 60];

/// How a receiver packs a frame in a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    /// Report 1, nothing before the frame.
    One,
    /// Report 2, two zeros before it.
    Two,
    /// Report 2, a CRC-16 before it. After each report the receiver says whether it took it.
    Checked,
}

impl Pack {
    /// The number of the report.
    #[must_use]
    pub const fn report(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two | Self::Checked => 2,
        }
    }

    /// Where the frame starts.
    const fn start(self) -> usize {
        match self {
            Self::One => 3,
            Self::Two | Self::Checked => 5,
        }
    }
}

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Switches remote mode.
    Remote(bool),
    /// Whether the receiver has its headset. Needs no remote mode.
    Link,
    /// A value of the headset, by its number.
    Read(u8),
    /// Sets one.
    Write(u8, u8),
}

/// A number of the headset we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The number that reads it.
    pub id: u8,
    /// What it is.
    pub name: &'static str,
    /// What it may be set to; empty where it is only read.
    pub values: &'static [u8],
    /// What it rests on.
    pub basis: Basis,
}

/// What a receiver takes.
#[derive(Debug, Clone, Copy)]
pub struct List {
    /// The product ids of the receivers.
    pub products: &'static [u16],
    /// How it packs frames.
    pub pack: Pack,
    /// The number each frame has there; `None` where it is one of our choice.
    pub number: Option<u8>,
    /// What remote mode rests on; `None` where it is never switched.
    pub remote: Option<Basis>,
    /// The number of the question whether the headset is there, where it is answered without remote mode, and what it rests on.
    pub link: Option<(u8, Basis)>,
    /// The numbers of the headset.
    pub sent: &'static [Sent],
}

macro_rules! at {
    ($id:expr, $name:literal, $url:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: $url,
            date: "2026-12-26",
        }
    };
}
macro_rules! official {
    ($id:expr, $name:literal, $app:literal, $place:literal, $url:expr) => {
        Basis::Official {
            app: $app,
            place: $place,
            read_in: at!($id, $name, $url),
        }
    };
}
/// `leag/razer-barracuda` ba3c537, MIT: its reading of the maker's Android app, tried on a real 0552.
macro_rules! audio {
    ($id:expr, $name:literal, $lines:literal) => {
        official!(
            $id,
            $name,
            "Razer Audio 30.0.0 for Android",
            "the classes named in the reading",
            concat!(
                "https://github.com/leag/razer-barracuda/blob/ba3c5371f784b861c185a615f5296f45dc0cac3a/",
                $lines
            )
        )
    };
}
/// `TarikTopalovic/razer-barracuda-2.4-linux` cc57a8c, MIT: captures of Razer Synapse 4 with a real 053C.
macro_rules! captures {
    ($id:expr, $name:literal) => {
        official!(
            $id,
            $name,
            "Razer Synapse 4",
            "USB captures of it with a Barracuda, receiver 053C",
            "https://github.com/TarikTopalovic/razer-barracuda-2.4-linux/blob/cc57a8c0e02b848c9025433dc745d3bc45120910/FINDINGS.txt#L49-L83"
        )
    };
}
/// `HeyOkay/HaloBattery` ee15d11, GPL-3.0: a capture of Synapse with a real Barracuda Pro.
macro_rules! halo {
    ($id:expr, $name:literal) => {
        official!(
            $id,
            $name,
            "Razer Synapse",
            "a USB capture of it with a Barracuda Pro",
            "https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L314-L318"
        )
    };
}
/// `nanomad/openbarracuda` f98781e: its reading of the logs and scripts of Synapse 4, tried on a real 0584.
macro_rules! mabel {
    ($id:expr, $name:literal) => {
        official!(
            $id,
            $name,
            "Razer Synapse 4",
            "its script class AudioMxicMabelT1_ecr, and its log",
            "https://github.com/nanomad/openbarracuda/blob/f98781ec8426b8619c14772056b5ef601823f7e1/docs/protocol.md?plain=1#L9-L115"
        )
    };
}
/// openrazer pull request 2862 846cc49, GPL-2.0-or-later: captures of Synapse with a real V2 Pro.
macro_rules! razer {
    ($id:expr, $name:literal) => {
        official!(
            $id,
            $name,
            "Razer Synapse",
            "a USB capture of it with a BlackShark V2 Pro of 2023",
            "https://github.com/openrazer/openrazer/blob/846cc499a9ac8b174e251cec4256bda8661dfb0a/driver/razerblackshark_driver.h#L91-L194"
        )
    };
}

/// The same pull request: Synapse's own order for a preset, and so `victor141516/razed` be0cf85, `src/dev.rs` L212-L278.
macro_rules! sequence {
    ($id:expr, $name:literal) => {
        official!(
            $id,
            $name,
            "Razer Synapse",
            "its order of frames for an equalizer preset",
            "https://github.com/openrazer/openrazer/blob/846cc499a9ac8b174e251cec4256bda8661dfb0a/driver/razerblackshark_driver.c#L337-L368"
        )
    };
}

const SWITCH: &[u8] = &[0, 1];
/// Game, music, movie and custom.
const PRO_PRESETS: &[u8] = &[7, 8, 9, 0xFF];
/// Default, game, music, movie and custom.
const X_PRESETS: &[u8] = &[0, 7, 8, 9, 0xFF];
const TO_TEN: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const TO_FIFTEEN: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Every receiver, and what it is sent.
pub static LISTS: &[List] = &[
    List {
        products: &[0x0552],
        pack: Pack::One,
        number: None,
        remote: Some(X_REMOTE),
        link: Some((
            LINK,
            audio!(
                0xE3,
                "is the headset there",
                "docs/PROTOCOL.md?plain=1#L145-L155"
            ),
        )),
        sent: X,
    },
    List {
        products: &[0x0550],
        pack: Pack::Checked,
        number: None,
        remote: Some(X_REMOTE),
        link: Some((
            LINK,
            audio!(
                0xE3,
                "is the headset there",
                "docs/PROTOCOL.md?plain=1#L145-L155"
            ),
        )),
        sent: X,
    },
    List {
        products: &[0x053C],
        pack: Pack::One,
        number: Some(8),
        remote: Some(captures!(0xE1, "remote mode")),
        link: None,
        sent: &[
            read(BATTERY, "battery", captures!(0x21, "battery")),
            read(CHARGING, "charging", captures!(0x2A, "charging")),
        ],
    },
    List {
        products: &[0x0584],
        pack: Pack::Two,
        number: Some(0),
        remote: Some(mabel!(0xE1, "remote mode")),
        link: None,
        sent: &[
            read(BATTERY, "battery", mabel!(0x21, "battery")),
            read(CHARGING, "charging", mabel!(0x2A, "charging")),
            set(
                SIDETONE,
                "sidetone level",
                TO_FIFTEEN,
                mabel!(0x19, "sidetone level"),
            ),
            set(
                SLEEP,
                "power-off timer",
                PRO_MINUTES,
                mabel!(0x2C, "power-off timer"),
            ),
        ],
    },
    List {
        products: &[0x053A],
        pack: Pack::One,
        number: Some(8),
        remote: Some(halo!(0xE1, "remote mode")),
        link: None,
        sent: &[
            read(BATTERY, "battery", halo!(0x21, "battery")),
            read(CHARGING, "charging", halo!(0x2A, "charging")),
        ],
    },
    List {
        products: &[0x0555, 0x0583, 0x0A49],
        pack: Pack::Two,
        number: Some(0),
        remote: Some(official!(
            0xE1,
            "remote mode",
            "Razer Synapse",
            "a USB capture of it with a BlackShark V2 Pro of 2023",
            "https://github.com/openrazer/openrazer/blob/846cc499a9ac8b174e251cec4256bda8661dfb0a/driver/razerblackshark_driver.c#L97-L235"
        )),
        link: None,
        sent: &[
            read(BATTERY, "battery", razer!(0x21, "battery")),
            read(
                CHARGING,
                "charging",
                Basis::Seen(at!(
                    0x2A,
                    "charging",
                    "https://github.com/openrazer/openrazer/blob/846cc499a9ac8b174e251cec4256bda8661dfb0a/driver/razerblackshark_driver.c#L614-L627"
                )),
            ),
            set(
                PRESET,
                "equalizer preset",
                PRO_PRESETS,
                razer!(0x13, "equalizer preset"),
            ),
            read(
                FAMILY_ASKED,
                "family of the preset",
                sequence!(0x1E, "family of the preset"),
            ),
            set(
                FAMILY,
                "family of the preset",
                &[ORDINARY],
                sequence!(0x1D, "family of the preset"),
            ),
            set(
                SIDETONE_ON,
                "sidetone on",
                SWITCH,
                razer!(0x18, "sidetone on"),
            ),
            set(
                SIDETONE,
                "sidetone level",
                TO_TEN,
                razer!(0x19, "sidetone level"),
            ),
            set(
                CALLS,
                "block Bluetooth calls",
                SWITCH,
                razer!(0x27, "block Bluetooth calls"),
            ),
            set(
                SLEEP,
                "power-off timer",
                PRO_MINUTES,
                razer!(0x2C, "power-off timer"),
            ),
        ],
    },
    // It tells its battery by itself, so remote mode is not needed; there it takes one more command, of the group that the
    // maker's updater uses.
    List {
        products: &[0x1014],
        pack: Pack::Checked,
        number: None,
        remote: None,
        link: Some((
            STATE,
            official!(
                0xE6,
                "state of the receiver",
                "Razer's updater and the headset's firmware 1.0.7",
                "the frames named in the reading",
                "https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/razer_blackshark_v2_pro_ps.hpp#L31-L203"
            ),
        )),
        sent: &[],
    },
];

const X_REMOTE: Basis = Basis::Separate([
    at!(
        0xE1,
        "remote mode",
        "https://github.com/leag/razer-barracuda/blob/ba3c5371f784b861c185a615f5296f45dc0cac3a/docs/PROTOCOL.md?plain=1#L24-L30"
    ),
    at!(
        0xE1,
        "remote mode",
        "https://github.com/nightdevx/barracuda-x-battery/blob/0511a0179e2db85839714b5bea5a147079336943/barracuda.py#L86-L118"
    ),
]);
/// A Barracuda X of 2022: read and written on a real 0550 (`nightdevx/barracuda-x-battery` 0511a01, `barracuda.py` L28-L39).
const X: &[Sent] = &[
    read(
        BATTERY,
        "battery",
        audio!(0x21, "battery", "docs/ANDROID_ANALYSIS.md?plain=1#L52-L78"),
    ),
    read(
        CHARGING,
        "charging",
        Basis::Separate([
            at!(
                0x2A,
                "charging",
                "https://github.com/leag/razer-barracuda/blob/ba3c5371f784b861c185a615f5296f45dc0cac3a/docs/ANDROID_ANALYSIS.md?plain=1#L52-L78"
            ),
            at!(
                0x2A,
                "charging",
                "https://github.com/nightdevx/barracuda-x-battery/blob/0511a0179e2db85839714b5bea5a147079336943/barracuda.py#L29"
            ),
        ]),
    ),
    set(
        PRESET,
        "equalizer preset",
        X_PRESETS,
        audio!(
            0x13,
            "equalizer preset",
            "docs/ANDROID_ANALYSIS.md?plain=1#L171-L200"
        ),
    ),
    set(
        CALLS,
        "block Bluetooth calls",
        SWITCH,
        audio!(
            0x27,
            "block Bluetooth calls",
            "docs/ANDROID_ANALYSIS.md?plain=1#L171-L200"
        ),
    ),
    set(
        SLEEP,
        "power-off timer",
        X_MINUTES,
        audio!(
            0x2C,
            "power-off timer",
            "docs/ANDROID_ANALYSIS.md?plain=1#L171-L200"
        ),
    ),
];

const fn read(id: u8, name: &'static str, basis: Basis) -> Sent {
    set(id, name, &[], basis)
}

const fn set(id: u8, name: &'static str, values: &'static [u8], basis: Basis) -> Sent {
    Sent {
        id,
        name,
        values,
        basis,
    }
}

/// What must never be sent: a whole group, or one number of it.
#[derive(Debug, Clone, Copy)]
pub struct NeverSent {
    /// The group.
    pub group: u8,
    /// The number; `None` is all of the group.
    pub number: Option<u8>,
    /// The only receiver this is about; `None` for all.
    pub only: Option<u16>,
    /// Why not.
    pub why: &'static str,
}

const fn never(group: u8, number: Option<u8>, why: &'static str) -> NeverSent {
    NeverSent {
        group,
        number,
        only: None,
        why,
    }
}

/// Numbers we know and must never send. `docs/research/headsets/sources.md`, "Never send", has the place of each. The bare
/// commands, without a frame, are refused because every report of ours carries one.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x06, None, "the group that writes or erases the storage"),
    never(
        0x07,
        None,
        "the group that resets it or deletes its pairing",
    ),
    NeverSent {
        group: RECEIVER,
        number: Some(REMOTE),
        only: Some(0x1014),
        why: "remote mode of this receiver, which needs a command of the group of the updater,",
    },
    never(
        RECEIVER,
        Some(0xE0),
        "whether remote mode is on, which is not needed,",
    ),
    never(RECEIVER, Some(0xF0), "pairing"),
    never(RECEIVER, Some(0xE5), "pairing"),
    never(HEADSET, Some(0x2D), "a list with Bluetooth addresses"),
    never(
        HEADSET,
        Some(0x14),
        "gaming mode, which does not change what is read,",
    ),
    never(HEADSET, Some(0x15), "the bands of the equalizer"),
    never(
        HEADSET,
        Some(0x16),
        "a microphone preset, which cannot be read back,",
    ),
    never(
        HEADSET,
        Some(0x56),
        "the mode of the microphone, which cannot be read back,",
    ),
    never(HEADSET, Some(0x66), "the light, which does nothing,"),
];

/// The list of a model.
#[must_use]
pub fn list(model: &Model) -> Option<&'static List> {
    LISTS.iter().find(|l| {
        model
            .products
            .first()
            .is_some_and(|p| l.products.contains(p))
    })
}

/// Whether `model` is asked for `id`.
#[must_use]
pub fn has(model: &Model, id: u8) -> bool {
    list(model).is_some_and(|l| l.sent.iter().any(|s| s.id == id))
}

/// CRC-16 with polynomial 1021 from 0, over the whole report with zeros in its place
/// (`mehdibouchami/razer-barracuda-x-battery` 5482c03; `nightdevx/barracuda-x-battery` 0511a01, `barracuda.py` L131-L137).
fn crc(report: &[u8]) -> u16 {
    report.iter().fold(0, |crc, byte| {
        (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc: u16, _| {
            if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            }
        })
    })
}

/// Makes the whole report for `ask`.
fn build(pack: Pack, link: u8, ask: Ask, number: u8) -> Option<Vec<u8>> {
    let (group, body) = match ask {
        Ask::Remote(on) => (RECEIVER, vec![2, REMOTE, u8::from(on)]),
        Ask::Link => (RECEIVER, vec![1, link]),
        Ask::Read(id) => (HEADSET, vec![3, id, 0, 0]),
        Ask::Write(id, value) => (HEADSET, vec![4, id | WRITE, 0, 1, value]),
    };
    let count = u8::try_from(body.len().checked_add(4)?).ok()?;
    let mut out = vec![pack.report(), CARRIES, count];
    out.resize(pack.start(), 0);
    out.extend(MARK);
    out.extend([group, number]);
    out.extend(body);
    out.resize(LENGTH, 0);
    if pack == Pack::Checked {
        let [low, high] = crc(&out).to_le_bytes();
        for (place, byte) in out.iter_mut().skip(3).zip([low, high]) {
            *place = byte;
        }
    }
    Some(out)
}

/// Whether the finished bytes are a listed command with a value it takes.
fn check(list: &List, bytes: &[u8]) -> Result<(), Refusal> {
    let unknown = Refusal::NotListed(u32::MAX);
    let pack = list.pack;
    let (head, frame) = bytes.split_at_checked(pack.start()).ok_or(unknown)?;
    let [report, CARRIES, count, check @ ..] = head else {
        return Err(unknown);
    };
    let (frame, tail) = frame.split_at_checked(usize::from(*count)).ok_or(unknown)?;
    let [0x50, 0x41, group, _, body @ ..] = frame else {
        return Err(unknown);
    };
    let sound = match pack {
        Pack::One | Pack::Two => check.iter().all(|b| *b == 0),
        Pack::Checked => {
            let mut plain = bytes.to_vec();
            plain.iter_mut().skip(3).take(2).for_each(|b| *b = 0);
            check == crc(&plain).to_le_bytes()
        }
    };
    if *report != pack.report() || bytes.len() != LENGTH || !sound || tail.iter().any(|b| *b != 0) {
        return Err(unknown);
    }
    let number = body.get(1).copied().unwrap_or(0);
    let id = u32::from(u16::from_be_bytes([*group, number]));
    let never = |n: &&NeverSent| {
        n.only.is_none_or(|p| list.products.contains(&p))
            && n.group == *group
            && n.number
                .is_none_or(|n| n == number || (*group == HEADSET && n == number & !WRITE))
    };
    if let Some(n) = NEVER_SENT.iter().find(never) {
        return Err(Refusal::NeverSent(n.why));
    }
    let sent = |id: u8| list.sent.iter().find(|s| s.id == id);
    let fits = match (*group, body) {
        (RECEIVER, [2, REMOTE, 0 | 1]) => list.remote.is_some(),
        (RECEIVER, [1, id]) => list.link.is_some_and(|(link, _)| link == *id),
        (HEADSET, [3, id, 0, 0]) => *id != FAMILY && sent(*id).is_some(),
        (HEADSET, [4, id, 0, 1, value]) => {
            id & WRITE != 0 && sent(id & !WRITE).is_some_and(|s| s.values.contains(value))
        }
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::NotListed(id))
}

/// Makes the report for `ask`; `number` is one of our choice, where the model takes any.
///
/// # Errors
/// [`Refusal`] for another model, or what is not on the list of this one.
pub fn encode(model: &Model, ask: Ask, number: u8) -> Result<Frame, Refusal> {
    let list = list(model)
        .filter(|_| matches!(model.family, Family::RazerRemote | Family::RazerTells))
        .ok_or(Refusal::NotOnModel("it has no remote mode"))?;
    let link = list.link.map_or(LINK, |(id, _)| id);
    let bytes = build(list.pack, link, ask, list.number.unwrap_or(number))
        .ok_or(Refusal::Value(u32::MAX))?;
    check(list, &bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
