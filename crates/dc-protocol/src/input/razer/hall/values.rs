//! What a keyboard says of how its keys react.

use dc_core::input_keys::{DepthLimits, KeyDepth, KeyJobs, KeyPosition, PressDepth};

use super::super::buttons::{self, Block};
use super::{Form, Hall, TENTH, assigned};
use crate::input::keys::{KeyReading, RawDepth, RawJob};
use crate::input::rongyuan::keymap;

/// How many units are a millimetre.
const PER_MM: u16 = 16_380;
/// The deepest any of them goes, 4.0 mm. The 8KHz one allows a little more; that is read and not set.
const DEEPEST: u16 = 65_520;
/// How many bytes a key has in a copy, and how many come before them.
const COPIED: usize = 10;
const HEAD: usize = 4;

/// One key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) form: Form,
    pub(super) number: u8,
    /// Where it is let go, and where it counts as pressed.
    pub(super) release: u16,
    pub(super) press: u16,
    pub(super) rapid: bool,
    /// How far it moves for rapid trigger, up and down.
    pub(super) up: u16,
    pub(super) down: u16,
    /// What it does, where the keyboard has that together with its depths and it was just read.
    pub(super) does: Option<Block>,
}

/// Whether one of these keyboards has a key with this number.
pub(super) fn is_key(number: u8) -> bool {
    let mut words = super::HALL.iter().filter(|h| h.form == Form::Words);
    words.any(|h| buttons::numbers_of(h.product).contains(&number))
}

/// Whether these bytes of a pair may be sent: two keys, or none.
pub(super) fn pair_can_be_set([on, one, other]: [u8; 3]) -> bool {
    match on {
        0 => [one, other].iter().all(|k| *k == 0 || is_key(*k)),
        1 => one != other && is_key(one) && is_key(other),
        _ => false,
    }
}

impl Key {
    pub(super) fn of_depth([number, a, b, c, d]: [u8; 5]) -> Self {
        Self {
            number,
            release: u16::from_be_bytes([a, b]),
            press: u16::from_be_bytes([c, d]),
            rapid: false,
            up: 0,
            down: 0,
            form: Form::Words,
            does: None,
        }
    }

    /// `None` when it is neither on nor off.
    pub(super) fn of_rapid([number, on, a, b, c, d]: [u8; 6]) -> Option<Self> {
        (on <= 1).then_some(Self {
            number,
            release: 0,
            press: 0,
            rapid: on == 1,
            up: u16::from_be_bytes([a, b]),
            down: u16::from_be_bytes([c, d]),
            form: Form::Words,
            does: None,
        })
    }

    pub(super) fn take_rapid(&mut self, from: Self) {
        (self.rapid, self.up, self.down) = (from.rapid, from.up, from.down);
    }

    pub(super) fn depth_bytes(&self) -> [u8; 5] {
        let ([a, b], [c, d]) = (self.release.to_be_bytes(), self.press.to_be_bytes());
        [self.number, a, b, c, d]
    }

    pub(super) fn rapid_bytes(&self) -> [u8; 6] {
        let ([a, b], [c, d]) = (self.up.to_be_bytes(), self.down.to_be_bytes());
        [self.number, self.rapid.into(), a, b, c, d]
    }

    /// Whether it is something such a keyboard can say.
    fn is_sound(&self) -> bool {
        match self.form {
            Form::Words => true,
            Form::Assigned => assigned::is_sound(self),
        }
    }

    /// Whether its depth is one that may be sent.
    pub(super) fn depth_can_be_set(&self) -> bool {
        match self.form {
            Form::Words => {
                let deep = (TENTH..=DEEPEST).contains(&self.press);
                is_key(self.number) && deep && self.release < self.press
            }
            Form::Assigned => assigned::depth_can_be_set(self),
        }
    }

    /// Whether it reacts as `other`, and does the same where both say what.
    fn is_as(&self, other: &Self) -> bool {
        let does = self.does.zip(other.does).is_none_or(|(a, b)| a == b);
        let plain = |k: &Self| Self { does: None, ..*k };
        does && plain(self) == plain(other)
    }

    /// The same for rapid trigger. A 0 would leave what the keyboard has, which then could not be compared.
    pub(super) fn rapid_can_be_set(&self) -> bool {
        self.form == Form::Words
            && is_key(self.number)
            && [self.up, self.down]
                .iter()
                .all(|n| (1..=DEEPEST).contains(n))
    }
}

/// How all keys react.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Values {
    /// The stored profile that is in use. These are what the keyboard does now, which can differ from what is stored there.
    pub(super) profile: u8,
    pub(super) keys: Vec<Key>,
    /// Whether there is a pair, and its keys.
    pub(super) pair: [u8; 3],
}

impl Values {
    /// `None` when it is nothing such a keyboard can say.
    pub(super) fn new(profile: u8, keys: Vec<Key>, pair: [u8; 3]) -> Option<Self> {
        let sound = !keys.is_empty() && pair[0] <= 1;
        // One that does not know the question can answer it with zeros. Where what the keys do is in the answer, too, zeros are what the maker's app
        // leaves there.
        let some = keys.iter().any(|k| k.press > 0 || k.form == Form::Assigned);
        (sound && some).then_some(Self {
            profile,
            keys,
            pair,
        })
    }

    pub(super) fn key(&self, number: u8) -> Option<Key> {
        self.keys.iter().find(|k| k.number == number).copied()
    }

    pub(super) fn set(&mut self, new: Key) {
        if let Some(key) = self.keys.iter_mut().find(|k| k.number == new.number) {
            *key = new;
        }
    }

    /// The other key of the pair, when this one is in it.
    pub(super) fn other_of(&self, number: u8) -> Option<u8> {
        match self.pair {
            [1, one, other] if one == number => Some(other),
            [1, one, other] if other == number => Some(one),
            _ => None,
        }
    }

    pub(super) fn to_store(&self) -> Vec<u8> {
        let mut copy = vec![self.profile];
        copy.extend(self.pair);
        for key in &self.keys {
            copy.extend(key.depth_bytes());
            // Without its number, which is there already.
            copy.extend(key.rapid_bytes().iter().skip(1));
        }
        copy
    }

    /// What the keyboard did when the copy was made.
    pub(super) fn stored(form: Form, copy: &[u8]) -> Option<Self> {
        let (live, rest) = halves(form, copy)?;
        let live = Self::one(form, live)?;
        // What is behind it has to be whole, too.
        let sound = rest.is_empty() || Self::one(form, rest).is_some_and(|r| r.is_like(&live));
        sound.then_some(live)
    }

    /// What the stored profile had then; `None` when the copy does not say it.
    pub(super) fn at_rest(form: Form, copy: &[u8]) -> Option<Self> {
        Self::stored(form, copy)?;
        Self::one(form, halves(form, copy)?.1)
    }

    fn is_like(&self, other: &Self) -> bool {
        let numbers = |v: &Self| v.keys.iter().map(|k| k.number).collect::<Vec<_>>();
        self.profile == other.profile && numbers(self) == numbers(other)
    }

    fn one(form: Form, copy: &[u8]) -> Option<Self> {
        let (&[profile, pair @ ..], keys) = copy.split_first_chunk::<HEAD>()?;
        let (keys, rest) = keys.as_chunks::<COPIED>();
        let key = |bytes: &[u8; COPIED]| {
            let (depth, rapid) = bytes.split_first_chunk::<5>()?;
            let mut key = Key::of_depth(*depth);
            let mut with_number = [key.number; 6];
            with_number.get_mut(1..)?.copy_from_slice(rapid);
            key.take_rapid(Key::of_rapid(with_number)?);
            key.form = form;
            Some(key).filter(Key::is_sound)
        };
        let keys: Option<Vec<Key>> = keys.iter().map(key).collect();
        let stored = Self::new(profile, keys?, pair)?;
        rest.is_empty().then_some(stored)
    }

    /// How a key reacts and its second job, in the numbers that the rest of this program has for magnetic keys, which are those of
    /// another maker.
    fn depth(&self, key: &Key) -> RawDepth {
        if key.form == Form::Assigned {
            return assigned::depth(key);
        }
        let (job, partner) = match self.other_of(key.number) {
            Some(other) => (keymap::jobs::LAST_WINS, other),
            None => (0, keymap::jobs::NOBODY),
        };
        RawDepth {
            position: key.number,
            count: key.press,
            per_mm: PER_MM,
            mode: Some(keymap::reacting(key.rapid) | job),
            steps: Some([key.down, key.up]),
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

    pub(super) fn depths(&self) -> Vec<RawDepth> {
        self.keys.iter().map(|k| self.depth(k)).collect()
    }

    /// The keys that are not as in `now`.
    pub(super) fn differing(&self, now: &Self) -> Vec<KeyPosition> {
        let same = |k: &Key| {
            now.key(k.number).is_some_and(|n| k.is_as(&n))
                && self.other_of(k.number) == now.other_of(k.number)
        };
        let keys = self.keys.iter().filter(|k| !same(k));
        keys.map(|k| k.number.into()).collect()
    }

    /// Adds how the keys react to what is known of what they do.
    pub(super) fn tell(&self, hall: &Hall, reading: &mut KeyReading) {
        let depths = self.depths();
        let words = hall.form == Form::Words;
        reading.depths = if words {
            depths.iter().filter_map(shown).collect()
        } else {
            depths.iter().map(assigned::shown).collect()
        };
        reading.limits = Some(limits(hall));
        reading.layout = buttons::hall_layout(hall.product);
        reading.fixed = Some(ONLY_REACT);
        reading.rapid_needs_one = words;
        // The older ones have no rapid trigger: nothing moves for it.
        reading.farthest_move = Some(if words { FARTHEST } else { PressDepth(0) });
        reading.not_tried = false;
        reading.depths_not_tried = !hall.tried;
        reading.rapid_not_tried = words && !hall.tried;
        reading.jobs = KeyJobs {
            last_wins: words,
            not_tried: !hall.tried,
            ..KeyJobs::default()
        };
        // Only what it does now is written, and that is gone without power.
        reading.kept = false;
        reading.stored = self.to_store();
        reading.raw_depths = depths;
    }
}

/// A depth, when it is a whole number of tenths.
fn shown(depth: &RawDepth) -> Option<KeyDepth> {
    let exact = depth.count > 0 && depth.count.is_multiple_of(TENTH);
    exact.then(|| KeyDepth {
        position: depth.position.into(),
        press: PressDepth(depth.count.div_euclid(TENTH).saturating_mul(10)),
        rapid: keymap::is_rapid(depth.mode.unwrap_or(0)),
        moves: keymap::moves(depth),
        ends: None,
        job: keymap::jobs::job(depth),
    })
}

/// The two parts of a copy: what the keyboard did, and what its stored profile had, which older copies lack. Both are equally long. In the second the first
/// byte has the profile, too, so where it begins is known from the number of keys: a copy has the same key in the middle again.
fn halves(form: Form, copy: &[u8]) -> Option<(&[u8], &[u8])> {
    let half = copy.len() / 2;
    let first = copy.get(HEAD);
    let again = half.checked_add(HEAD).and_then(|at| copy.get(at));
    let whole = half.checked_sub(HEAD)?.is_multiple_of(COPIED) && copy.len().is_multiple_of(2);
    let two = form == Form::Words && whole && half > HEAD && first == again;
    Some(if two {
        copy.split_at(half)
    } else {
        copy.split_at(copy.len())
    })
}

const ONLY_REACT: &str = "on this keyboard only how deep a key must go and how it reacts are changed from here, not what it does";

/// The farthest a key can be set to move for rapid trigger: 1.0 mm, the last step of the firmware (protocol.md L64), and what
/// `OpenMouse-Project/keyboard-protocol` 518e27c7 allows (`src/razer/index.ts` L155-L159).
pub(super) const FARTHEST: PressDepth = PressDepth(100);

pub(super) fn limits(hall: &Hall) -> DepthLimits {
    DepthLimits {
        min: PressDepth(u16::from(hall.least).saturating_mul(10)),
        max: PressDepth(u16::from(hall.most).saturating_mul(10)),
    }
}

/// Whether a copy of these is one of the keyboard with this product id, and has these depths.
pub(in crate::input) fn is_whole(
    product: u16,
    profile: u8,
    copy: &[u8],
    depths: &[RawDepth],
) -> bool {
    let numbers = buttons::numbers_of(product);
    let form = super::of(product).map(|h| h.form);
    let copy = form.and_then(|form| Values::stored(form, copy));
    copy.is_some_and(|v| {
        v.profile == profile && v.keys.iter().map(|k| k.number).eq(numbers) && v.depths() == depths
    })
}
