//! What a keyboard says of its keys, and what can be put on them.

use dc_core::input_keys::{
    DeeperKeys, DepthLimits, KeyAction, KeyBinding, KeyDeeper, KeyDepth, KeyJobs, KeyMap, KeyOffer,
    KeyPosition, PressDepth, SecondPress,
};

use super::super::apex;
use super::{Analog, LAYER, LIVE, SECOND};
use crate::input::keys::{KeyBackup, KeyReading, Layout, RawDepth, RawKey, printed};
use crate::input::razer::buttons::Block;
use crate::input::rongyuan::keymap;

/// The key the maker calls the `SteelSeries` key.
const FN_KEY: u8 = 0xF0;
const FN: &str = "the Fn key always stays the Fn key";
/// The report about depths does nothing to it.
const LEFT_WIN: &str = "Left Win";
/// Rapid trigger.
const RAPID: u8 = 2;
/// The farthest a key can move for it, in tenths of a millimetre.
const FARTHEST: u8 = 40;

/// The keys with a sensor, but Fn. The two keys that only a keyboard with a tall Enter has, and those of a Japanese one, are left out: it is not asked
/// which it is.
#[rustfmt::skip]
const SENSORS: &[&str] = &[
    "`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Backspace",
    "Tab", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]", "\\",
    "Caps Lock", "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", "Enter",
    "Left Shift", "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "Right Shift",
    "Left Ctrl", LEFT_WIN, "Left Alt", "Space", "Right Alt", "Right Win", "Right Ctrl",
];
/// Those without one.
#[rustfmt::skip]
const PLAIN: &[&str] = &[
    "Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "Print Screen", "Scroll Lock", "Pause", "Insert", "Home", "Page Up", "Delete", "End", "Page Down", "Up", "Left", "Down", "Right",
];
#[rustfmt::skip]
const NUMBERS: &[&str] = &[
    "Num Lock", "Num /", "Num *", "Num -", "Num 7", "Num 8", "Num 9", "Num +", "Num 4", "Num 5", "Num 6",
    "Num 1", "Num 2", "Num 3", "Num Enter", "Num 0", "Num .",
];

/// Where a key counts as pressed and where as let go, in 255ths of its way, for each tenth of a millimetre from 0.1 to 4.0: what the maker's app (GG) sends to
/// an Apex Pro Gen 3 with the firmware 4.16.8, captured by the project `OpenGG` on 2026-12-07 and kept in `Ven0m0/steelseriesgg-rs` 15572915,
/// `src/devices/keyboards/apex_pro_2024_profile.rs` L89-L130. The curve in the firmware (steelmc c3555bcf, `apex-analog/src/curve.rs` L8-L29) has the
/// same places for the millimetres it names up to 3.0.
#[rustfmt::skip]
pub(super) const STEPS: [(u8, u8); 40] = [
    (5, 5), (5, 4), (6, 5), (8, 6), (10, 8), (12, 10), (14, 12), (16, 14), (18, 16), (21, 18),
    (23, 20), (26, 23), (28, 25), (31, 28), (34, 31), (38, 34), (42, 38), (46, 42), (50, 46), (55, 50),
    (60, 55), (65, 60), (71, 65), (77, 71), (84, 77), (91, 84), (99, 91), (108, 99), (118, 108), (128, 118),
    (134, 128), (151, 139), (165, 152), (180, 165), (188, 184), (197, 192), (206, 201), (215, 197), (215, 199), (215, 201),
];

/// The numbers of these keys.
fn named<'a>(names: &'a [&'static str]) -> impl Iterator<Item = (u8, &'static str)> + use<'a> {
    names.iter().filter_map(|n| Some((printed::usage(n)?, *n)))
}

/// The number and the name of every key that is shown.
fn keys(numbers: bool) -> impl Iterator<Item = (u8, &'static str)> {
    let block = if numbers { NUMBERS } else { &[] };
    named(PLAIN)
        .chain(named(SENSORS))
        .chain([(FN_KEY, "Fn")])
        .chain(named(block))
}

/// The numbers of the keys of a keyboard, in the order they are shown.
pub(super) fn numbers(analog: &Analog) -> Vec<u8> {
    keys(analog.numbers).map(|(k, _)| k).collect()
}

/// The numbers of the keys of which it is shown how they react.
pub(super) fn sensors() -> Vec<u8> {
    let reacts = named(SENSORS).filter(|(_, name)| *name != LEFT_WIN);
    reacts.map(|(k, _)| k).collect()
}

/// `i` of the groups of `many` keys.
pub(super) fn group(keys: &[u8], many: usize, i: usize) -> Option<Vec<u8>> {
    keys.chunks(many).nth(i).map(<[u8]>::to_vec)
}

pub(super) fn can_be_asked(key: u8) -> bool {
    keys(true).any(|(k, _)| k == key)
}

pub(super) fn has_sensor(key: u8) -> bool {
    sensors().contains(&key)
}

/// Whether what a key does is changed here.
pub(super) fn can_change(key: u8) -> bool {
    key != FN_KEY && can_be_asked(key)
}

/// Whether these bytes may be put on a key: what a person can choose.
pub(super) fn may_write(block: Block) -> bool {
    match decode(block) {
        KeyAction::Off | KeyAction::Key(_) | KeyAction::Media(_) => true,
        KeyAction::Mouse(_) | KeyAction::Function(_) | KeyAction::Other(_) => false,
    }
}

/// What the bytes mean: as on the Apex Pro TKL (2023).
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    apex::decode(block)
}

/// How one key reacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) number: u8,
    /// Where it counts as pressed, and where as let go.
    pub(super) press: u8,
    pub(super) release: u8,
    pub(super) mode: u8,
    /// How far it moves for rapid trigger, in tenths of a millimetre.
    pub(super) moves: u8,
    /// Where its second press starts and ends; [`BOTTOM`] is the very bottom.
    pub(super) second: (u8, u8),
    /// Whether it is guarded, 0 or 1, and by how many tenths of a millimetre, with a sign.
    pub(super) guarded: u8,
    pub(super) by: u8,
}

/// A second press that starts only at the very bottom (steelmc c3555bcf, `apex-analog/src/commands.rs` L56).
pub(super) const BOTTOM: (u8, u8) = (u8::MAX, u8::MAX);
/// How long a guard can last (L59 there).
pub(super) const LONGEST: u32 = 1000;

/// A depth that is none of [`STEPS`] is kept in this unit, in which no such depth is a whole number of hundredths of a millimetre.
const ODD: u16 = 65_521;
const PER_MM: u16 = 1000;

impl Key {
    pub(super) const fn numbered(number: u8) -> Self {
        Self {
            number,
            press: 0,
            release: 0,
            mode: 0,
            moves: 0,
            second: BOTTOM,
            guarded: 0,
            by: 0,
        }
    }

    /// Whether its second press may be sent: at the bottom, or deeper than the first. The keyboard ignores one that is not (steelmc,
    /// `apex-analog/src/keyboard.rs` L499).
    pub(super) fn second_can_be_set(self) -> bool {
        has_sensor(self.number) && is_second(self.second)
    }

    /// Whether the second press is below the first.
    pub(super) fn is_in_order(self) -> bool {
        self.second.0 > self.press
    }

    pub(super) fn guard_can_be_set(self) -> bool {
        has_sensor(self.number) && self.guarded <= 1
    }

    /// With a sign: a number below 0 would let the key count sooner.
    pub(super) fn by_can_be_set(self) -> bool {
        has_sensor(self.number) && (1..=FARTHEST).contains(&self.by)
    }

    /// The same without what a keyboard that does not answer about it has.
    fn without_deeper(self) -> Self {
        Self {
            second: BOTTOM,
            guarded: 0,
            by: 0,
            ..self
        }
    }

    fn with_deeper_of(self, other: Option<Self>) -> Self {
        let other = other.unwrap_or(Self::numbered(self.number));
        Self {
            second: other.second,
            guarded: other.guarded,
            by: other.by,
            ..self
        }
    }

    fn deeper(self) -> KeyDeeper {
        let named = |pair: (u8, u8)| {
            let at = STEPS.iter().position(|s| *s == pair)?;
            Some(PressDepth(
                u16::try_from(at).ok()?.saturating_add(1).saturating_mul(10),
            ))
        };
        let below = STEPS.iter().find(|s| s.0 > self.press);
        KeyDeeper {
            position: self.number.into(),
            second: match self.second {
                BOTTOM => SecondPress::Bottom,
                pair => named(pair).map_or(SecondPress::Other, SecondPress::At),
            },
            least: below.and_then(|s| named(*s)),
            guarded: self.guarded == 1,
            by: self
                .by_can_be_set()
                .then(|| PressDepth(u16::from(self.by).saturating_mul(10))),
        }
    }

    /// Its depth in tenths of a millimetre, when it is one of the maker's.
    fn tenths(self) -> Option<u16> {
        let at = STEPS.iter().position(|s| *s == (self.press, self.release));
        u16::try_from(at?.saturating_add(1)).ok()
    }

    /// Whether its depth may be sent: one of the maker's, or one it had, which can be of the keyboard's own menu.
    pub(super) fn depth_can_be_set(self) -> bool {
        has_sensor(self.number) && self.press > 0 && self.release > 0 && self.release <= self.press
    }

    pub(super) fn mode_can_be_set(self) -> bool {
        has_sensor(self.number) && [0, RAPID].contains(&self.mode)
    }

    pub(super) fn moves_can_be_set(self) -> bool {
        has_sensor(self.number) && (1..=FARTHEST).contains(&self.moves)
    }

    pub(super) fn is_rapid(self) -> bool {
        self.mode == RAPID
    }

    pub(super) fn set_rapid(&mut self, on: bool) {
        self.mode = if on { RAPID } else { 0 };
    }

    /// In the numbers that the rest of this program has for magnetic keys, which are those of another maker.
    fn raw(self) -> RawDepth {
        let (count, per_mm, steps) = match self.tenths() {
            Some(tenths) => {
                let moves = u16::from(self.moves).saturating_mul(100);
                (tenths.saturating_mul(100), PER_MM, Some([moves; 2]))
            }
            None => (u16::from_be_bytes([self.press, self.release]), ODD, None),
        };
        RawDepth {
            position: self.number,
            count,
            per_mm,
            mode: Some(keymap::reacting(self.is_rapid())),
            steps,
            job: None,
            ends: None,
            top: None,
            deep: None,
        }
    }
}

/// Whether a second press can be this pair: the bottom, or a place where it starts and one no deeper where it ends.
fn is_second(pair: (u8, u8)) -> bool {
    pair == BOTTOM || (pair.0 < u8::MAX && (1..=pair.0).contains(&pair.1))
}

/// How many bytes a key has in a copy.
const COPIED: usize = 5;
/// The same for its second press and its guard, which follow after all of them, and then four bytes for how long a guard lasts.
const COPIED_DEEPER: usize = 5;

/// What all keys do and how they react.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Values {
    /// Those of the first press, and then those of the second when they are known.
    pub(super) blocks: Vec<RawKey>,
    pub(super) keys: Vec<Key>,
    /// How long a guard lasts, in milliseconds. `None` when the keyboard did not answer about the second press and the guard: then nothing here
    /// says anything about them.
    pub(super) lasts: Option<u32>,
}

impl Values {
    pub(super) fn take_keys(&mut self, layer: u8, fields: &[[u8; 6]]) {
        let block = |[position, does, a, b, c, d]: &[u8; 6]| RawKey {
            layer,
            position: *position,
            block: [*does, *a, *b, *c, *d, 0, 0],
        };
        self.blocks.extend(fields.iter().map(block));
    }

    pub(super) fn take_depths(&mut self, fields: &[[u8; 3]]) {
        self.keys
            .extend(fields.iter().map(|[number, press, release]| Key {
                press: *press,
                release: *release,
                ..Key::numbered(*number)
            }));
    }

    fn each(&mut self, fields: &[[u8; 2]], put: fn(&mut Key, u8)) {
        for [number, value] in fields {
            if let Some(key) = self.keys.iter_mut().find(|k| k.number == *number) {
                put(key, *value);
            }
        }
    }

    pub(super) fn take_modes(&mut self, fields: &[[u8; 2]]) {
        self.each(fields, |key, mode| key.mode = mode);
    }

    pub(super) fn take_moves(&mut self, fields: &[[u8; 2]]) {
        self.each(fields, |key, moves| key.moves = moves);
    }

    pub(super) fn take_seconds(&mut self, fields: &[[u8; 3]]) {
        for [number, press, release] in fields {
            if let Some(key) = self.keys.iter_mut().find(|k| k.number == *number) {
                key.second = (*press, *release);
            }
        }
    }

    pub(super) fn take_guards(&mut self, fields: &[[u8; 2]]) {
        self.each(fields, |key, on| key.guarded = on);
    }

    pub(super) fn take_bys(&mut self, fields: &[[u8; 2]]) {
        self.each(fields, |key, by| key.by = by);
    }

    /// Forgets what it said of the second press and the guard: only all of it counts.
    pub(super) fn forget_deeper(&mut self) {
        self.lasts = None;
        self.blocks.retain(|k| k.layer == LAYER);
        for key in &mut self.keys {
            *key = key.without_deeper();
        }
    }

    /// The same, but for the second press and the guard what `now` has, unless both say it.
    pub(super) fn as_far_as(&self, now: &Self) -> Self {
        let mut same = self.clone();
        if now.lasts.is_none() {
            same.forget_deeper();
        } else if self.lasts.is_none() {
            same.lasts = now.lasts;
            let second = now.blocks.iter().filter(|k| k.layer == SECOND);
            same.blocks.extend(second.copied());
            for key in &mut same.keys {
                *key = key.with_deeper_of(now.key(key.number));
            }
        }
        same
    }

    /// The second press and the guard of each key, when the keyboard told them.
    pub(super) fn deeper(&self, analog: &Analog) -> Option<DeeperKeys> {
        Some(DeeperKeys {
            keys: self.keys.iter().map(|k| k.deeper()).collect(),
            lasts: self.lasts?,
            not_tried: !analog.keys_tried,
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

    pub(super) fn of_backup(backup: &KeyBackup) -> Option<Self> {
        let (keys, lasts) = stored(backup.stored())?;
        Some(Self {
            blocks: backup.keys().to_vec(),
            keys,
            lasts,
        })
    }

    /// The keys that are not as in `now`.
    pub(super) fn differing(&self, now: &Self) -> Vec<KeyPosition> {
        let block = |k: &&RawKey| !now.blocks.contains(k);
        let key = |k: &&Key| now.key(k.number) != Some(**k);
        let blocks = self.blocks.iter().filter(block);
        let blocks = blocks.map(|k| KeyPosition::in_layer(k.layer, k.position));
        let keys = self.keys.iter().filter(key).map(|k| k.number.into());
        // The time is of all keys: the first one stands for them.
        let time = (self.lasts != now.lasts).then(|| self.keys.first());
        let time = time.flatten().map(|k| k.number.into());
        let mut all: Vec<KeyPosition> = Vec::new();
        for position in blocks.chain(keys).chain(time) {
            if !all.contains(&position) {
                all.push(position);
            }
        }
        all
    }

    pub(super) fn raw_depths(&self) -> Vec<RawDepth> {
        self.keys.iter().map(|k| k.raw()).collect()
    }

    pub(super) fn reading(&self, analog: &Analog) -> KeyReading {
        let raw_depths = self.raw_depths();
        let exact = raw_depths.iter().filter(|d| d.per_mm == PER_MM);
        let depth = |d: &RawDepth| KeyDepth {
            position: d.position.into(),
            press: PressDepth(d.count / 10),
            rapid: keymap::is_rapid(d.mode.unwrap_or(0)),
            moves: keymap::moves(d),
            job: None,
            ends: None,
        };
        let action = |k: &RawKey| KeyBinding {
            position: KeyPosition::in_layer(k.layer, k.position),
            action: decode(k.block),
        };
        let offer = |(position, name): (u8, &str)| KeyOffer {
            position: position.into(),
            name: name.to_owned(),
            read_only: (position == FN_KEY).then(|| FN.to_owned()),
        };
        KeyReading {
            layout: Some(Layout::ApexPro(analog.product)),
            map: KeyMap {
                profile: LIVE,
                keys: self.blocks.iter().map(action).collect(),
            },
            offers: keys(analog.numbers)
                .map(offer)
                .chain(self.lasts.map(|_| second_offers()).into_iter().flatten())
                .collect(),
            depths: exact.map(depth).collect(),
            limits: Some(LIMITS),
            kept: false,
            not_tried: !analog.keys_tried,
            functions: Vec::new(),
            media_not_tried: false,
            firmware: None,
            layer_not_tried: false,
            layer_unsure: false,
            depths_not_tried: !analog.depths_tried,
            rapid_not_tried: !analog.depths_tried,
            letter_jobs: Vec::new(),
            jobs: KeyJobs::default(),
            raw: self.blocks.clone(),
            raw_depths,
            fixed: None,
            rapid_needs_one: false,
            let_go: false,
            top: false,
            farthest_move: None,
            one_move: true,
            more: dc_core::input_keys::MoreKeys::default(),
            stored: to_store(self),
            name: String::new(),
        }
    }
}

/// What the maker's app offers for this keyboard: 0.1 to 4.0 mm in steps of 0.1.
pub(super) const LIMITS: DepthLimits = DepthLimits {
    min: PressDepth(10),
    max: PressDepth(400),
};

/// The keys in the layer of the second press, each with the name of the key.
fn second_offers() -> impl Iterator<Item = KeyOffer> {
    let reacts = named(SENSORS).filter(|(_, name)| *name != LEFT_WIN);
    reacts.map(|(key, name)| KeyOffer {
        position: KeyPosition::in_layer(SECOND, key),
        name: format!("Layer 2, {name}"),
        read_only: None,
    })
}

fn to_store(values: &Values) -> Vec<u8> {
    let bytes = |k: &Key| [k.number, k.press, k.release, k.mode, k.moves];
    let mut copy: Vec<u8> = values.keys.iter().flat_map(bytes).collect();
    if let Some(lasts) = values.lasts {
        let deeper = |k: &Key| [k.number, k.second.0, k.second.1, k.guarded, k.by];
        copy.extend(values.keys.iter().flat_map(deeper));
        copy.extend(lasts.to_le_bytes());
    }
    copy
}

/// The keys of a copy, and how long a guard lasts when the copy has that.
fn stored(copy: &[u8]) -> Option<(Vec<Key>, Option<u32>)> {
    let first = sensors().len().checked_mul(COPIED)?;
    let (reacts, more) = copy.split_at_checked(first)?;
    let mut keys = reacting(reacts)?;
    if more.is_empty() {
        return Some((keys, None));
    }
    let (deeper, lasts) = more.split_last_chunk::<4>()?;
    let (deeper, rest) = deeper.as_chunks::<COPIED_DEEPER>();
    if !rest.is_empty() || deeper.len() != keys.len() {
        return None;
    }
    for (key, [number, press, release, guarded, by]) in keys.iter_mut().zip(deeper) {
        if key.number != *number {
            return None;
        }
        (key.second, key.guarded, key.by) = ((*press, *release), *guarded, *by);
    }
    Some((keys, Some(u32::from_le_bytes(*lasts))))
}

fn reacting(copy: &[u8]) -> Option<Vec<Key>> {
    let (keys, rest) = copy.as_chunks::<COPIED>();
    let key = |[number, press, release, mode, moves]: &[u8; COPIED]| Key {
        press: *press,
        release: *release,
        mode: *mode,
        moves: *moves,
        ..Key::numbered(*number)
    };
    rest.is_empty().then(|| keys.iter().map(key).collect())
}

/// Whether a copy of these is one of the keyboard with this product id.
pub(in crate::input) fn is_whole(
    product: u16,
    profile: u8,
    raw: &[RawKey],
    copy: &[u8],
    depths: &[RawDepth],
) -> bool {
    let Some((analog, (keys, lasts))) = super::of(product).zip(stored(copy)) else {
        return false;
    };
    let second = if lasts.is_some() {
        sensors()
    } else {
        Vec::new()
    };
    let second = second.into_iter().map(|k| (SECOND, k));
    let places = raw.iter().map(|k| (k.layer, k.position));
    profile == LIVE
        && places.eq(numbers(analog)
            .into_iter()
            .map(|k| (LAYER, k))
            .chain(second))
        && raw.iter().all(|k| matches!(k.block, [.., 0, 0]))
        && keys.iter().map(|k| k.number).eq(sensors())
        && keys.iter().map(|k| k.raw()).eq(depths.iter().copied())
}

/// How the keys of a copy react, without what they do.
pub(super) fn of_copy(copy: &[u8]) -> Option<Values> {
    let (keys, lasts) = stored(copy)?;
    Some(Values {
        blocks: Vec::new(),
        keys,
        lasts,
    })
}

/// The second press and the guard of each key in a copy, or in what a keyboard said last.
pub(in crate::input) fn deeper_of(product: u16, copy: &[u8]) -> Option<DeeperKeys> {
    of_copy(copy)?.deeper(super::of(product)?)
}

/// What a copy without the second press and the guard gets from a reading that has them: the whole new copy, and the keys in the second layer.
pub(in crate::input) fn adds(
    copy: &[u8],
    now: &[u8],
    raw: &[RawKey],
) -> Option<(Vec<u8>, Vec<RawKey>)> {
    let (old, now) = (of_copy(copy)?, of_copy(now)?);
    if old.lasts.is_some() || now.lasts.is_none() {
        return None;
    }
    let second = raw.iter().filter(|k| k.layer == SECOND).copied();
    Some((to_store(&old.as_far_as(&now)), second.collect()))
}
