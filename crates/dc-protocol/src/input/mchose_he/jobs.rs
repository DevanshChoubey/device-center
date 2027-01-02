//! The second jobs of a key: a pair of which one counts, tap and hold, and a key that stays on.
//!
//! Source: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md` "Rapid snap and SOCD pairs" and "Key actions", and
//! `src/mchose/advanced.ts`: a reading of M HUB, the maker's app. Its authors made an SOCD pair, a rapid snap pair, a mod-tap and a toggle on a real
//! Ace 68 Air III and Ace 68 II, read them back, and removed them again byte for byte.
//!
//! A key with one has an entry `type slot number` in the keymap. Mod-tap (`92`) names a slot of the table of 32 (tap, hold) and how long a tap is at
//! most, in steps of 10 ms. A pair (`94`, SOCD) has a slot for each key, `{ tap: its own, hold: the other's }`, and names the other key; which of them
//! counts is in the upper half of byte 1 of each key's travel record: 0 the last, 1 this one, 2 the other, 3 neither. A key that stays (`91`) names a
//! slot of the table of what it holds. The other kinds (`90` DKS, `93` rapid snap, `95` layer tap) are only shown.

use dc_core::input_keys::{Counts, JobChange, KeyChange, KeyJob, KeyPosition, KeyStroke};

use super::frame::PIECE;
use super::values::{Values, entry, entry_of};
use crate::input::keys::NotChanged;
use crate::input::rongyuan::keymap;

const MOD_TAP: u8 = 0x92;
const PAIR: u8 = 0x94;
const TOGGLE: u8 = 0x91;
/// The slots of each table.
const SLOTS: u8 = 32;
/// How long a tap is at most, in the steps of the keyboard.
const LONGEST_TAP: u16 = 100;

const HAS_JOB: &str = "this key has a second job already; take that off first";
const OTHER_HAS_JOB: &str = "the other key has a second job already; take that off first";
const NO_KEY: &str =
    "this key does not type a key now, and it is not known how it works with a second job";
const SAME: &str = "a key cannot be a pair with itself";
const NO_ROOM: &str = "this keyboard has no room for another key of that kind; take one off first";
const SHARED_RULE: &str = "the other keys of this profile, for a Mac or for Windows, have a pair of this key with another rule; \
                           which key counts is the same for both";
const NO_JOB: &str = "this key has no second job";
const BY_HAND: &str = "it is not known what this key of the keys for a Mac did when new; give it a key on the keys page";
const NOT_OURS: &str = "this key has a job that is only shown here; change that in M HUB";

/// Whether the pieces that a keymap is written in cut the entry of this place in two: a change that is cut off there leaves a mix of
/// what was and what was to be.
fn is_cut(place: u8) -> bool {
    let at = usize::from(place).saturating_mul(3);
    at / PIECE != at.saturating_add(2) / PIECE
}

/// The places of `map`, other than `place`, whose entries name the slot `slot` of the table that `kind` names.
fn naming(map: &[u8], place: u8, kind: u8, slot: u8) -> impl Iterator<Item = u8> + '_ {
    let entries = map.as_chunks::<3>().0.iter();
    (0_u8..)
        .zip(entries)
        .filter(move |(at, [k, s, _])| *at != place && *s == slot && same_table(kind, *k))
        .map(|(at, _)| at)
}

/// Whether the entries of these two kinds name slots of the same table.
fn same_table(one: u8, other: u8) -> bool {
    let pairs_and_taps = |kind| matches!(kind, MOD_TAP | 0x93 | PAIR | 0x95);
    (one == TOGGLE && other == TOGGLE) || (pairs_and_taps(one) && pairs_and_taps(other))
}

/// What a key's second job is, as far as it is changed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Job {
    /// With its slot, what a tap types, and how long in steps of 10 ms.
    ModTap { slot: u8, tap: [u8; 3], time: u8 },
    /// With its slot and the place of the other key.
    Pair { slot: u8, with: u8 },
    /// With its slot.
    Stays { slot: u8 },
    /// Only shown.
    Other,
}

/// The bytes of slot `slot` of a table of `record` bytes each.
fn record(table: &[u8], slot: u8, record: usize) -> Option<&[u8]> {
    let from = usize::from(slot).checked_mul(record)?;
    table.get(from..from.checked_add(record)?)
}

fn three(bytes: &[u8]) -> Option<[u8; 3]> {
    bytes.first_chunk().copied()
}

/// Whether an entry types one key, as a second job needs.
fn types(entry: [u8; 3]) -> bool {
    matches!(entry, [0x10, held, usage] if held != 0 || usage != 0)
}

impl Values {
    /// The second job of the key at `place`, with what the key types beside it. `None` for a key without one.
    pub(super) fn job(&self, place: u8) -> Option<(Job, Option<[u8; 3]>)> {
        let [kind, slot, number] = entry(&self.map, place)?;
        if !matches!(kind, 0x90..=0x95) {
            return None;
        }
        // No two keys of a layer have one slot. Where two name it, the one that can be cut in two does not own it.
        let named: Vec<u8> = naming(&self.map, place, kind, slot).collect();
        if !named.is_empty() && (is_cut(place) || !named.iter().any(|at| is_cut(*at))) {
            return Some((Job::Other, None));
        }
        // Nor can such a key be believed that names a slot of the keys of the other layer.
        if is_cut(place) && naming(&self.other, place, kind, slot).next().is_some() {
            return Some((Job::Other, None));
        }
        let modtap = || record(&self.modtap, slot, 6).filter(|_| slot < SLOTS);
        let known = match kind {
            MOD_TAP => modtap().and_then(|r| {
                let (tap, hold) = (three(r)?, three(r.get(3..)?)?);
                let job = Job::ModTap {
                    slot,
                    tap,
                    time: number,
                };
                (types(tap) && types(hold)).then_some((job, hold))
            }),
            PAIR => modtap().and_then(|r| {
                let own = three(r)?;
                let back = entry(&self.map, number)?;
                let paired = number != place && back[0] == PAIR && back[2] == place;
                (paired && types(own)).then_some((Job::Pair { slot, with: number }, own))
            }),
            TOGGLE => record(&self.toggle, slot, 3)
                .filter(|_| slot < SLOTS)
                .and_then(three)
                .filter(|held| types(*held))
                .map(|held| (Job::Stays { slot }, held)),
            _ => None,
        };
        Some(known.map_or((Job::Other, None), |(job, own)| (job, Some(own))))
    }

    /// What the key types beside its second job, or what its entry says.
    pub(super) fn typed(&self, place: u8) -> Option<[u8; 3]> {
        match self.job(place) {
            Some((_, Some(own))) => Some(own),
            Some((_, None)) | None => entry(&self.map, place),
        }
    }

    /// The job in the words of the rest of this program.
    pub(super) fn shown_job(&self, place: u8) -> Option<KeyJob> {
        let Some((job, _)) = self.job(place) else {
            return Some(KeyJob::None);
        };
        Some(match job {
            Job::ModTap { tap, time, .. } => match tap_key(tap) {
                Some(tap) => KeyJob::TapHold {
                    tap,
                    within: u16::from(time).saturating_mul(10),
                },
                None => KeyJob::Other,
            },
            Job::Pair { with, .. } => {
                let with = KeyPosition::from(with);
                match self.record(place)?.0[1] >> 4 {
                    0 => KeyJob::LastWins { with },
                    1 => KeyJob::OneOf {
                        with,
                        counts: Counts::This,
                    },
                    2 => KeyJob::OneOf {
                        with,
                        counts: Counts::Other,
                    },
                    3 => KeyJob::OneOf {
                        with,
                        counts: Counts::Neither,
                    },
                    _ => KeyJob::Other,
                }
            }
            Job::Stays { .. } => KeyJob::Stays { repeats: false },
            Job::Other => KeyJob::Other,
        })
    }

    fn free(table: &[u8], size: usize, taken: &[u8]) -> Result<u8, NotChanged> {
        (0..SLOTS)
            .filter(|slot| !taken.contains(slot))
            .find(|slot| record(table, *slot, size).is_some_and(|r| r.iter().all(|b| *b == 0)))
            .ok_or(NotChanged::ReadOnly(NO_ROOM))
    }

    fn set_slot(&mut self, toggle: bool, slot: u8, bytes: &[u8]) -> Option<()> {
        let table = if toggle {
            &mut self.toggle
        } else {
            &mut self.modtap
        };
        let from = usize::from(slot).checked_mul(bytes.len())?;
        table
            .get_mut(from..from.checked_add(bytes.len())?)?
            .copy_from_slice(bytes);
        Some(())
    }

    /// Whether the other layer of the profile has the key at `place` in a pair: its rule is then that pair's, too.
    fn shares_rule(&self, place: u8) -> bool {
        matches!(entry(&self.other, place), Some([0x93 | PAIR, ..]))
    }

    /// Gives every key whose rule a pair of the other layer uses the rule that it has in `now`: nothing that goes back or is
    /// changed here is to change it there.
    pub(super) fn keep_shared_rules(&mut self, now: &Self) -> Result<(), NotChanged> {
        for place in now.places() {
            if !now.shares_rule(place) {
                continue;
            }
            let rule = now.record(place).map(|r| r.0[1] >> 4);
            let rule = rule.ok_or(NotChanged::NoWayBack)?;
            self.set_rule(place, rule).ok_or(NotChanged::NoWayBack)?;
        }
        Ok(())
    }

    /// Whether the rule of the key at `place` can be `rule`: not another one than a pair of the other layer has.
    fn rule_fits(&self, place: u8, rule: u8) -> Result<(), NotChanged> {
        let has = self.record(place).map(|r| r.0[1] >> 4);
        if self.shares_rule(place) && has != Some(rule) {
            return Err(NotChanged::ReadOnly(SHARED_RULE));
        }
        Ok(())
    }

    /// Which of the two keys counts: the upper half of byte 1 of the record of each.
    fn set_rule(&mut self, place: u8, rule: u8) -> Option<()> {
        let mut record = self.record(place)?;
        record.0[1] = record.0[1] & 0x0F | rule << 4;
        self.set_record(place, record)
    }

    /// Whether the key at `place` has half of a job of a kind that is made here, as a change leaves it that was cut off: the entry of one
    /// key of a pair without that of the other, say.
    pub(super) fn is_half(&self, place: u8) -> bool {
        matches!(self.job(place), Some((Job::Other, _)))
            && matches!(entry(&self.map, place), Some([MOD_TAP | PAIR | TOGGLE, ..]))
    }

    /// Whether another key, of this layer or the other, names the slot of `kind` that the key at `place` names: then the slot stays.
    fn is_anothers(&self, place: u8, [kind, slot, _]: [u8; 3]) -> bool {
        let of = |map| naming(map, place, kind, slot).next().is_some();
        of(&self.map) || of(&self.other)
    }

    /// Takes the slot that `entry` names back as `other` has it.
    fn copy_slot(&mut self, other: &Self, [kind, slot, _]: [u8; 3]) {
        let (toggle, size) = match kind {
            MOD_TAP | PAIR => (false, 6),
            TOGGLE => (true, 3),
            _ => return,
        };
        let table = if toggle { &other.toggle } else { &other.modtap };
        let bytes = record(table, slot, size).filter(|_| slot < SLOTS);
        if let Some(bytes) = bytes.map(<[u8]>::to_vec) {
            let _ = self.set_slot(toggle, slot, &bytes);
        }
    }

    /// Makes the entry of the key at `place` what it was in `first`, and the slots that it names then and now what they were.
    pub(super) fn go_back(&mut self, first: &Self, place: u8) -> Option<()> {
        let (then, has) = (entry(&first.map, place)?, entry(&self.map, place)?);
        self.set_entry(place, then)?;
        // A slot is emptied only by the key that it is of.
        if !self.is_anothers(place, has) {
            self.copy_slot(first, has);
        }
        self.copy_slot(first, then);
        Some(())
    }

    /// Gives the key at `place` what it did when the keyboard was new, by the keyboard's own table of that (`07`): for a half that the
    /// copy has too, which is no original. A slot that no other key names is emptied.
    pub(super) fn go_new(&mut self, place: u8) -> Result<(), NotChanged> {
        let no_way = NotChanged::NoWayBack;
        // The table of what keys did when new is read for the first layer, and no source says that it holds for the keys for a Mac.
        if self.is_for_a_mac() {
            return Err(NotChanged::ReadOnly(BY_HAND));
        }
        let new = entry(&self.factory, place).filter(|e| !matches!(e, [0xF0, ..]));
        let new = new.ok_or(no_way)?;
        self.replace_half(place, new)
    }

    /// Whether the keymap is that of the layer for a Mac.
    pub(super) fn is_for_a_mac(&self) -> bool {
        self.layer.is_some_and(|layer| layer % 4 == 2)
    }

    /// Puts `new` where half of a job is: the slot that it names is emptied when no other key names it, and its rule.
    pub(super) fn replace_half(&mut self, place: u8, new: [u8; 3]) -> Result<(), NotChanged> {
        let no_way = NotChanged::NoWayBack;
        let has = entry(&self.map, place).ok_or(no_way)?;
        if !self.is_anothers(place, has) {
            let _ = match has[0] {
                MOD_TAP | PAIR => self.set_slot(false, has[1], &[0; 6]),
                TOGGLE => self.set_slot(true, has[1], &[0; 3]),
                _ => None,
            };
        }
        self.set_entry(place, new).ok_or(no_way)?;
        if !self.shares_rule(place) {
            self.set_rule(place, 0).ok_or(no_way)?;
        }
        Ok(())
    }

    /// Undoes what is half made at the key at `place`, and at the other key of a pair, from the copy `first`.
    pub(super) fn undo(&mut self, first: &Self, place: u8) -> Result<(), NotChanged> {
        if first.modtap.is_empty() {
            return Err(NotChanged::ReadOnly(NOT_OURS));
        }
        let names = |at: u8| entry(&self.map, at).filter(|e| e[0] == PAIR).map(|e| e[2]);
        let keys: Vec<u8> = self
            .places()
            .into_iter()
            .filter(|at| {
                *at == place
                    || (self.is_half(*at)
                        && (names(*at) == Some(place) || names(place) == Some(*at)))
            })
            .collect();
        for key in keys {
            if first.is_half(key) {
                self.go_new(key)?;
                continue;
            }
            let rule = first.record(key).map(|r| r.0[1] >> 4);
            self.go_back(first, key).ok_or(NotChanged::NoWayBack)?;
            if let Some(rule) = rule {
                self.set_rule(key, rule).ok_or(NotChanged::NoWayBack)?;
            }
        }
        Ok(())
    }

    /// Takes the second job of the key at `place` off: it, and the other key of a pair, type what they typed beside it.
    pub(super) fn take_off(&mut self, place: u8) -> Result<(), NotChanged> {
        let no_way = NotChanged::NoWayBack;
        let Some((job, own)) = self.job(place) else {
            return Err(NotChanged::ReadOnly(NO_JOB));
        };
        let own = own.ok_or(NotChanged::ReadOnly(NOT_OURS))?;
        let keeps = entry(&self.map, place).is_some_and(|e| self.is_anothers(place, e));
        match job {
            Job::ModTap { .. } | Job::Stays { .. } if keeps => Some(()),
            Job::ModTap { slot, .. } => self.set_slot(false, slot, &[0; 6]),
            Job::Stays { slot } => self.set_slot(true, slot, &[0; 3]),
            Job::Pair { slot, with } => {
                let Some((Job::Pair { slot: other, .. }, Some(back))) = self.job(with) else {
                    return Err(no_way);
                };
                self.set_entry(with, back).ok_or(no_way)?;
                for key in [with, place] {
                    if !self.shares_rule(key) {
                        self.set_rule(key, 0).ok_or(no_way)?;
                    }
                }
                // A slot that a key of the other layer names stays.
                for (key, slot) in [(place, slot), (with, other)] {
                    if !self.is_anothers(key, [PAIR, slot, 0]) {
                        self.set_slot(false, slot, &[0; 6]).ok_or(no_way)?;
                    }
                }
                Some(())
            }
            Job::Other => return Err(NotChanged::ReadOnly(NOT_OURS)),
        }
        .ok_or(no_way)?;
        self.set_entry(place, own).ok_or(no_way)
    }

    /// Gives the key at `place` what is asked. It must have no second job, or be a pair with the same other key.
    pub(super) fn give(
        &mut self,
        place: u8,
        change: JobChange,
        first: &Self,
    ) -> Result<(), NotChanged> {
        let JobChange::Use(job) = change else {
            return self.take_off(place);
        };
        match job {
            KeyJob::LastWins { with } => self.pair(place, with, 0, first),
            KeyJob::OneOf { with, counts } => self.pair(place, with, rule_of(counts)?, first),
            KeyJob::TapHold { tap, within } => self.tap_hold(place, tap, within, first),
            KeyJob::Stays { repeats: false } => self.stays(place, first),
            KeyJob::Stays { repeats: true } | KeyJob::None | KeyJob::ByDepth(_) | KeyJob::Other => {
                Err(NotChanged::NotPossible)
            }
        }
    }

    /// What the key at `place`, which must have no second job, types.
    fn plain(&self, place: u8) -> Result<[u8; 3], NotChanged> {
        if self.job(place).is_some() {
            return Err(NotChanged::ReadOnly(HAS_JOB));
        }
        let own = entry(&self.map, place).filter(|e| types(*e));
        own.ok_or(NotChanged::ReadOnly(NO_KEY))
    }

    /// A pair of `place` and `with`, with `rule` as the key at `place` holds it.
    fn pair(
        &mut self,
        place: u8,
        with: KeyPosition,
        rule: u8,
        original: &Self,
    ) -> Result<(), NotChanged> {
        let no_way = NotChanged::NoWayBack;
        let with = u8::try_from(with.0).ok().filter(|p| *p < 128);
        let with = with.ok_or(NotChanged::NoSuchKey)?;
        if with == place {
            return Err(NotChanged::ReadOnly(SAME));
        }
        // The second key holds the rule mirrored.
        let mirrored = match rule {
            1 => 2,
            2 => 1,
            other => other,
        };
        self.rule_fits(place, rule)?;
        self.rule_fits(with, mirrored)?;
        // The same two keys in another way: only which counts changes.
        if matches!(self.job(place), Some((Job::Pair { with: has, .. }, _)) if has == with) {
            self.set_rule(place, rule).ok_or(no_way)?;
            return self.set_rule(with, mirrored).ok_or(no_way);
        }
        let own = self.plain(place)?;
        let other = self.plain(with).map_err(|why| {
            if why == NotChanged::ReadOnly(HAS_JOB) {
                NotChanged::ReadOnly(OTHER_HAS_JOB)
            } else {
                why
            }
        })?;
        let mut taken = used(&original.modtap, 6);
        let first = Self::free(&self.modtap, 6, &taken)?;
        taken.push(first);
        let second = Self::free(&self.modtap, 6, &taken)?;
        self.set_slot(false, first, &[own, other].concat())
            .ok_or(no_way)?;
        self.set_slot(false, second, &[other, own].concat())
            .ok_or(no_way)?;
        self.set_entry(place, [PAIR, first, with]).ok_or(no_way)?;
        self.set_entry(with, [PAIR, second, place]).ok_or(no_way)?;
        self.set_rule(place, rule).ok_or(no_way)?;
        self.set_rule(with, mirrored).ok_or(no_way)
    }

    fn tap_hold(
        &mut self,
        place: u8,
        tap: KeyStroke,
        within: u16,
        original: &Self,
    ) -> Result<(), NotChanged> {
        let own = self.plain(place)?;
        let time = u8::try_from(within / 10).ok().filter(|time| {
            within.is_multiple_of(10) && (1..=LONGEST_TAP).contains(&u16::from(*time))
        });
        let time = time.ok_or(NotChanged::NotPossible)?;
        // A tap types one key with one modifier at most.
        let typed = entry_of(KeyChange::Key(tap)).filter(|_| tap.modifiers().count_ones() <= 1);
        let typed = typed.ok_or(NotChanged::NotPossible)?;
        let slot = Self::free(&self.modtap, 6, &used(&original.modtap, 6))?;
        self.set_slot(false, slot, &[typed, own].concat())
            .ok_or(NotChanged::NoWayBack)?;
        self.set_entry(place, [MOD_TAP, slot, time])
            .ok_or(NotChanged::NoWayBack)
    }

    fn stays(&mut self, place: u8, original: &Self) -> Result<(), NotChanged> {
        let own = self.plain(place)?;
        let slot = Self::free(&self.toggle, 3, &used(&original.toggle, 3))?;
        self.set_slot(true, slot, &own)
            .ok_or(NotChanged::NoWayBack)?;
        self.set_entry(place, [TOGGLE, slot, 0])
            .ok_or(NotChanged::NoWayBack)
    }
}

/// The slots that something is in, in a copy: they are left to what was there, which can be named by the keys of the other layer.
fn used(table: &[u8], size: usize) -> Vec<u8> {
    (0..SLOTS)
        .filter(|slot| record(table, *slot, size).is_some_and(|r| r.iter().any(|b| *b != 0)))
        .collect()
}

/// Which key counts, as the key that has the job holds it in its record.
fn rule_of(counts: Counts) -> Result<u8, NotChanged> {
    match counts {
        Counts::This => Ok(1),
        Counts::Other => Ok(2),
        Counts::Neither => Ok(3),
        Counts::Deeper => Err(NotChanged::NotPossible),
    }
}

/// The key a tap types, when it is one this program knows.
fn tap_key([kind, held, usage]: [u8; 3]) -> Option<KeyStroke> {
    let tap = KeyStroke::new(held, usage).filter(|_| kind == 0x10)?;
    (tap.modifiers().count_ones() <= 1).then_some(tap)
}

/// What a job is in the numbers that the rest of this program has for magnetic keys: the mode bits, the other key, how long a tap is, and what a
/// tap types.
pub(super) fn raw(values: &Values, place: u8) -> (u8, u8, u8, [u8; 4]) {
    let nobody = keymap::jobs::NOBODY;
    let none = (0, nobody, 0, [0; 4]);
    match values.shown_job(place) {
        Some(KeyJob::None) | None => none,
        Some(KeyJob::LastWins { with }) => (
            keymap::jobs::LAST_WINS,
            u8::try_from(with.0).unwrap_or(nobody),
            0,
            [0; 4],
        ),
        Some(KeyJob::OneOf { with, counts }) => (
            keymap::jobs::one_of(counts),
            u8::try_from(with.0).unwrap_or(nobody),
            0,
            [0; 4],
        ),
        Some(KeyJob::TapHold { tap, within }) => (
            keymap::jobs::TAP_HOLD,
            nobody,
            u8::try_from(within / 10).unwrap_or(0),
            keymap::encode(KeyChange::Key(tap)).unwrap_or_default(),
        ),
        Some(KeyJob::Stays { .. }) => (keymap::jobs::STAYS, nobody, 0, [0; 4]),
        Some(KeyJob::ByDepth(_) | KeyJob::Other) => (keymap::jobs::BY_DEPTH, nobody, 0, [0; 4]),
    }
}
