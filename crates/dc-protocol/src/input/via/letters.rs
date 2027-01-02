//! Pairs of keys of which one counts while both are held, on Keychron and Lemokey keyboards with ordinary switches. The maker calls it Snap
//! Click.
//!
//! derived-upstream, facts only: the firmware the maker published, `Keychron/qmk_firmware` 57e682ca (GPL-2.0-or-later),
//! `keyboards/keychron/common/snap_click/snap_click.c` and `keychron_raw_hid.h` L49-L83. `more.txt` has the keyboards that are built with it. No
//! keyboard was read.
//!
//! A pair counts by letter and not by place: every key that types one of the two belongs to it, in every layer. The keyboard says how many
//! pairs it has room for. A change is taken at once and is lost without power until all pairs are stored. So the order is: read the keys and
//! all pairs, write, read all pairs again, and store them only when every byte is what it should be. Whether they were stored the
//! keyboard does not say.

use dc_core::ReadError;
use dc_core::input_keys::{Counts, JobChange, KeyJob, KeyJobs, KeyPosition, PairRoom, PairWays};

use super::keychron::{self, More};
use super::keymap::{Keys, ids, plain_code, position};
use super::{Ask, Outcome, Question};
use crate::input::Exchange;
use crate::input::keys::{KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged, RawKey};

const SAME: &str = "a pair needs two different letters";
const NO_KEY: &str = "only a key that types one plain key can belong to a pair";
const TAKEN: &str = "this key has a second job already; take that off first";
const OTHER_TAKEN: &str = "the other key has a second job already; take that off first";
const NOT_OURS: &str =
    "this key belongs to a pair of another kind, or to several; change that in Keychron Launcher";
const NOT_THIS: &str = "this key is not changed from here";
const NO_ROOM: &str = "this keyboard has no room for another pair; take one off first";

/// The most pairs a keyboard is believed to have; those that are published have 20.
const MOST: u8 = 80;
/// The most in one message.
pub(super) const PIECE: u8 = 9;
/// The kinds: an ordinary pair that this program does not offer, and the four that it does.
const LAST: u8 = 2;
const FIRST: u8 = 3;
const SECOND: u8 = 4;
const NEITHER: u8 = 5;

/// A kind, and the numbers of the two keys. All 0: there is none.
pub(super) type Pair = [u8; 3];

/// Whether the keyboard takes these bytes for a pair.
pub(super) fn is_sound([kind, one, other]: Pair) -> bool {
    match kind {
        0 => one == 0 && other == 0,
        1..=NEITHER => one != 0 && other != 0,
        _ => false,
    }
}

/// Whether the keyboard with these ids has such pairs.
pub(in crate::input) fn is(ids: (u16, u16)) -> bool {
    keychron::has_letter(ids, 'c')
}

/// All pairs in the bytes of a copy; `None` when they are none.
fn stored(bytes: &[u8]) -> Option<Vec<Pair>> {
    let (pairs, []) = bytes.as_chunks::<3>() else {
        return None;
    };
    let whole = (1..=usize::from(MOST)).contains(&pairs.len());
    (whole && pairs.iter().all(|p| is_sound(*p))).then(|| pairs.to_vec())
}

/// Whether a copy of such a keyboard can have these bytes. One from before they were kept has none.
pub(in crate::input) fn is_whole(bytes: &[u8]) -> bool {
    bytes.is_empty() || stored(bytes).is_some()
}

/// The keys that type one plain key, with its number.
fn letters(reading: &KeyReading) -> Vec<(KeyPosition, u8)> {
    let there = |at: KeyPosition| reading.offers.iter().any(|o| o.position == at);
    let place = |key: &RawKey| reading.layout.map(|l| position(l, key));
    let all = reading.raw.iter();
    let all = all.filter_map(|k| Some((place(k)?, plain_code(k)?)));
    all.filter(|(at, _)| there(*at)).collect()
}

/// What each key has of these pairs.
fn jobs(pairs: &[Pair], reading: &KeyReading) -> Vec<(KeyPosition, KeyJob)> {
    let letters = letters(reading);
    let of = |(at, letter): &(KeyPosition, u8)| {
        let mut mine = pairs
            .iter()
            .filter(|p| p[0] != 0 && p[1..].contains(letter));
        let pair = *mine.next()?;
        let known = || {
            let [kind, one, other] = pair;
            let partner = if one == *letter { other } else { one };
            let mut with = letters.iter().filter(|(_, l)| *l == partner);
            let with = with.next().filter(|_| one != other)?.0;
            job(kind, one == *letter, with)
        };
        let known = if mine.next().is_none() { known() } else { None };
        Some((*at, known.unwrap_or(KeyJob::Other)))
    };
    letters.iter().filter_map(of).collect()
}

/// What a pair of this kind is, seen from its first key or from the other one.
fn job(kind: u8, from_first: bool, with: KeyPosition) -> Option<KeyJob> {
    let counts = match kind {
        LAST => return Some(KeyJob::LastWins { with }),
        FIRST => Counts::This,
        SECOND => Counts::Other,
        NEITHER => Counts::Neither,
        _ => return None,
    };
    let counts = if from_first { counts } else { counts.turned() };
    Some(KeyJob::OneOf { with, counts })
}

/// The number of the kind, seen from the first key. `None` for one that needs magnetic keys, or is none of a pair.
fn kind(job: KeyJob, from_first: bool) -> Option<u8> {
    let counts = match job {
        KeyJob::LastWins { .. } => return Some(LAST),
        KeyJob::OneOf { counts, .. } if from_first => counts,
        KeyJob::OneOf { counts, .. } => counts.turned(),
        KeyJob::None
        | KeyJob::TapHold { .. }
        | KeyJob::Stays { .. }
        | KeyJob::ByDepth(_)
        | KeyJob::Other => {
            return None;
        }
    };
    match counts {
        Counts::This => Some(FIRST),
        Counts::Other => Some(SECOND),
        Counts::Neither => Some(NEITHER),
        Counts::Deeper => None,
    }
}

/// The keys whose pair is not as in the copy, each with what it would have by that.
pub(in crate::input) fn changed(copy: &[u8], now: &KeyReading) -> Vec<(KeyPosition, KeyJob)> {
    let Some((then, is)) = stored(copy).zip(stored(&now.stored)) else {
        return Vec::new();
    };
    let (then, is) = (jobs(&then, now), jobs(&is, now));
    let of = |all: &[(KeyPosition, KeyJob)], at| {
        let mut all = all.iter();
        all.find(|(p, _)| *p == at).map_or(KeyJob::None, |j| j.1)
    };
    // Of the keys that type the same one stands for all: the first.
    let mut told = Vec::new();
    let mut all = letters(now);
    all.retain(|(_, letter)| {
        let new = !told.contains(letter);
        told.push(*letter);
        new
    });
    let all = all.into_iter().map(|(at, _)| at);
    all.filter(|at| of(&then, *at) != of(&is, *at))
        .map(|at| (at, of(&then, at)))
        .collect()
}

/// One pair to be written, and all as they are then.
type Asked = (Vec<u8>, Vec<Pair>);

/// What is written so that the key at `position` has `change`.
fn plan(
    now: &[Pair],
    position: KeyPosition,
    change: JobChange,
    reading: &KeyReading,
) -> Result<Asked, NotChanged> {
    let letters = letters(reading);
    let letter = |at: KeyPosition| {
        let mut offers = reading.offers.iter();
        let offer = offers.find(|o| o.position == at);
        let offer = offer.ok_or(NotChanged::NoSuchKey)?;
        if offer.read_only.is_some() {
            return Err(NotChanged::ReadOnly(NOT_THIS));
        }
        let found = letters.iter().find(|(p, _)| *p == at);
        found.map(|l| l.1).ok_or(NotChanged::ReadOnly(NO_KEY))
    };
    let one = letter(position)?;
    let with = |letter: u8| {
        let all = (0..u8::MAX).zip(now);
        all.filter(move |(_, p)| p[0] != 0 && p[1..].contains(&letter))
            .map(|(place, pair)| (place, *pair))
    };
    let (place, new) = match change {
        JobChange::Off => {
            let mut mine = with(one);
            match (mine.next(), mine.next()) {
                (None, _) => return Ok((Vec::new(), now.to_vec())),
                (Some((place, [LAST..=NEITHER, ..])), None) => (place, [0; 3]),
                (Some(_), _) => return Err(NotChanged::ReadOnly(NOT_OURS)),
            }
        }
        JobChange::Use(job) => {
            let other = letter(job.partner().ok_or(NotChanged::NotPossible)?)?;
            if one == other {
                return Err(NotChanged::ReadOnly(SAME));
            }
            let (mine, theirs): (Vec<_>, Vec<_>) = (with(one).collect(), with(other).collect());
            let same = match (mine.as_slice(), theirs.as_slice()) {
                ([a], [b]) if a == b && a.1[0] >= LAST => Some(*a),
                ([], []) => None,
                ([], _) => return Err(NotChanged::ReadOnly(OTHER_TAKEN)),
                _ => return Err(NotChanged::ReadOnly(TAKEN)),
            };
            // The same two keys in another way: the pair stays where it is, with its first key first.
            let (place, [_, first, second]) = if let Some(same) = same {
                same
            } else {
                let mut empty = (0..u8::MAX).zip(now).filter(|(_, p)| **p == [0; 3]);
                let empty = empty.next().ok_or(NotChanged::ReadOnly(NO_ROOM))?;
                (empty.0, [0, one, other])
            };
            let kind = kind(job, first == one).ok_or(NotChanged::NotPossible)?;
            (place, [kind, first, second])
        }
    };
    let mut asked = now.to_vec();
    let pair = asked.get_mut(usize::from(place));
    let pair = pair.ok_or(NotChanged::NoSuchKey)?;
    let writes = if *pair == new {
        Vec::new()
    } else {
        vec![place]
    };
    *pair = new;
    Ok((writes, asked))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    /// Only what the keys do is read or changed; the pairs are read.
    Keys,
    Change(KeyPosition, JobChange),
    Restore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The other conversation, about what the keys do.
    Keys,
    Which,
    Room,
    /// The pairs from this one on.
    Pairs,
    Write(usize),
    Store,
    Over,
}

/// Reads and changes a keyboard that has such pairs: first what its keys do, as any keyboard with VIA, then the pairs.
#[derive(Debug)]
pub(in crate::input) struct Letters {
    keys: Keys,
    job: Job,
    /// The pairs of the copy, and whether the last change was cut off.
    copy: Option<Vec<Pair>>,
    cut_off: bool,
    step: Step,
    question: Option<Question>,
    room: u8,
    pairs: Vec<Pair>,
    asked: Vec<Pair>,
    writes: Vec<u8>,
    /// Whether a pair was written.
    wrote: bool,
    /// What the other conversation said.
    said: Option<KeyOutcome>,
    outcome: Option<KeyOutcome>,
}

impl Letters {
    fn new(keys: Keys, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            keys,
            job,
            copy: backup.and_then(|b| stored(b.stored())),
            cut_off: backup.is_some_and(KeyBackup::is_cut_off),
            step: Step::Keys,
            question: None,
            room: 0,
            pairs: Vec::new(),
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
            said: None,
            outcome: None,
        }
    }

    /// Reads, or changes what a key does, which `keys` makes.
    pub(in crate::input) fn with(keys: Keys) -> Self {
        Self::new(keys, Job::Keys, None)
    }

    pub(in crate::input) fn change(
        backup: &KeyBackup,
        position: KeyPosition,
        change: JobChange,
    ) -> Result<Self, NotChanged> {
        let ids = ids(backup.layout()).filter(|ids| is(*ids));
        let keys = Keys::read(ids.ok_or(NotChanged::Model)?);
        let new = Self::new(keys, Job::Change(position, change), Some(backup));
        if let JobChange::Use(job) = change {
            kind(job, true).ok_or(NotChanged::NotPossible)?;
        }
        new.copy
            .is_some()
            .then_some(new)
            .ok_or(NotChanged::NoWayBack)
    }

    pub(in crate::input) fn restore(keys: Keys, backup: &KeyBackup) -> Self {
        Self::new(keys, Job::Restore, Some(backup))
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.step = Step::Over;
        self.question = None;
        self.outcome = Some(outcome);
    }

    fn ask(&mut self, step: Step, more: More) {
        self.step = step;
        self.question = Some(Question::new(Ask::More(more)));
    }

    /// What the other conversation read, when it did.
    fn reading(&mut self) -> Option<&mut KeyReading> {
        match self.said.as_mut()? {
            KeyOutcome::Read(reading)
            | KeyOutcome::Confirmed(reading)
            | KeyOutcome::NotStored(reading)
            | KeyOutcome::Differs(reading, _) => Some(reading),
            KeyOutcome::NotRead(_)
            | KeyOutcome::Refused(_)
            | KeyOutcome::OtherChanged(..)
            | KeyOutcome::NotConfirmed(_) => None,
        }
    }

    /// The other conversation is over.
    fn keys_are(&mut self) {
        self.said = Some(self.keys.outcome());
        if self.reading().is_some() {
            self.ask(Step::Which, More::Which);
        } else {
            self.end(self.keys.outcome());
        }
    }

    /// The pairs were not read, or it has none.
    fn no_pairs(&mut self, error: ReadError) {
        let said = self.said.take();
        self.end(match (self.job, said) {
            _ if self.wrote => KeyOutcome::NotConfirmed(error),
            (Job::Change(..), _) | (_, None) => KeyOutcome::NotRead(error),
            // What the keys do is known all the same.
            (Job::Keys | Job::Restore, Some(said)) => said,
        });
    }

    fn after(&mut self, outcome: &Outcome) {
        let error = match outcome {
            Outcome::Silent => ReadError::NoReply,
            Outcome::Values(_) | Outcome::Refused => ReadError::NotReported,
        };
        let taken = match outcome {
            Outcome::Values(values) => values.strip_prefix(&[0]),
            Outcome::Refused | Outcome::Silent => None,
        };
        match (self.step, taken) {
            (Step::Which, _) if keychron::has_pairs(outcome) => self.ask(Step::Room, More::Room),
            (Step::Room, Some([room, ..])) if (1..=MOST).contains(room) => {
                self.room = *room;
                self.read_pairs();
            }
            (Step::Pairs, Some(values)) => {
                let count = usize::from(self.piece().1);
                let (pairs, _) = values.as_chunks::<3>();
                self.pairs.extend(pairs.iter().take(count).map(|p| {
                    // Without a kind the keyboard does not look at the rest.
                    if p[0] == 0 { [0; 3] } else { *p }
                }));
                self.next_piece();
            }
            // Whatever it says to a change, only the pairs count.
            (Step::Write(index), _) => self.write(index.saturating_add(1)),
            (Step::Store, Some(_)) => {
                let done = self.reading().cloned().map(KeyOutcome::Confirmed);
                self.end(done.unwrap_or(KeyOutcome::NotConfirmed(error)));
            }
            (Step::Which | Step::Room | Step::Pairs | Step::Store, _) => self.no_pairs(error),
            (Step::Keys | Step::Over, _) => {}
        }
    }

    /// The next pairs: from which on, and how many.
    fn piece(&self) -> (u8, u8) {
        let from = u8::try_from(self.pairs.len()).unwrap_or(u8::MAX);
        (from, self.room.saturating_sub(from).min(PIECE))
    }

    fn read_pairs(&mut self) {
        self.pairs.clear();
        self.next_piece();
    }

    fn next_piece(&mut self) {
        match self.piece() {
            (_, 0) if !self.pairs.iter().all(|p| is_sound(*p)) => {
                self.no_pairs(ReadError::InvalidValue {
                    what: "pairs of keys",
                    raw: 0,
                });
            }
            (_, 0) if self.wrote => self.compare(),
            (_, 0) => self.decide(),
            (from, count) => self.ask(Step::Pairs, More::Pairs(from, count)),
        }
    }

    /// Adds the pairs to what was read of the keys.
    fn tell(&mut self) {
        let pairs = self.pairs.clone();
        let free = pairs.iter().filter(|p| **p == [0; 3]).count();
        let room = PairRoom {
            all: self.room,
            free: u8::try_from(free).unwrap_or(u8::MAX),
        };
        if let Some(reading) = self.reading() {
            reading.letter_jobs = jobs(&pairs, reading);
            reading.stored = pairs.concat();
            reading.jobs = KeyJobs {
                last_wins: true,
                one_of: Some(PairWays::Known),
                by_letter: Some(room),
                not_tried: true,
                ..KeyJobs::default()
            };
        }
    }

    /// The pairs were read for the first time.
    fn decide(&mut self) {
        self.tell();
        let whole = matches!(
            self.said,
            Some(KeyOutcome::Read(_) | KeyOutcome::Confirmed(_))
        );
        let pairs = self.pairs.clone();
        let copy = self.copy.clone().filter(|c| c.len() == pairs.len());
        let plan = match (self.job, copy) {
            (Job::Change(position, change), Some(_)) => {
                self.reading().map_or(Err(NotChanged::Model), |reading| {
                    plan(&pairs, position, change, reading)
                })
            }
            (Job::Change(..), None) => Err(NotChanged::NoWayBack),
            (Job::Restore, Some(copy)) if whole => {
                let all = (0..u8::MAX).zip(copy.iter().zip(&pairs));
                let writes = all.filter(|(_, (then, is))| then != is).map(|(n, _)| n);
                Ok((writes.collect(), copy))
            }
            (Job::Keys | Job::Restore, _) => Ok((Vec::new(), pairs)),
        };
        match plan {
            Err(why) => self.end(KeyOutcome::Refused(why)),
            Ok((writes, asked)) => {
                let idle = writes.is_empty();
                (self.writes, self.asked) = (writes, asked);
                if !idle {
                    self.write(0);
                } else if self.cut_off && whole {
                    // They are as they should be, and may not be stored.
                    self.store();
                } else {
                    let said = self.said.take();
                    self.end(said.unwrap_or(KeyOutcome::NotRead(ReadError::NotReported)));
                }
            }
        }
    }

    fn write(&mut self, index: usize) {
        self.wrote = true;
        let place = self.writes.get(index).copied();
        let pair = place.and_then(|p| Some((p, *self.asked.get(usize::from(p))?)));
        match pair {
            Some((place, pair)) => self.ask(Step::Write(index), More::SetPair(place, pair)),
            None => self.read_pairs(),
        }
    }

    fn store(&mut self) {
        self.wrote = true;
        self.ask(Step::Store, More::StorePairs);
    }

    /// The pairs were read after the change. Nothing is stored that is not what was asked for.
    fn compare(&mut self) {
        self.tell();
        if self.pairs == self.asked {
            return self.store();
        }
        let differ = self.pairs.iter().zip(&self.asked).filter(|(a, b)| a != b);
        let wrong: Vec<u8> = differ.flat_map(|(a, b)| [a[1], a[2], b[1], b[2]]).collect();
        let end = self.reading().map(|reading| {
            let keys = letters(reading).into_iter();
            let keys = keys.filter(|(_, letter)| wrong.contains(letter));
            KeyOutcome::Differs(reading.clone(), keys.map(|k| k.0).collect())
        });
        self.end(end.unwrap_or(KeyOutcome::NotConfirmed(ReadError::NotReported)));
    }
}

impl KeyDialog for Letters {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            match self.step {
                Step::Over => return None,
                Step::Keys => {
                    if let Some(exchange) = self.keys.next() {
                        return Some(exchange);
                    }
                    self.keys_are();
                }
                Step::Which | Step::Room | Step::Pairs | Step::Write(_) | Step::Store => {
                    if let Some(exchange) = self.question.as_mut()?.next() {
                        return Some(exchange);
                    }
                    self.after(&Outcome::Silent);
                }
            }
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Keys {
            return self.keys.answer(report);
        }
        let outcome = self.question.as_mut().and_then(|q| q.answer(report));
        if let Some(outcome) = outcome {
            self.after(&outcome);
        }
    }

    /// From the first write of a pair until they are stored.
    fn is_in_a_round(&self) -> bool {
        self.wrote && matches!(self.step, Step::Write(_) | Step::Pairs | Step::Store)
    }

    fn outcome(&self) -> KeyOutcome {
        match (&self.outcome, &self.said) {
            (Some(outcome), _) => outcome.clone(),
            (None, _) if self.wrote => KeyOutcome::NotConfirmed(ReadError::NotReadYet),
            (None, None) => self.keys.outcome(),
            // It was broken off after a key was changed, or before a pair was.
            (None, Some(KeyOutcome::Confirmed(_))) => {
                KeyOutcome::NotConfirmed(ReadError::NotReadYet)
            }
            (None, Some(_)) => KeyOutcome::NotRead(ReadError::NotReadYet),
        }
    }
}

#[cfg(test)]
mod tests;
