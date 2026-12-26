//! What the base of an Astro A50 may be sent. Generations 3 and 4 share a frame, but not every command; generation 5 has
//! another one.
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`LISTS`] and [`NEVER_SENT`].
//! The sources are in `docs/headset-id-audit.md`, "Astro".

use super::{Frame, Refusal};
use crate::headsets::models::{Family, Model};
use crate::wire::{Basis, Source};

/// The report of questions and answers.
pub const REPORT: u8 = 0x02;
/// The whole report, with its number.
const LENGTH: usize = 64;
/// The loudest level. The base takes larger numbers (`Sapd/HeadsetControl` 580e62d, `logitech_astro_a50_gen4.hpp` L68).
pub const LEVEL_MAX: u8 = 100;
/// The presets are numbered from 1.
pub const PRESETS: u8 = 3;
/// The noise gate has these many settings, from 0.
pub const GATES: u8 = 4;

const LINKED: u8 = 0x54;
const BATTERY: u8 = 0x7C;
/// On a generation 3 the preset, the balance and the battery in one.
const BALANCE: u8 = 0x72;
const SLIDER: u8 = 0x68;
const SET_SLIDER: u8 = 0x62;
const GATE: u8 = 0x6A;
const SET_GATE: u8 = 0x64;
const PRESET: u8 = 0x6C;
const SET_PRESET: u8 = 0x67;
/// The two of a generation 5.
const FIVE_BATTERY: u8 = 0x06;
const FIVE_BALANCE: u8 = 0x0A;
/// What follows the report number on a generation 5, and the number we give each question.
const FIVE: u8 = 0x0C;

/// A level the base keeps by a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    /// The microphone on the stream port.
    StreamMicrophone = 0,
    /// The chat on the stream port.
    StreamChat = 1,
    /// The game on the stream port.
    StreamGame = 2,
    /// What the aux input has, on the stream port.
    StreamAux = 3,
    /// The microphone.
    Microphone = 4,
    /// Hearing your own voice.
    Sidetone = 5,
}

impl Slider {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> u8 {
        self as u8
    }
}

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Whether the headset is on.
    Linked,
    /// The battery.
    Battery,
    /// The balance of game and chat; on a generation 3 with the battery.
    Balance,
    /// A level.
    Slider(Slider),
    /// The noise gate.
    Gate,
    /// The equalizer preset.
    Preset,
    /// Sets a level, 0 to [`LEVEL_MAX`].
    SetSlider(Slider, u8),
    /// Sets the noise gate.
    SetGate(u8),
    /// Sets the equalizer preset.
    SetPreset(u8),
}

impl Ask {
    /// The number on the wire, and what follows it.
    const fn on_the_wire(self, family: Family) -> (u8, [u8; 2], u8) {
        match (self, family) {
            (Self::Battery, Family::AstroFive) => (FIVE_BATTERY, [0, 0], 0),
            (Self::Balance, Family::AstroFive) => (FIVE_BALANCE, [0, 0], 0),
            (Self::Balance, Family::AstroThree) => (BALANCE, [1, 0], 1),
            (Self::Linked, _) => (LINKED, [0, 0], 0),
            (Self::Battery, _) => (BATTERY, [0, 0], 0),
            (Self::Balance, _) => (BALANCE, [0, 0], 0),
            (Self::Slider(s), _) => (SLIDER, [s.number(), 0], 1),
            (Self::Gate, _) => (GATE, [0, 0], 0),
            (Self::Preset, _) => (PRESET, [0, 0], 0),
            (Self::SetSlider(s, v), _) => (SET_SLIDER, [s.number(), v], 2),
            (Self::SetGate(v), _) => (SET_GATE, [v, 0], 1),
            (Self::SetPreset(v), _) => (SET_PRESET, [v, 0], 1),
        }
    }

    /// Whether it changes something.
    #[must_use]
    pub const fn changes(self) -> bool {
        matches!(
            self,
            Self::SetSlider(..) | Self::SetGate(_) | Self::SetPreset(_)
        )
    }
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// Its number.
    pub id: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! at {
    ($name:literal, $id:literal, $url:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: $url,
            date: "2026-12-26",
        }
    };
}
/// `tdryer/eh-fifty` 57066cc, MIT: a real generation 4.
macro_rules! fifty {
    ($name:literal, $id:literal, $lines:literal) => {
        at!($name, $id, concat!("https://github.com/tdryer/eh-fifty/blob/57066cc9f6ae2d2d7277a65d5f946d8044c4bf58/eh_fifty.py#", $lines))
    };
}
/// `Sapd/HeadsetControl` 580e62d, GPL-3.0: another real generation 4.
macro_rules! control {
    ($name:literal, $id:literal, $lines:literal) => {
        at!($name, $id, concat!("https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/logitech_astro_a50_gen4.hpp#", $lines))
    };
}
/// `BenStein1/OpenAstroCC` 0d5857f, GPL-3.0-only: its reading of the maker's program, tried on a real generation 3.
macro_rules! centre {
    ($name:literal, $id:literal, $lines:literal) => {
        at!($name, $id, concat!("https://github.com/BenStein1/OpenAstroCC/blob/0d5857f26f4bcb9c92d42b20e21002a018d3579a/docs/A50-PROTOCOL.md?plain=1#", $lines))
    };
}
macro_rules! two {
    ($id:literal, $name:literal, $one:expr, $other:expr) => {
        Sent {
            id: $id,
            name: $name,
            basis: Basis::Separate([$one, $other]),
        }
    };
}
macro_rules! official {
    ($id:literal, $name:literal, $app:literal, $place:literal, $read_in:expr) => {
        Sent {
            id: $id,
            name: $name,
            basis: Basis::Official {
                app: $app,
                place: $place,
                read_in: $read_in,
            },
        }
    };
}
macro_rules! hub {
    ($id:literal, $name:literal, $lines:literal) => {
        official!($id, $name, "Logitech G HUB", "USB captures of it with an A50 of generation 5",
            at!($name, $id, concat!("https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/logitech_astro_a50.hpp#", $lines)))
    };
}

/// A generation 4.
const FOUR: &[Sent] = &[
    two!(
        0x54,
        "is the headset on",
        fifty!("is the headset on", 0x54, "L271-L278"),
        control!("is the headset on", 0x54, "L270-L291")
    ),
    two!(
        0x7C,
        "battery",
        fifty!("battery", 0x7C, "L318-L325"),
        control!("battery", 0x7C, "L270-L291")
    ),
    // Only read.
    Sent {
        id: 0x72,
        name: "balance",
        basis: Basis::Seen(fifty!("balance", 0x72, "L294-L408")),
    },
    // The levels and their numbers: the second source reads the maker's program for a generation 3.
    two!(
        0x68,
        "level",
        fifty!("level", 0x68, "L294-L408"),
        centre!("level", 0x68, "L148-L153")
    ),
    two!(
        0x62,
        "level",
        fifty!("level", 0x62, "L423-L505"),
        centre!("level", 0x62, "L148-L153")
    ),
    two!(
        0x6A,
        "noise gate",
        fifty!("noise gate", 0x6A, "L294-L408"),
        control!("noise gate", 0x6A, "L385-L450")
    ),
    two!(
        0x64,
        "noise gate",
        fifty!("noise gate", 0x64, "L423-L505"),
        control!("noise gate", 0x64, "L385-L450")
    ),
    two!(
        0x6C,
        "equalizer preset",
        fifty!("equalizer preset", 0x6C, "L294-L408"),
        control!("equalizer preset", 0x6C, "L410-L422")
    ),
    two!(
        0x67,
        "equalizer preset",
        fifty!("equalizer preset", 0x67, "L423-L505"),
        control!("equalizer preset", 0x67, "L385-L450")
    ),
];
/// A generation 3.
const THREE: &[Sent] = &[
    official!(
        0x72,
        "preset, balance and battery",
        "Astro Command Center 1.0.226",
        "its commands, with their addresses",
        centre!("preset, balance and battery", 0x72, "L103-L109")
    ),
    official!(
        0x68,
        "level",
        "Astro Command Center 1.0.226",
        "its commands, with their addresses",
        centre!("level", 0x68, "L148-L153")
    ),
    official!(
        0x62,
        "level",
        "Astro Command Center 1.0.226",
        "its commands, with their addresses",
        centre!("level", 0x62, "L148-L153")
    ),
];
/// A generation 5 and an A50 X.
const FIFTH: &[Sent] = &[
    hub!(0x06, "battery", "L125-L165"),
    hub!(0x0A, "balance", "L155-L165"),
];

/// Every command we send, for each kind of base.
pub static LISTS: &[(Family, &[Sent])] = &[
    (Family::AstroFour, FOUR),
    (Family::AstroThree, THREE),
    (Family::AstroFive, FIFTH),
];

/// A command that must never be sent.
#[derive(Debug, Clone, Copy)]
pub struct NeverSent {
    /// The kinds of base that have it.
    pub families: &'static [Family],
    /// Its number.
    pub number: u8,
    /// Why not.
    pub why: &'static str,
}

const BOTH: &[Family] = &[Family::AstroThree, Family::AstroFour];

/// Commands we know and must never send. `docs/research/headsets/sources.md`, "Never send", has the place of each.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        families: BOTH,
        number: 0x61,
        why: "saving, because it saves everything, also what other programs changed,",
    },
    NeverSent {
        families: BOTH,
        number: 0x63,
        why: "setting the bands of the equalizer, whose short form belongs to another model,",
    },
    NeverSent {
        families: &[Family::AstroThree],
        number: 0x64,
        why: "the noise gate of a generation 3, which wants another packet,",
    },
    NeverSent {
        families: &[Family::AstroFour],
        number: 0x74,
        why: "the power-off timer, whose meaning the sources do not agree on,",
    },
    NeverSent {
        families: &[Family::AstroFour],
        number: 0x75,
        why: "the light of the base, which the sources do not agree on,",
    },
    NeverSent {
        families: BOTH,
        number: 0xDA,
        why: "a command that nobody has explained",
    },
];

/// Makes the whole report for `ask`.
fn build(family: Family, ask: Ask, counter: u8) -> Vec<u8> {
    let (id, values, count) = ask.on_the_wire(family);
    let mut out = if family == Family::AstroFive {
        vec![REPORT, FIVE, 3, 0, id, FIVE]
    } else {
        let mut out = vec![REPORT, id, count | (counter << 6)];
        out.extend(values.into_iter().take(usize::from(count)));
        out
    };
    out.resize(LENGTH, 0);
    out
}

/// Whether the finished bytes are a listed command with a value it takes.
fn check(family: Family, bytes: &[u8]) -> Result<(), Refusal> {
    let (number, values, tail) = match (family, bytes) {
        (Family::AstroFive, [REPORT, FIVE, 3, 0, number, FIVE, tail @ ..]) => {
            (*number, &[][..], tail)
        }
        (Family::AstroThree | Family::AstroFour, [REPORT, number, count, rest @ ..]) => {
            let (values, tail) = rest
                .split_at_checked(usize::from(count & 0x3F))
                .ok_or(Refusal::NotListed(u32::from(*number)))?;
            (*number, values, tail)
        }
        _ => return Err(Refusal::NotListed(u32::MAX)),
    };
    let id = u32::from(number);
    if let Some(n) = NEVER_SENT
        .iter()
        .find(|n| n.number == number && n.families.contains(&family))
    {
        return Err(Refusal::NeverSent(n.why));
    }
    let listed = LISTS
        .iter()
        .any(|(f, list)| *f == family && list.iter().any(|s| s.id == number));
    if !listed || bytes.len() != LENGTH || tail.iter().any(|b| *b != 0) {
        return Err(Refusal::NotListed(id));
    }
    let sidetone = Slider::Sidetone.number();
    let fits = match (number, values) {
        (BALANCE, [1]) => family == Family::AstroThree,
        (BALANCE, []) => family == Family::AstroFour,
        (LINKED | BATTERY | GATE | PRESET | FIVE_BATTERY | FIVE_BALANCE, []) => true,
        (SLIDER, [slider]) => *slider <= sidetone,
        (SET_SLIDER, [slider, level]) => *slider <= sidetone && *level <= LEVEL_MAX,
        (SET_GATE, [gate]) => *gate < GATES,
        (SET_PRESET, [preset]) => (1..=PRESETS).contains(preset),
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the report for `ask`. The base repeats the two bits of `counter` in its answer, but not a generation 5.
///
/// # Errors
/// [`Refusal`] for another model, or what is not on the list of this one.
pub fn encode(model: &Model, ask: Ask, counter: u8) -> Result<Frame, Refusal> {
    let family = model.family;
    if !LISTS.iter().any(|(f, _)| *f == family) {
        return Err(Refusal::NotOnModel("it is not an Astro A50"));
    }
    let bytes = build(family, ask, counter);
    check(family, &bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
