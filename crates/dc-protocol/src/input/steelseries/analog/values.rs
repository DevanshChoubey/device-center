//! What a keyboard says of its keys, and what can be put on them.

use dc_core::input_keys::{
    DepthLimits, KeyAction, KeyBinding, KeyDepth, KeyJobs, KeyMap, KeyOffer, KeyPosition,
    PressDepth,
};

use super::super::apex;
use super::{Analog, LAYER, LIVE};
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
}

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
        }
    }
}

/// How many bytes a key has in a copy.
const COPIED: usize = 5;

/// What all keys do and how they react.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Values {
    pub(super) blocks: Vec<RawKey>,
    pub(super) keys: Vec<Key>,
}

impl Values {
    pub(super) fn take_keys(&mut self, fields: &[[u8; 6]]) {
        let block = |[position, does, a, b, c, d]: &[u8; 6]| RawKey {
            layer: LAYER,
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

    pub(super) fn key(&self, number: u8) -> Option<Key> {
        self.keys.iter().find(|k| k.number == number).copied()
    }

    pub(super) fn set(&mut self, new: Key) {
        if let Some(key) = self.keys.iter_mut().find(|k| k.number == new.number) {
            *key = new;
        }
    }

    pub(super) fn of_backup(backup: &KeyBackup) -> Option<Self> {
        Some(Self {
            blocks: backup.keys().to_vec(),
            keys: stored(backup.stored())?,
        })
    }

    /// The keys that are not as in `now`.
    pub(super) fn differing(&self, now: &Self) -> Vec<KeyPosition> {
        let block = |k: &&RawKey| !now.blocks.contains(k);
        let key = |k: &&Key| now.key(k.number) != Some(**k);
        let blocks = self.blocks.iter().filter(block).map(|k| k.position);
        let keys = self.keys.iter().filter(key).map(|k| k.number);
        let mut all: Vec<KeyPosition> = Vec::new();
        for position in blocks.chain(keys).map(KeyPosition::from) {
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
            position: k.position.into(),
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
            offers: keys(analog.numbers).map(offer).collect(),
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
            stored: to_store(&self.keys),
            name: String::new(),
        }
    }
}

/// What the maker's app offers for this keyboard: 0.1 to 4.0 mm in steps of 0.1.
pub(super) const LIMITS: DepthLimits = DepthLimits {
    min: PressDepth(10),
    max: PressDepth(400),
};

fn to_store(keys: &[Key]) -> Vec<u8> {
    let bytes = |k: &Key| [k.number, k.press, k.release, k.mode, k.moves];
    keys.iter().flat_map(bytes).collect()
}

fn stored(copy: &[u8]) -> Option<Vec<Key>> {
    let (keys, rest) = copy.as_chunks::<COPIED>();
    let key = |[number, press, release, mode, moves]: &[u8; COPIED]| Key {
        number: *number,
        press: *press,
        release: *release,
        mode: *mode,
        moves: *moves,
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
    let Some((analog, keys)) = super::of(product).zip(stored(copy)) else {
        return false;
    };
    let places = raw.iter().map(|k| (k.layer, k.position));
    profile == LIVE
        && places.eq(numbers(analog).into_iter().map(|k| (LAYER, k)))
        && raw.iter().all(|k| matches!(k.block, [.., 0, 0]))
        && keys.iter().map(|k| k.number).eq(sensors())
        && keys.iter().map(|k| k.raw()).eq(depths.iter().copied())
}

/// How the keys of a copy react, without what they do.
pub(super) fn of_copy(copy: &[u8]) -> Option<Values> {
    Some(Values {
        blocks: Vec::new(),
        keys: stored(copy)?,
    })
}
