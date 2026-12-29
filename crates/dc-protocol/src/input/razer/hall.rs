//! How the keys of the Razer Huntsman V3 Pro family react: depth, rapid trigger, and one pair of which the last key counts.
//!
//! `janeblower/easyrazer` 695830eb, `docs/en/devices/huntsman-v3-analog/protocol.md`, is a reading of the maker's app (the module of Synapse 4 for the
//! Huntsman V3 Pro) and of its firmware. Its author changed the three on a real V3 Pro Mini, with other forms of two of the commands. No keyboard
//! was read here.
//!
//! - `02/99` and `02/19`: for up to 15 keys where a key is let go and where it counts as pressed, in 16380ths of a millimetre.
//! - `02/9A` and `02/1A`: for up to 13 keys whether rapid trigger is on, and how far a key moves for it, up and down.
//! - `02/A1` and `02/21`: whether there is a pair, and its two keys.
//!
//! **A change goes to profile 0 alone:** what the keyboard does now. It is lost without power, and that is how it was tried on the real one.
//!
//! **Keeping it** ([`Job::Keep`]) writes how the keys react now into the stored profile in use, and only when a person asks for it (approved 2026-12-28 by
//! the coordinator, under the owner's delegation). By the source each such message erases two pages of the memory, however many keys it has, so only what differs is
//! written, as many keys at once as fit. Each message is read back before the next one, and none is sent twice. What the profile had is in the copy first, and
//! goes back with it. The guard takes such a message only with a [`Permit`], which this module alone makes for exactly its bytes.
//!
//! **Rapid trigger has a second switch, for the whole profile.** No question reads it, and the source says two things about what turns it on. So
//! rapid trigger is changed only while some key has it, which shows that the switch is on, and the last key keeps it.
//!
//! **The older ones, Huntsman V2 Analog and Huntsman Mini Analog, have [`Form::Assigned`]:** the two depths, a byte each, stand in front of what a key
//! does, and are changed with it. `02/92` asks for one key and `02/12` sets it: profile, key, layer, press, release, then what it does. That is sent back as
//! it was just read. The same project, `huntsman-v2-analog/protocol.md` L70-L83: its author changed them on a real V2 Analog; by its firmware the Mini
//! Analog does the same. They have no rapid trigger and no pair of their own: the maker's app does that while it runs.
//!
//! Never asked or sent: `02/9C`, how deep a key is now, and the mode in which the keyboard tells that by itself (`00/04`).

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::buttons::{Block, Buttons};
use super::settings::{Command, PROFILE};
use super::{
    AGAIN, ARGUMENTS, CHECKSUM, CLASS, ID, LENGTH, QUESTIONS, READS, REPORT, STATUS, TRANSACTION,
    checksum, report,
};
use crate::input::guard::Frame;
use crate::input::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged};
use crate::input::{Exchange, Family, Model};

mod assigned;
mod change;
mod keep;
mod values;

use change::{Asked, plan};
pub(in crate::input) use change::{Change, add_to};
pub(in crate::input) use keep::{Permit, completed, not_kept, other_at_rest, stored_question};
pub(in crate::input) use values::is_whole;
use values::{Key, Values};

/// How a keyboard has the depths of its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// Two bytes for each, and questions about many keys at once.
    Words,
    /// One byte for each, together with what the key does ([`assigned`]).
    Assigned,
}

pub(super) const GET_DEPTH: u16 = 0x0299;
pub(super) const SET_DEPTH: u16 = 0x0219;
pub(super) const GET_RAPID: u16 = 0x029A;
pub(super) const SET_RAPID: u16 = 0x021A;
pub(super) const GET_PAIR: u16 = 0x02A1;
pub(super) const SET_PAIR: u16 = 0x0221;
pub(super) const GET_ASSIGNED: u16 = 0x0292;
pub(super) const SET_ASSIGNED: u16 = 0x0212;

/// The transaction id of a keyboard on its cable.
const OURS: u8 = 0x1F;
/// What the keyboard does now.
const LIVE: u8 = 0;
/// What a key does while Fn is not held.
const NORMAL: u8 = 0;
/// How many keys one question is about: as many as the one about rapid trigger takes.
const MANY: usize = 13;
/// How many bytes a key has in an answer about depths, and in one about rapid trigger.
const DEPTH_BYTES: usize = 5;
const RAPID_BYTES: usize = 6;
/// A tenth of a millimetre.
pub(super) const TENTH: u16 = 1638;

/// A keyboard whose keys react so.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Hall {
    pub(super) product: u16,
    pub(super) form: Form,
    /// The least depth, and the most, in tenths of a millimetre.
    pub(super) least: u8,
    pub(super) most: u8,
    /// Whether somebody is known to have changed them on this model.
    pub(super) tried: bool,
    /// Whether the rules for Linux had it already in version 0.1.30, for its light. No new one gets a rule: `02/9C` tells every program how deep its
    /// keys are.
    released: bool,
}

const fn hall(product: u16, most: u8, tried: bool) -> Hall {
    Hall {
        product,
        form: Form::Words,
        least: 1,
        most,
        tried,
        released: false,
    }
}

/// One of the older ones, which had a rule already.
const fn assigned(product: u16, tried: bool) -> Hall {
    Hall {
        form: Form::Assigned,
        least: assigned::LEAST,
        ..hall(product, assigned::MOST, tried).released()
    }
}

impl Hall {
    const fn released(self) -> Self {
        Self {
            released: true,
            ..self
        }
    }
}

/// The models of the source, each with a section of its own there.
#[rustfmt::skip]
pub(super) static HALL: &[Hall] = &[
    // Huntsman V3 Pro and its 8KHz.
    hall(0x02A6, 40, false).released(), hall(0x02CF, 40, false),
    // Tenkeyless, its 8KHz, Signature Edition.
    hall(0x02A7, 40, false).released(), hall(0x02D0, 40, false), hall(0x02D8, 40, false),
    // Mini: tried by the author of the source.
    hall(0x02B0, 40, true),
    // V3 TKL 8KHz, and the Low-profile Tenkeyless 8KHz, whose switches are shallower.
    hall(0x02E5, 40, false), hall(0x02E6, 28, false),
    // Huntsman V2 Analog: tried by the author of the source. Huntsman Mini Analog.
    assigned(0x0266, true), assigned(0x0282, false),
];

pub(super) fn of(product: u16) -> Option<&'static Hall> {
    HALL.iter().find(|h| h.product == product)
}

/// Whether the keys of `model` react so.
pub(in crate::input) fn is(model: &Model) -> bool {
    model.vendor == super::VENDOR && of(model.product).is_some()
}

/// Whether a rule for `model` came with Device Center before it was known what every program can ask it.
pub(in crate::input) fn rule_was_released(model: &Model) -> bool {
    is(model) && of(model.product).is_some_and(|h| h.released)
}

/// What the backups of `model` are called.
pub(in crate::input) fn layout(model: &Model) -> Option<Layout> {
    of(model.product).and_then(|h| super::buttons::hall_layout(h.product))
}

/// Whether the keyboards whose backups have this number react so.
pub(in crate::input) fn has(product: u16) -> bool {
    of(product).is_some()
}

/// A question or a change. Everything is about profile 0.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    /// Which stored profile is in use.
    Profile,
    Depths(Vec<u8>),
    Rapids(Vec<u8>),
    Pair,
    SetDepths(Vec<Key>),
    SetRapids(Vec<Key>),
    SetPair([u8; 3]),
    /// Both depths of one key, and what it does.
    Assigned(u8),
    SetAssigned(Key, Block),
    /// The same about a stored profile.
    Of(u8, Box<Ask>),
}

impl Ask {
    fn command(&self) -> Command {
        let length = |each: usize, keys: usize| {
            u8::try_from(each.saturating_mul(keys).saturating_add(2)).unwrap_or(u8::MAX)
        };
        let of = |keys: &[u8]| [&[0, LIVE], keys].concat();
        match self {
            Self::Profile => Command::new(PROFILE, 2, vec![0, 0]),
            // The answer has more bytes than the question, and announces them all.
            Self::Depths(keys) => {
                Command::new(GET_DEPTH, length(DEPTH_BYTES, keys.len()), of(keys))
            }
            Self::Rapids(keys) => {
                Command::new(GET_RAPID, length(RAPID_BYTES, keys.len()), of(keys))
            }
            Self::Pair => Command::new(GET_PAIR, 4, vec![LIVE]),
            Self::SetDepths(keys) => {
                let keys: Vec<u8> = keys.iter().flat_map(Key::depth_bytes).collect();
                Command::new(SET_DEPTH, length(1, keys.len()), of(&keys))
            }
            Self::SetRapids(keys) => {
                let keys: Vec<u8> = keys.iter().flat_map(Key::rapid_bytes).collect();
                Command::new(SET_RAPID, length(1, keys.len()), of(&keys))
            }
            Self::SetPair([on, one, other]) => {
                Command::new(SET_PAIR, 4, vec![LIVE, *on, *one, *other])
            }
            Self::Assigned(key) => {
                Command::new(GET_ASSIGNED, assigned::LENGTH, vec![LIVE, *key, NORMAL])
            }
            Self::Of(profile, ask) => {
                let mut command = ask.command();
                if let Some(at) = command.arguments.get_mut(profile_at(command.id)) {
                    *at = *profile;
                }
                command
            }
            Self::SetAssigned(key, does) => {
                Command::new(SET_ASSIGNED, assigned::LENGTH, assigned::set(key, *does))
            }
        }
    }

    fn changes(&self) -> bool {
        match self {
            Self::Profile | Self::Depths(_) | Self::Rapids(_) | Self::Pair | Self::Assigned(_) => {
                false
            }
            Self::Of(_, ask) => ask.changes(),
            Self::SetDepths(_) | Self::SetRapids(_) | Self::SetPair(_) | Self::SetAssigned(..) => {
                true
            }
        }
    }

    /// What of an answer must be as in the question.
    fn is_answered_by(&self, said: &[u8]) -> bool {
        let names = |each: usize, keys: &[u8]| {
            let mut found = said.get(2..).unwrap_or_default().chunks(each);
            said.get(..2) == Some(&[0, LIVE])
                && keys
                    .iter()
                    .all(|k| found.next().and_then(<[u8]>::first) == Some(k))
        };
        match self {
            Self::Depths(keys) => names(DEPTH_BYTES, keys),
            Self::Rapids(keys) => names(RAPID_BYTES, keys),
            Self::Pair => said.first() == Some(&LIVE),
            Self::Of(profile, ask) => {
                let at = profile_at(ask.command().id);
                let mut live = said.to_vec();
                let own = live.get_mut(at).filter(|p| **p == *profile);
                own.map(|p| *p = LIVE).is_some() && ask.is_answered_by(&live)
            }
            Self::Assigned(key) => said.starts_with(&[LIVE, *key, NORMAL]),
            // Of a change only what is read afterwards counts.
            Self::Profile
            | Self::SetDepths(_)
            | Self::SetRapids(_)
            | Self::SetPair(_)
            | Self::SetAssigned(..) => true,
        }
    }

    /// What has these bytes, when it is one that may be sent.
    fn of(bytes: &[u8]) -> Option<Self> {
        let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
        let length = usize::from(*bytes.get(LENGTH)?);
        let args = bytes.get(ARGUMENTS)?;
        let values = args.get(2..length.max(2))?;
        let keys = |each: usize| -> Option<Vec<u8>> {
            let count = values.len().checked_div(each)?;
            Some(values.get(..count)?.to_vec())
        };
        let known = |keys: &Vec<u8>| {
            (1..=MANY).contains(&keys.len()) && keys.iter().all(|k| values::is_key(*k))
        };
        match id {
            GET_DEPTH => keys(DEPTH_BYTES).filter(known).map(Self::Depths),
            GET_RAPID => keys(RAPID_BYTES).filter(known).map(Self::Rapids),
            GET_PAIR => Some(Self::Pair),
            SET_DEPTH => {
                let (keys, _) = values.as_chunks::<DEPTH_BYTES>();
                let keys: Vec<Key> = keys.iter().map(|k| Key::of_depth(*k)).collect();
                let fit =
                    (1..=MANY).contains(&keys.len()) && keys.iter().all(Key::depth_can_be_set);
                fit.then_some(Self::SetDepths(keys))
            }
            SET_RAPID => {
                let (keys, _) = values.as_chunks::<RAPID_BYTES>();
                let keys: Vec<Key> = keys.iter().filter_map(|k| Key::of_rapid(*k)).collect();
                let fit =
                    (1..=MANY).contains(&keys.len()) && keys.iter().all(Key::rapid_can_be_set);
                fit.then_some(Self::SetRapids(keys))
            }
            SET_PAIR => {
                let pair = *args.get(1..)?.first_chunk()?;
                values::pair_can_be_set(pair).then_some(Self::SetPair(pair))
            }
            GET_ASSIGNED => {
                let key = args.get(1).copied();
                key.filter(|k| assigned::is_key(*k)).map(Self::Assigned)
            }
            SET_ASSIGNED => {
                let (key, does) = assigned::of(args)?;
                assigned::can_be_set(&key, does).then_some(Self::SetAssigned(key, does))
            }
            _ => None,
        }
        .filter(|ask| report(OURS, &ask.command()) == bytes)
    }
}

/// Where the profile is in the arguments of a command that has one.
const fn profile_at(command: u16) -> usize {
    match command {
        GET_PAIR | SET_PAIR => 0,
        // An open list: of the others the first byte says how long a value is.
        _ => 1,
    }
}

/// The command of `bytes`, when it is exactly a question or a change of this module. Nothing about a stored profile is one ([`stored_question`], [`Permit`]).
pub(super) fn command_of(bytes: &[u8]) -> Option<u16> {
    Ask::of(bytes).map(|ask| ask.command().id)
}

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    Read,
    Change(Change),
    Restore,
    /// Writes how the keys react now into the stored profile.
    Keep,
}

/// Where it stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Profile,
    /// Which of the groups of keys.
    Depths(usize),
    Rapids(usize),
    Pair,
    /// The other conversation, about what the keys do.
    Keys,
    /// Whether the same profile is still in use.
    SameProfile,
    Write(usize),
    Over,
}

/// Reads and changes how the keys react. What they do is read by the conversation that all Razer keyboards have.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one conversation"
)]
pub(in crate::input) struct Magnetic {
    hall: &'static Hall,
    job: Job,
    backup: Option<KeyBackup>,
    keys: Buttons,
    /// The numbers of its keys.
    all: Vec<u8>,
    step: Step,
    /// Whether the question went out and only its answer is missing.
    sent: bool,
    questions: u8,
    reads: u8,
    profile: Option<u8>,
    /// As far as it is read.
    values: Vec<Key>,
    before: Option<Values>,
    asked: Option<Values>,
    /// Whether what is read now is of the stored profile, and not what the keyboard does now.
    at_rest: bool,
    /// What the stored profile has; `None` when the keyboard does not say it.
    rest: Option<Values>,
    /// What it is to have, while it is written.
    keeping: Option<Values>,
    /// This many of the messages to it arrived.
    written: usize,
    /// Whether writing it is over, or was not needed.
    kept_over: bool,
    writes: Vec<Ask>,
    left_out: Vec<KeyPosition>,
    wrote: bool,
    reading: Option<KeyReading>,
    outcome: Option<KeyOutcome>,
}

impl Magnetic {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Option<Self> {
        let keys = Buttons::read(model)?;
        Some(Self {
            hall: of(model.product)?,
            job,
            backup: backup.cloned(),
            all: keys.numbers(),
            keys,
            step: Step::Profile,
            sent: false,
            questions: 0,
            reads: 0,
            profile: None,
            values: Vec::new(),
            before: None,
            asked: None,
            at_rest: false,
            rest: None,
            keeping: None,
            written: 0,
            kept_over: false,
            writes: Vec::new(),
            left_out: Vec::new(),
            wrote: false,
            reading: None,
            outcome: None,
        })
    }

    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        change: Change,
    ) -> Result<Self, NotChanged> {
        let hall = of(model.product).ok_or(NotChanged::Model)?;
        change.check(hall, backup)?;
        Self::new(model, Job::Change(change), Some(backup)).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Option<Self> {
        Self::new(model, Job::Restore, Some(backup))
    }

    /// Writes how the keys react now into the stored profile in use, which is that of `backup`.
    pub(in crate::input) fn keep(
        model: &'static Model,
        backup: &KeyBackup,
    ) -> Result<Self, NotChanged> {
        let hall = of(model.product).ok_or(NotChanged::Model)?;
        if hall.form != Form::Words {
            return Err(NotChanged::NotPossible);
        }
        if Values::at_rest(hall.form, backup.stored()).is_none() {
            return Err(NotChanged::NoWayBack);
        }
        Self::new(model, Job::Keep, Some(backup)).ok_or(NotChanged::Model)
    }

    /// The keys that one question is about.
    fn group(&self, index: usize) -> Option<Vec<u8>> {
        let many = match self.hall.form {
            Form::Words => MANY,
            Form::Assigned => 1,
        };
        self.all.chunks(many).nth(index).map(<[u8]>::to_vec)
    }

    fn asking(&self) -> Option<Ask> {
        let ask = self.asking_live()?;
        let of_values = matches!(self.step, Step::Depths(_) | Step::Rapids(_) | Step::Pair);
        let stored = self.profile.filter(|_| self.at_rest && of_values);
        Some(match stored {
            Some(profile) => Ask::Of(profile, Box::new(ask)),
            None => ask,
        })
    }

    fn asking_live(&self) -> Option<Ask> {
        match self.step {
            Step::Profile | Step::SameProfile => Some(Ask::Profile),
            Step::Depths(i) => {
                let keys = self.group(i)?;
                Some(match self.hall.form {
                    Form::Words => Ask::Depths(keys),
                    Form::Assigned => Ask::Assigned(*keys.first()?),
                })
            }
            Step::Rapids(i) => self.group(i).map(Ask::Rapids),
            Step::Pair => Some(Ask::Pair),
            Step::Write(i) => self.writes.get(i).cloned(),
            Step::Keys | Step::Over => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.sent = false;
        self.questions = 0;
        self.reads = 0;
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.go_to(Step::Over);
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    /// The question of this step has no answer.
    fn give_up(&mut self, error: ReadError) {
        let refused = error == ReadError::NotReported;
        match self.step {
            // It may have arrived all the same. Nothing more is written; what is read next says what became of it.
            Step::Write(_) => self.read_again(),
            // It does not say what the stored profile has: that is then not offered to be changed.
            Step::Depths(_) | Step::Rapids(_) | Step::Pair
                if refused && self.at_rest && self.keeping.is_none() =>
            {
                self.values.clear();
                self.rest = None;
                self.after_rest();
            }
            // It does not know these questions: only what its keys do is shown.
            Step::Depths(_) | Step::Rapids(_) | Step::Pair if refused && !self.wrote => {
                self.before = None;
                self.go_to(Step::Keys);
            }
            Step::Profile
            | Step::Depths(_)
            | Step::Rapids(_)
            | Step::Pair
            | Step::SameProfile
            | Step::Keys
            | Step::Over => self.end(self.broken_off(error)),
        }
    }

    fn read_again(&mut self) {
        self.values.clear();
        self.at_rest = self.keeping.is_some();
        self.go_to(Step::Depths(0));
    }

    fn take(&mut self, ask: &Ask, said: &[u8]) {
        match self.step {
            Step::Profile | Step::SameProfile => self.take_profile(said.first().copied()),
            Step::Depths(i) => self.take_depths(i, said),
            Step::Rapids(i) => {
                let (keys, _) = said.get(2..).unwrap_or_default().as_chunks::<RAPID_BYTES>();
                let count = self.group(i).map_or(0, |g| g.len());
                for bytes in keys.iter().take(count) {
                    let mut all = self.values.iter_mut();
                    let key = all.find(|k| k.number == bytes[0]);
                    let Some((key, new)) = key.zip(Key::of_rapid(*bytes)) else {
                        return self.end(self.broken_off(ReadError::InvalidValue {
                            what: "rapid trigger",
                            raw: bytes[1].into(),
                        }));
                    };
                    key.take_rapid(new);
                }
                let next = i.saturating_add(1);
                self.go_to(if self.group(next).is_some() {
                    Step::Rapids(next)
                } else {
                    Step::Pair
                });
            }
            Step::Pair => self.values_are_read(said),
            // What is stored is read back after each message.
            Step::Write(_) if self.keeping.is_some() => self.read_again(),
            Step::Write(i) => {
                debug_assert!(ask.changes(), "only a change is written");
                let next = i.saturating_add(1);
                if next < self.writes.len() {
                    self.go_to(Step::Write(next));
                } else {
                    self.read_again();
                }
            }
            Step::Keys | Step::Over => {}
        }
    }

    fn take_depths(&mut self, group: usize, said: &[u8]) {
        match self.hall.form {
            Form::Words => {
                let (keys, _) = said.get(2..).unwrap_or_default().as_chunks::<DEPTH_BYTES>();
                let count = self.group(group).map_or(0, |g| g.len());
                let new = keys.iter().take(count).map(|k| Key::of_depth(*k));
                self.values.extend(new);
            }
            Form::Assigned => {
                let key = assigned::of(said).map(|(key, does)| Key {
                    does: Some(does),
                    ..key
                });
                self.values.extend(key);
            }
        }
        let next = group.saturating_add(1);
        if self.group(next).is_some() {
            self.go_to(Step::Depths(next));
        } else {
            match self.hall.form {
                Form::Words => self.go_to(Step::Rapids(0)),
                // It has neither rapid trigger nor a pair.
                Form::Assigned => self.values_are_read(&[LIVE; 4]),
            }
        }
    }

    fn take_profile(&mut self, said: Option<u8>) {
        let Some(profile) = said.filter(|p| (1..=6).contains(p)) else {
            return self.end(KeyOutcome::NotRead(ReadError::InvalidValue {
                what: "profile",
                raw: said.unwrap_or(0).into(),
            }));
        };
        let other = self.profile.is_some_and(|p| p != profile);
        let of_another = self.backup.as_ref().is_some_and(|b| b.profile() != profile);
        if other && self.backup.is_none() {
            // It was changed at the keyboard while this was read, which is then of neither.
            self.end(KeyOutcome::NotRead(ReadError::NotReadYet));
        } else if other || of_another {
            self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
        } else if self.step == Step::Profile {
            self.profile = Some(profile);
            self.go_to(Step::Depths(0));
        } else {
            self.decide();
        }
    }

    fn values_are_read(&mut self, said: &[u8]) {
        let pair = said.get(1..).and_then(<[u8]>::first_chunk).copied();
        let keys = std::mem::take(&mut self.values);
        let profile = self.profile.unwrap_or(LIVE);
        let values = pair.and_then(|pair| Values::new(profile, keys, pair));
        if self.at_rest {
            return self.rest_is_read(values);
        }
        let Some(values) = values else {
            return self.end(self.broken_off(ReadError::InvalidValue {
                what: "depth of all keys",
                raw: 0,
            }));
        };
        if self.asked.is_some() {
            self.compare(&values);
        } else {
            self.before = Some(values);
            // Of the older ones a stored profile was only written together with what the keys do, which is not done here.
            if self.hall.form == Form::Words && self.rest.is_none() {
                self.at_rest = true;
                self.go_to(Step::Depths(0));
            } else {
                self.after_rest();
            }
        }
    }

    /// Everything about how the keys react is read.
    fn after_rest(&mut self) {
        self.at_rest = false;
        let Some(mut reading) = self.reading.take() else {
            return self.go_to(Step::Keys);
        };
        if let Some(before) = self.before.clone() {
            before.tell(self.hall, &mut reading);
            reading.stored = self.to_store(&before);
        }
        self.reading = Some(reading);
        self.go_to(Step::SameProfile);
    }

    /// The other conversation is over.
    fn keys_are(&mut self) {
        let mut outcome = self.keys.outcome();
        let KeyOutcome::Read(reading) = &mut outcome else {
            return self.end(outcome);
        };
        reading.map.profile = self.profile.unwrap_or(LIVE);
        if let Some(before) = &self.before {
            before.tell(self.hall, reading);
            reading.stored = self.to_store(before);
        }
        self.reading = Some(reading.clone());
        self.go_to(Step::SameProfile);
    }

    /// Everything is read, and it is all of one profile: what is to be written?
    fn decide(&mut self) {
        if let Some(wanted) = self.wanted_at_rest() {
            return match wanted {
                Ok(wanted) => self.start_keeping(&wanted),
                Err(why) => self.end(KeyOutcome::Refused(why)),
            };
        }
        let Some(reading) = self.reading.clone() else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let asked = match (&self.job, &self.before, &self.backup) {
            (Job::Read | Job::Keep, ..) => return self.end(KeyOutcome::Read(reading)),
            (Job::Change(change), Some(before), Some(backup)) => {
                change.plan(self.hall, before, backup, &reading)
            }
            (Job::Restore, Some(before), Some(backup)) => {
                Values::stored(self.hall.form, backup.stored())
                    .ok_or(NotChanged::BadBackup)
                    .map(|old| plan(&old, before))
            }
            (Job::Change(_) | Job::Restore, ..) => Err(NotChanged::Model),
        };
        match asked {
            Err(why) => self.end(KeyOutcome::Refused(why)),
            Ok(Asked {
                values,
                writes,
                left_out,
            }) => {
                (self.asked, self.writes, self.left_out) = (Some(values), writes, left_out);
                if self.writes.is_empty() {
                    self.over(reading);
                } else {
                    self.go_to(Step::Write(0));
                }
            }
        }
    }

    fn compare(&mut self, now: &Values) {
        let Some((asked, mut reading)) = self.asked.clone().zip(self.reading.clone()) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        now.tell(self.hall, &mut reading);
        reading.stored = self.to_store(now);
        let wrong = asked.differing(now);
        if wrong.is_empty() {
            self.over(reading);
        } else {
            self.end(KeyOutcome::Differs(reading, wrong));
        }
    }

    fn over(&mut self, reading: KeyReading) {
        let left = std::mem::take(&mut self.left_out);
        self.end(if !left.is_empty() {
            KeyOutcome::Differs(reading, left)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    /// Asks the same again, or gives up. A write is never sent twice.
    fn ask_again(&mut self) {
        self.sent = false;
        self.reads = 0;
        if matches!(self.step, Step::Write(_)) || self.questions >= QUESTIONS {
            self.give_up(ReadError::NoReply);
        }
    }
}

impl KeyDialog for Magnetic {
    fn next(&mut self) -> Option<Exchange> {
        while self.step == Step::Keys {
            if let Some(exchange) = self.keys.next() {
                return Some(exchange);
            }
            self.keys_are();
        }
        let ask = self.asking()?;
        if self.sent {
            return Some(Exchange {
                frame: None,
                wait: AGAIN,
                read: true,
            });
        }
        let bytes = report(OURS, &ask.command());
        let frame = if ask.changes() && matches!(ask, Ask::Of(..)) {
            Frame::razer_kept(bytes.clone(), &Permit::new(bytes))
        } else if matches!(ask, Ask::Of(..)) {
            Frame::razer_at_rest(self.hall.product, bytes)
        } else {
            Frame::new(Family::Razer, bytes)
        };
        let Ok(frame) = frame else {
            self.end(self.broken_off(ReadError::FeatureNotOnModel));
            return None;
        };
        self.wrote |= ask.changes();
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: AGAIN,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Keys {
            return self.keys.answer(report);
        }
        let Some(ask) = self.asking() else { return };
        let command = ask.command();
        let at = |i: usize| report.get(i).copied();
        let [class, id] = command.id.to_be_bytes();
        let ours = report.len() == REPORT
            && at(TRANSACTION) == Some(OURS)
            && (at(CLASS), at(ID)) == (Some(class), Some(id));
        let said = report.get(ARGUMENTS).filter(|_| ours);
        match (said, at(STATUS)) {
            (Some(said), Some(2))
                if at(CHECKSUM) == Some(checksum(report)) && ask.is_answered_by(said) =>
            {
                self.take(&ask, said);
            }
            (Some(_), Some(4)) => self.ask_again(),
            (Some(_), Some(3 | 5)) => self.give_up(ReadError::NotReported),
            _ => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.ask_again();
                }
            }
        }
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod assigned_tests;
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod tests;
