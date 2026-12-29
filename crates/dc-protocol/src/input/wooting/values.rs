//! What a keyboard holds of how its keys react, and what they do: four messages of its profile.
//!
//! A key is named by its row and column, `row << 5 | column`. Outside of here its place is counted along the rows of [`COLS`].
//!
//! Sources, both with captures of a real 60HE+: `eng1n88r/wooting` 7d4c6ad0, `docs/protocol.md` and `docs/captures/README.md` (firmware 2.14.1);
//! `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/wooting-support.md` and `src/wooting/index.ts` (firmware 2.13.0, and Wootility 5.4.2).

use dc_core::input_keys::{
    DepthLimits, KeyAction, KeyBinding, KeyDepth, KeyJobs, KeyMap, KeyOffer, KeyStroke,
    OtherAction, PressDepth,
};

use super::proto::{Field, Value, fields, message, numbers};
use crate::input::keys::{KeyReading, Layout, RawDepth, RawJob, RawKey};
use crate::input::rongyuan::keymap;

pub(super) const ROWS: u8 = 6;
pub(super) const COLS: u8 = 21;
/// A code for no key.
const NOTHING: u8 = 0xFF;
/// The bit that every distance has, and the largest number beside it, which is 4.0 mm.
const DISTANCE: u16 = 0x4000;
const FULL: u32 = 0x3FFF;
const FULL_MM: u32 = 400;
/// The most groups of keys for rapid trigger, and keys in one: Wootility 5.4.2.
const MOST_GROUPS: usize = 30;
const MOST_IN_GROUP: usize = 10;
/// Of a pair the key that was pressed last: "Last Input Priority".
const LAST_WINS: u64 = 4;
/// The most keys with a job of their own: one message of Wootility has no more.
const MOST_JOBS: usize = 10;

const FN: &str = "the Fn key always stays the Fn key";
const ONLY_REACT: &str = "on this keyboard only how deep a key must go and how it reacts are changed from here, not what it does";

/// A distance in hundredths of a millimetre as the keyboard has it.
pub(super) fn code(PressDepth(hundredths): PressDepth) -> Option<u16> {
    let all = u32::from(hundredths).checked_mul(FULL)?;
    let rounded = all.checked_add(FULL_MM / 2)?.checked_div(FULL_MM)?;
    let number = u16::try_from(rounded).ok()?;
    (number < DISTANCE).then_some(DISTANCE | number)
}

/// In hundredths of a millimetre, and whether that is exact, to the last count. `None` for what is no distance.
pub(super) fn distance(code: u16) -> Option<(PressDepth, bool)> {
    let number = u32::from(code.checked_sub(DISTANCE)?);
    if number > FULL {
        return None;
    }
    let hundredths = number.checked_mul(FULL_MM)?.checked_add(FULL / 2)? / FULL;
    let depth = PressDepth(u16::try_from(hundredths).ok()?);
    let near = self::code(depth).is_some_and(|c| c.abs_diff(code) <= 1);
    Some((depth, near))
}

/// How far a key moves for rapid trigger, by numbers of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Own {
    pub(super) down: u16,
    /// `None` when it is the same.
    pub(super) up: Option<u16>,
    /// Whether it also reacts above the depth at which the key counts as pressed.
    pub(super) all_the_way: bool,
}

/// What stands about rapid trigger of one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Rapid {
    /// Nothing: as all keys.
    AsAll,
    Off,
    /// On, with the distances of all keys.
    On,
    Own(Own),
}

/// What all keys have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Base {
    pub(super) press: u16,
    pub(super) rapid: bool,
    pub(super) down: u16,
    pub(super) up: u16,
    pub(super) all_the_way: bool,
}

/// A profile, as far as it is about the keys. The messages are kept byte for byte: what goes back is them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::input) struct Values {
    pub(super) slot: u8,
    pub(super) base: Vec<u8>,
    pub(super) depths: Vec<u8>,
    pub(super) rapids: Vec<u8>,
    pub(super) jobs: Vec<u8>,
}

/// The number of the key at a place, counted along the rows.
pub(super) fn matrix(place: u8) -> Option<u8> {
    let row = place.checked_div(COLS)?;
    (row < ROWS).then_some(row << 5 | place.checked_rem(COLS)?)
}

pub(super) fn place(matrix: u64) -> Option<u8> {
    let matrix = u8::try_from(matrix).ok()?;
    let (row, col) = (matrix >> 5, matrix & 31);
    let inside = row < ROWS && col < COLS;
    inside.then_some(row.checked_mul(COLS)?.checked_add(col)?)
}

pub(super) fn places() -> std::ops::Range<u8> {
    0..ROWS.saturating_mul(COLS)
}

/// One key with a job of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Job {
    /// Its place.
    pub(super) key: u8,
    /// The other key, when it is a pair of which the last one pressed counts.
    pub(super) last_wins_with: Option<u8>,
    /// The other key of any kind of pair.
    pub(super) other: Option<u8>,
    /// Whether it is for the first layer.
    pub(super) first_layer: bool,
}

fn distance_in(all: &[Field], number: u32) -> Option<u16> {
    let value = all.iter().find_map(|f| f.is(number))?;
    u16::try_from(value).ok().filter(|v| distance(*v).is_some())
}

fn flag_in(all: &[Field], number: u32) -> bool {
    all.iter().find_map(|f| f.is(number)).unwrap_or(0) != 0
}

impl Values {
    pub(super) fn base(&self) -> Option<Base> {
        let all = fields(&self.base)?;
        let down = distance_in(&all, 4)?;
        Some(Base {
            press: distance_in(&all, 1)?,
            rapid: flag_in(&all, 3),
            down,
            up: distance_in(&all, 8).unwrap_or(down),
            all_the_way: !flag_in(&all, 7),
        })
    }

    /// The depths that keys have of their own, each with the number of its key. `None` when there is something in the message that is not known.
    pub(super) fn own_depths(&self) -> Option<Vec<(u8, u16)>> {
        let mut own = Vec::new();
        for field in fields(&self.depths)? {
            let Value::Bytes(list) = &field.value else {
                return None;
            };
            if field.number != 4 {
                return None;
            }
            let list = fields(list)?;
            if list.iter().any(|f| f.number != 1) {
                return None;
            }
            for value in numbers(&list, 1)? {
                let depth = u16::try_from(value >> 16).ok()?;
                distance(depth)?;
                own.push((place(value & 0xFFFF)?, depth));
            }
        }
        Some(own)
    }

    /// The groups of keys for rapid trigger.
    pub(super) fn groups(&self) -> Option<Vec<(Vec<u8>, Rapid)>> {
        let mut groups = Vec::new();
        for field in fields(&self.rapids)? {
            let (1, Value::Bytes(group)) = (field.number, &field.value) else {
                return None;
            };
            let group = fields(group)?;
            let keys = numbers(&group, 1)?.into_iter().map(place);
            let keys: Option<Vec<u8>> = keys.collect();
            let mut rapid = None;
            for field in group.iter().filter(|f| f.number != 1) {
                rapid = Some(match (field.number, &field.value) {
                    (3, Value::Number(0)) => Rapid::Off,
                    (3, Value::Number(1)) => Rapid::On,
                    (2, Value::Bytes(own)) => {
                        let own = fields(own)?;
                        if own.iter().any(|f| !(1..=3).contains(&f.number)) {
                            return None;
                        }
                        Rapid::Own(Own {
                            down: distance_in(&own, 1)?,
                            up: distance_in(&own, 2),
                            all_the_way: flag_in(&own, 3),
                        })
                    }
                    _ => return None,
                });
            }
            groups.push((keys?, rapid?));
        }
        Some(groups)
    }

    /// The keys with a job of their own.
    pub(super) fn jobs(&self) -> Option<Vec<Job>> {
        let mut jobs = Vec::new();
        for field in fields(&self.jobs)? {
            let (1, Value::Bytes(item)) = (field.number, &field.value) else {
                continue;
            };
            let item = fields(item)?;
            let of = |number| item.iter().find_map(|f| f.is(number));
            let pair = item.iter().find_map(|f| match &f.value {
                Value::Bytes(pair) if matches!(f.number, 4 | 5) => Some((f.number, fields(pair)?)),
                Value::Bytes(_) | Value::Number(_) => None,
            });
            let other = pair
                .as_ref()
                .and_then(|(_, p)| place(p.iter().find_map(|f| f.is(1))?));
            let last = pair.is_some_and(|(kind, p)| {
                kind == 5 && p.iter().find_map(|f| f.is(2)) == Some(LAST_WINS)
            });
            jobs.push(Job {
                key: place(of(8)?)?,
                last_wins_with: other.filter(|_| last),
                other,
                first_layer: of(9).unwrap_or(0) == 0,
            });
        }
        Some(jobs)
    }

    /// The bytes for a copy: each message with its length before it.
    pub(super) fn to_store(&self) -> Vec<u8> {
        let mut copy = vec![self.slot];
        for part in [&self.base, &self.depths, &self.rapids, &self.jobs] {
            copy.extend(u16::try_from(part.len()).unwrap_or(0).to_le_bytes());
            copy.extend(part);
        }
        copy
    }

    pub(super) fn stored(copy: &[u8]) -> Option<Self> {
        let (slot, mut rest) = copy.split_first()?;
        let mut part = || {
            let (length, after) = rest.split_first_chunk()?;
            let length = usize::from(u16::from_le_bytes(*length));
            let (part, after) = after.split_at_checked(length)?;
            rest = after;
            Some(part.to_vec())
        };
        let values = Self {
            slot: *slot,
            base: part()?,
            depths: part()?,
            rapids: part()?,
            jobs: part()?,
        };
        (rest.is_empty() && values.keys().is_some()).then_some(values)
    }

    /// How every place reacts, in the numbers that the rest of this program has for magnetic keys, which are those of another maker. `None`
    /// when a message has something that is not known: then nothing is shown or changed.
    pub(super) fn keys(&self) -> Option<Vec<(RawDepth, bool)>> {
        let base = self.base()?;
        let (own, groups, jobs) = (self.own_depths()?, self.groups()?, self.jobs()?);
        places()
            .map(|place| Self::key(place, base, &own, &groups, &jobs))
            .collect()
    }

    /// One place, and whether its depth is a whole number of hundredths.
    fn key(
        place: u8,
        base: Base,
        own: &[(u8, u16)],
        groups: &[(Vec<u8>, Rapid)],
        jobs: &[Job],
    ) -> Option<(RawDepth, bool)> {
        let own = own.iter().rev().find(|(p, _)| *p == place).map(|(_, d)| *d);
        let (PressDepth(count), exact) = distance(own.unwrap_or(base.press))?;
        let rapid = groups.iter().rev().find(|(keys, _)| keys.contains(&place));
        let (on, down, up) = match rapid.map(|(_, r)| r) {
            None | Some(Rapid::AsAll) => (base.rapid, base.down, base.up),
            Some(Rapid::Off) => (false, base.down, base.up),
            Some(Rapid::On) => (true, base.down, base.up),
            Some(Rapid::Own(own)) => (true, own.down, own.up.unwrap_or(own.down)),
        };
        let steps = [distance(down)?.0.0, distance(up)?.0.0];
        let of = |j: &&Job| j.key == place || j.other == Some(place);
        let mine: Vec<&Job> = jobs.iter().filter(of).collect();
        let nobody = keymap::jobs::NOBODY;
        let (job, partner) = match mine.as_slice() {
            [] => (0, nobody),
            [one] if one.first_layer && one.last_wins_with.is_some() => {
                let other = if one.key == place {
                    one.other
                } else {
                    Some(one.key)
                };
                (keymap::jobs::LAST_WINS, other.unwrap_or(nobody))
            }
            [..] => (keymap::jobs::BY_DEPTH, nobody),
        };
        let depth = RawDepth {
            position: place,
            count,
            per_mm: 100,
            mode: Some(keymap::reacting(on) | job),
            steps: Some(steps),
            job: Some(RawJob {
                partner,
                hold: 0,
                tap: [0; 4],
            }),
        };
        Some((depth, exact))
    }

    pub(super) fn raw_depths(&self) -> Vec<RawDepth> {
        let keys = self.keys().unwrap_or_default();
        keys.into_iter().map(|(d, _)| d).collect()
    }

    /// What is there about rapid trigger of one key.
    pub(super) fn rapid_of(&self, place: u8) -> Option<Rapid> {
        let groups = self.groups()?;
        let of = groups
            .into_iter()
            .rev()
            .find(|(keys, _)| keys.contains(&place));
        Some(of.map_or(Rapid::AsAll, |(_, rapid)| rapid))
    }

    /// The same with these depths of their own.
    pub(super) fn with_depths(&self, own: &[(u8, u16)]) -> Option<Self> {
        let values = own.iter().map(|(place, depth)| {
            let value = u64::from(*depth) << 16 | u64::from(matrix(*place)?);
            Some(Field::number(1, value))
        });
        let values: Vec<Field> = values.collect::<Option<_>>()?;
        let depths = if values.is_empty() {
            Vec::new()
        } else {
            message(&[Field::bytes(4, message(&values))])
        };
        Some(Self {
            depths,
            ..self.clone()
        })
    }

    /// The same with these keys in the groups they belong to. The groups that are not touched stay byte for byte. `None` when there is no
    /// room for so many groups.
    pub(super) fn with_rapids(&self, new: &[(u8, Rapid)]) -> Option<Self> {
        let moved = |key: &u8| new.iter().any(|(k, _)| k == key);
        let mut groups = Vec::new();
        for (field, (keys, rapid)) in fields(&self.rapids)?.into_iter().zip(self.groups()?) {
            if !keys.iter().any(moved) {
                groups.push(field);
                continue;
            }
            let left: Vec<u8> = keys.into_iter().filter(|k| !moved(k)).collect();
            groups.extend(group(&left, &rapid)?);
        }
        let mut kinds: Vec<(Rapid, Vec<u8>)> = Vec::new();
        for (key, rapid) in new.iter().filter(|(_, r)| *r != Rapid::AsAll) {
            match kinds.iter_mut().find(|(r, _)| r == rapid) {
                Some((_, keys)) => keys.push(*key),
                None => kinds.push((rapid.clone(), vec![*key])),
            }
        }
        for (rapid, keys) in &kinds {
            for some in keys.chunks(MOST_IN_GROUP) {
                groups.extend(group(some, rapid)?);
            }
        }
        (groups.len() <= MOST_GROUPS).then(|| Self {
            rapids: message(&groups),
            ..self.clone()
        })
    }

    /// The same with a pair of which the last key counts. `None` when there is no room.
    pub(super) fn with_pair(&self, one: u8, other: u8) -> Option<Self> {
        let number = |number, place| Some(Field::number(number, matrix(place)?));
        let pair = message(&[
            number(1, other)?,
            Field::number(2, LAST_WINS),
            Field::number(3, 0_u8),
        ]);
        let item = message(&[
            Field::bytes(5, pair),
            number(8, one)?,
            Field::number(9, 0_u8),
        ]);
        self.with_items(|items| items.push(Field::bytes(1, item)))
    }

    /// The same without the pair that this key is in.
    pub(super) fn without_pair(&self, place: u8) -> Option<Self> {
        let jobs = self.jobs()?;
        let of = |j: &Job| j.last_wins_with.is_some() && (j.key == place || j.other == Some(place));
        let mut keep = jobs.iter().map(|j| !of(j));
        self.with_items(|items| items.retain(|_| keep.next().unwrap_or(true)))
    }

    /// Changes the list of jobs, and the number that says how many there are. What else is in the message stays.
    fn with_items(&self, change: impl FnOnce(&mut Vec<Field>)) -> Option<Self> {
        let all = fields(&self.jobs)?;
        let (mut items, mut rest): (Vec<Field>, Vec<Field>) =
            all.into_iter().partition(|f| f.number == 1);
        change(&mut items);
        if items.len() > MOST_JOBS {
            return None;
        }
        let count = u64::try_from(items.len()).ok()?;
        if rest.is_empty() {
            rest = vec![Field::number(2, 0_u8), Field::number(3, 0_u8)];
        }
        for field in rest.iter_mut().filter(|f| f.number == 3) {
            field.value = Value::Number(count);
        }
        items.append(&mut rest);
        Some(Self {
            jobs: message(&items),
            ..self.clone()
        })
    }

    /// Whether both say the same about every key. The keyboard writes some lists in another form than it was sent them.
    pub(super) fn differing(&self, now: &Self) -> Vec<u8> {
        let (asked, is) = (self.raw_depths(), now.raw_depths());
        let same = |place: &u8| {
            let at = |all: &[RawDepth]| all.get(usize::from(*place)).copied();
            at(&asked).is_some()
                && at(&asked) == at(&is)
                && self.rapid_of(*place) == now.rapid_of(*place)
        };
        places().filter(|p| !same(p)).collect()
    }
}

/// The group of these keys, or nothing where none is needed. `None` for a key that the keyboard cannot name.
fn group(keys: &[u8], rapid: &Rapid) -> Option<Vec<Field>> {
    if keys.is_empty() {
        return Some(Vec::new());
    }
    let numbers = keys.iter().map(|k| Some(Field::number(1, matrix(*k)?)));
    let mut all: Vec<Field> = numbers.collect::<Option<_>>()?;
    all.push(match rapid {
        Rapid::AsAll => return Some(Vec::new()),
        Rapid::Off => Field::number(3, 0_u8),
        Rapid::On => Field::number(3, 1_u8),
        Rapid::Own(own) => {
            let mut config = vec![Field::number(1, own.down)];
            config.extend(own.up.map(|up| Field::number(2, up)));
            config.push(Field::number(3, own.all_the_way));
            Field::bytes(2, message(&config))
        }
    });
    Some(vec![Field::bytes(1, message(&all))])
}

/// What the keys of the first layer type: six rows of 21 codes. `None` when that is not what came.
pub(super) fn codes(body: &[u8]) -> Option<Vec<u8>> {
    let mut codes = Vec::new();
    for field in fields(body)? {
        let (1, Value::Bytes(row)) = (field.number, &field.value) else {
            return None;
        };
        let row = fields(row)?;
        let [
            Field {
                number: 1,
                value: Value::Bytes(row),
            },
        ] = row.as_slice()
        else {
            return None;
        };
        if row.len() != usize::from(COLS) {
            return None;
        }
        codes.extend(row);
    }
    let whole = codes.len() == usize::from(ROWS).saturating_mul(COLS.into());
    // Without one key that types there is nothing to know the keys by.
    let types = codes
        .iter()
        .any(|c| matches!(action(*c), KeyAction::Key(_)));
    (whole && types).then_some(codes)
}

/// What a code does (`crates/wooting-proto/src/keycode.rs` L10-L131 there).
pub(super) fn action(code: u8) -> KeyAction {
    let (modifiers, usage) = match code {
        // A to the arrows, and the key beside the left Shift of an ISO keyboard.
        0x01..=0x4F | 0x61 => (0, code.checked_add(3)),
        // The number pad.
        0x51..=0x60 => (0, code.checked_add(2)),
        0x63..=0x6A => (1_u8 << code.saturating_sub(0x63), Some(0)),
        // F13 to F24, Menu.
        0x6B..=0x76 => (0, code.checked_sub(3)),
        0x77 => (0, Some(0x65)),
        0xE7 | 0xEA | 0xEB => return KeyAction::Other(OtherAction::Layer),
        NOTHING => return KeyAction::Off,
        _ => return KeyAction::Other(OtherAction::Unknown),
    };
    let stroke = usage.and_then(|usage| KeyStroke::new(modifiers, usage));
    stroke.map_or(KeyAction::Other(OtherAction::Unknown), KeyAction::Key)
}

fn raw_keys(codes: &[u8]) -> Vec<RawKey> {
    let one = |(position, code): (u8, &u8)| RawKey {
        layer: 0,
        position,
        block: [*code, 0, 0, 0, 0, 0, 0],
    };
    places().zip(codes).map(one).collect()
}

/// Everything about a keyboard, to show and to change.
pub(super) fn reading(product: u16, tried: bool, values: &Values, codes: &[u8]) -> KeyReading {
    let keys = || places().zip(codes).filter(|(_, c)| **c != NOTHING);
    let name = |place: u8, code: u8| {
        let (row, col) = (place / COLS, place % COLS);
        let count = |n: u8| u16::from(n).saturating_add(1);
        let at = format!("Layer 1, row {}, column {}", count(row), count(col));
        match crate::input::via::keycode::label(action(code)) {
            Some(label) => format!("{at}: {label}"),
            None => at,
        }
    };
    let depths = values.keys().unwrap_or_default();
    let shown = depths.iter().filter(|(d, exact)| {
        *exact
            && codes
                .get(usize::from(d.position))
                .is_some_and(|c| *c != NOTHING)
    });
    let shown = shown.map(|(d, _)| KeyDepth {
        position: d.position.into(),
        press: PressDepth(d.count),
        rapid: keymap::is_rapid(d.mode.unwrap_or(0)),
        moves: keymap::moves(d),
        job: keymap::jobs::job(d),
    });
    KeyReading {
        layout: Some(Layout::Wooting(product)),
        map: KeyMap {
            profile: values.slot,
            keys: keys()
                .map(|(p, c)| KeyBinding {
                    position: p.into(),
                    action: action(*c),
                })
                .collect(),
        },
        offers: keys()
            .map(|(p, c)| KeyOffer {
                position: p.into(),
                name: name(p, *c),
                read_only: (action(*c) == KeyAction::Other(OtherAction::Layer))
                    .then(|| FN.to_owned()),
            })
            .collect(),
        depths: shown.collect(),
        limits: Some(LIMITS),
        not_tried: false,
        fixed: Some(ONLY_REACT),
        rapid_needs_one: false,
        farthest_move: None,
        one_move: false,
        layer_not_tried: false,
        layer_unsure: false,
        media_not_tried: false,
        functions: Vec::new(),
        depths_not_tried: !tried,
        rapid_not_tried: !tried,
        jobs: KeyJobs {
            last_wins: true,
            // Wootility showed the pair that the source read; nobody says how it worked.
            not_tried: true,
            ..KeyJobs::default()
        },
        kept: true,
        firmware: None,
        raw: raw_keys(codes),
        raw_depths: values.raw_depths(),
        stored: values.to_store(),
        name: String::new(),
    }
}

/// 0.1 to 4.0 mm: Wootility.
pub(super) const LIMITS: DepthLimits = DepthLimits {
    min: PressDepth(10),
    max: PressDepth(400),
};

/// What the bytes of a key in a copy say.
pub(in crate::input) fn decode(block: crate::input::razer::buttons::Block) -> KeyAction {
    action(block[0])
}

/// Whether a copy is whole.
pub(in crate::input) fn is_whole(
    profile: u8,
    keys: &[RawKey],
    copy: &[u8],
    depths: &[RawDepth],
) -> bool {
    let codes: Vec<u8> = keys.iter().map(|k| k.block[0]).collect();
    Values::stored(copy).is_some_and(|v| {
        v.slot == profile
            && codes.len() == places().len()
            && raw_keys(&codes) == keys
            && v.raw_depths() == depths
    })
}
