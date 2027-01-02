//! MCHOSE magnetic keyboards that keep how their keys react in one table and pass it in pieces of 56 bytes: Ace 68 II, Air II, Air III and V2 III, and
//! Mix 87 III. How deep keys must go, and rapid trigger. (The mice of this maker are in [`super::mchose`].)
//!
//! Source: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md`: a reading of M HUB, the maker's app, where the command set is called
//! `glw`. Its authors changed depths on a real Ace 68 Air III and Ace 68 II, read them back and put them back.
//!
//! **What is typed is never read.** In a debug mode that M HUB turns on, the keyboard sends which key moves and how deep to every program that has it open. As
//! with [`super::wooting`], it is open only for a conversation that somebody asked for, the first such report ends it without being looked at, and nothing is
//! sent after it. Its settings say whether the mode is on; if so, nothing more is asked. That block of settings is never written from here.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{DepthChange, JobChange, KeyChange, KeyPosition, KeyProfiles};

use crate::headsets::descriptor::{Descriptor, OutputReport};

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};
use super::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

mod change;
mod frame;
mod jobs;
mod values;

use change::back;
pub(in crate::input) use change::{Change, add_to, changed_jobs};
use frame::{Ask, Heard, PROFILES, Part, heard};
use values::{Values, reading};
pub(in crate::input) use values::{decode, ends, has_layer, is_whole, joined};

/// Why a profile is not put in use.
const TELLS_THERE: &str =
    "in that profile the keyboard is set to tell which key moves; turn that off in M HUB first";
/// How long the keyboard gets to store a change before it is asked anything.
const STORES: Duration = Duration::from_millis(200);
/// How many reports are read for one question, and how often it is sent.
const READS: u8 = 4;
const SENDS: u8 = 2;

const fn model(vendor: u16, product: u16, name: &'static str) -> Model {
    Model {
        vendor,
        product,
        maker: "MCHOSE",
        name,
        kind: Kind::Keyboard,
        plug: Plug::Cable,
        family: Family::MchoseHe,
        interface: 1,
        // No page of a maker: "undefined", which is not a key, a mouse or anything else. Decided for these five by name (2026-12-27): it must be
        // alone on its interface, with these reports and no other.
        usage: (0x01, 0x00),
        channel: Channel::Commands {
            feature: 0,
            reports: &[(0, 64)],
            // It was seen to need 180 ms while it stores, and the maker's app waits longer.
            limit: Duration::from_millis(500),
        },
        variant: 0,
        charging: false,
        wait: Duration::ZERO,
    }
}

/// The models with this command set.
pub static MODELS: &[Model] = &[
    model(0x41E4, 0x2116, "Ace 68 II"),
    model(0x41E4, 0x2120, "Ace 68 Air II"),
    model(0x41E4, 0x2132, "Ace 68 Air III"),
    model(0x3837, 0x3024, "Ace 68 V2 III"),
    model(0x3837, 0x300D, "Mix 87 III"),
];

/// Whether an interface with this descriptor is the one with the settings. Its page is no maker's, so everything in it is looked at, and nothing may be there but the
/// 64 bytes in and out of one collection without a meaning: no feature report, no number, and nothing that is typed or moved.
#[must_use]
pub fn is_its_interface(d: &Descriptor) -> bool {
    let one = |all: &[OutputReport]| matches!(all, [one] if (one.id, one.len()) == (0, 64));
    let alone = matches!(d.collections.as_slice(), [c] if (c.page, c.usage) == (0x01, 0x00));
    alone && one(&d.inputs) && one(&d.outputs) && d.features.is_empty() && !d.has_typed()
}

/// Whether somebody was seen to change depths on this model with this firmware, rapid trigger, and a key that types another: "Hardware
/// checks" in the source, which has the Ace 68 II on firmware 121 and the Ace 68 Air III on 116.
fn tried(product: u16, firmware: u16) -> [bool; 3] {
    match (product, firmware) {
        (0x2116, 0x0121) => [true, true, true],
        // The depth of one key, and one entry of the keymap.
        (0x2132, 0x0116) => [true, false, true],
        _ => [false, false, false],
    }
}

/// Whether somebody was seen to change the profile in use on this model: "Hardware checks" in the source.
fn switch_tried(product: u16, firmware: u16) -> bool {
    (product, firmware) == (0x2132, 0x0116)
}

/// The number of `bytes` in our lists, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    Ask::of(bytes)?.command()
}

macro_rules! source {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/keyboard-protocol/blob/518e27c777f96b905e8960cfd5da4227adeb420c/docs/mchose-support.md",
            $at
        )
    };
}

/// A reading of the maker's app, whose authors have the real keyboards.
const fn read_there(command: u16, name: &'static str, purpose: Purpose) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: source!("#L50-L67"),
                real: true,
            },
            Proof {
                url: source!("#L252-L331"),
                real: true,
            },
        ],
    }
}

/// What is sent. What keys do, their second jobs and the profile in use (`08`, `09`, `0E`, `A4` to `A7`; some of them were on the never-sent
/// list as "not needed"): asked for by the owner, 2027-01-01.
pub static SENT: &[Sent] = &[
    read_there(0x03, "firmware", Purpose::Ask),
    read_there(0x04, "which profile is in use", Purpose::Ask),
    read_there(0x05, "settings of a profile", Purpose::Ask),
    read_there(0x07, "what the keys did when it was new", Purpose::Ask),
    read_there(0x08, "what the keys do", Purpose::Ask),
    read_there(0xA0, "how the keys react", Purpose::Ask),
    read_there(
        0xA4,
        "the slots of tap and hold, and of pairs",
        Purpose::Ask,
    ),
    read_there(0xA6, "the slots of keys that stay on", Purpose::Ask),
    read_there(
        0x0E,
        "which profile is in use, changed",
        Purpose::Change { read_back: 0x04 },
    ),
    read_there(
        0xA1,
        "set how the keys react",
        Purpose::Change { read_back: 0xA0 },
    ),
    read_there(
        0x09,
        "set what the keys do",
        Purpose::Change { read_back: 0x08 },
    ),
    read_there(
        0xA5,
        "set the slots of tap and hold, and of pairs",
        Purpose::Change { read_back: 0xA4 },
    ),
    read_there(
        0xA7,
        "set the slots of keys that stay on",
        Purpose::Change { read_back: 0xA6 },
    ),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

const RESET: &str = "it deletes what the owner stored";
const CALIBRATES: &str = "a calibration that is cut off leaves keys that miss";
const FIRMWARE: &str = "it changes the firmware";
const NOT_NEEDED: &str = "not needed";
const TELLS: &str = "the block has the debug mode, in which the keyboard tells which key moves, and so what is typed";

/// What is never sent.
#[rustfmt::skip]
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x06, "settings of a profile, with the debug mode", TELLS),
    never(0x0B, "colours of the keys", NOT_NEEDED),
    never(0x0D, "macros", NOT_NEEDED),
    never(0x5F, "firmware", FIRMWARE),
    never(0x80, "firmware", FIRMWARE),
    never(0x81, "firmware", FIRMWARE),
    never(0x82, "firmware", FIRMWARE),
    never(0x83, "firmware", FIRMWARE),
    never(0x84, "firmware", FIRMWARE),
    never(0xA3, "several actions of a key", NOT_NEEDED),
    never(0xA8, "start of the calibration", CALIBRATES),
    never(0xA9, "end of the calibration", CALIBRATES),
    never(0xB1, "calibration once more", CALIBRATES),
    never(0xEE, "reset", RESET),
    never(0xF2, "names of the profiles", NOT_NEEDED),
];

/// The keyboard is there: it is plugged in and has the interface. It is asked nothing for that, so that it is open only when somebody asked for its keys.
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

/// The firmware in the first answer, when that has the known form: `0116` is 116, then the day it was made, and what it is made of, as letters.
fn firmware(info: &[u8]) -> Option<u16> {
    let (version, text) = info.split_first_chunk()?;
    let printed = text.iter().all(|b| *b == 0 || (0x20..0x7F).contains(b));
    let version = u16::from_le_bytes(*version);
    (version >> 8 == 1 && printed && text.len() >= 20).then_some(version)
}

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    Read,
    Change(Change),
    Restore,
    /// Puts the profile at this place of the list in use.
    Use(u8),
}

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Piece by piece one part.
    Read(Part, usize),
    /// Nothing: whether another program has the keyboard tell which key moves. Then nothing is changed.
    Listen,
    Write(usize),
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
    /// What came of the part that is read now.
    part: Vec<u8>,
    firmware: u16,
    /// The layer in use, counted through all profiles.
    layer: u8,
    values: Values,
    asked: Option<Values>,
    writes: Vec<Ask>,
    wrote: bool,
    /// The list of the profiles, as the keyboard last said it.
    profiles: Vec<u8>,
    /// The settings of the profile that is to be put in use are being read.
    checking: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            model,
            job,
            backup: backup.cloned(),
            step: Step::Read(Part::Info, 0),
            reads: 0,
            sends: SENDS,
            part: Vec::new(),
            firmware: 0,
            layer: 0,
            values: Values::default(),
            asked: None,
            writes: Vec::new(),
            wrote: false,
            profiles: Vec::new(),
            checking: false,
            outcome: None,
        }
    }

    pub(in crate::input) fn read(model: &'static Model) -> Self {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        let change = Change::depths(positions, change)?;
        Ok(Self::new(model, Job::Change(change), Some(backup)))
    }

    /// Puts the profile at place `at` of the keyboard's list in use, and reads its keys.
    pub(in crate::input) fn use_profile(model: &'static Model, at: u8) -> Self {
        Self::new(model, Job::Use(at), None)
    }

    pub(in crate::input) fn change_key(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let change = Change::key(position, change)?;
        Ok(Self::new(model, Job::Change(change), Some(backup)))
    }

    pub(in crate::input) fn change_job(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: JobChange,
    ) -> Result<Self, NotChanged> {
        let change = Change::job(position, change)?;
        Ok(Self::new(model, Job::Change(change), Some(backup)))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn asking(&self) -> Option<Ask> {
        match self.step {
            Step::Read(part, piece) => Ask::whole(part).get(piece).cloned(),
            Step::Write(index) => self.writes.get(index).cloned(),
            Step::Listen | Step::Over => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.reads = 0;
        self.sends = if matches!(step, Step::Write(_)) {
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

    /// Takes in one answer, and goes on.
    fn take(&mut self, data: &[u8]) {
        match self.step {
            Step::Read(part, piece) => {
                self.part.extend(data);
                let next = piece.saturating_add(1);
                if next < Ask::whole(part).len() {
                    return self.go_to(Step::Read(part, next));
                }
                let all = std::mem::take(&mut self.part);
                self.part_is_read(part, all);
            }
            Step::Write(index) => {
                let next = index.saturating_add(1);
                self.go_to(if next < self.writes.len() {
                    Step::Write(next)
                } else {
                    let maps = |a: &Ask| matches!(a, Ask::Write(Part::Map(_), ..));
                    let profiles = |a: &Ask| matches!(a, Ask::Write(Part::Profiles, ..));
                    let part = if self.writes.iter().any(profiles) {
                        Part::Profiles
                    } else if self.writes.iter().any(maps) {
                        Part::Map(self.layer)
                    } else {
                        Part::Table(self.values.profile)
                    };
                    Step::Read(part, 0)
                });
            }
            Step::Listen | Step::Over => {}
        }
    }

    fn part_is_read(&mut self, part: Part, all: Vec<u8>) {
        let next = match part {
            Part::Info => match firmware(&all) {
                Some(version) => {
                    self.firmware = version;
                    Part::Profiles
                }
                None => return self.fail(ReadError::ModelNotRecognised),
            },
            Part::Profiles => match in_use(&all) {
                Some(profile) => {
                    self.values.profile = profile;
                    self.profiles.clone_from(&all);
                    Part::Config(profile)
                }
                None => return self.fail(ReadError::ModelNotRecognised),
            },
            Part::Config(profile) if self.checking => {
                self.checking = false;
                return match config(profile, &all) {
                    // Only a profile in which it is seen not to tell is put in use.
                    Config::Layer(_) => {
                        if let Err(why) = self.switch() {
                            self.end(KeyOutcome::Refused(why));
                        }
                    }
                    Config::Tells => {
                        self.end(KeyOutcome::Refused(NotChanged::ReadOnly(TELLS_THERE)));
                    }
                    Config::Unknown => self.fail(ReadError::ModelNotRecognised),
                };
            }
            Part::Config(profile) => match config(profile, &all) {
                Config::Layer(layer) => {
                    self.layer = layer;
                    self.values.layer = Some(layer);
                    match self.to_switch_to() {
                        Ok(Some(target)) => {
                            self.checking = true;
                            Part::Config(target)
                        }
                        Ok(None) => Part::Factory,
                        Err(why) => return self.end(KeyOutcome::Refused(why)),
                    }
                }
                // It tells how deep keys are, although nothing came yet.
                Config::Tells => return self.fail(ReadError::ControlChannelBusy),
                Config::Unknown => return self.fail(ReadError::ModelNotRecognised),
            },
            Part::Factory => {
                self.values.factory = all;
                Part::Map(self.layer)
            }
            Part::Map(layer) if layer != self.layer => {
                self.values.other = all;
                return self.all_is_read();
            }
            Part::Map(_) => {
                self.values.map = all;
                Part::Table(self.values.profile)
            }
            Part::Table(_) => {
                self.values.table = all;
                Part::ModTap(self.values.profile)
            }
            Part::ModTap(_) => {
                self.values.modtap = all;
                Part::Toggle(self.values.profile)
            }
            Part::Toggle(_) => {
                self.values.toggle = all;
                // The rule of a pair is shared with the other layer of the profile: whatever is written looks at that first.
                if matches!(self.job, Job::Change(_) | Job::Restore) && self.values.other.is_empty()
                {
                    Part::Map(self.layer ^ 2)
                } else {
                    return self.all_is_read();
                }
            }
        };
        self.go_to(Step::Read(next, 0));
    }

    /// The profile that is still to be put in use, if any.
    fn to_switch_to(&self) -> Result<Option<u8>, NotChanged> {
        let Job::Use(at) = self.job else {
            return Ok(None);
        };
        if self.wrote || self.profiles.first() == Some(&at) {
            return Ok(None);
        }
        let there = self.profiles.get(1).is_some_and(|count| at < *count);
        let order = self.profiles.get(2..).unwrap_or_default();
        let profile = order.get(usize::from(at)).filter(|_| there);
        profile.copied().ok_or(NotChanged::NotPossible).map(Some)
    }

    /// Writes the list with another place in use.
    fn switch(&mut self) -> Result<(), NotChanged> {
        let Job::Use(at) = self.job else {
            return Err(NotChanged::NotPossible);
        };
        // The other bytes go back as they were read.
        let mut list = self.profiles.clone();
        if let Some(place) = list.first_mut() {
            *place = at;
        }
        let write = Ask::Write(Part::Profiles, 0, list);
        let report = write.report().ok_or(NotChanged::NotPossible)?;
        Ask::of(&report).ok_or(NotChanged::NotPossible)?;
        self.writes = vec![write];
        self.go_to(Step::Listen);
        self.reads = READS;
        Ok(())
    }

    fn reading(&self) -> KeyReading {
        let ids = (self.model.vendor, self.model.product);
        let mut reading = reading(
            ids,
            self.firmware,
            tried(self.model.product, self.firmware),
            &self.values,
        );
        reading.more.profiles = match self.profiles.as_slice() {
            [at, count, ..] => Some(KeyProfiles {
                in_use: *at,
                count: *count,
                not_tried: !switch_tried(self.model.product, self.firmware),
            }),
            _ => None,
        };
        reading
    }

    fn all_is_read(&mut self) {
        if !self.values.is_known() {
            // Something is in it that we do not know. It could not be put back.
            return self.fail(ReadError::NotReported);
        }
        let reading = self.reading();
        if let Job::Use(at) = self.job {
            return self.end(match (self.profiles.first() == Some(&at), self.wrote) {
                (true, true) => KeyOutcome::Confirmed(reading),
                (true, false) => KeyOutcome::Read(reading),
                (false, _) => KeyOutcome::Differs(reading, Vec::new()),
            });
        }
        if let Some(asked) = &self.asked {
            let wrong: Vec<KeyPosition> = asked
                .differing(&self.values)
                .into_iter()
                .map(Into::into)
                .collect();
            return self.end(if wrong.is_empty() {
                KeyOutcome::Confirmed(reading)
            } else {
                KeyOutcome::Differs(reading, wrong)
            });
        }
        let asked = match (&self.job, &self.backup) {
            (Job::Read | Job::Use(_), _) => return self.end(KeyOutcome::Read(reading)),
            (_, Some(backup)) if backup.profile() != self.values.number() => {
                Err(NotChanged::OtherProfile)
            }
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

    /// The pieces that make what is there `asked`. A slot is filled before a key names it, and emptied only after no key names it any more.
    fn writes_for(&self, asked: &Values) -> Vec<Ask> {
        let now = &self.values;
        let profile = asked.profile;
        // Every slot with what is to be in it, and with what is in it now where it is to be emptied.
        let between = |old: &[u8], new: &[u8], size: usize| {
            let mut all = new.to_vec();
            for (slot, was) in all.chunks_mut(size).zip(old.chunks(size)) {
                if slot.iter().all(|b| *b == 0) {
                    slot.copy_from_slice(was);
                }
            }
            all
        };
        let modtap = between(&now.modtap, &asked.modtap, 6);
        let toggle = between(&now.toggle, &asked.toggle, 3);
        let mut writes = Ask::writes(Part::ModTap(profile), &now.modtap, &modtap);
        writes.extend(Ask::writes(Part::Toggle(profile), &now.toggle, &toggle));
        writes.extend(Ask::writes(Part::Map(self.layer), &now.map, &asked.map));
        writes.extend(Ask::writes(Part::ModTap(profile), &modtap, &asked.modtap));
        writes.extend(Ask::writes(Part::Toggle(profile), &toggle, &asked.toggle));
        writes.extend(Ask::writes(Part::Table(profile), &now.table, &asked.table));
        writes
    }

    /// Writes what is not as it should be: each piece at most once.
    fn start(&mut self, asked: Values, reading: KeyReading) {
        let writes = self.writes_for(&asked);
        if writes.is_empty() {
            return self.end(KeyOutcome::Read(reading));
        }
        // Not one goes out when one of them could not.
        let sound = |ask: &Ask| {
            let report = ask.report();
            report.is_some_and(|r| Ask::of(&r).is_some())
        };
        if !writes.iter().all(sound) {
            return self.end(KeyOutcome::Refused(NotChanged::NoWayBack));
        }
        self.writes = writes;
        self.asked = Some(asked);
        self.go_to(Step::Listen);
        self.reads = READS;
    }
}

/// The profile in use: a place in a list of the profiles, how many there are, and the list.
fn in_use(profiles: &[u8]) -> Option<u8> {
    let [at, count, order @ ..] = profiles else {
        return None;
    };
    let order = order.first_chunk::<4>()?;
    let mut sorted = *order;
    sorted.sort_unstable();
    let whole = sorted == [0, 1, 2, 3] && (1..=PROFILES).contains(count) && at < count;
    whole
        .then(|| order.get(usize::from(*at)).copied())
        .flatten()
}

#[derive(Debug, PartialEq, Eq)]
enum Config {
    Layer(u8),
    /// The keyboard is told to say which key moves.
    Tells,
    Unknown,
}

/// The layer in use: the first of its profile, or the third, which is for a Mac.
fn config(profile: u8, config: &[u8]) -> Config {
    let (Some(layer), Some(flags)) = (config.get(1), config.get(7)) else {
        return Config::Unknown;
    };
    let layer = layer & 0x0F;
    let first = profile.saturating_mul(4);
    if flags & 0x08 != 0 {
        Config::Tells
    } else if [Some(first), first.checked_add(2)].contains(&Some(layer)) {
        Config::Layer(layer)
    } else {
        Config::Unknown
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
                self.go_to(Step::Write(0));
            }
            let ask = self.asking()?;
            let Some(sends) = self.sends.checked_sub(1) else {
                self.fail(ReadError::NoReply);
                continue;
            };
            self.sends = sends;
            let bytes = ask.report().unwrap_or_default();
            let Ok(frame) = Frame::new(Family::MchoseHe, bytes) else {
                self.fail(ReadError::FeatureNotOnModel);
                continue;
            };
            self.wrote |= ask.changes();
            self.reads = READS;
            let is_last = self.step == Step::Write(self.writes.len().saturating_sub(1));
            return Some(Exchange {
                frame: Some(frame),
                wait: if is_last { STORES } else { Duration::ZERO },
                read: true,
            });
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Over {
            return;
        }
        if report.is_empty() {
            // Nothing came in time, so nothing more is on its way.
            self.reads = 0;
            return;
        }
        let ask = self.asking();
        match heard(ask.as_ref(), report) {
            Heard::Answer(data) => {
                let data = data.to_vec();
                self.take(&data);
            }
            Heard::Another => {}
            // Another program has it tell which key moves. Nothing of that is looked at, and nothing is sent any more.
            Heard::Live => self.fail(ReadError::ControlChannelBusy),
            Heard::Unknown => self.fail(ReadError::ModelNotRecognised),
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
