//! What a keyboard says of how its keys react.

use dc_core::input_keys::{DepthLimits, KeyDepth, KeyJobs, KeyPosition, PressDepth};

use super::super::buttons;
use super::{Hall, TENTH};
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
    pub(super) number: u8,
    /// Where it is let go, and where it counts as pressed.
    pub(super) release: u16,
    pub(super) press: u16,
    pub(super) rapid: bool,
    /// How far it moves for rapid trigger, up and down.
    pub(super) up: u16,
    pub(super) down: u16,
}

/// Whether one of these keyboards has a key with this number.
pub(super) fn is_key(number: u8) -> bool {
    super::HALL
        .iter()
        .any(|h| buttons::numbers_of(h.product).contains(&number))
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

    /// Whether its depth is one that may be sent.
    pub(super) fn depth_can_be_set(&self) -> bool {
        is_key(self.number) && (TENTH..=DEEPEST).contains(&self.press) && self.release < self.press
    }

    /// The same for rapid trigger. A 0 would leave what the keyboard has, which then could not be compared.
    pub(super) fn rapid_can_be_set(&self) -> bool {
        is_key(self.number)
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
        // One that does not know the question can answer it with zeros.
        let some = keys.iter().any(|k| k.press > 0);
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

    pub(super) fn stored(copy: &[u8]) -> Option<Self> {
        let (&[profile, pair @ ..], keys) = copy.split_first_chunk::<HEAD>()?;
        let (keys, rest) = keys.as_chunks::<COPIED>();
        let key = |bytes: &[u8; COPIED]| {
            let (depth, rapid) = bytes.split_first_chunk::<5>()?;
            let mut key = Key::of_depth(*depth);
            let mut with_number = [key.number; 6];
            with_number.get_mut(1..)?.copy_from_slice(rapid);
            key.take_rapid(Key::of_rapid(with_number)?);
            Some(key)
        };
        let keys: Option<Vec<Key>> = keys.iter().map(key).collect();
        let stored = Self::new(profile, keys?, pair)?;
        rest.is_empty().then_some(stored)
    }

    /// How a key reacts and its second job, in the numbers that the rest of this program has for magnetic keys, which are those of
    /// another maker.
    fn depth(&self, key: &Key) -> RawDepth {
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
            now.key(k.number) == Some(*k) && self.other_of(k.number) == now.other_of(k.number)
        };
        let keys = self.keys.iter().filter(|k| !same(k));
        keys.map(|k| k.number.into()).collect()
    }

    /// Adds how the keys react to what is known of what they do.
    pub(super) fn tell(&self, hall: &Hall, reading: &mut KeyReading) {
        let depths = self.depths();
        let exact = depths
            .iter()
            .filter(|d| d.count > 0 && d.count.is_multiple_of(TENTH));
        let shown = exact.map(|d| KeyDepth {
            position: d.position.into(),
            press: PressDepth(d.count.div_euclid(TENTH).saturating_mul(10)),
            rapid: keymap::is_rapid(d.mode.unwrap_or(0)),
            moves: keymap::moves(d),
            ends: None,
            job: keymap::jobs::job(d),
        });
        reading.depths = shown.collect();
        reading.limits = Some(limits(hall));
        reading.layout = buttons::hall_layout(hall.product);
        reading.fixed = Some(ONLY_REACT);
        reading.rapid_needs_one = true;
        reading.farthest_move = Some(FARTHEST);
        reading.not_tried = false;
        reading.depths_not_tried = !hall.tried;
        reading.rapid_not_tried = !hall.tried;
        reading.jobs = KeyJobs {
            last_wins: true,
            not_tried: !hall.tried,
            ..KeyJobs::default()
        };
        // Only what it does now is written, and that is gone without power.
        reading.kept = false;
        reading.stored = self.to_store();
        reading.raw_depths = depths;
    }
}

const ONLY_REACT: &str = "on this keyboard only how deep a key must go and how it reacts are changed from here, not what it does";

/// The farthest a key can be set to move for rapid trigger: 1.0 mm, the last step of the firmware (protocol.md L64), and what
/// `OpenMouse-Project/keyboard-protocol` 518e27c7 allows (`src/razer/index.ts` L155-L159).
pub(super) const FARTHEST: PressDepth = PressDepth(100);

pub(super) fn limits(hall: &Hall) -> DepthLimits {
    DepthLimits {
        min: PressDepth(10),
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
    Values::stored(copy).is_some_and(|v| {
        v.profile == profile && v.keys.iter().map(|k| k.number).eq(numbers) && v.depths() == depths
    })
}
