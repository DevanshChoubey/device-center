//! The bytes of a profile, and what they mean.
//!
//! In this order (`Keychron/qmk_firmware` 57e682ca, `analog_matrix_type.h` L95-L141): how keys react that have nothing of their own; the
//! same for every place, row by row; the keys that do several things by depth; the pairs of keys; a name; a checksum that the firmware
//! does not use.

use dc_core::by_depth::DepthJobs;
use dc_core::input_keys::{
    Counts, DepthLimits, KeyDepth, KeyJob, KeyJobs, KeyPosition, PairWays, PressDepth,
};

use super::several::{SEVERAL, Several};
use super::{COLS, MOST, PROFILES, ROWS, boards};
use crate::input::keys::{KeyReading, RawDepth, RawJob};
use crate::input::rongyuan::keymap;

/// How many bytes one key has.
pub(super) const SLOT: usize = 4;
/// How many a pair has.
const PAIR: usize = 3;
/// The name and the checksum.
const END: usize = 32;

/// The basic way a key reacts.
const FIXED: u8 = 1;
const RAPID: u8 = 2;
/// The bits of a second job, and what stands there for none and for a press that stays.
const NO_JOB: u16 = 0;
const STAYS: u16 = 5;
/// The lower four of them for a key that does several things by depth; the upper eight say which of them it is.
const SEVERAL_JOB: u16 = 3;
/// Which of two keys counts while both are held (`action_socd.h` L17-L26 there). In every one but the first only one of them ever does, and
/// when it is let go the other one counts (`action_socd.c`); in the first both do once both are all the way down.
const DEEPER_OR_BOTH: u8 = 1;
const DEEPER: u8 = 2;
const LAST_WINS: u8 = 3;
const FIRST: u8 = 4;
const SECOND: u8 = 5;
const NEITHER: u8 = 6;

/// One key, as it is in the profile: how it reacts in the lower bits (mode, depth, and how far it moves for rapid trigger, down and up),
/// its second job in the upper ones. A 0 in one of the first four means that it has what all keys have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::input) struct Slot(pub(super) [u8; SLOT]);

impl Slot {
    /// One without a second job.
    pub(super) fn new([mode, depth, press, release]: [u8; 4]) -> Self {
        // Too large a number would reach into the next one; it is caught by `can_be_set`, which finds another number then.
        let bits = u32::from(mode & 3)
            | u32::from(depth & 63) << 2
            | u32::from(press & 63) << 8
            | u32::from(release & 63) << 14;
        Self(bits.to_le_bytes())
    }

    /// Mode, depth, and how far it moves down and up.
    pub(super) fn fields(self) -> [u8; 4] {
        let bits = u32::from_le_bytes(self.0);
        let six = |at: u32| u8::try_from(bits >> at & 63).unwrap_or(0);
        [u8::try_from(bits & 3).unwrap_or(0), six(2), six(8), six(14)]
    }

    /// The second job, with its number.
    pub(super) fn job(self) -> u16 {
        u16::from_le_bytes([self.0[2], self.0[3]]) >> 4
    }

    pub(super) fn has_job(self) -> bool {
        self.job() != NO_JOB
    }

    pub(super) fn stays(self) -> bool {
        self.job() == STAYS
    }

    /// The same key with how `other` reacts.
    pub(super) fn reacting_as(self, other: Self) -> Self {
        let [_, _, third, fourth] = self.0;
        let [first, second, upper, _] = other.0;
        Self([first, second, upper & 0x0F | third & 0xF0, fourth])
    }

    /// The same key with this one, or none.
    pub(super) fn staying(self, on: bool) -> Self {
        let [first, second, third, _] = self.0;
        let job = if on { STAYS } else { NO_JOB };
        let job = u8::try_from(job).unwrap_or(0) << 4;
        Self([first, second, third & 0x0F | job, 0])
    }

    /// Which of the things by depth it does.
    pub(super) fn several(self) -> Option<u8> {
        let job = self.job();
        let is = job & 0x0F == SEVERAL_JOB;
        u8::try_from(job >> 4).ok().filter(|_| is)
    }

    /// The same key with that job, at this place of those by depth.
    pub(super) fn doing(self, place: u8) -> Self {
        let [first, second, third, _] = self.0;
        let job = u8::try_from(SEVERAL_JOB).unwrap_or(0) << 4;
        Self([first, second, third & 0x0F | job, place])
    }

    /// Whether the firmware takes how it reacts, for one key or for `all`.
    pub(super) fn can_be_set(self, all: bool) -> bool {
        let [mode, depth, press, release] = self.fields();
        let known = [depth, press, release].iter().all(|n| *n <= MOST);
        let whole = !all || [mode, depth, press].iter().all(|n| *n > 0);
        mode <= RAPID && known && whole
    }

    /// How it reacts next to what `all` keys have: every number that is 0 is theirs (`analog_matrix.c` L163-L204).
    fn with(self, all: Self) -> [u8; 4] {
        let [mode, depth, press, release] = self.fields();
        let [all_mode, all_depth, all_press, all_release] = all.fields();
        let or = |own: u8, all: u8| if own == 0 { all } else { own };
        [
            or(mode, all_mode),
            or(depth, all_depth),
            or(press, all_press),
            or(release, or(all_release, all_press)),
        ]
    }
}

/// The two keys of a pair, each by row and column.
pub(super) fn keys_of([first, second, _]: [u8; 3]) -> ((u8, u8), (u8, u8)) {
    let key = |byte: u8| (byte & 7, byte >> 3);
    (key(first), key(second))
}

/// A key in a pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct InPair {
    /// The number of the pair.
    pub(super) number: u8,
    /// The place of the other key.
    pub(super) with: u8,
    kind: u8,
    /// Whether it is the first of the two.
    is_first: bool,
}

impl InPair {
    /// What the pair is, seen from this key; [`KeyJob::Other`] for one that is not set here.
    pub(super) fn job(self) -> KeyJob {
        let with = self.with.into();
        let counts = match (self.kind, self.is_first) {
            (LAST_WINS, _) => return KeyJob::LastWins { with },
            (DEEPER, _) => Counts::Deeper,
            (FIRST, true) | (SECOND, false) => Counts::This,
            (FIRST, false) | (SECOND, true) => Counts::Other,
            (NEITHER, _) => Counts::Neither,
            // `DEEPER_OR_BOTH`, or nothing that is known.
            (0 | DEEPER_OR_BOTH | 7.., _) => return KeyJob::Other,
        };
        KeyJob::OneOf { with, counts }
    }

    /// The number for `job`, which is told from this key.
    pub(super) fn kind_for(self, job: KeyJob) -> Option<u8> {
        kind(job, self.is_first)
    }
}

/// The number of a pair with this `job`, told from its first key or from its second.
pub(super) fn kind(job: KeyJob, from_first: bool) -> Option<u8> {
    let counts = match job {
        KeyJob::LastWins { .. } => return Some(LAST_WINS),
        KeyJob::OneOf { counts, .. } => counts,
        KeyJob::None
        | KeyJob::TapHold { .. }
        | KeyJob::Stays { .. }
        | KeyJob::ByDepth(_)
        | KeyJob::Other => {
            return None;
        }
    };
    let counts = if from_first { counts } else { counts.turned() };
    Some(match counts {
        Counts::This => FIRST,
        Counts::Other => SECOND,
        Counts::Deeper => DEEPER,
        Counts::Neither => NEITHER,
    })
}

/// The bytes of a pair; `None` for one that the firmware does not take. Kind 0 is no pair, and has no keys.
pub(super) fn pair(one: (u8, u8), other: (u8, u8), kind: u8) -> Option<[u8; 3]> {
    if kind == 0 {
        return (one == (0, 0) && other == (0, 0)).then_some([0; 3]);
    }
    let byte = |(row, col): (u8, u8)| (row < ROWS && col < COLS).then_some(col << 3 | row);
    let pair = [byte(one)?, byte(other)?, kind];
    (kind <= NEITHER && one != other).then_some(pair)
}

/// What the keyboard says of its profiles, and how many rows and columns it has. It fits together: the length is right for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Head {
    pub(super) profile: u8,
    pub(super) size: u16,
    several: u8,
    pairs: u8,
    rows: u8,
    cols: u8,
}

impl Head {
    /// How many bytes its places in the profile have.
    fn places(self) -> usize {
        usize::from(self.rows).saturating_mul(usize::from(self.cols))
    }

    fn several_at(self) -> usize {
        self.places().saturating_add(1).saturating_mul(SLOT)
    }

    fn pairs_at(self) -> usize {
        let several = usize::from(self.several).saturating_mul(SEVERAL);
        self.several_at().saturating_add(several)
    }

    fn is_sound(self) -> bool {
        let pairs = usize::from(self.pairs).saturating_mul(PAIR);
        let all = self.pairs_at().saturating_add(pairs).saturating_add(END);
        let fits = (1..=ROWS).contains(&self.rows) && (1..=COLS).contains(&self.cols);
        fits && self.profile < PROFILES && all == usize::from(self.size)
    }

    /// From the answer. `None` when the length is not that of a keyboard with so many rows and columns.
    pub(super) fn of(answer: &[u8], (rows, cols): (u8, u8)) -> Option<Self> {
        let [profile, count, low, high, several, pairs, ..] = *answer else {
            return None;
        };
        let head = Self {
            profile,
            size: u16::from_le_bytes([low, high]),
            several,
            pairs,
            rows,
            cols,
        };
        (profile < count && head.is_sound()).then_some(head)
    }
}

/// A profile that was read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::input) struct Profile {
    pub(super) head: Head,
    bytes: Vec<u8>,
}

impl Profile {
    /// `None` when what all keys have is nothing a keyboard can have: the firmware always puts that right.
    pub(super) fn new(head: Head, bytes: Vec<u8>) -> Option<Self> {
        let profile = Self { head, bytes };
        let [mode, depth, press, _] = profile.all().fields();
        let sound = matches!(mode, FIXED | RAPID) && depth > 0 && press > 0;
        (sound && profile.bytes.len() == usize::from(head.size)).then_some(profile)
    }

    /// From a copy: a few bytes about the keyboard, then those of the profile.
    pub(super) fn stored(copy: &[u8]) -> Option<Self> {
        let ([profile, several, pairs, rows, cols], bytes) = copy.split_first_chunk()?;
        let head = Head {
            profile: *profile,
            size: u16::try_from(bytes.len()).ok()?,
            several: *several,
            pairs: *pairs,
            rows: *rows,
            cols: *cols,
        };
        head.is_sound().then(|| Self::new(head, bytes.to_vec()))?
    }

    fn to_store(&self) -> Vec<u8> {
        let Head {
            profile,
            several,
            pairs,
            rows,
            cols,
            size: _,
        } = self.head;
        let mut copy = vec![profile, several, pairs, rows, cols];
        copy.extend(&self.bytes);
        copy
    }

    /// The four bytes of the slot with this number: 0 is what all keys have, the places follow.
    fn slot(&self, number: usize) -> Slot {
        let (slots, _) = self.bytes.as_chunks::<SLOT>();
        Slot(slots.get(number).copied().unwrap_or_default())
    }

    pub(super) fn all(&self) -> Slot {
        self.slot(0)
    }

    pub(super) fn key(&self, place: u8) -> Slot {
        self.slot(usize::from(place).saturating_add(1))
    }

    /// Every place, whether it has a key or not.
    pub(super) fn places(&self) -> impl Iterator<Item = u8> + use<> {
        let places = self.head.places();
        (0..u8::MAX).take(places)
    }

    pub(super) fn set_all(&mut self, slot: Slot) {
        self.put(0, slot.0);
    }

    pub(super) fn set_key(&mut self, place: u8, slot: Slot) {
        self.put(
            (usize::from(place).saturating_add(1)).saturating_mul(SLOT),
            slot.0,
        );
    }

    fn put<const N: usize>(&mut self, at: usize, new: [u8; N]) {
        let old = self.bytes.get_mut(at..).and_then(<[u8]>::first_chunk_mut);
        if let Some(old) = old {
            *old = new;
        }
    }

    pub(super) fn pairs(&self) -> Vec<[u8; PAIR]> {
        let from = self.bytes.get(self.head.pairs_at()..).unwrap_or_default();
        let (pairs, _) = from.as_chunks::<PAIR>();
        let pairs = pairs.iter().take(usize::from(self.head.pairs));
        pairs.copied().collect()
    }

    pub(super) fn set_pair(&mut self, number: u8, pair: [u8; PAIR]) {
        let before = usize::from(number).saturating_mul(PAIR);
        self.put(self.head.pairs_at().saturating_add(before), pair);
    }

    /// The bytes at this place of those by depth.
    pub(super) fn several(&self, number: u8) -> Option<Several> {
        let before = usize::from(number).saturating_mul(SEVERAL);
        let at = self.head.several_at().saturating_add(before);
        let bytes = self.bytes.get(at..).filter(|_| number < self.head.several);
        bytes?.first_chunk().copied().map(Several)
    }

    pub(super) fn set_several(&mut self, number: u8, several: Several) {
        let before = usize::from(number).saturating_mul(SEVERAL);
        self.put(self.head.several_at().saturating_add(before), several.0);
    }

    /// What the key at `place` does by depth, in bytes, and at which place of those; `None` for one that does nothing like that.
    pub(super) fn several_of(&self, place: u8) -> Option<(u8, Several)> {
        let number = self.key(place).several()?;
        Some((number, self.several(number)?))
    }

    /// A place of those by depth that no key uses.
    pub(super) fn free_several(&self) -> Option<u8> {
        let used: Vec<u8> = self
            .places()
            .filter_map(|p| self.key(p).several())
            .collect();
        (0..self.head.several).find(|number| !used.contains(number))
    }

    /// How many are free.
    pub(super) fn is_the_only_one(&self, place: u8, number: u8) -> bool {
        let mut others = self.places().filter(|p| *p != place);
        !others.any(|p| self.key(p).several() == Some(number))
    }

    /// The second job of a key, as it is shown.
    pub(super) fn job(&self, place: u8) -> KeyJob {
        let depth = self.depth(place);
        let several = self
            .several_of(place)
            .filter(|_| self.pairs_with(place).is_empty());
        let job = several.and_then(|(_, several)| several.job());
        job.map_or_else(
            || keymap::jobs::any(&depth).unwrap_or(KeyJob::Other),
            KeyJob::ByDepth,
        )
    }

    pub(super) fn place(&self, (row, col): (u8, u8)) -> Option<u8> {
        let inside = row < self.head.rows && col < self.head.cols;
        inside.then_some(row.checked_mul(self.head.cols)?.checked_add(col)?)
    }

    /// The row and column of a place.
    pub(super) fn at(&self, place: u8) -> Option<(u8, u8)> {
        let row = place.checked_div(self.head.cols)?;
        Some((row, place.checked_rem(self.head.cols)?))
    }

    /// The pairs this key is in.
    pub(super) fn pairs_with(&self, place: u8) -> Vec<InPair> {
        let pairs = self.pairs();
        let with = (0..u8::MAX).zip(&pairs).filter(|(_, p)| p[2] != 0);
        with.filter_map(|(number, pair)| {
            let (one, other) = keys_of(*pair);
            let (one, other) = (self.place(one)?, self.place(other)?);
            let with = match place {
                p if p == one => other,
                p if p == other => one,
                _ => return None,
            };
            Some(InPair {
                number,
                with,
                kind: pair[2],
                is_first: place == one,
            })
        })
        .collect()
    }

    /// The pair of this key, when neither of the two has anything else besides.
    pub(super) fn only_pair(&self, place: u8) -> Option<InPair> {
        let alone = |p: u8| !self.key(p).has_job() && self.pairs_with(p).len() == 1;
        let pair = *self.pairs_with(place).first()?;
        (alone(place) && alone(pair.with)).then_some(pair)
    }

    /// How a key reacts in the end: mode, depth, and how far it moves.
    pub(super) fn reacts(&self, place: u8) -> [u8; 4] {
        self.key(place).with(self.all())
    }

    /// How a key reacts and its second job, in the numbers that the rest of this program has for magnetic keys, which are those of
    /// another maker.
    fn depth(&self, place: u8) -> RawDepth {
        let [mode, depth, press, release] = self.reacts(place);
        let slot = self.key(place);
        let nobody = keymap::jobs::NOBODY;
        let by_depth = (keymap::jobs::BY_DEPTH, nobody);
        let (job, partner) = if self.pairs_with(place).is_empty() {
            match slot {
                slot if !slot.has_job() => (0, nobody),
                slot if slot.stays() => (keymap::jobs::STAYS, nobody),
                _ => by_depth,
            }
        } else {
            self.only_pair(place)
                .map_or(by_depth, |pair| match pair.job() {
                    KeyJob::LastWins { .. } => (keymap::jobs::LAST_WINS, pair.with),
                    KeyJob::OneOf { counts, .. } => (keymap::jobs::one_of(counts), pair.with),
                    KeyJob::None
                    | KeyJob::TapHold { .. }
                    | KeyJob::Stays { .. }
                    | KeyJob::ByDepth(_)
                    | KeyJob::Other => by_depth,
                })
        };
        RawDepth {
            position: place,
            count: depth.into(),
            per_mm: 10,
            mode: Some(keymap::reacting(mode == RAPID) | job),
            steps: Some([press.into(), release.into()]),
            ends: None,
            top: None,
            deep: None,
            job: Some(RawJob {
                partner,
                hold: 0,
                tap: [0; 4],
            }),
        }
    }

    pub(super) fn all_depths(&self) -> Vec<RawDepth> {
        self.places().map(|p| self.depth(p)).collect()
    }

    /// The places that are not as in `now`; `None` when every byte is the same.
    pub(super) fn differing(&self, now: &Self) -> Option<Vec<KeyPosition>> {
        if self == now {
            return None;
        }
        let same = |p: &u8| {
            self.key(*p) == now.key(*p)
                && self.reacts(*p) == now.reacts(*p)
                && self.pairs_with(*p) == now.pairs_with(*p)
                && self.several_of(*p) == now.several_of(*p)
        };
        let places = self.places().filter(|p| !same(p));
        Some(places.map(|p| KeyPosition(p.into())).collect())
    }

    /// Adds how the keys react to what is known of what they do.
    pub(super) fn tell(&self, ids: (u16, u16), reading: &mut KeyReading) {
        let board = boards::find(ids);
        let has = |p: u8| board.as_ref().is_some_and(|b| b.has(p.into()));
        let depths = self.all_depths();
        let shown = depths.iter().filter(|d| has(d.position));
        let shown = shown.map(|d| KeyDepth {
            position: d.position.into(),
            press: PressDepth(d.count.saturating_mul(10)),
            rapid: keymap::is_rapid(d.mode.unwrap_or(0)),
            moves: keymap::moves(d),
            ends: None,
            job: Some(self.job(d.position)),
        });
        reading.depths = shown.collect();
        reading.limits = limits(ids);
        reading.depths_not_tried = true;
        reading.rapid_not_tried = true;
        let can = reading.limits.is_some();
        reading.jobs = KeyJobs {
            by_letter: None,
            by_depth: reading.limits.map(|limits| DepthJobs {
                points: Some([limits, limits]),
                besides: 4,
                second_may_be: None,
                by_state: false,
                at_once: true,
                up_first_only_after_second: true,
            }),
            last_wins: can,
            one_of: can.then_some(PairWays::Known),
            tap_hold: false,
            own_tap_time: false,
            stays: can,
            lets_go: false,
            repeats: false,
            not_tried: can,
        };
        reading.map.profile = self.head.profile;
        reading.stored = self.to_store();
        reading.raw_depths = depths;
    }
}

/// The depths that this keyboard is known to take.
pub(super) fn limits(ids: (u16, u16)) -> Option<DepthLimits> {
    let (least, most) = boards::depths(ids).filter(|(_, most)| *most > 0)?;
    let depth = |tenths: u8| PressDepth(u16::from(tenths).saturating_mul(10));
    Some(DepthLimits {
        min: depth(least),
        max: depth(most),
    })
}

/// Whether a copy of a keyboard with so many rows and columns is whole. One from before the keyboard told how its keys react has none.
pub(in crate::input) fn is_whole(
    ids: (u16, u16),
    size: (u8, u8),
    profile: u8,
    copy: &[u8],
    depths: &[RawDepth],
) -> bool {
    if copy.is_empty() {
        return profile == 0 && depths.is_empty();
    }
    if let Some((index, _)) = super::fine::copied(copy) {
        // A valid original may exceed the conservative write limit for
        // this variant. Its remap and profile identity still matter.
        if index != profile || size != (6, 16) || super::fine::write_limits(ids).is_none() {
            return false;
        }
        return match super::fine::Saved::of(copy) {
            Some(saved) => saved.ids == ids && saved.depths() == depths,
            None => depths.is_empty(),
        };
    }
    Profile::stored(copy).is_some_and(|p| {
        let of = p.all_depths();
        (p.head.rows, p.head.cols) == size
            && p.head.profile == profile
            && of.len() == depths.len()
            && of.iter().zip(depths).all(|(a, b)| a.is_but_for_the_job(b))
    })
}

/// How the keys react by the bytes of a copy; `None` without them.
pub(in crate::input) fn depths_of(copy: &[u8]) -> Option<Vec<RawDepth>> {
    if let Some(saved) = super::fine::Saved::of(copy) {
        return Some(saved.depths());
    }
    Some(Profile::stored(copy)?.all_depths())
}

/// The keys whose second job is not as in the copy, each with the one of then.
pub(in crate::input) fn changed_jobs(copy: &[u8], now: &[u8]) -> Vec<(KeyPosition, KeyJob)> {
    let Some((then, now)) = Profile::stored(copy).zip(Profile::stored(now)) else {
        return Vec::new();
    };
    let differs = then.places().filter(|p| then.job(*p) != now.job(*p));
    differs
        .map(|p| (KeyPosition(p.into()), then.job(p)))
        .collect()
}
