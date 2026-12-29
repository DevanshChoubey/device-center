//! How the keys of the `SteelSeries` Apex Pro, Apex Pro TKL and Apex Pro Gen 3 react, and what they do, on the cable.
//!
//! `milescoviello/steelmc` c3555bcf, `apex-analog/`, read the handler of each command in the firmware 4.16.8, and changed and read back each of these on a
//! real Apex Pro Gen 3. An owner of an Apex Pro says that depth and rapid trigger work there; nobody is known to have tried the TKL.
//!
//! - `E3` and `63`: what up to 10 keys do in a layer, five bytes a key as on the Apex Pro TKL (2023) ([`super::apex`]). The normal layer, 0, and that of the second press.
//!   The one in between is what the keys do with the key of the maker held: it is never asked for.
//! - `B1` and `31`: where up to 20 keys count as pressed and as let go, in 255ths of the way, which are no even steps ([`values::STEPS`]).
//! - `B2` and `32`: how up to 30 keys react; 2 is rapid trigger.
//! - `B4` and `34`: how far they move for that, the same down and up, in tenths of a millimetre.
//! - `B3 02` and `33 02`: where a second press starts, further down than the first; the layer 2 of `E3` and `63` is what it does.
//! - `B5` and `35`: whether a key is guarded against slips, "Protection Mode"; `B6` and `36`: how much deeper it must go for a moment after a key next to it
//!   was pressed; `B7` and `37`: how long, one time for all keys. The author did not try the last two changes.
//!
//! An answer has no number of its question, only the keys that were asked about. So once a question had to be asked again, whatever still comes is read
//! away before the next one.
//!
//! **All of it is gone without power:** nothing here stores it. The command that does (`09`) writes over one of the five stored sets of settings.
//!
//! **Only the firmware 4.16.8** was read, so no other is asked anything. The number of the USB device says 4.16; that is all the source looks at, too. No
//! source names a 4.16 without these commands: `docs/input-id-audit.md`. The second press and the guard are offered only when the keyboard answered all
//! four questions about them.
//!
//! What their lights show is told in [`lights`], and never confirmed.
//!
//! Never asked or sent: `D7`, how deep each key is now, and `DA`, their calibration. Rapid Tap needs `1B`, which is on the list of what is never sent to
//! this family.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::packet;
use crate::input::guard::Frame;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey,
};
use crate::input::{Exchange, Family, Model};

mod change;
pub(in crate::input) mod lights;
mod values;

use change::{Asked, Write};
pub(in crate::input) use change::{Change, add_to, plan};
use values::{Key, Values};
pub(in crate::input) use values::{adds, decode, deeper_of, is_whole};

const GET_KEYS: u8 = 0xE3;
const SET_KEYS: u8 = 0x63;
const GET_DEPTH: u8 = 0xB1;
const SET_DEPTH: u8 = 0x31;
const GET_MODE: u8 = 0xB2;
const SET_MODE: u8 = 0x32;
const GET_MOVE: u8 = 0xB4;
const SET_MOVE: u8 = 0x34;
const GET_SECOND: u8 = 0xB3;
const SET_SECOND: u8 = 0x33;
const GET_GUARD: u8 = 0xB5;
const SET_GUARD: u8 = 0x35;
const GET_BY: u8 = 0xB6;
const SET_BY: u8 = 0x36;
const GET_LASTS: u8 = 0xB7;
const SET_LASTS: u8 = 0x37;

/// Its commands in the lists of this family: the same bytes mean something else to a mouse.
const OWN: u16 = 0x0100;
/// The number of the command `byte` in the lists.
pub(super) const fn listed(byte: u8) -> u16 {
    OWN | byte as u16
}
#[cfg(test)]
pub(super) const fn is_own(command: u16) -> bool {
    command & OWN != 0
}
pub(super) const KEYS: [u16; 2] = [listed(GET_KEYS), listed(SET_KEYS)];
pub(super) const DEPTH: [u16; 2] = [listed(GET_DEPTH), listed(SET_DEPTH)];
pub(super) const MODE: [u16; 2] = [listed(GET_MODE), listed(SET_MODE)];
pub(super) const MOVE: [u16; 2] = [listed(GET_MOVE), listed(SET_MOVE)];
pub(super) const START: [u16; 2] = [listed(GET_SECOND), listed(SET_SECOND)];
pub(super) const GUARD: [u16; 2] = [listed(GET_GUARD), listed(SET_GUARD)];
pub(super) const BY: [u16; 2] = [listed(GET_BY), listed(SET_BY)];
pub(super) const LASTS: [u16; 2] = [listed(GET_LASTS), listed(SET_LASTS)];

/// The normal layer.
const LAYER: u8 = 0;
/// That of the second press, as this program counts: the second one of two. The keyboard calls it 2; its 1 is not used here.
const SECOND: u8 = 1;
/// What the keyboard calls it, in the reports about what keys do and about where they are pressed.
const DEEP: u8 = 2;
/// What it does now, which is not asked to be one of its stored sets.
const LIVE: u8 = 0;
/// How many keys one report is about: as many as the source asks for, and sets.
const MANY_KEYS: usize = 10;
const MANY: usize = 12;
/// An answer came after 1 ms in the source, which gives it 30.
const WAIT: Duration = Duration::from_millis(5);
/// How long the keyboard gets after a change, which has no answer: 5 ms in the source.
const TAKES: Duration = Duration::from_millis(20);
/// How often a question is asked, and how many reports are read for it: turning its wheel sends some, too.
const QUESTIONS: u8 = 5;
const READS: u8 = 8;
/// The longest wait for one report.
pub(super) const LIMIT: Duration = Duration::from_millis(100);

/// What the USB device says of its firmware 4.16.8.
const FIRMWARE: u16 = 0x0416;
const OTHER_FIRMWARE: &str = "the way this keyboard is changed is known for its firmware 4.16.8 only, and it has another one or does not tell";

/// A keyboard whose keys react so.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Analog {
    pub(super) product: u16,
    /// Whether it has a block of numbers on the right.
    numbers: bool,
    /// Whether somebody is known to have changed what its keys do, and how they react.
    pub(super) keys_tried: bool,
    pub(super) depths_tried: bool,
}

pub(super) static ANALOG: &[Analog] = &[
    Analog {
        product: 0x1640,
        numbers: true,
        keys_tried: true,
        depths_tried: true,
    },
    Analog {
        product: 0x1610,
        numbers: true,
        keys_tried: false,
        depths_tried: true,
    },
    Analog {
        product: 0x1614,
        numbers: false,
        keys_tried: false,
        depths_tried: false,
    },
];

pub(super) fn of(product: u16) -> Option<&'static Analog> {
    ANALOG.iter().find(|a| a.product == product)
}

/// Whether the keys of `model` react so.
pub(in crate::input) fn is(model: &Model) -> bool {
    model.family == Family::SteelSeries && of(model.product).is_some()
}

/// What the backups of `model` are called.
pub(in crate::input) fn layout(model: &Model) -> Option<Layout> {
    is(model).then_some(Layout::ApexPro(model.product))
}

/// A question or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    /// Of a layer, as this program counts them.
    Keys(u8, Vec<u8>),
    Seconds(Vec<u8>),
    Guards(Vec<u8>),
    Bys(Vec<u8>),
    Lasts,
    Depths(Vec<u8>),
    Modes(Vec<u8>),
    Moves(Vec<u8>),
    Set(Write),
}

/// `command`, what comes before the keys, how many, and `field` for each of them.
fn report<const N: usize>(command: &[u8], fields: &[[u8; N]]) -> Vec<u8> {
    let count = u8::try_from(fields.len()).unwrap_or(u8::MAX);
    packet(&[command, &[count], fields.as_flattened()].concat())
}

/// What the keyboard calls a layer.
const fn on_the_wire(layer: u8) -> u8 {
    if layer == SECOND { DEEP } else { LAYER }
}

fn change_report(write: &Write) -> Vec<u8> {
    fn all<const N: usize>(command: &[u8], keys: &[Key], field: fn(&Key) -> [u8; N]) -> Vec<u8> {
        report(command, &keys.iter().map(field).collect::<Vec<_>>())
    }
    match write {
        Write::Keys(keys) => {
            let field = |k: &RawKey| {
                let [does, a, b, c, d, _, _] = k.block;
                [k.position, does, a, b, c, d]
            };
            // All keys of one report are of one layer: `Ask::of` refuses the others.
            let layer = keys.first().map_or(LAYER, |k| k.layer);
            report(
                &[SET_KEYS, on_the_wire(layer)],
                &keys.iter().map(field).collect::<Vec<_>>(),
            )
        }
        Write::Depths(keys) => all(&[SET_DEPTH], keys, |k| [k.number, k.press, k.release]),
        Write::Modes(keys) => all(&[SET_MODE], keys, |k| [k.number, k.mode]),
        Write::Moves(keys) => all(&[SET_MOVE], keys, |k| [k.number, k.moves]),
        Write::Seconds(keys) => all(&[SET_SECOND, DEEP], keys, |k| {
            [k.number, k.second.0, k.second.1]
        }),
        Write::Guards(keys) => all(&[SET_GUARD], keys, |k| [k.number, k.guarded]),
        Write::Bys(keys) => all(&[SET_BY], keys, |k| [k.number, k.by]),
        Write::Lasts(time) => packet(&[&[SET_LASTS][..], &time.to_le_bytes()].concat()),
    }
}

impl Ask {
    fn report(&self) -> Vec<u8> {
        fn empty<const N: usize>(command: &[u8], keys: &[u8]) -> Vec<u8> {
            let field = |key: &u8| {
                let mut field = [0; N];
                field[..1].copy_from_slice(&[*key]);
                field
            };
            report(command, &keys.iter().map(field).collect::<Vec<[u8; N]>>())
        }
        match self {
            Self::Keys(layer, keys) => empty::<6>(&[GET_KEYS, on_the_wire(*layer)], keys),
            Self::Seconds(keys) => empty::<3>(&[GET_SECOND, DEEP], keys),
            Self::Guards(keys) => empty::<2>(&[GET_GUARD], keys),
            Self::Bys(keys) => empty::<2>(&[GET_BY], keys),
            Self::Lasts => packet(&[GET_LASTS]),
            Self::Depths(keys) => empty::<3>(&[GET_DEPTH], keys),
            Self::Modes(keys) => empty::<2>(&[GET_MODE], keys),
            Self::Moves(keys) => empty::<2>(&[GET_MOVE], keys),
            Self::Set(write) => change_report(write),
        }
    }

    /// What has these bytes, when it is one that may be sent.
    fn of(bytes: &[u8]) -> Option<(u8, Self)> {
        let [0, command, rest @ ..] = bytes else {
            return None;
        };
        let ask = match (*command, rest) {
            (GET_LASTS, _) => Some(Self::Lasts),
            (SET_LASTS, [a, b, c, d, ..]) => {
                let time = Write::Lasts(u32::from_le_bytes([*a, *b, *c, *d]));
                time.is_allowed().then_some(Self::Set(time))
            }
            (GET_KEYS | SET_KEYS, [LAYER, rest @ ..]) => Self::of_keys(*command, LAYER, rest),
            (GET_KEYS | SET_KEYS, [DEEP, rest @ ..]) => Self::of_keys(*command, SECOND, rest),
            (GET_SECOND | SET_SECOND, [DEEP, rest @ ..]) => Self::of_sensors(*command, rest),
            (GET_KEYS | SET_KEYS | GET_SECOND | SET_SECOND, _) => None,
            _ => Self::of_sensors(*command, rest),
        }?;
        (ask.report() == bytes).then_some((*command, ask))
    }

    /// A question or a change of what keys do in `layer`: how many, and six bytes for each.
    fn of_keys(command: u8, layer: u8, rest: &[u8]) -> Option<Self> {
        let (count, data) = rest.split_first()?;
        let fields = data.as_chunks::<6>().0.iter().take((*count).into());
        if !(1..=MANY_KEYS).contains(&usize::from(*count)) {
            return None;
        }
        if command == GET_KEYS {
            let keys: Vec<u8> = fields.map(|[key, ..]| *key).collect();
            let known =
                |k: &u8| values::can_be_asked(*k) && (layer == LAYER || values::has_sensor(*k));
            return keys.iter().all(known).then_some(Self::Keys(layer, keys));
        }
        let keys = fields.map(|[position, does, a, b, c, d]| RawKey {
            layer,
            position: *position,
            block: [*does, *a, *b, *c, *d, 0, 0],
        });
        let write = Write::Keys(keys.collect());
        write.is_allowed().then_some(Self::Set(write))
    }

    /// One about how keys with a sensor react: how many, and two or three bytes for each.
    fn of_sensors(command: u8, rest: &[u8]) -> Option<Self> {
        let (count, data) = rest.split_first()?;
        let count = usize::from(*count);
        let numbers = |each: usize| -> Option<Vec<u8>> {
            let fields = data.chunks(each).take(count);
            sensors(fields.filter_map(|f| f.first().copied()).collect())
        };
        let set = |writes: Write| {
            let fits = (1..=MANY).contains(&count) && writes.is_allowed();
            fits.then_some(Self::Set(writes))
        };
        let twos = |put: fn(&mut Key, u8)| -> Vec<Key> {
            let fields = data.as_chunks::<2>().0.iter().take(count);
            let key = |[number, value]: &[u8; 2]| {
                let mut key = Key::numbered(*number);
                put(&mut key, *value);
                key
            };
            fields.map(key).collect()
        };
        let threes = |put: fn(&mut Key, (u8, u8))| -> Vec<Key> {
            let fields = data.as_chunks::<3>().0.iter().take(count);
            let key = |[number, press, release]: &[u8; 3]| {
                let mut key = Key::numbered(*number);
                put(&mut key, (*press, *release));
                key
            };
            fields.map(key).collect()
        };
        match command {
            GET_DEPTH => numbers(3).map(Self::Depths),
            GET_MODE => numbers(2).map(Self::Modes),
            GET_MOVE => numbers(2).map(Self::Moves),
            GET_SECOND => numbers(3).map(Self::Seconds),
            GET_GUARD => numbers(2).map(Self::Guards),
            GET_BY => numbers(2).map(Self::Bys),
            SET_DEPTH => set(Write::Depths(threes(|k, pair| (k.press, k.release) = pair))),
            SET_SECOND => set(Write::Seconds(threes(|k, pair| k.second = pair))),
            SET_MODE => set(Write::Modes(twos(|k, mode| k.mode = mode))),
            SET_MOVE => set(Write::Moves(twos(|k, moves| k.moves = moves))),
            SET_GUARD => set(Write::Guards(twos(|k, on| k.guarded = on))),
            SET_BY => set(Write::Bys(twos(|k, by| k.by = by))),
            _ => None,
        }
    }
}

fn sensors(keys: Vec<u8>) -> Option<Vec<u8>> {
    let known = (1..=MANY).contains(&keys.len()) && keys.iter().all(|k| values::has_sensor(*k));
    known.then_some(keys)
}

/// The number in the lists of `bytes`, a report with its number, when it is exactly a question or a change of this module.
pub(super) fn command_of(bytes: &[u8]) -> Option<u16> {
    Ask::of(bytes).map(|(command, _)| listed(command))
}

/// The fields of an answer to a question about `keys`; `None` when it is something else.
fn fields<const N: usize>(keys: &[u8], said: &[u8]) -> Option<Vec<[u8; N]>> {
    let (fields, _) = said.as_chunks::<N>();
    let ours = fields.get(..keys.len())?;
    let same = ours.iter().zip(keys).all(|(f, k)| f.first() == Some(k));
    let rest = said.get(keys.len().checked_mul(N)?..)?;
    (same && rest.iter().all(|b| *b == 0)).then(|| ours.to_vec())
}

/// How long a guard lasts, in an answer that has nothing else.
fn time(said: &[u8]) -> Option<u32> {
    let (time, rest) = said.split_first_chunk::<4>()?;
    rest.iter()
        .all(|b| *b == 0)
        .then(|| u32::from_le_bytes(*time))
}

/// What the conversation is for.
#[derive(Debug, Clone)]
enum Job {
    Read,
    Change(Change),
    Restore,
}

/// Where it stands: which group of keys is asked about, or which report is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Keys(usize),
    Depths(usize),
    Modes(usize),
    Moves(usize),
    /// What the second press does, where it starts, and the guard. A keyboard that does not answer one of these has none of it.
    SecondKeys(usize),
    Seconds(usize),
    Guards(usize),
    Bys(usize),
    Lasts(usize),
    Write(usize),
    Over,
}

/// Reads and changes what the keys do and how they react.
#[derive(Debug)]
pub(in crate::input) struct Keyboard {
    analog: &'static Analog,
    job: Job,
    backup: Option<KeyBackup>,
    /// The firmware that the USB device says it has.
    firmware: Option<u16>,
    step: Step,
    /// Whether the question of this step went out, and its answer is waited for.
    sent: bool,
    /// Whether an answer to an earlier question may still come.
    late: bool,
    questions: u8,
    reads: u8,
    /// As far as it is read.
    values: Values,
    asked: Option<Values>,
    writes: Vec<Write>,
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keyboard {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Option<Self> {
        Some(Self {
            analog: of(model.product)?,
            job,
            backup: backup.cloned(),
            firmware: None,
            step: Step::Keys(0),
            sent: false,
            late: false,
            questions: 0,
            reads: 0,
            values: Values::default(),
            asked: None,
            writes: Vec::new(),
            wrote: false,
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
        let analog = of(model.product).ok_or(NotChanged::Model)?;
        change.check(analog, backup)?;
        Self::new(model, Job::Change(change), Some(backup)).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Option<Self> {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn asking(&self) -> Option<Ask> {
        let sensors = |i: usize| values::group(&values::sensors(), MANY, i);
        match self.step {
            Step::Keys(i) => {
                let keys = values::group(&values::numbers(self.analog), MANY_KEYS, i);
                keys.map(|k| Ask::Keys(LAYER, k))
            }
            Step::SecondKeys(i) => {
                let keys = values::group(&values::sensors(), MANY_KEYS, i);
                keys.map(|k| Ask::Keys(SECOND, k))
            }
            Step::Seconds(i) => sensors(i).map(Ask::Seconds),
            Step::Guards(i) => sensors(i).map(Ask::Guards),
            Step::Bys(i) => sensors(i).map(Ask::Bys),
            Step::Lasts(i) => (i == 0).then_some(Ask::Lasts),
            Step::Depths(i) => sensors(i).map(Ask::Depths),
            Step::Modes(i) => sensors(i).map(Ask::Modes),
            Step::Moves(i) => sensors(i).map(Ask::Moves),
            Step::Write(i) => self.writes.get(i).cloned().map(Ask::Set),
            Step::Over => None,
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

    /// After this step: the next group of keys, or the next question. Nothing is asked twice of one key.
    fn next_step(&mut self) {
        let next = |step: fn(usize) -> Step, i: usize| step(i.saturating_add(1));
        let (more, then) = match self.step {
            Step::Keys(i) => (next(Step::Keys, i), Step::Depths(0)),
            Step::Depths(i) => (next(Step::Depths, i), Step::Modes(0)),
            Step::Modes(i) => (next(Step::Modes, i), Step::Moves(0)),
            Step::Moves(i) => (next(Step::Moves, i), Step::SecondKeys(0)),
            Step::SecondKeys(i) => (next(Step::SecondKeys, i), Step::Seconds(0)),
            Step::Seconds(i) => (next(Step::Seconds, i), Step::Guards(0)),
            Step::Guards(i) => (next(Step::Guards, i), Step::Bys(0)),
            Step::Bys(i) => (next(Step::Bys, i), Step::Lasts(0)),
            Step::Lasts(i) => (next(Step::Lasts, i), Step::Over),
            Step::Write(i) => (next(Step::Write, i), Step::Keys(0)),
            Step::Over => return,
        };
        let writing = matches!(self.step, Step::Write(_));
        self.go_to(more);
        if self.asking().is_none() {
            if writing {
                self.values = Values::default();
            }
            self.go_to(then);
        }
        if self.step == Step::Over {
            self.is_read();
        }
    }

    /// Everything is read.
    fn is_read(&mut self) {
        let now = std::mem::take(&mut self.values);
        if let Some(asked) = self.asked.take() {
            return self.compare(&asked, &now);
        }
        let reading = now.reading(self.analog);
        let asked = match (&self.job, &self.backup) {
            (Job::Read, _) => return self.end(KeyOutcome::Read(reading)),
            (Job::Change(change), Some(backup)) => change.asked(&now, backup),
            (Job::Restore, Some(backup)) => {
                let old = Values::of_backup(backup).ok_or(NotChanged::BadBackup);
                old.map(|old| change::back(&old, &now))
            }
            (Job::Change(_) | Job::Restore, None) => Err(NotChanged::Model),
        };
        match asked {
            Err(why) => self.end(KeyOutcome::Refused(why)),
            Ok(Asked { values, writes }) => {
                self.writes = writes;
                if self.writes.is_empty() {
                    self.compare(&values, &now);
                } else {
                    self.asked = Some(values);
                    self.go_to(Step::Write(0));
                }
            }
        }
    }

    /// The question of this step stays without an answer.
    fn unanswered(&mut self) {
        let deeper = match self.step {
            Step::SecondKeys(_)
            | Step::Seconds(_)
            | Step::Guards(_)
            | Step::Bys(_)
            | Step::Lasts(_) => true,
            Step::Keys(_)
            | Step::Depths(_)
            | Step::Modes(_)
            | Step::Moves(_)
            | Step::Write(_)
            | Step::Over => false,
        };
        let changed = self.wrote && self.writes.iter().any(Write::is_deeper);
        if !deeper || changed {
            return self.end(self.broken_off(ReadError::NoReply));
        }
        self.values.forget_deeper();
        self.go_to(Step::Over);
        self.is_read();
    }

    fn compare(&mut self, asked: &Values, now: &Values) {
        // A keyboard that stopped answering about what was not changed is not one that has something else.
        let asked = asked.as_far_as(now);
        let wrong: Vec<KeyPosition> = asked.differing(now);
        let reading: KeyReading = now.reading(self.analog);
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    /// Takes in an answer; whether it was the one that is waited for.
    fn take(&mut self, said: &[u8]) -> bool {
        let taken = match self.asking() {
            Some(Ask::Keys(layer, keys)) => {
                fields::<6>(&keys, said).map(|f| self.values.take_keys(layer, &f))
            }
            Some(Ask::Seconds(keys)) => {
                fields::<3>(&keys, said).map(|f| self.values.take_seconds(&f))
            }
            Some(Ask::Guards(keys)) => {
                fields::<2>(&keys, said).map(|f| self.values.take_guards(&f))
            }
            Some(Ask::Bys(keys)) => fields::<2>(&keys, said).map(|f| self.values.take_bys(&f)),
            Some(Ask::Lasts) => time(said).map(|t| self.values.lasts = Some(t)),
            Some(Ask::Depths(keys)) => {
                fields::<3>(&keys, said).map(|f| self.values.take_depths(&f))
            }
            Some(Ask::Modes(keys)) => fields::<2>(&keys, said).map(|f| self.values.take_modes(&f)),
            Some(Ask::Moves(keys)) => fields::<2>(&keys, said).map(|f| self.values.take_moves(&f)),
            Some(Ask::Set(_)) | None => None,
        };
        taken.is_some()
    }
}

impl KeyDialog for Keyboard {
    fn hear_firmware(&mut self, firmware: Option<u16>) {
        self.firmware = firmware;
    }

    fn next(&mut self) -> Option<Exchange> {
        let ask = self.asking()?;
        if self.firmware != Some(FIRMWARE) {
            self.end(KeyOutcome::Refused(NotChanged::ReadOnly(OTHER_FIRMWARE)));
            return None;
        }
        if self.sent || self.late {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let Ok(frame) = Frame::steelseries_own(self.analog.product, ask.report()) else {
            self.end(self.broken_off(ReadError::FeatureNotOnModel));
            return None;
        };
        if matches!(ask, Ask::Set(_)) {
            // It is not answered, and never sent twice.
            self.wrote = true;
            self.next_step();
            return Some(Exchange {
                frame: Some(frame),
                wait: TAKES,
                read: false,
            });
        }
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: WAIT,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let said = match report {
            [0, said @ ..] if said.len() == super::REPORT => said,
            _ => &[],
        };
        if !self.sent {
            // Something that came late. It ends when nothing comes any more.
            self.reads = self.reads.saturating_add(1);
            self.late = !report.is_empty();
            if self.reads >= READS && self.late {
                self.end(self.broken_off(ReadError::NoReply));
            }
        } else if self.take(said) {
            self.late = self.questions > 1;
            self.next_step();
        } else {
            self.reads = self.reads.saturating_add(1);
            if !report.is_empty() && self.reads < READS {
                return;
            }
            (self.sent, self.late, self.reads) = (false, true, 0);
            if self.questions >= QUESTIONS {
                self.unanswered();
            }
        }
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NoReply);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
