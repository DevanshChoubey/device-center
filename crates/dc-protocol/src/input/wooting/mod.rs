//! Wooting ARM keyboards: actuation, rapid trigger, pairs, toggle and the wired 60HE+ four-step actions.
//!
//! A question is a feature report of eight bytes, `01 D1 DA command`, then the profile and three zeros. The answer is an input report, `D1 DA command 88`,
//! a length and a message. A change is an output report, `D1 DA kind flags`, a length and a message; it has no answer. The flags say where it goes:
//! `profile << 1 | 1` stores it in that profile, 0 is only for now. Profiles can be read back only as they are stored, so changes go there, and then the
//! keyboard is told to take its profile from its memory again.
//!
//! Sources: `values.rs`. Both projects have captures of a real 60HE+; the second changed depths and rapid trigger of single keys on it and read them back.
//!
//! **What is typed is never read.** While Wootility is open it asks for the live depth of every key all the time, and on most systems each program that has
//! the interface open gets the answers. So the interface is open only for one conversation that somebody asked for, and the first such report ends it: only
//! the three bytes that say what it is are looked at ([`is_live`]), and nothing is sent after it. Those commands are never sent from here.

use std::time::Duration;

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{
    ANY_INTERFACE, Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence,
};

mod change;
pub(in crate::input) mod colours;
mod deep;
mod dialog;
mod list;
mod proto;
mod values;

pub(in crate::input) use change::{Change, add_to};
pub(in crate::input) use dialog::Keys;
pub use list::{WootingJobs, wooting_jobs};
use values::Values;
pub(in crate::input) use values::{changed_jobs, decode, depths_of, is_whole};

/// Wooting's USB vendor id.
const VENDOR: u16 = 0x31E3;
/// The output and input reports: number, and length without it.
const REPORTS: &[(u8, usize)] = &[(1, 32), (2, 62), (3, 254), (4, 510), (5, 1022), (6, 2046)];
/// The length of a question, with its number.
const QUESTION: usize = 8;
/// An answer that says that the command was done.
const DONE: u8 = 0x88;
/// The most profiles.
const SLOTS: u8 = 4;
/// How long the keyboard gets to store a change before it is asked anything.
const STORES: Duration = Duration::from_millis(200);
/// How many reports are read for one question, and how often it is sent.
const READS: u8 = 4;
const SENDS: u8 = 2;

const fn model(product: u16, name: &'static str) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Wooting",
        name,
        kind: Kind::Keyboard,
        plug: Plug::Cable,
        family: Family::Wooting,
        interface: ANY_INTERFACE,
        usage: (0xFF55, 0x01),
        channel: Channel::Commands {
            feature: QUESTION,
            reports: REPORTS,
            limit: Duration::from_millis(250),
        },
        variant: 0,
        charging: false,
        wait: Duration::ZERO,
    }
}

/// The models with this firmware. Each has three product ids; which one depends on whether it is a game controller, too.
#[rustfmt::skip]
pub static MODELS: &[Model] = &[
    model(0x1230, "Two HE (ARM)"), model(0x1231, "Two HE (ARM)"), model(0x1232, "Two HE (ARM)"),
    model(0x1310, "60HE (ARM)"), model(0x1311, "60HE (ARM)"), model(0x1312, "60HE (ARM)"),
    model(0x1320, "60HE+"), model(0x1321, "60HE+"), model(0x1322, "60HE+"),
    model(0x1340, "60HE v2"), model(0x1341, "60HE v2"), model(0x1342, "60HE v2"),
    model(0x1400, "80HE"), model(0x1401, "80HE"), model(0x1402, "80HE"),
    model(0x1410, "80HE+"), model(0x1411, "80HE+"), model(0x1412, "80HE+"),
    model(0x1500, "UwU"), model(0x1501, "UwU"), model(0x1502, "UwU"),
    model(0x1510, "UwU RGB"), model(0x1511, "UwU RGB"), model(0x1512, "UwU RGB"),
];

/// The firmware whose messages are known: from the one with rapid trigger for single keys in this form on, and no new first number.
fn is_known(version: [u8; 3]) -> bool {
    version[0] == 2 && version[1] >= 10
}

/// The product id that stands for a model in a copy.
fn base(product: u16) -> u16 {
    product & 0xFFF0
}

/// What a copy of `model` is called.
#[must_use]
pub fn layout(model: &Model) -> u16 {
    base(model.product)
}

/// A question, a change or an order.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    Version,
    /// Which profile is in use.
    Active,
    /// What all keys have, what the keys type, their depths, rapid trigger, and jobs: of this profile.
    Base(u8),
    Codes(u8),
    Depths(u8),
    Rapids(u8),
    Jobs(u8),
    /// The core of the light, and the two pages of colours, of this profile.
    Core(u8),
    ColoursA(u8),
    ColoursB(u8),
    /// Stores the lights of this profile.
    SaveLight(u8),
    /// The same written, only for now: [`Self::SaveLight`] stores it.
    SetCore(Vec<u8>),
    SetColoursA(Vec<u8>),
    SetColoursB(Vec<u8>),
    /// The keyboard takes the profile from its memory again.
    Reload(u8),
    /// Stores the jobs that it has now in this profile.
    KeepJobs(u8),
    SetDepths(u8, Vec<u8>),
    SetRapids(u8, Vec<u8>),
    /// Only for now: this one is stored by [`Self::KeepJobs`].
    SetJobs(Vec<u8>),
}

impl Ask {
    /// Its number, and for a question the profile it is about.
    fn command(&self) -> (u8, u8) {
        match self {
            Self::Version => (0x01, 0),
            Self::Active => (0x0B, 0),
            Self::Base(slot) => (0x27, *slot),
            Self::Codes(slot) => (0x30, *slot),
            Self::Depths(slot) => (0x31, *slot),
            Self::Rapids(slot) => (0x3D, *slot),
            Self::Jobs(slot) => (0x34, *slot),
            Self::Core(slot) => (0x32, *slot),
            Self::ColoursA(slot) => (0x23, *slot),
            Self::ColoursB(slot) => (0x24, *slot),
            Self::SaveLight(slot) => (0x08, *slot),
            Self::SetCore(_) => (0x16, 0),
            Self::SetColoursA(_) => (0x0E, 0),
            Self::SetColoursB(_) => (0x0F, 0),
            Self::Reload(slot) => (0x26, *slot),
            Self::KeepJobs(slot) => (0x35, *slot),
            Self::SetDepths(slot, _) => (0x15, stored(*slot)),
            Self::SetRapids(slot, _) => (0x1D, stored(*slot)),
            Self::SetJobs(_) => (0x18, 0),
        }
    }

    /// The message of a change.
    fn message(&self) -> Option<&[u8]> {
        match self {
            Self::SetDepths(_, message)
            | Self::SetRapids(_, message)
            | Self::SetJobs(message)
            | Self::SetCore(message)
            | Self::SetColoursA(message)
            | Self::SetColoursB(message) => Some(message),
            Self::Version
            | Self::Active
            | Self::Base(_)
            | Self::Codes(_)
            | Self::Depths(_)
            | Self::Rapids(_)
            | Self::Jobs(_)
            | Self::Core(_)
            | Self::ColoursA(_)
            | Self::ColoursB(_)
            | Self::SaveLight(_)
            | Self::Reload(_)
            | Self::KeepJobs(_) => None,
        }
    }

    fn report(&self) -> Option<Vec<u8>> {
        let (command, argument) = self.command();
        let Some(message) = self.message() else {
            return Some(vec![1, 0xD1, 0xDA, command, argument, 0, 0, 0]);
        };
        let [low, high] = u16::try_from(message.len()).ok()?.to_le_bytes();
        let mut report = vec![0, 0xD1, 0xDA, command, argument, low, high];
        report.extend(message);
        let needed = report.len().checked_sub(1)?;
        let (number, length) = REPORTS.iter().find(|(_, l)| *l >= needed)?;
        report.resize(length.checked_add(1)?, 0);
        *report.first_mut()? = *number;
        Some(report)
    }

    /// Whether it changes something. Such a one is sent once and never again.
    fn changes(&self) -> bool {
        self.message().is_some()
            || matches!(
                self,
                Self::Reload(_) | Self::KeepJobs(_) | Self::SaveLight(_)
            )
    }

    /// What has this report, when it is one that may be sent.
    fn of(report: &[u8], dks: bool) -> Option<Self> {
        let [_, 0xD1, 0xDA, command, argument, rest @ ..] = report else {
            return None;
        };
        let slot = (*argument < SLOTS).then_some(*argument);
        if report.len() == QUESTION {
            return match command {
                0x01 => Some(Self::Version),
                0x0B => Some(Self::Active),
                0x26 => slot.map(Self::Reload),
                0x27 => slot.map(Self::Base),
                0x30 => slot.map(Self::Codes),
                0x31 => slot.map(Self::Depths),
                0x34 => slot.map(Self::Jobs),
                0x35 => slot.map(Self::KeepJobs),
                0x3D => slot.map(Self::Rapids),
                0x08 => slot.map(Self::SaveLight),
                0x23 => slot.map(Self::ColoursA),
                0x24 => slot.map(Self::ColoursB),
                0x32 => slot.map(Self::Core),
                _ => None,
            }
            .filter(|ask| ask.report().as_deref() == Some(report));
        }
        let (length, message) = rest.split_first_chunk()?;
        let length = usize::from(u16::from_le_bytes(*length));
        let message = message.get(..length)?.to_vec();
        let slot = (0..SLOTS).find(|s| stored(*s) == *argument);
        let mut values = Values {
            slot: 0,
            base: Vec::new(),
            depths: Vec::new(),
            rapids: Vec::new(),
            jobs: Vec::new(),
        };
        // Only a message that is understood whole.
        let ask = match command {
            0x15 => {
                values.depths.clone_from(&message);
                values.own_depths()?;
                Self::SetDepths(slot?, message)
            }
            0x1D => {
                values.rapids.clone_from(&message);
                values.groups()?;
                Self::SetRapids(slot?, message)
            }
            0x16 if *argument == 0 => {
                colours::brightness(&message)?;
                Self::SetCore(message)
            }
            0x0E | 0x0F if *argument == 0 => {
                colours::page(&message)?;
                if *command == 0x0E {
                    Self::SetColoursA(message)
                } else {
                    Self::SetColoursB(message)
                }
            }
            0x18 if *argument == 0 => {
                values.jobs.clone_from(&message);
                values.writable_jobs(dks)?;
                Self::SetJobs(message)
            }
            _ => return None,
        };
        Some(ask).filter(|ask| ask.report().as_deref() == Some(report))
    }
}

/// The flags of a change that is stored in this profile.
fn stored(slot: u8) -> u8 {
    slot << 1 | 1
}

/// The number of `bytes` in our lists, when it is exactly a report we build: 1 before that of a change, 0 before that of any other, because the
/// keyboard counts the two apart.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    command(bytes, false)
}

pub(super) fn supports_dks(model: &Model) -> bool {
    deep::supported(model)
}

/// A by-depth job requires the exact model and a reply to the version question.
pub(super) fn command_for(model: &Model, firmware: Option<[u8; 3]>, bytes: &[u8]) -> Option<u16> {
    if !MODELS.contains(model) {
        return None;
    }
    command(
        bytes,
        firmware.is_some_and(|version| deep::available(model, version)),
    )
}

fn command(bytes: &[u8], dks: bool) -> Option<u16> {
    let ask = Ask::of(bytes, dks)?;
    let (command, _) = ask.command();
    Some(u16::from_be_bytes([
        ask.message().is_some().into(),
        command,
    ]))
}

macro_rules! eng1n88r {
    ($at:literal) => {
        concat!(
            "https://github.com/eng1n88r/wooting/blob/7d4c6ad09d78ffd783261ba93ac75233fbeece5d/docs/",
            $at
        )
    };
}
macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/",
            $at
        )
    };
}

const fn both(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    [first, second]: [&'static str; 2],
) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: first,
                real: true,
            },
            Proof {
                url: second,
                real: true,
            },
        ],
    }
}

const LIST: &str = eng1n88r!("protocol.md#L49-L65");
const COMMANDS: &str = openmouse!("src/wooting/index.ts#L305-L400");

const LIGHT_FIRST: &str = eng1n88r!("protocol.md#L93-L115");
const LIGHT_SECOND: &str = openmouse!("docs/wooting-support.md#L290-L346");

/// What is sent.
pub static SENT: &[Sent] = &[
    both(
        0x0032,
        "the core of the light",
        Purpose::Ask,
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x0023,
        "the colours of the upper rows",
        Purpose::Ask,
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x0024,
        "the colours of the lower rows",
        Purpose::Ask,
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x0116,
        "set the core of the light",
        Purpose::Change { read_back: 0x0032 },
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x010E,
        "set the colours of the upper rows",
        Purpose::Change { read_back: 0x0023 },
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x010F,
        "set the colours of the lower rows",
        Purpose::Change { read_back: 0x0024 },
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(
        0x0008,
        "store the lights of the profile",
        Purpose::Change { read_back: 0x0032 },
        [LIGHT_FIRST, LIGHT_SECOND],
    ),
    both(0x0001, "firmware version", Purpose::Ask, [LIST, COMMANDS]),
    both(
        0x000B,
        "which profile is in use",
        Purpose::Ask,
        [LIST, COMMANDS],
    ),
    both(0x0027, "what all keys have", Purpose::Ask, [LIST, COMMANDS]),
    both(0x0030, "what the keys do", Purpose::Ask, [LIST, COMMANDS]),
    both(
        0x0031,
        "the depths of single keys",
        Purpose::Ask,
        [LIST, COMMANDS],
    ),
    both(
        0x0034,
        "the jobs of single keys",
        Purpose::Ask,
        [LIST, COMMANDS],
    ),
    both(
        0x003D,
        "rapid trigger of single keys",
        Purpose::Ask,
        [
            eng1n88r!("protocol.md#L191-L197"),
            openmouse!("docs/wooting-support.md#L234-L290"),
        ],
    ),
    both(
        0x0026,
        "take the profile from memory",
        Purpose::Change { read_back: 0x000B },
        [LIST, openmouse!("docs/wooting-support.md#L186-L203")],
    ),
    both(
        0x0035,
        "store the jobs of single keys",
        Purpose::Change { read_back: 0x0034 },
        [LIST, openmouse!("docs/wooting-support.md#L210-L222")],
    ),
    both(
        0x0115,
        "set the depths of single keys",
        Purpose::Change { read_back: 0x0031 },
        [
            eng1n88r!("captures/README.md#L94-L98"),
            openmouse!("docs/wooting-support.md#L197-L203"),
        ],
    ),
    both(
        0x011D,
        "set rapid trigger of single keys",
        Purpose::Change { read_back: 0x003D },
        [
            eng1n88r!("captures/README.md#L99-L105"),
            openmouse!("docs/wooting-support.md#L234-L290"),
        ],
    ),
    both(
        0x0118,
        "set the jobs of single keys",
        Purpose::Change { read_back: 0x0034 },
        [
            eng1n88r!("captures/README.md#L120-L131"),
            openmouse!("docs/wooting-support.md#L358-L380"),
        ],
    ),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

const LIVE: &str = "it says how deep every key is now, and so what is typed";
const RESET: &str = "it deletes what the owner stored";
const NOT_VERIFIED: &str = "not verified";

/// What is never sent.
#[rustfmt::skip]
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x0002, "start the bootloader", "the keyboard stops being one"),
    never(0x0003, "serial number", "it is the device's identity"),
    never(0x0014, "how deep every key is now", LIVE),
    never(0x0049, "how deep every key is now", LIVE),
    never(0x004A, "how deep every key is now", LIVE),
    never(0x002C, "raw values of the sensors", LIVE),
    never(0x0015, "turn all keys off", "the keyboard stops typing"),
    never(0x0017, "use another profile", "the keys of the keyboard do that"),
    never(0x0019, "restart", "not needed"),
    never(0x002B, "reset the settings", RESET),
    never(0x003F, "delete a profile", RESET),
    never(0x0040, "make a profile", NOT_VERIFIED),
    never(0x0007, "take the first profile from memory", "not needed"),
    never(0x002A, "store what all keys have", NOT_VERIFIED),
    never(0x0053, "the kind of the switches", "a wrong one makes keys miss"),
    never(0x0107, "settings of the device", NOT_VERIFIED),
    never(0x0111, "what all keys have", "it changes every key that has nothing of its own"),
    never(0x0114, "what the keys do", NOT_VERIFIED),
    never(0x011B, "an unknown block of a profile", NOT_VERIFIED),
];

/// Whether an input report says how deep keys are now, by the three bytes that say what it is. Nothing else of it is looked at.
#[must_use]
pub fn is_live(report: &[u8]) -> bool {
    matches!(report, [_, 0xD1, 0xDA, 0x14 | 0x2C | 0x49 | 0x4A, ..])
}

/// The keyboard is there: it is plugged in and has the interface. It is asked nothing for that, so that the interface is open only when somebody asked for
/// its keys.
#[derive(Debug, Default)]
pub struct Battery;

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        None
    }

    fn answer(&mut self, _: &[u8]) {}

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: Kind::Keyboard,
            name: None,
            presence: Presence::On,
            percent: None,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
