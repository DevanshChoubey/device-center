//! Ready sets for games: how deep a few keys must go, and rapid trigger, in one step. The numbers are ours, not those of a maker
//! (design/mock/NOTES.md, "Ready sets for games"), and nobody measured which are best.
//!
//! Nothing here speaks to a keyboard in a way of its own: a set is a few of the usual changes ([`InputDevices::set_depths`]), each read back. Before the
//! first of them, what every key of the set has now is saved on the disk, byte for byte as the keyboard said it. From that each key gets its own old
//! value again, also when the keyboard stopped answering in the middle. A second set keeps what was saved, and adds only the keys that are new.

use std::path::{Path, PathBuf};

use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::keys::{self, KeyBackup, KeyReading, NotChanged};
use serde::{Deserialize, Serialize};

use super::backups::{Backups, Failure};
use super::check::ChangeNote;
use super::keys::{not_changed, not_kept, refused};
use super::settings::Desk;
use super::{
    DepthChange, Family, InputDevices, InputKeys, KeyDepth, KeyMemory, KeyOffer, KeyPosition,
    KeyRequest, KeySet, Known, PressDepth, RapidDistances, RapidMove, RapidMoves, whole,
};
use crate::{ApiError, Ticket, WriteOutcome};

const FOLDER: &str = "ready-sets";
const LOCK: &str = "lock";
/// More changes than any set needs.
const MOST_STEPS: usize = 8;
/// A keyboard with finer or coarser steps gives back a number that is not quite the one that was asked for, in thousandths of a millimetre.
const NEAR: u32 = 50;

const NO_KEYS: &str = "none of the keys of this set can be changed on this keyboard";
const FOLLOWS_PROFILE: &str =
    "the keys of this keyboard can follow the depth of its profile, and a ready set would end that";
const NO_WAY_BACK: &str = "what it has now could not be put back from here";
const NO_RAPID: &str = "this keyboard has none that Device Center can change";
const NOT_FOR_ALL: &str = "not every key of the set can have it";
const NOTHING_SAVED: &str = "no ready set is in use, so there is nothing to put back";
const ANOTHER: &str = "another Device Center changes the keys right now; try again in a moment";
const NOT_SAVED: &str =
    "what the keys have now could not be saved on this computer, so nothing was changed";

/// Three starting points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReadySet {
    /// W A S D early, and let go at once.
    QuickSteps,
    /// D F J K alike, and ready again fast.
    OnTheBeat,
    /// Every key deep, without rapid trigger.
    NoSlips,
}

impl ReadySet {
    /// Each of them, in the order they are shown.
    pub const ALL: [Self; 3] = [Self::QuickSteps, Self::OnTheBeat, Self::NoSlips];

    /// Where its keys are to count as pressed.
    #[must_use]
    pub const fn depth(self) -> PressDepth {
        PressDepth(match self {
            Self::QuickSteps => 80,
            Self::OnTheBeat => 100,
            Self::NoSlips => 260,
        })
    }

    /// How far they are to move for rapid trigger, down and up; `None`: it is to be off.
    #[must_use]
    pub const fn moves(self) -> Option<PressDepth> {
        match self {
            Self::QuickSteps => Some(PressDepth(30)),
            Self::OnTheBeat => Some(PressDepth(50)),
            Self::NoSlips => None,
        }
    }

    /// What is printed on its keys; `None`: every key.
    #[must_use]
    pub const fn letters(self) -> Option<[&'static str; 4]> {
        match self {
            Self::QuickSteps => Some(["W", "A", "S", "D"]),
            Self::OnTheBeat => Some(["D", "F", "J", "K"]),
            Self::NoSlips => None,
        }
    }
}

/// What a set would do to one keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyPlan {
    /// Its keys.
    pub keys: KeySet,
    /// The depth each of them gets: that of the set, or the nearest one that the keyboard has.
    pub depth: PressDepth,
    /// How rapid trigger will be; `Err`: it stays as it is, for this reason.
    pub rapid: Result<RapidGoal, &'static str>,
    /// The keys that would belong to it and stay as they are, each with the reason. The Fn key is not among them.
    pub left_out: Vec<(KeyPosition, String)>,
}

/// How rapid trigger is to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RapidGoal {
    /// On, with this distance down and up.
    On(PressDepth),
    /// Off.
    Off,
}

/// The set that is in use, or was begun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyState {
    /// Which one.
    pub set: ReadySet,
    /// When it was asked for.
    pub at: Timestamp,
    /// Its keys.
    pub keys: KeySet,
    /// Those of them that are not as the set has them, by what the keyboard said last.
    pub missing: KeySet,
    /// Whether the keyboard confirmed all of it once. If so, what is missing was changed after it.
    pub whole: bool,
    /// What each key had before, also those of a set that was in use before this one.
    pub before: Vec<KeyDepth>,
}

/// What a set asks of its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Goal {
    depth: PressDepth,
    /// `None`: it stays as it is.
    rapid: Option<RapidGoal>,
}

/// What some keys had, byte for byte and to be shown.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Saved {
    keys: Vec<KeyDepth>,
    all: KeyBackup,
}

impl Saved {
    fn positions(&self) -> Vec<KeyPosition> {
        self.keys.iter().map(|k| k.position).collect()
    }
}

/// The file of one profile of one keyboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Note {
    set: ReadySet,
    at: Timestamp,
    goal: Goal,
    keys: Vec<KeyPosition>,
    whole: bool,
    /// The keys of the first set first.
    saved: Vec<Saved>,
}

/// Where these files are.
#[derive(Debug, Clone)]
pub(super) struct ReadyNotes(PathBuf);

impl ReadyNotes {
    /// Beside the copies of the keys.
    fn beside(backups: &Backups) -> Self {
        Self(backups.beside(FOLDER))
    }

    fn name(id: DeviceId, profile: u8) -> String {
        format!("{id}-{profile}.json")
    }

    fn load(&self, id: DeviceId, profile: u8) -> Result<Option<Note>, Failure> {
        let bytes = whole::read(&self.0, &Self::name(id, profile))?;
        let note = bytes.map(|b| serde_json::from_slice(&b));
        note.transpose().map_err(|_| Failure::Unreadable)
    }

    fn save(&self, id: DeviceId, profile: u8, note: &Note) -> Result<(), ApiError> {
        let bytes = serde_json::to_vec(note).map_err(|_| refused(NOT_SAVED))?;
        let written = whole::write(&self.0, &Self::name(id, profile), &bytes);
        written.map_err(|failure| {
            tracing::warn!(?failure, "the note of a ready set was not written");
            refused(NOT_SAVED)
        })
    }

    fn forget(&self, id: DeviceId, profile: u8) {
        if let Err(error) = std::fs::remove_file(Path::new(&self.0).join(Self::name(id, profile))) {
            tracing::warn!(kind = ?error.kind(), "the note of a ready set was not removed");
        }
    }

    fn lock(&self) -> Result<std::fs::File, ApiError> {
        match whole::lock(&self.0, LOCK) {
            Ok(Some(lock)) => Ok(lock),
            Ok(None) => Err(refused(ANOTHER)),
            Err(failure) => {
                tracing::warn!(?failure, "the notes of ready sets were not locked");
                Err(refused(NOT_SAVED))
            }
        }
    }
}

/// What is printed on a key, by its name: "W", "Layer 1, W" or "Layer 1, row 2, column 3: W".
fn printed(offer: &KeyOffer) -> &str {
    let name = match offer.name.strip_prefix("Layer ") {
        Some(rest) => rest.split_once(", ").map_or(rest, |(_, name)| name),
        None => &offer.name,
    };
    name.split_once(": ").map_or(name, |(_, label)| label)
}

fn is_near(a: u32, b: PressDepth) -> bool {
    a.abs_diff(u32::from(b.0).saturating_mul(10)) < NEAR
}

/// Whether both distances are this one.
fn moves_are(moves: Option<RapidMoves>, goal: PressDepth) -> bool {
    let is = |m: RapidMove| is_near(m.thousandths(), goal);
    moves.is_some_and(|m| is(m.press) && is(m.release))
}

impl Goal {
    fn of(plan: &ReadyPlan) -> Self {
        Self {
            depth: plan.depth,
            rapid: plan.rapid.ok(),
        }
    }

    fn deep_enough(self, key: &KeyDepth) -> bool {
        is_near(u32::from(key.press.0).saturating_mul(10), self.depth)
    }

    fn has(self, key: &KeyDepth) -> bool {
        let rapid = match self.rapid {
            None => true,
            Some(RapidGoal::Off) => !key.rapid,
            Some(RapidGoal::On(moves)) => key.rapid && moves_are(key.moves, moves),
        };
        rapid && self.deep_enough(key)
    }

    /// The next change, and the keys that need it; `None` when all have what they are to have.
    fn next(self, keys: &[KeyDepth]) -> Option<(Vec<KeyPosition>, DepthChange)> {
        let those = |needs: &dyn Fn(&KeyDepth) -> bool| -> Vec<KeyPosition> {
            let need = keys.iter().filter(|k| needs(k));
            need.map(|k| k.position).collect()
        };
        let on = match self.rapid {
            Some(RapidGoal::On(moves)) => Some(moves),
            Some(RapidGoal::Off) | None => None,
        };
        let distances = |moves| DepthChange::Distances(RapidDistances::both(moves));
        let known = |k: &KeyDepth| k.moves.is_some_and(RapidMoves::are_known);
        // Without a distance some keyboards do not turn it on; others take a distance only while it is on.
        let first = on.map(|moves| (those(&|k| !known(k)), distances(moves)));
        let depth = Some((
            those(&|k| !self.deep_enough(k)),
            DepthChange::To(self.depth),
        ));
        let rapid = self.rapid.map(|goal| {
            let to = matches!(goal, RapidGoal::On(_));
            (those(&|k| k.rapid != to), DepthChange::Rapid(to))
        });
        let last = on.map(|moves| (those(&|k| !moves_are(k.moves, moves)), distances(moves)));
        let all = [first, depth, rapid, last].into_iter().flatten();
        all.into_iter().find(|(keys, _)| !keys.is_empty())
    }
}

impl InputKeys {
    fn depth_of(&self, position: KeyPosition) -> Option<&KeyDepth> {
        self.depths.iter().find(|d| d.position == position)
    }

    /// What `set` would do to this keyboard, by what it said when it was read.
    ///
    /// # Errors
    /// Why it can do nothing.
    pub fn ready_plan(&self, set: ReadySet) -> Result<ReadyPlan, ApiError> {
        if self.uses_profile_defaults() {
            return Err(refused(FOLLOWS_PROFILE));
        }
        let limits = self.limits.ok_or(refused(NO_KEYS))?;
        let depth = set.depth().clamp(limits.min, limits.max);
        let letters = set.letters();
        let of_it = |o: &&KeyOffer| {
            letters.map_or_else(|| printed(o) != "Fn", |all| all.contains(&printed(o)))
        };
        let mut keys = Vec::new();
        let mut left_out = Vec::new();
        for offer in self.physical().filter(of_it) {
            let old = self.depth_of(offer.position).map(|d| d.press);
            let to = |depth| self.can_react(offer.position, DepthChange::To(depth));
            match (to(depth), old.map(to)) {
                (Ok(()), Some(Ok(()))) => keys.push(offer.position),
                (Err(ApiError::Refused { reason }), _) => {
                    left_out.push((offer.position, reason.to_owned()));
                }
                (Ok(()) | Err(_), _) => left_out.push((offer.position, NO_WAY_BACK.to_owned())),
            }
        }
        let keys = KeySet::of(keys).filter(|k| !k.is_empty());
        let keys = keys.ok_or(refused(NO_KEYS))?;
        Ok(ReadyPlan {
            rapid: self.rapid_goal(set, keys),
            keys,
            depth,
            left_out,
        })
    }

    /// How rapid trigger of these keys can be as the set has it, or why it stays.
    fn rapid_goal(&self, set: ReadySet, keys: KeySet) -> Result<RapidGoal, &'static str> {
        if !self.has_rapid() {
            return Err(NO_RAPID);
        }
        let on = set.moves();
        if let Some(why) = self.rapid_refused(|k| keys.contains(k), on.is_some())
            && !self.all_have(keys, on.is_some())
        {
            return Err(why);
        }
        let Some(moves) = on else {
            return Ok(RapidGoal::Off);
        };
        let moves = moves.clamp(self.move_limits().min, self.move_limits().max);
        let both = DepthChange::Distances(RapidDistances::both(moves));
        let can = keys.iter().all(|k| self.can_react(k, both).is_ok());
        if can {
            Ok(RapidGoal::On(moves))
        } else {
            Err(NOT_FOR_ALL)
        }
    }

    fn all_have(&self, keys: KeySet, rapid: bool) -> bool {
        let is = |k| self.depth_of(k).is_some_and(|d| d.rapid == rapid);
        keys.iter().all(is)
    }

    /// How a key is now beside how it was.
    fn is_as(&self, was: &KeyDepth) -> bool {
        self.depth_of(was.position).is_some_and(|now| {
            (now.press, now.rapid, now.moves) == (was.press, was.rapid, was.moves)
        })
    }
}

impl Note {
    fn state(&self, keys: &InputKeys) -> Option<ReadyState> {
        let before: Vec<KeyDepth> = self.saved.iter().flat_map(|s| s.keys.clone()).collect();
        if before.iter().all(|was| keys.is_as(was)) {
            return None;
        }
        let of = KeySet::of(self.keys.iter().copied())?;
        let has = |k: KeyPosition| keys.depth_of(k).is_some_and(|d| self.goal.has(d));
        // It forgets a set without power. Then none of the keys has it, whatever was changed since.
        if self.whole && keys.memory == KeyMemory::Working && !of.iter().any(has) {
            return None;
        }
        Some(ReadyState {
            set: self.set,
            at: self.at,
            missing: KeySet::of(of.iter().filter(|k| !has(*k)))?,
            keys: of,
            whole: self.whole,
            before,
        })
    }
}

impl InputDevices {
    /// Gives the keys of `set` what [`InputKeys::ready_plan`] says, after what they have now was saved. Asked for again after it was cut off, it goes on
    /// where it stopped.
    ///
    /// As [`Self::set_depths`]. Not confirmed when some key did not take it; [`InputKeys::ready`] says which.
    #[must_use]
    pub fn use_ready_set(&self, id: DeviceId, set: ReadySet) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Ready(set))
    }

    /// Gives every key that a ready set changed what it had before, also when it was changed again since.
    ///
    /// As [`Self::use_ready_set`].
    #[must_use]
    pub fn leave_ready_set(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Unready)
    }
}

/// The keyboard of one of these changes, and where the notes about it are.
#[derive(Clone, Copy)]
struct Place<'a> {
    slot: u8,
    id: DeviceId,
    requested: KeyRequest,
    backups: &'a Backups,
}

/// The set that is in use there, by what the keyboard says now.
pub(super) fn ready_state(keys: &InputKeys, id: DeviceId, backups: &Backups) -> Option<ReadyState> {
    let profile = keys.map.value()?.profile;
    let note = ReadyNotes::beside(backups).load(id, profile);
    let note = note.inspect_err(|failure| {
        tracing::warn!(?failure, "the note of a ready set was not read");
    });
    note.ok().flatten()?.state(keys)
}

impl Desk<'_> {
    pub(super) fn change_ready_set(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        requested: KeyRequest,
        backups: &Backups,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let notes = ReadyNotes::beside(backups);
        let _lock = notes.lock()?;
        let place = Place {
            slot,
            id,
            requested,
            backups,
        };
        // The first copy of all is made before the first change, whatever that is. A ready set has one of its own beside it.
        self.backup(known, slot, id, backups, true)?;
        let reading = self.read_keys(known, slot, Some(backups), None)?;
        let end = if let KeyRequest::Ready(set) = requested {
            self.use_set(known, place, (set, &notes), &reading, note)
        } else {
            self.leave_set(known, place, &notes, &reading, note)
        };
        if let Some(snapshot) = known.snapshots.get_mut(&slot)
            && let Some(keys) = &mut snapshot.keys
        {
            keys.ready = ready_state(keys, id, backups);
        }
        self.shared.publish(known);
        end
    }

    fn use_set(
        &self,
        known: &mut Known,
        place: Place<'_>,
        (set, notes): (ReadySet, &ReadyNotes),
        reading: &KeyReading,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let profile = reading.map.profile;
        let Some(keys) = known.keys(place.slot) else {
            return Err(refused(NO_KEYS));
        };
        let plan = keys.ready_plan(set)?;
        // One whose keys are all as before is over.
        let old = notes.load(place.id, profile).map_err(not_kept)?;
        let old = old.filter(|n| n.state(keys).is_some());
        let mut saved = old.map_or_else(Vec::new, |n| n.saved);
        let has = |k: &KeyPosition| saved.iter().any(|s| s.positions().contains(k));
        let new: Vec<KeyPosition> = plan.keys.iter().filter(|k| !has(k)).collect();
        if !new.is_empty() {
            let all = keys::back_up(reading).ok_or(refused(NO_WAY_BACK))?;
            keys::can_go_back(known.interface.model, &all, &new).map_err(not_changed)?;
            let depths = known.keys(place.slot).map_or_default(|k| k.depths.clone());
            let of = depths.into_iter().filter(|d| new.contains(&d.position));
            saved.push(Saved {
                keys: of.collect(),
                all,
            });
        }
        let mut new = Note {
            set,
            at: self.clock.now(),
            goal: Goal::of(&plan),
            keys: plan.keys.iter().collect(),
            whole: false,
            saved,
        };
        notes.save(place.id, profile, &new)?;
        let end = self.reach(known, place, &new, note)?;
        if end == WriteOutcome::Confirmed {
            new.whole = true;
            notes.save(place.id, profile, &new)?;
        }
        Ok(end)
    }

    /// Changes the keys until all have what they are to have. Each change is read back, and one that did not do it ends it.
    fn reach(
        &self,
        known: &mut Known,
        place: Place<'_>,
        to: &Note,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let mut last = None;
        for _ in 0..MOST_STEPS {
            let now = known.keys(place.slot).map_or_default(|k| k.depths.clone());
            let now: Vec<KeyDepth> = now
                .into_iter()
                .filter(|d| to.keys.contains(&d.position))
                .collect();
            let next = to.goal.next(&now);
            let Some((keys, change)) = next.clone() else {
                return Ok(WriteOutcome::Confirmed);
            };
            if next == last {
                break;
            }
            last = next;
            let make = |known: &Known, backup: &mut KeyBackup| {
                let model = known.interface.model;
                keys::change_depths(model, backup, &keys, change, self.clock.now())
            };
            if self.one_change(known, place, make, note)? == WriteOutcome::NotConfirmed {
                break;
            }
        }
        Ok(WriteOutcome::NotConfirmed)
    }

    /// One of the changes, once the memory rested from the one before.
    fn one_change(
        &self,
        known: &mut Known,
        place: Place<'_>,
        make: impl FnOnce(&Known, &mut KeyBackup) -> Result<Box<dyn keys::KeyDialog>, NotChanged>,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let Place {
            slot,
            id,
            requested,
            backups,
        } = place;
        let mut kept = self.backup(known, slot, id, backups, true)?;
        let keyboard = &known.interface;
        if keyboard.model.family == Family::Via && kept.backup.via_ids() != Some(keyboard.ids) {
            return Err(not_changed(NotChanged::OtherDevice));
        }
        self.let_rest(&kept.backup);
        if self.pausing() {
            return Err(ApiError::Shutdown);
        }
        let dialog = make(known, &mut kept.backup).map_err(not_changed)?;
        backups.update(id, &kept).map_err(not_kept)?;
        self.run_keys(known, slot, (requested, dialog), backups, note)
    }

    fn leave_set(
        &self,
        known: &mut Known,
        place: Place<'_>,
        notes: &ReadyNotes,
        reading: &KeyReading,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let profile = reading.map.profile;
        let saved = notes.load(place.id, profile).map_err(not_kept)?;
        // One that is over is not put back: the keys may have got something else since.
        let in_use = |n: &Note| (known.keys(place.slot)).is_some_and(|k| n.state(k).is_some());
        let saved = saved.filter(in_use).ok_or(refused(NOTHING_SAVED))?.saved;
        for part in saved.iter().rev() {
            let back = known
                .keys(place.slot)
                .is_some_and(|k| part.keys.iter().all(|was| k.is_as(was)));
            if back {
                continue;
            }
            let make = |known: &Known, backup: &mut KeyBackup| {
                let (model, now) = (known.interface.model, self.clock.now());
                keys::depths_as_before(model, backup, &part.all, &part.positions(), now)
            };
            if self.one_change(known, place, make, note)? == WriteOutcome::NotConfirmed {
                return Ok(WriteOutcome::NotConfirmed);
            }
        }
        notes.forget(place.id, profile);
        Ok(WriteOutcome::Confirmed)
    }
}
