//! Wooting keyboards with the ARM firmware: how deep keys must go, rapid trigger, pairs of which not both keys count, and keys that stay on.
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

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};
use super::{
    ANY_INTERFACE, Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence,
};

mod change;
mod deep;
mod proto;
mod values;

use change::back;
pub(in crate::input) use change::{Change, add_to};
use values::{Values, codes, reading};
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
            Self::SetDepths(_, message) | Self::SetRapids(_, message) | Self::SetJobs(message) => {
                Some(message)
            }
            Self::Version
            | Self::Active
            | Self::Base(_)
            | Self::Codes(_)
            | Self::Depths(_)
            | Self::Rapids(_)
            | Self::Jobs(_)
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
        self.message().is_some() || matches!(self, Self::Reload(_) | Self::KeepJobs(_))
    }

    /// What has this report, when it is one that may be sent.
    fn of(report: &[u8]) -> Option<Self> {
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
            0x18 if *argument == 0 => {
                values.jobs.clone_from(&message);
                values.jobs()?;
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
    let ask = Ask::of(bytes)?;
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

/// What is sent.
pub static SENT: &[Sent] = &[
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

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    Read,
    Change(Change),
    Restore,
}

/// Where it stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    Active,
    Base,
    Codes,
    Depths,
    Rapids,
    Jobs,
    /// Nothing: whether another program reads the keyboard now. Then nothing is changed.
    Listen,
    Write(usize),
    Reload,
    Over,
}

/// Reads and changes how the keys react.
#[derive(Debug)]
pub(in crate::input) struct Keys {
    model: &'static Model,
    job: Job,
    backup: Option<KeyBackup>,
    step: Step,
    /// How many reports are still read for the question that is on its way, and how often it can be sent.
    reads: u8,
    sends: u8,
    values: Values,
    codes: Vec<u8>,
    asked: Option<Values>,
    writes: Vec<Ask>,
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            model,
            job,
            backup: backup.cloned(),
            step: Step::Version,
            reads: 0,
            sends: SENDS,
            values: Values {
                slot: 0,
                base: Vec::new(),
                depths: Vec::new(),
                rapids: Vec::new(),
                jobs: Vec::new(),
            },
            codes: Vec::new(),
            asked: None,
            writes: Vec::new(),
            wrote: false,
            outcome: None,
        }
    }

    pub(in crate::input) fn read(model: &'static Model) -> Self {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        change: Change,
    ) -> Self {
        Self::new(model, Job::Change(change), Some(backup))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn asking(&self) -> Option<Ask> {
        let slot = self.values.slot;
        match self.step {
            Step::Version => Some(Ask::Version),
            Step::Active => Some(Ask::Active),
            Step::Base => Some(Ask::Base(slot)),
            Step::Codes => Some(Ask::Codes(slot)),
            Step::Depths => Some(Ask::Depths(slot)),
            Step::Rapids => Some(Ask::Rapids(slot)),
            Step::Jobs => Some(Ask::Jobs(slot)),
            Step::Write(index) => self.writes.get(index).cloned(),
            Step::Reload => Some(Ask::Reload(slot)),
            Step::Listen | Step::Over => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.reads = 0;
        self.sends = if self.asking().is_some_and(|a| a.changes()) {
            1
        } else {
            SENDS
        };
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.step = Step::Over;
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn fail(&mut self, error: ReadError) {
        self.end(self.broken_off(error));
    }

    /// Takes in the message of an answer, and goes on.
    fn take(&mut self, message: &[u8]) {
        match self.step {
            Step::Version => match message {
                [major, minor, patch] if is_known([*major, *minor, *patch]) => {
                    self.go_to(Step::Active);
                }
                _ => self.fail(ReadError::ModelNotRecognised),
            },
            Step::Active => match message {
                [slot, ..] if *slot < SLOTS => {
                    self.values.slot = *slot;
                    let other = self.backup.as_ref().is_some_and(|b| b.profile() != *slot);
                    if other {
                        self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
                    } else {
                        self.go_to(Step::Base);
                    }
                }
                _ => self.fail(ReadError::NotReported),
            },
            Step::Base => {
                self.values.base = message.to_vec();
                self.go_to(Step::Codes);
            }
            Step::Codes => match codes(message) {
                Some(codes) => {
                    self.codes = codes;
                    self.go_to(Step::Depths);
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Depths => {
                self.values.depths = message.to_vec();
                self.go_to(Step::Rapids);
            }
            Step::Rapids => {
                self.values.rapids = message.to_vec();
                self.go_to(Step::Jobs);
            }
            Step::Jobs => {
                self.values.jobs = message.to_vec();
                self.profile_is_read();
            }
            Step::Write(index) => self.write(index.saturating_add(1)),
            Step::Reload => {
                let reading = self.reading();
                self.end(KeyOutcome::Confirmed(reading));
            }
            Step::Listen | Step::Over => {}
        }
    }

    fn reading(&self) -> KeyReading {
        // Both projects changed single keys of a 60HE+.
        let tried = base(self.model.product) == 0x1320;
        reading(layout(self.model), tried, &self.values, &self.codes)
    }

    fn profile_is_read(&mut self) {
        if self.values.keys().is_none() {
            // Something is in it that we do not know. It could not be put back.
            return self.fail(ReadError::NotReported);
        }
        if let Some(asked) = &self.asked {
            let wrong: Vec<KeyPosition> = asked
                .differing(&self.values)
                .into_iter()
                .map(Into::into)
                .collect();
            if wrong.is_empty() {
                self.go_to(Step::Reload);
            } else {
                let reading = self.reading();
                self.end(KeyOutcome::Differs(reading, wrong));
            }
            return;
        }
        let reading = self.reading();
        let asked = match (&self.job, &self.backup) {
            (Job::Read, _) => return self.end(KeyOutcome::Read(reading)),
            (Job::Change(change), Some(backup)) => change.plan(&self.values, backup, &reading),
            (Job::Restore, Some(backup)) => match Values::stored(backup.stored()) {
                Some(_) if Some(backup.layout()) != reading.layout => Err(NotChanged::OtherDevice),
                Some(old) => Ok(back(&old, &self.values)),
                None => Err(NotChanged::BadBackup),
            },
            (Job::Change(_) | Job::Restore, None) => Err(NotChanged::BadBackup),
        };
        match asked {
            Err(why) => self.end(KeyOutcome::Refused(why)),
            Ok(asked) => self.start(asked, reading),
        }
    }

    /// Writes what is not as it should be: each list at most once.
    fn start(&mut self, asked: Values, reading: KeyReading) {
        let slot = self.values.slot;
        if asked.depths != self.values.depths {
            self.writes.push(Ask::SetDepths(slot, asked.depths.clone()));
        }
        if asked.rapids != self.values.rapids {
            self.writes.push(Ask::SetRapids(slot, asked.rapids.clone()));
        }
        if asked.jobs != self.values.jobs {
            self.writes.push(Ask::SetJobs(asked.jobs.clone()));
            self.writes.push(Ask::KeepJobs(slot));
        }
        let cut_off = self.backup.as_ref().is_some_and(KeyBackup::is_cut_off);
        if asked.differing(&self.values).is_empty() && !cut_off {
            return self.end(KeyOutcome::Read(reading));
        }
        self.asked = Some(asked);
        self.go_to(Step::Listen);
        self.reads = READS;
    }

    fn write(&mut self, index: usize) {
        self.wrote = true;
        self.go_to(if index < self.writes.len() {
            Step::Write(index)
        } else {
            Step::Depths
        });
    }

    /// Nothing more comes for this question.
    fn is_silent(&mut self) {
        if let Step::Write(index) = self.step {
            // A change has no answer. What is read afterwards says what became of it.
            self.write(index.saturating_add(1));
        } else {
            self.fail(ReadError::NoReply);
        }
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            if self.step == Step::Over {
                return None;
            }
            if self.reads > 0 {
                self.reads = self.reads.saturating_sub(1);
                return Some(Exchange {
                    frame: None,
                    wait: Duration::ZERO,
                    read: true,
                });
            }
            if self.step == Step::Listen {
                self.write(0);
            }
            let ask = self.asking()?;
            let Some(sends) = self.sends.checked_sub(1) else {
                self.is_silent();
                continue;
            };
            self.sends = sends;
            let bytes = ask.report().unwrap_or_default();
            let Ok(frame) = Frame::new(Family::Wooting, bytes) else {
                self.fail(ReadError::FeatureNotOnModel);
                continue;
            };
            // A change has none, but another program's can come.
            let has_answer = ask.message().is_none();
            self.reads = if has_answer { READS } else { 0 };
            return Some(Exchange {
                frame: Some(frame),
                wait: if ask.changes() {
                    STORES
                } else {
                    Duration::ZERO
                },
                read: true,
            });
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Over {
            return;
        }
        if is_live(report) {
            // Another program asks how deep every key is, and gets it told here, too. Nothing of it is looked at, and nothing is sent any more.
            return self.fail(ReadError::ControlChannelBusy);
        }
        if report.is_empty() {
            // Nothing came in time, so nothing more is on its way.
            self.reads = 0;
            return;
        }
        let Some(ask) = self.asking() else { return };
        let [_, 0xD1, 0xDA, command, status, low, high, rest @ ..] = report else {
            return;
        };
        if ask.message().is_some() || *command != ask.command().0 {
            return;
        }
        let length = usize::from(u16::from_le_bytes([*low, *high]));
        match (*status, rest.get(..length)) {
            (DONE, Some(message)) => {
                let message = message.to_vec();
                self.take(&message);
            }
            _ => self.fail(ReadError::NotReported),
        }
    }

    fn is_in_a_round(&self) -> bool {
        self.wrote && self.step != Step::Over
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
