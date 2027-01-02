//! The second jobs of a magnetic key: last key wins, tap and hold, stays on.
//!
//! Which one a key has is in the low bits of its mode (table 7). What belongs to it is elsewhere: the place of the other key of a pair
//! (table 9), how long a tap is at most (table 5), and what a tap types, in the second layer of the keys.
//!
//! These are stored and read back before the mode is, and when a job is taken off the mode goes first: the firmware takes the row and column of
//! the other key from table 9 without asking whether there is such a key (sharkfin fc754f09, docs/PROTOCOL.md L773-L779), and 255 stands
//! there until somebody writes one.
//!
//! The fourth job, several actions by how deep the key is (mode 2), is in [`super::deep`].
//!
//! What each does, the same in all of these: `GKihlstadius/hallboard` e44694eb, `hallboard/magnet.py` L330-L420, which names the functions of
//! the maker's app (`setSnapKeySimple`, `setMagnetismInfoSimple`, `setKeyConfigSimple`); dniminenn/sharkfin fc754f09, docs/PROTOCOL.md L676-L697 and L755-L779,
//! from the firmware; inarisound/OpenFun60 3f2e28f1, docs/PROTOCOL.md L70-L86; `PlayerintheBUG` e805f865, ui/PROTOCOLLO.md L79-L103.

use dc_core::by_depth::ByDepth;
use dc_core::input_keys::{Counts, JobChange, KeyAction, KeyChange, KeyJob, KeyJobs, KeyPosition};

use super::{
    BY_PRESS, Board, Job, Keys, SET, Write, action, block, board, can_tap, encode, magnetic, place,
};
use super::{deep, trial};
use crate::input::Model;
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RawDepth, RawJob};
use crate::input::trial::{Opened, Trial};

/// The layer that has what a tap types.
pub(super) const TAP_LAYER: u8 = 1;

pub(in crate::input) const TAP_HOLD: u8 = 3;
pub(in crate::input) const STAYS: u8 = 4;
const REPEATS: u8 = 5;
pub(in crate::input) const LAST_WINS: u8 = 7;
/// Several actions by how deep the key is pressed.
pub(in crate::input) const BY_DEPTH: u8 = 2;
/// No numbers of these keyboards: what other makers' pairs are called here.
const THIS: u8 = 0x71;
const OTHER: u8 = 0x72;
const DEEPER: u8 = 0x73;
const NEITHER: u8 = 0x74;
/// The bits of a mode that say which job it is.
const JOB: u8 = 0x7F;

/// How long a tap is at most, in the unit of the keyboard: 1000 ms.
const LONGEST_TAP: u8 = 100;
/// What stands for no other key.
pub(in crate::input) const NOBODY: u8 = 255;

const TAKEN: &str = "this key has a second job already; take that off first";
const OTHER_TAKEN: &str = "the other key has a second job already; take that off first";
const SAME: &str = "a key cannot be a pair with itself";
/// Both keys of a pair are named by their places. No source says what happens when one of them types something else.
const MOVED_KEY: &str = "one of the two keys does something else than what is printed on it, and it is not known how a pair of such \
                         keys works; put it back first";
/// The sources name a key that is held or stays down. What a media key or a key without a function does then is not known.
const NO_KEY: &str = "this key does not type a key now, and it is not known how it works with a second job; put it back first";

/// A model whose second jobs are known, with the firmware versions this counts for.
#[derive(Debug)]
pub(super) struct Known {
    pub(super) id: u32,
    firmware: (u16, u16),
    /// Who says so of this model, and where.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read by a test, so that no model is added without"
        )
    )]
    pub(super) source: &'static str,
}

/// Only models that a source names. The maker's app has one class for all of them, but no source says that every model has these jobs.
///
/// Each source read one version (3.06, 3.09, 4.07 and 5.01), and the versions here are all of the same first number. That is held to be safe for
/// two reasons. These four firmwares, of four models and three first numbers, have the same tables, numbers of modes and layer for them, so another
/// version with one of these first numbers is not expected to have others. And if one has, nothing half-known is left on a key: what belongs to a job is stored and
/// read back before the mode is set, the mode is read back too, and all of it can go back to what was there first. A version with another first number is
/// for "Try it".
pub(super) static KNOWN: &[Known] = &[
    Known {
        id: 2949,
        firmware: (0x0400, 0x0500),
        source: "echtzeit-solutions/monsgeek-akko-linux b9bce32b docs/PROTOCOL.md L500-L526: its firmware 4.07",
    },
    Known {
        id: 2307,
        firmware: (0x0300, 0x0400),
        source: "inarisound/OpenFun60 3f2e28f1 README.md L187 and docs/PROTOCOL.md L70-L86: stored and read back on a real one, 3.06",
    },
    Known {
        id: 4211,
        firmware: (0x0500, 0x0600),
        source: "PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux e805f865 ui/PROTOCOLLO.md L79-L113: the maker's web app and firmware 5.01",
    },
    Known {
        id: 2268,
        firmware: (0x0300, 0x0400),
        source: "dniminenn/sharkfin fc754f09 docs/PROTOCOL.md L650-L779: its firmware 3.09",
    },
];

/// Whether the second jobs of the model `id` with this firmware are known.
pub(super) fn are_known(id: u32, firmware: u16) -> bool {
    KNOWN.iter().any(|k| {
        let (from, to) = k.firmware;
        k.id == id && (from..to).contains(&firmware)
    })
}

/// Whether second jobs can be tried on the model `id` with this firmware: only the maker's app, which has one class for all, says that it has them.
/// The keys that a trial is about must be there.
pub(in crate::input::rongyuan) fn can_try(id: u32, firmware: u16) -> bool {
    let fits = |b: &Board| {
        let has = |name: &&str| b.keys().any(|k| k.1 == *name);
        b.magnetic && b.has_known_units(firmware) && trial::NAMES.iter().all(has)
    };
    !are_known(id, firmware) && board(id).is_some_and(fits)
}

/// The second jobs of the model `id` with this firmware: those that are known, what the person `opened`, and what is tried now.
pub(super) fn kinds(id: u32, firmware: u16, opened: &[Opened], trying: Option<Trial>) -> KeyJobs {
    if are_known(id, firmware) {
        return KeyJobs {
            by_letter: None,
            by_depth: deep::can(id, firmware),
            last_wins: true,
            one_of: None,
            tap_hold: true,
            own_tap_time: false,
            stays: true,
            lets_go: true,
            repeats: true,
            // They were stored and read back on one of them (2307), whose author asks for word from somebody who typed with them (README.md L187).
            not_tried: true,
        };
    }
    if !can_try(id, firmware) {
        return KeyJobs::default();
    }
    let ours = |o: &&Opened| (o.model, o.firmware) == (id, firmware);
    let open =
        |trial| trying == Some(trial) || opened.iter().filter(ours).any(|o| o.trial == trial);
    KeyJobs {
        by_letter: None,
        by_depth: None,
        last_wins: open(Trial::LastWins),
        one_of: None,
        tap_hold: open(Trial::TapHold),
        own_tap_time: false,
        // Never a trial: that a second press lets the key go again is known of the firmware of one model.
        stays: false,
        lets_go: false,
        repeats: false,
        not_tried: false,
    }
}

/// Whether a mode with a second job is one that is set here.
pub(super) fn is_ours(mode: u8) -> bool {
    matches!(
        mode & JOB,
        BY_DEPTH | TAP_HOLD | STAYS | REPEATS | LAST_WINS
    )
}

pub(super) fn is_by_depth(mode: u8) -> bool {
    mode & JOB == BY_DEPTH
}

/// Whether a value may stand in the table of the other keys.
pub(super) fn is_partner(value: u8) -> bool {
    value < 128 || value == NOBODY
}

pub(super) fn is_hold(value: u8) -> bool {
    value <= LONGEST_TAP
}

/// Whether a tap may type these bytes: what a person can choose, or the nothing that is there at first.
pub(super) fn is_tap(value: [u8; 4]) -> bool {
    value == [0; 4] || can_tap(value)
}

/// The mode for a pair of another maker's keyboard.
pub(in crate::input) fn one_of(counts: Counts) -> u8 {
    match counts {
        Counts::This => THIS,
        Counts::Other => OTHER,
        Counts::Deeper => DEEPER,
        Counts::Neither => NEITHER,
    }
}

/// The second job of a key of these keyboards, as it is shown.
pub(in crate::input) fn job(depth: &RawDepth) -> Option<KeyJob> {
    let job = any(depth)?;
    Some(match job {
        KeyJob::OneOf { .. } => KeyJob::Other,
        KeyJob::None
        | KeyJob::LastWins { .. }
        | KeyJob::TapHold { .. }
        | KeyJob::Stays { .. }
        | KeyJob::ByDepth(_)
        | KeyJob::Other => job,
    })
}

/// The second job of a key of any maker, as it is shown.
pub(in crate::input) fn any(depth: &RawDepth) -> Option<KeyJob> {
    let (mode, job) = (depth.mode?, depth.job?);
    let one_of = |counts| match job.partner {
        with @ 0..=127 => KeyJob::OneOf {
            with: with.into(),
            counts,
        },
        128..=255 => KeyJob::Other,
    };
    Some(match mode & JOB {
        0 => KeyJob::None,
        LAST_WINS if job.partner < 128 => KeyJob::LastWins {
            with: job.partner.into(),
        },
        TAP_HOLD if let KeyAction::Key(tap) = action(block(job.tap)) => KeyJob::TapHold {
            tap,
            within: u16::from(job.hold).saturating_mul(10),
        },
        STAYS => KeyJob::Stays { repeats: false },
        REPEATS => KeyJob::Stays { repeats: true },
        THIS => one_of(Counts::This),
        OTHER => one_of(Counts::Other),
        DEEPER => one_of(Counts::Deeper),
        NEITHER => one_of(Counts::Neither),
        _ => KeyJob::Other,
    })
}

/// A job as the keyboard holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Second {
    LastWins(u8),
    TapHold {
        tap: [u8; 4],
        hold: u8,
    },
    Stays {
        repeats: bool,
    },
    ByDepth(ByDepth),
    /// It is taken off.
    Off,
}

impl Second {
    fn of(backup: &KeyBackup, position: u8, change: JobChange) -> Result<Self, NotChanged> {
        Ok(match change {
            JobChange::Off => Self::Off,
            JobChange::Use(KeyJob::LastWins { with }) => {
                let with = place(backup, with)?;
                if with == position {
                    return Err(NotChanged::ReadOnly(SAME));
                }
                Self::LastWins(with)
            }
            JobChange::Use(KeyJob::TapHold { tap, within }) => {
                let fits = KeyJob::TAP_MS.contains(&within) && within.is_multiple_of(10);
                let hold = u8::try_from(within / 10).map_err(|_| NotChanged::NotPossible)?;
                let tap = encode(KeyChange::Key(tap)).filter(|_| fits);
                Self::TapHold {
                    tap: tap.ok_or(NotChanged::NotPossible)?,
                    hold,
                }
            }
            JobChange::Use(KeyJob::Stays { repeats }) => Self::Stays { repeats },
            JobChange::Use(KeyJob::ByDepth(job)) => {
                job.can_be().map_err(|_| NotChanged::NotPossible)?;
                Self::ByDepth(job)
            }
            JobChange::Use(KeyJob::None | KeyJob::OneOf { .. } | KeyJob::Other) => {
                return Err(NotChanged::NotPossible);
            }
        })
    }

    fn mode(self) -> u8 {
        match self {
            Self::LastWins(_) => LAST_WINS,
            Self::TapHold { .. } => TAP_HOLD,
            Self::Stays { repeats: false } => STAYS,
            Self::Stays { repeats: true } => REPEATS,
            Self::ByDepth(_) => BY_DEPTH,
            Self::Off => 0,
        }
    }
}

/// Whether what belongs to a job can be written, so that it can also go back.
fn can_go_back(job: RawJob) -> bool {
    is_partner(job.partner) && is_hold(job.hold) && is_tap(job.tap)
}

/// The writes that make what belongs to the job of `now` that of `to`.
fn tables(to: &RawDepth, now: &RawDepth) -> Vec<Write> {
    let (Some(then), Some(is)) = (to.job, now.job) else {
        return Vec::new();
    };
    let position = to.position;
    let mut writes = deep_tables(to, now);
    let of_jobs = [
        (then.partner != is.partner).then_some(Write::Partner(position, then.partner)),
        (then.hold != is.hold).then_some(Write::Hold(position, then.hold)),
        (then.tap != is.tap).then_some(Write::Tap(position, then.tap)),
    ];
    writes.extend(of_jobs.into_iter().flatten());
    writes
}

/// The same for what belongs to a key that does several things by depth.
fn deep_tables(to: &RawDepth, now: &RawDepth) -> Vec<Write> {
    let (Some(then), Some(is)) = (to.deep, now.deep) else {
        return Vec::new();
    };
    let position = to.position;
    let [third, fourth] = then.types;
    let types = deep::LAYERS.into_iter().zip([third, fourth]).zip(is.types);
    let types = types
        .filter(|((_, then), is)| then != is)
        .map(|((layer, value), _)| Write::Type(layer, position, value));
    let first = (then.first != is.first).then_some(Write::First(position, then.first));
    let does = (then.does != is.does).then_some(Write::Does(position, then.does));
    first.into_iter().chain(does).chain(types).collect()
}

/// What of `backup` must be written next to a keyboard that says `now` because some key has or had a second job, and the places nothing else
/// is written to yet. After it the keyboard is read, and this is asked again.
pub(super) fn back(backup: &KeyBackup, now: &[RawDepth]) -> (Vec<Write>, Vec<u8>) {
    let (mut writes, mut busy) = (Vec::new(), Vec::new());
    for then in backup.depths() {
        let is = now.iter().find(|d| d.position == then.position);
        let Some((is, old)) = is.zip(then.job) else {
            continue;
        };
        let (Some(mode), Some(has), Some(_)) = (then.mode, is.mode, is.job) else {
            continue;
        };
        let place = then.position;
        let differ = tables(then, is);
        let (was_plain, is_plain) = (magnetic::is_plain(mode), magnetic::is_plain(has));
        if (was_plain && is_plain && differ.is_empty()) || (mode == has && differ.is_empty()) {
            continue;
        }
        // What a key does by depth is known only where it was read.
        let read = then.deep.is_some() && is.deep.is_some();
        let known = |m: u8| magnetic::is_plain(m) || is_ours(m) && (read || !is_by_depth(m));
        let deep = then.deep.is_none_or(deep::can_go_back);
        if !can_go_back(old) || !deep || !known(mode) || !known(has) {
            busy.push(place);
        } else if !is_plain {
            writes.push(Write::Mode(place, has & !JOB));
            busy.push(place);
        } else if !differ.is_empty() {
            writes.extend(differ);
            busy.push(place);
        } else if (then.count, then.steps) == (is.count, is.steps) {
            writes.push(Write::Mode(place, mode));
            busy.push(place);
        } else {
            // The depth and the distances go first; its mode is not a matter of rapid trigger alone.
            busy.push(place);
            writes.extend((then.count != is.count).then_some(Write::Depth(*then)));
            writes.extend(super::steps_to(then, is));
        }
    }
    (writes, busy)
}

impl Keys {
    pub(in crate::input) fn change_job(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: JobChange,
    ) -> Result<Self, NotChanged> {
        let place = place(backup, position)?;
        let to = Second::of(backup, place, change)?;
        let job = Job::Second {
            position: place,
            to,
            backup: backup.clone(),
        };
        Ok(Self::new(model, job, Some(backup)))
    }

    /// What the backup and the keyboard have for the key at `position`, when its job can be changed and put back.
    fn both(&self, backup: &KeyBackup, position: u8) -> Result<(RawDepth, RawDepth), NotChanged> {
        let at = |all: &[RawDepth]| all.iter().find(|d| d.position == position).copied();
        let old = at(backup.depths()).ok_or(NotChanged::BadBackup)?;
        let now = at(&self.asked_depths).ok_or(NotChanged::NoSuchKey)?;
        if now.job.is_none() {
            return Err(NotChanged::Model);
        }
        let deep = old.deep.is_none_or(deep::can_go_back);
        if old.mode.is_none() || !old.job.is_some_and(can_go_back) || !deep {
            return Err(NotChanged::NoWayBack);
        }
        Ok((old, now))
    }

    /// Plans the change of a second job: what is written, and what only once that is seen to be there.
    pub(super) fn decide_job(
        &mut self,
        (board, id): (&Board, u32),
        (position, to): (u8, Second),
        backup: &KeyBackup,
        now: &KeyReading,
    ) -> Result<(), NotChanged> {
        let has = has_kind(self.kinds(), to);
        if !has {
            return Err(NotChanged::Model);
        }
        let (old, before) = self.both(backup, position)?;
        let mut pairs = vec![(old, before)];
        match to {
            Second::LastWins(with) => pairs.push(self.both(backup, with)?),
            Second::Off => {
                if let Some(other) = self.other_half(&before) {
                    pairs.push(self.both(backup, other)?);
                }
            }
            Second::TapHold { .. } | Second::Stays { .. } | Second::ByDepth(_) => {}
        }
        for (_, before) in pairs.iter().filter(|_| to != Second::Off) {
            can_have(board, position, before, to, now)?;
        }
        let mut first = Vec::new();
        let mut later = Vec::new();
        for (old, before) in &pairs {
            let mode = before.mode.ok_or(NotChanged::NoWayBack)?;
            let after = job_after(to, position, (old, before), now)?;
            let set = after.mode.filter(|m| *m != mode);
            let set = set.map(|m| Write::Mode(after.position, m));
            let mut moved = tables(&after, before);
            moved.extend((after.count != before.count).then_some(Write::Depth(after)));
            if to == Second::Off {
                first.extend(set);
                later.extend(moved);
            } else {
                first.extend(moved);
                later.extend(set);
            }
            if let Some(asked) = self
                .asked_depths
                .iter_mut()
                .find(|d| d.position == after.position)
            {
                *asked = after;
            }
        }
        let all = first.iter().chain(&later);
        if !all.clone().all(|w| self.takes(id, *w)) {
            return Err(NotChanged::NotPossible);
        }
        if first.is_empty() {
            std::mem::swap(&mut first, &mut later);
        }
        for writes in [&mut first, &mut later] {
            writes.sort_by_key(kind);
        }
        (self.writes, self.later) = (first, later);
        self.store_anyway(id, now);
        if self.writes.is_empty() || board.agrees(&now.raw) {
            Ok(())
        } else {
            Err(NotChanged::OtherPlaces)
        }
    }

    /// The other key of a pair, when both say so.
    fn other_half(&self, key: &RawDepth) -> Option<u8> {
        let pair = |d: &RawDepth| {
            let mode = d.mode.is_some_and(|m| m & JOB == LAST_WINS);
            d.job.filter(|_| mode).map(|j| j.partner)
        };
        let other = pair(key)?;
        let mut all = self.asked_depths.iter();
        let other = all.find(|d| d.position == other)?;
        (pair(other) == Some(key.position)).then_some(other.position)
    }

    /// The first writes of a job are there, or not: a mode is set only when everything that belongs to it was read back, for both keys of a
    /// pair, and what belongs to it goes back only once the key has no job.
    pub(super) fn job_is_ready(&self, now: &KeyReading) -> bool {
        let sets_modes = self.later.iter().any(|w| matches!(w, Write::Mode(..)));
        let mut places = self.later.iter().map(|w| match w {
            Write::Mode(p, _)
            | Write::Partner(p, _)
            | Write::Hold(p, _)
            | Write::Tap(p, _)
            | Write::Rapid(p, _)
            | Write::Bottom(p, _)
            | Write::LetGo(p, _)
            | Write::Top(p, _)
            | Write::First(p, _)
            | Write::Does(p, _)
            | Write::Type(_, p, _)
            | Write::Step(_, p, _) => *p,
            Write::Key(key) => key.position,
            Write::Depth(depth) => depth.position,
        });
        places.all(|place| {
            let at = |all: &[RawDepth]| all.iter().find(|d| d.position == place).copied();
            let Some((is, asked)) = at(&now.raw_depths).zip(at(&self.asked_depths)) else {
                return false;
            };
            if sets_modes {
                (is.job, is.deep, is.count) == (asked.job, asked.deep, asked.count)
                    && is.mode.is_some_and(magnetic::is_plain)
            } else {
                is.mode == asked.mode
            }
        })
    }

    /// The bytes that belong to the second job of the key at `place`; `None` where that is not read.
    pub(super) fn raw_job(&self, place: u8) -> Option<RawJob> {
        let at = usize::from(place);
        let [partners, holds, taps] = &self.seconds;
        let (taps, _) = taps.as_chunks::<4>();
        Some(RawJob {
            partner: *partners.get(at)?,
            hold: *holds.get(at)?,
            tap: *taps.get(at)?,
        })
    }
}

fn has_kind(kinds: KeyJobs, to: Second) -> bool {
    match to {
        Second::LastWins(_) => kinds.last_wins,
        Second::TapHold { .. } => kinds.tap_hold,
        Second::Stays { .. } => kinds.stays,
        Second::ByDepth(job) => kinds.by_depth.is_some_and(|can| can.fits(job.points)),
        Second::Off => true,
    }
}

/// What a key that says `before` should say once the one at `position` has the job `to`; `old` is what the backup has for it.
fn job_after(
    to: Second,
    position: u8,
    (old, before): (&RawDepth, &RawDepth),
    now: &KeyReading,
) -> Result<RawDepth, NotChanged> {
    let mode = before.mode.ok_or(NotChanged::NoWayBack)?;
    let deep = is_by_depth(mode);
    Ok(match to {
        Second::Off if magnetic::is_plain(mode) => *before,
        Second::Off if !is_ours(mode) || deep && before.deep.is_none() => {
            return Err(NotChanged::ReadOnly(BY_PRESS));
        }
        Second::Off => RawDepth {
            mode: Some(mode & !JOB),
            job: old.job,
            deep: old.deep.or(before.deep),
            // Its second point was the depth of the key.
            count: if deep { old.count } else { before.count },
            ..*before
        },
        Second::ByDepth(job) => {
            let own = deep::own(&now.raw, position).ok_or(NotChanged::NoSuchKey)?;
            RawDepth {
                mode: Some(mode | to.mode()),
                ..deep::with(before, own, &job)?
            }
        }
        Second::LastWins(_) | Second::TapHold { .. } | Second::Stays { .. } => {
            let other = if before.position == position {
                to
            } else {
                Second::LastWins(position)
            };
            with_job(before, mode, other)
        }
    })
}

/// Whether the key that says `before` can have a job, or be the other key of the one at `position`.
fn can_have(
    board: &Board,
    position: u8,
    before: &RawDepth,
    to: Second,
    now: &KeyReading,
) -> Result<(), NotChanged> {
    let place = before.position;
    if !before.mode.is_some_and(magnetic::is_plain) {
        let which = if place == position {
            TAKEN
        } else {
            OTHER_TAKEN
        };
        return Err(NotChanged::ReadOnly(which));
    }
    let block = now.raw.iter().find(|k| k.position == place);
    let block = block.ok_or(NotChanged::NoSuchKey)?.block;
    let why = match to {
        Second::LastWins(_) if !board.types(place, block) => MOVED_KEY,
        Second::TapHold { .. } | Second::Stays { .. } | Second::ByDepth(_)
            if !matches!(action(block), KeyAction::Key(_)) =>
        {
            NO_KEY
        }
        Second::LastWins(_)
        | Second::TapHold { .. }
        | Second::Stays { .. }
        | Second::ByDepth(_)
        | Second::Off => return Ok(()),
    };
    Err(NotChanged::ReadOnly(why))
}

/// Writes of one kind stay together: the last of them says to store.
fn kind(write: &Write) -> u8 {
    match write {
        Write::Key(_)
        | Write::Depth(_)
        | Write::Rapid(..)
        | Write::Step(..)
        | Write::Bottom(..)
        | Write::LetGo(..)
        | Write::Top(..) => 0,
        Write::Tap(..) => 1,
        Write::Partner(..) => 2,
        Write::Hold(..) => 3,
        Write::First(..) => 4,
        Write::Does(..) => 5,
        Write::Type(..) => 6,
        Write::Mode(..) => 7,
    }
}

/// A key that says `before`, with the job `to` as well.
fn with_job(before: &RawDepth, mode: u8, to: Second) -> RawDepth {
    let job = before.job.map(|job| match to {
        Second::LastWins(partner) => RawJob { partner, ..job },
        Second::TapHold { tap, hold } => RawJob { hold, tap, ..job },
        Second::Stays { .. } | Second::ByDepth(_) | Second::Off => job,
    });
    RawDepth {
        mode: Some(mode | to.mode()),
        job,
        ..*before
    }
}

/// The report that sets what a tap of one key types. As the one of a key, in another layer.
pub(super) fn set_tap(profile: u8, position: u8, store: bool, value: [u8; 4]) -> Vec<u8> {
    set_layer(TAP_LAYER, (profile, position), store, value)
}

/// The same for the third or the fourth layer.
pub(super) fn set_layer(
    layer: u8,
    (profile, position): (u8, u8),
    store: bool,
    value: [u8; 4],
) -> Vec<u8> {
    let head = [SET, profile, position, 0, 0, u8::from(store), layer];
    let check = !head.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
    let mut report = head.to_vec();
    report.push(check);
    report.extend(value);
    report.resize(super::REPORT, 0);
    report
}
