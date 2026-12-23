//! Keyboards that speak VIA, read only.
//!
//! Any USB id can speak it, so such a keyboard is recognised by its report descriptor ([`recognise`]) and then by
//! its answer to one question, the protocol version. Other firmware uses the same collection and may use any
//! number for something else: until that answer is right, nothing else is asked.
//!
//! A message is 32 bytes: the command, its arguments, zeros. The answer is the same message with the values filled
//! in, or with FF as its first byte when the firmware does not know the command. It carries no number of the
//! question, and every program that has the interface open gets it, so an answer to something else is skipped.
//!
//! VIA has no battery reading. Layout and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::guard::{Frame, Proof, Purpose, Sent};
use super::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};
use crate::headsets::descriptor::{Collection, Descriptor};

mod never;
mod read;

pub use never::NEVER_SENT;
pub use read::Read;

/// The length of a message.
const MESSAGE: usize = 32;
/// The collection.
const RAW: Collection = Collection {
    page: 0xFF60,
    usage: 0x61,
};

/// Stands for every keyboard that [`recognise`] accepts. It has no USB ids, interface number or name of its own:
/// those are the ones of the keyboard that was found.
pub static MODEL: Model = Model {
    vendor: 0,
    product: 0,
    maker: "VIA",
    name: "keyboard",
    kind: Kind::Keyboard,
    plug: Plug::Cable,
    family: Family::Via,
    interface: 0,
    usage: (RAW.page, RAW.usage),
    channel: Channel::Interrupt {
        reports: &[(0, MESSAGE)],
        limit: Duration::from_millis(250),
    },
    variant: 0,
    charging: false,
    wait: Duration::ZERO,
};

/// Whether an interface with this descriptor may speak VIA: the one collection and the one output report, and
/// nothing beside them.
#[must_use]
pub fn recognise(descriptor: &Descriptor) -> bool {
    let reports: Vec<_> = descriptor.outputs.iter().map(|o| (o.id, o.len())).collect();
    descriptor.collections == [RAW] && reports == [(0, MESSAGE)] && descriptor.features.is_empty()
}

macro_rules! qmk {
    ($at:literal) => {
        concat!(
            "https://github.com/qmk/qmk_firmware/blob/8994cbebf5784968a835ca128e154bf2ea82a5c5/",
            $at
        )
    };
}
macro_rules! vitaly {
    ($at:literal) => {
        concat!(
            "https://github.com/bskaplou/vitaly/blob/e851da22228fe29515d0849b2208feb8682dab02/",
            $at
        )
    };
}
macro_rules! kbd_signal {
    ($at:literal) => {
        concat!(
            "https://github.com/Sora-bluesky/kbd-signal/blob/09a3e26f50a431a961c7d7e6714c39532960edf1/",
            $at
        )
    };
}

const fn sent(command: u16, name: &'static str, real: &'static str, second: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: real,
                real: true,
            },
            Proof {
                url: second,
                real: false,
            },
        ],
    }
}

/// Every command we send: the command byte, and its first argument where it has one.
///
/// The first proof is a program that shows what a real keyboard answered, the second the firmware or a client that
/// defines the command. Those programs were written from that definition, so the two are weaker than elsewhere:
/// see "VIA" in `docs/input-id-audit.md`.
pub static SENT: &[Sent] = &[
    sent(
        0x0100,
        "protocol version",
        kbd_signal!("README.md#L244-L250"),
        qmk!("quantum/via.c#L301-L305"),
    ),
    sent(
        0x0202,
        "layout options",
        vitaly!("README.md#L428-L440"),
        qmk!("quantum/via.c#L316-L322"),
    ),
    sent(
        0x1100,
        "layer count",
        vitaly!("README.md#L91-L99"),
        qmk!("quantum/via.c#L451-L454"),
    ),
    sent(
        0x0803,
        "a value of the RGB matrix (version 11 and up)",
        kbd_signal!("kbd_signal/via.py#L96-L125"),
        qmk!("quantum/via.c#L690-L713"),
    ),
    light_before_11(0x0880, "brightness of the light (up to version 10)"),
    light_before_11(0x0881, "effect of the light (up to version 10)"),
    light_before_11(0x0882, "speed of the light (up to version 10)"),
    light_before_11(0x0883, "colour of the light (up to version 10)"),
];

const fn light_before_11(command: u16, name: &'static str) -> Sent {
    sent(
        command,
        name,
        kbd_signal!("README.md#L244-L250"),
        "https://github.com/vial-kb/vial-gui/blob/aef8222a2d0429a183b2ed692d5f9efcfd383f08/src/main/python/protocol/constants.py#L22-L25",
    )
}

/// A value of the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LightValue {
    Brightness,
    Effect,
    Speed,
    /// Hue and saturation.
    Colour,
}

impl LightValue {
    const ALL: [Self; 4] = [Self::Brightness, Self::Effect, Self::Speed, Self::Colour];

    /// Its place in [`Self::ALL`].
    fn place(self) -> u8 {
        match self {
            Self::Brightness => 0,
            Self::Effect => 1,
            Self::Speed => 2,
            Self::Colour => 3,
        }
    }
}

/// How the light is asked for, which changed with version 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LightForm {
    /// Up to version 10: whichever light the firmware has.
    One,
    /// From version 11: channel 3, the RGB matrix.
    Matrix,
}

/// A question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Version,
    Layers,
    LayoutOptions,
    Light(LightForm, LightValue),
}

impl Ask {
    /// The bytes that name it. The answer starts with the same ones.
    fn head(self) -> Vec<u8> {
        match self {
            Self::Version => vec![0x01],
            Self::Layers => vec![0x11],
            Self::LayoutOptions => vec![0x02, 0x02],
            Self::Light(LightForm::One, value) => vec![0x08, 0x80 | value.place()],
            Self::Light(LightForm::Matrix, value) => {
                vec![0x08, 0x03, value.place().saturating_add(1)]
            }
        }
    }

    /// The report: its number, which is 0, and the message.
    fn report(self) -> Vec<u8> {
        let mut report = vec![0];
        report.extend(self.head());
        report.resize(MESSAGE.saturating_add(1), 0);
        report
    }

    fn all() -> impl Iterator<Item = Self> {
        let light = |form| LightValue::ALL.map(|value| Self::Light(form, value));
        [Self::Version, Self::Layers, Self::LayoutOptions]
            .into_iter()
            .chain(light(LightForm::One))
            .chain(light(LightForm::Matrix))
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let ask = Ask::all().find(|ask| ask.report() == bytes)?;
    let head = ask.head();
    let byte = |at: usize| head.get(at).copied().unwrap_or(0);
    Some(u16::from_be_bytes([byte(0), byte(1)]))
}

/// What came of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// The bytes after those that name the question.
    Values(Vec<u8>),
    /// The firmware does not know it.
    Refused,
    /// No answer to it came.
    Silent,
}

/// Reads an answer; `None` when it is one to something else.
fn outcome(ask: Ask, report: &[u8]) -> Option<Outcome> {
    let [0, message @ ..] = report else {
        return None;
    };
    if message.len() != MESSAGE {
        return None;
    }
    let head = ask.head();
    if let Some(values) = message.strip_prefix(head.as_slice()) {
        return Some(Outcome::Values(values.to_vec()));
    }
    let mut refused = ask.report();
    if let Some(command) = refused.get_mut(1) {
        *command = 0xFF;
    }
    (report == refused).then_some(Outcome::Refused)
}

/// How often a question is sent.
const SENDS: u8 = 2;
/// How many reports are read for each time.
const READS: u8 = 4;

/// A question on its way.
#[derive(Debug, Clone)]
struct Question {
    ask: Ask,
    sends: u8,
    reads: u8,
}

impl Question {
    fn new(ask: Ask) -> Self {
        Self {
            ask,
            sends: SENDS,
            reads: 0,
        }
    }

    /// What to do next; `None` when nothing more is tried.
    fn next(&mut self) -> Option<Exchange> {
        let frame = if self.reads == 0 {
            self.sends = self.sends.checked_sub(1)?;
            self.reads = READS;
            Some(Frame::new(Family::Via, self.ask.report()).ok()?)
        } else {
            None
        };
        self.reads = self.reads.saturating_sub(1);
        Some(Exchange {
            frame,
            wait: Duration::ZERO,
            read: true,
        })
    }

    /// Takes a report; the outcome, when it is the answer.
    fn answer(&mut self, report: &[u8]) -> Option<Outcome> {
        if report.is_empty() {
            // Nothing came in time, so nothing more is on its way.
            self.reads = 0;
        }
        outcome(self.ask, report)
    }
}

/// The versions whose commands are known. 9, 12 and 13 were seen on real keyboards.
const VERSIONS: std::ops::RangeInclusive<u8> = 9..=13;

/// The version, when the answer is right: a known one, and nothing after it.
fn version(outcome: &Outcome) -> Option<u8> {
    match outcome {
        Outcome::Values(values) => match values.as_slice() {
            [0, version, rest @ ..]
                if VERSIONS.contains(version) && rest.iter().all(|b| *b == 0) =>
            {
                Some(*version)
            }
            _ => None,
        },
        Outcome::Refused | Outcome::Silent => None,
    }
}

/// Asks whether the keyboard speaks VIA. There is no battery to ask for.
#[derive(Debug)]
pub struct Battery {
    question: Option<Question>,
    version: Option<u8>,
}

impl Battery {
    /// Starts asking.
    #[must_use]
    pub fn new() -> Self {
        Self {
            question: Some(Question::new(Ask::Version)),
            version: None,
        }
    }
}

impl Default for Battery {
    fn default() -> Self {
        Self::new()
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.question.as_mut()?.next()
    }

    fn answer(&mut self, report: &[u8]) {
        if let Some(outcome) = self.question.as_mut().and_then(|q| q.answer(report)) {
            self.version = version(&outcome);
            self.question = None;
        }
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: Kind::Keyboard,
            name: None,
            presence: match self.version {
                Some(_) => Presence::On,
                None => Presence::NoAnswer,
            },
            percent: None,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
