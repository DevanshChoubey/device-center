//! What these keyboards hold of how their keys react, and what they do: 128 places with eight bytes each.
//!
//! Source: `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/mchose-support.md`, `src/mchose/codec.ts` and `src/mchose/keymap.ts`: a reading of M HUB, the
//! maker's app.

use dc_core::input_keys::{
    DepthLimits, KeyAction, KeyBinding, KeyChange, KeyDepth, KeyEnds, KeyJobs, KeyMap, KeyOffer,
    KeyStroke, MediaKey, MoreKeys, MouseButton, OtherAction, PairWays, PressDepth, RapidMove,
};

use super::frame::PROFILES;
use super::jobs;
use crate::input::keys::{KeyReading, Layout, RawDepth, RawJob, RawKey};
use crate::input::rongyuan::keymap;

/// The table of how the keys react: eight bytes for each of 128 places.
pub(super) const TABLE: usize = 1024;
const EACH: usize = 8;
/// What the keys do: three bytes each.
pub(super) const MAP: usize = 384;
/// The 32 slots of tap and hold and of the pairs, six bytes each, and the bytes of one profile.
pub(super) const MODTAP: usize = 256;
/// The 32 slots of the keys that stay on, three bytes each, and the bytes of one profile.
pub(super) const TOGGLE: usize = 128;
/// Every model has at least 68 keys.
const LEAST: usize = 60;

const FN: &str = "the Fn key always stays the Fn key";
const NOT_THIS: &str = "this key is for the keyboard itself, and is not changed from here";

/// The keys along the rows of a small keyboard, by the numbers that they type.
const ROWS: &[u8] = &[
    0x29, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x35, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2D, 0x2E, 0x2A, 0x49, 0x4A,
    0x4B, 0x2B, 0x14, 0x1A, 0x08, 0x15, 0x17, 0x1C, 0x18, 0x0C, 0x12, 0x13, 0x2F, 0x30, 0x31, 0x4C,
    0x4D, 0x4E, 0x39, 0x04, 0x16, 0x07, 0x09, 0x0A, 0x0B, 0x0D, 0x0E, 0x0F, 0x33, 0x34, 0x28, 0x1D,
    0x1B, 0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0x52, 0x2C, 0x50, 0x51, 0x4F,
];

/// How one key reacts. The bits that are not named stay as they are: the kind of its switch, and which key of a pair counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Record(pub(super) [u8; EACH]);

/// A number of nine bits, one less than what it means.
fn nine(low: u8, high: u8) -> u16 {
    (u16::from(high & 1) << 8 | u16::from(low)).saturating_add(1)
}

/// The two bytes of such a number, with the other seven bits of the second.
fn put(count: u16, high: u8) -> Option<[u8; 2]> {
    let [low, bit] = count.checked_sub(1).filter(|c| *c < 512)?.to_le_bytes();
    Some([low, high & 0xFE | bit])
}

/// How many thousandths of a millimetre one step of rapid trigger is.
fn step(precision: u8) -> Option<u16> {
    match precision & 3 {
        0 => Some(10),
        1 => Some(5),
        // On an Ace 68 II keys stopped working with it. It is shown and never set.
        2 => Some(1),
        _ => None,
    }
}

impl Record {
    /// Whether it is one of a key: every key that was read had this mark.
    fn is_key(self) -> bool {
        self.0[0] >> 4 == 0xA
    }

    /// What it says. `None` when a number is not one that the source has.
    pub(super) fn read(self) -> Option<Reacts> {
        let [_, mode, d0, d1, p0, p1, r0, r1] = self.0;
        let depth = nine(d0, d1).checked_mul(10)?;
        let on = match mode & 0x0F {
            0 => false,
            1 | 2 => true,
            _ => return None,
        };
        let distances = [
            nine(p0, p1).checked_mul(step(d1 >> 3)?)?,
            nine(r0, r1).checked_mul(step(d1 >> 1)?)?,
        ];
        let of = |PressDepth(d): PressDepth| d.saturating_mul(10);
        (of(LIMITS.min)..=of(LIMITS.max))
            .contains(&depth)
            .then_some(Reacts {
                depth,
                on,
                distances,
            })
    }

    /// With another depth, in hundredths of a millimetre.
    pub(super) fn with_depth(mut self, PressDepth(depth): PressDepth) -> Option<Self> {
        [self.0[2], self.0[3]] = put(depth, self.0[3])?;
        Some(self)
    }

    /// With rapid trigger on or off. There are two kinds of on; it gets the one that the key has in the copy, or that with which the keyboards ship.
    pub(super) fn with_rapid(mut self, on: bool, Self(before): Self) -> Self {
        let mode = match (on, before[1] & 0x0F) {
            (false, _) => 0,
            (true, mode @ (1 | 2)) => mode,
            (true, _) => 2,
        };
        self.0[1] = self.0[1] & 0xF0 | mode;
        self
    }

    /// The dead zones, in hundredths of a millimetre: what M HUB calls "Top" and "Bottom".
    pub(super) fn ends(self) -> KeyEnds {
        let of = |byte: u8| RapidMove {
            count: u16::from(byte >> 1),
            per_mm: 100,
        };
        KeyEnds {
            release: None,
            bottom: of(self.0[7]),
            top: Some(of(self.0[5])),
            farthest: MOST_DEAD,
        }
    }

    /// With another dead zone at the top.
    pub(super) fn with_top(mut self, zone: PressDepth) -> Option<Self> {
        self.0[5] = with_dead(self.0[5], zone)?;
        Some(self)
    }

    /// With another dead zone at the bottom.
    pub(super) fn with_bottom(mut self, zone: PressDepth) -> Option<Self> {
        self.0[7] = with_dead(self.0[7], zone)?;
        Some(self)
    }

    /// With other distances for rapid trigger, in hundredths of a millimetre, and counted in those.
    pub(super) fn with_distances(
        mut self,
        press: Option<PressDepth>,
        release: Option<PressDepth>,
    ) -> Option<Self> {
        if let Some(PressDepth(press)) = press {
            [self.0[4], self.0[5]] = put(press, self.0[5])?;
            self.0[3] &= !0x18;
        }
        if let Some(PressDepth(release)) = release {
            [self.0[6], self.0[7]] = put(release, self.0[7])?;
            self.0[3] &= !0x06;
        }
        Some(self)
    }
}

/// The most a dead zone can be, in hundredths of a millimetre.
pub(super) const MOST_DEAD: PressDepth = PressDepth(50);

/// The byte with a dead zone in its upper seven bits. The lowest one belongs to the number before it.
fn with_dead(byte: u8, PressDepth(zone): PressDepth) -> Option<u8> {
    let zone = u8::try_from(zone).ok().filter(|z| *z <= 0x7F)?;
    Some(zone << 1 | byte & 1)
}

/// How one key reacts, in thousandths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reacts {
    pub(super) depth: u16,
    pub(super) on: bool,
    /// Down, and up.
    pub(super) distances: [u16; 2],
}

/// 0.1 to 3.4 mm: M HUB, for every switch it has for these models.
pub(super) const LIMITS: DepthLimits = DepthLimits {
    min: PressDepth(10),
    max: PressDepth(340),
};

/// Whether these bytes of a table, from `from` on, can be sent: there is a key in them, and every one that is whole has numbers of the
/// source.
pub(super) fn is_sound(from: usize, data: &[u8]) -> bool {
    // The last piece starts inside of a key.
    let skip = from.next_multiple_of(EACH).saturating_sub(from);
    let (whole, _) = data.get(skip..).unwrap_or_default().as_chunks::<EACH>();
    let records = || whole.iter().map(|bytes| Record(*bytes));
    let known = |r: Record| !r.is_key() || r.read().is_some();
    records().any(Record::is_key) && records().all(known)
}

/// All that was read of a keyboard, byte for byte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::input) struct Values {
    pub(super) profile: u8,
    /// The layer the keymap is of, counted through all profiles. `None` in a copy that does not say it: its keymap could be that of the
    /// other layer of the profile, so nothing is written from it.
    pub(super) layer: Option<u8>,
    pub(super) table: Vec<u8>,
    /// What the keys do now, and what they did when it was new, which says where they are.
    pub(super) map: Vec<u8>,
    pub(super) factory: Vec<u8>,
    /// The slots of tap and hold and of the pairs, and of the keys that stay on. Both empty in a copy of before 2027-01-01.
    pub(super) modtap: Vec<u8>,
    pub(super) toggle: Vec<u8>,
    /// The keymap of a copy that did not say which layer it was of, kept as it was ("earlier, layer unknown") and never written.
    /// Empty otherwise.
    pub(super) earlier: Vec<u8>,
    /// The keymap of the other layer of the profile, read before a second job is changed: the rule of a pair is the same for both
    /// layers. Empty otherwise, and in no copy.
    pub(super) other: Vec<u8>,
}

/// What an entry of three bytes does, in a form of our own: the first byte says what, the others are the entry.
fn block(entry: [u8; 3]) -> [u8; 7] {
    let [kind, one, two] = entry;
    let what = match entry {
        [0x10, 0, 0] => OFF,
        [0x10, ..] => TYPES,
        [0xF0, 0xFF, _] => LAYER,
        _ => OTHER,
    };
    [what, kind, one, two, 0, 0, 0]
}

const OFF: u8 = 0;
const TYPES: u8 = 1;
const LAYER: u8 = 2;
const OTHER: u8 = 3;

/// The kinds of an entry that M HUB has (`src/mchose/keymap.ts` of the source): key, mouse, wheel, media, system, macro, the second jobs and the
/// keyboard's own functions.
const KINDS: &[u8] = &[
    0x00, 0x10, 0x20, 0x21, 0x30, 0x40, 0x70, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0xF0,
];

/// The mouse buttons of an entry `20 mask 00`.
const BUTTONS: [(u8, MouseButton); 5] = [
    (1, MouseButton::Left),
    (2, MouseButton::Right),
    (4, MouseButton::Middle),
    (8, MouseButton::Back),
    (16, MouseButton::Forward),
];

/// The entry for what a person asks, or `None` for what these keyboards cannot be given from here.
pub(super) fn entry_of(change: KeyChange) -> Option<[u8; 3]> {
    Some(match change {
        KeyChange::Key(key) => [0x10, key.modifiers(), key.usage()],
        KeyChange::Off => [0x10, 0, 0],
        KeyChange::Mouse(MouseButton::WheelUp) => [0x21, 0, 1],
        KeyChange::Mouse(MouseButton::WheelDown) => [0x21, 0, 0xFF],
        KeyChange::Mouse(button) => {
            let mut all = BUTTONS.iter();
            [0x20, all.find(|(_, b)| *b == button)?.0, 0]
        }
        KeyChange::Media(media) => {
            let [low, high] = media.usage().to_le_bytes();
            [0x30, low, high]
        }
        KeyChange::Function(_) | KeyChange::Original => return None,
    })
}

/// What an entry says that is no key.
fn other(entry: [u8; 3]) -> KeyAction {
    let found = match entry {
        [0x20, mask, 0] => {
            let mut all = BUTTONS.iter();
            all.find(|(m, _)| *m == mask)
                .map(|(_, b)| KeyAction::Mouse(*b))
        }
        [0x21, 0, 1] => Some(KeyAction::Mouse(MouseButton::WheelUp)),
        [0x21, 0, 0xFF] => Some(KeyAction::Mouse(MouseButton::WheelDown)),
        [0x30, low, high] => {
            MediaKey::from_usage(u16::from_le_bytes([low, high])).map(KeyAction::Media)
        }
        _ => None,
    };
    found.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// What the bytes of a key in a copy say.
pub(in crate::input) fn decode(block: crate::input::razer::buttons::Block) -> KeyAction {
    match block {
        [OFF, ..] => KeyAction::Off,
        [TYPES, _, modifiers, usage, ..] => KeyStroke::new(modifiers, usage)
            .map_or(KeyAction::Other(OtherAction::Unknown), KeyAction::Key),
        [LAYER, ..] => KeyAction::Other(OtherAction::Layer),
        [OTHER, kind, one, two, ..] => other([kind, one, two]),
        _ => KeyAction::Other(OtherAction::Unknown),
    }
}

/// Whether these bytes of a keymap, from `from` on, can be sent: every whole entry in them is of a kind that M HUB has.
pub(super) fn is_sound_map(from: usize, data: &[u8]) -> bool {
    let skip = from.next_multiple_of(3).saturating_sub(from);
    let (whole, _) = data.get(skip..).unwrap_or_default().as_chunks::<3>();
    // A piece of nothing but zeros would take every key in it away; the keyboard's own entries are never all so.
    let filled = whole.iter().any(|e| *e != [0, 0, 0]);
    filled && whole.iter().all(|e| KINDS.contains(&e[0]))
}

/// Whether these bytes of a table of slots of `size` bytes each, from `from` on, can be sent: every whole slot in them has entries of kinds that M HUB
/// has.
pub(super) fn is_sound_slots(from: usize, data: &[u8], size: usize) -> bool {
    let skip = from.next_multiple_of(size).saturating_sub(from);
    let whole = data.get(skip..).unwrap_or_default().chunks_exact(size);
    // The slots end before the piece of a profile does; the rest is kept as it was read.
    let end = 32_usize
        .saturating_mul(size)
        .saturating_sub(from.saturating_add(skip));
    whole.take(end.checked_div(size).unwrap_or(0)).all(|slot| {
        let (entries, _) = slot.as_chunks::<3>();
        entries.iter().all(|[kind, ..]| KINDS.contains(kind))
    })
}

pub(super) fn entry(map: &[u8], place: u8) -> Option<[u8; 3]> {
    map.as_chunks::<3>().0.get(usize::from(place)).copied()
}

impl Values {
    pub(super) fn set_entry(&mut self, place: u8, entry: [u8; 3]) -> Option<()> {
        let (all, _) = self.map.as_chunks_mut::<3>();
        *all.get_mut(usize::from(place))? = entry;
        Some(())
    }

    pub(super) fn record(&self, place: u8) -> Option<Record> {
        let (all, _) = self.table.as_chunks::<EACH>();
        all.get(usize::from(place)).copied().map(Record)
    }

    pub(super) fn set_record(&mut self, place: u8, Record(bytes): Record) -> Option<()> {
        let (all, _) = self.table.as_chunks_mut::<EACH>();
        *all.get_mut(usize::from(place))? = bytes;
        Some(())
    }

    /// The places that have a key: where the keyboard did something when it was new.
    pub(super) fn places(&self) -> Vec<u8> {
        let is_key = |place: &u8| {
            let entry = entry(&self.factory, *place);
            entry.is_some_and(|e| matches!(e[0], 0x10 | 0xF0) && e[1..] != [0, 0])
        };
        (0..128).filter(is_key).collect()
    }

    /// Whether a key does something in the keyboard itself, such as Fn.
    fn is_its_own(&self, place: u8) -> bool {
        entry(&self.factory, place).is_none_or(|e| e[0] == 0xF0)
    }

    pub(super) fn raw_keys(&self) -> Option<Vec<RawKey>> {
        let one = |place: u8| {
            Some(RawKey {
                layer: 0,
                position: place,
                block: block(self.typed(place)?),
            })
        };
        self.places().into_iter().map(one).collect()
    }

    /// How every key reacts. `None` when some key has something that is not known.
    pub(super) fn raw_depths(&self) -> Option<Vec<RawDepth>> {
        let one = |place: u8| {
            let reacts = self.record(place).filter(|r| r.is_key())?.read()?;
            let (job, partner, hold, tap) = if self.modtap.is_empty() {
                // A copy without the slots: a key with a second job is only known to have one.
                let other = matches!(entry(&self.map, place), Some([0x90..=0x95, ..]));
                let job = if other { keymap::jobs::BY_DEPTH } else { 0 };
                (job, keymap::jobs::NOBODY, 0, [0; 4])
            } else {
                jobs::raw(self, place)
            };
            Some(RawDepth {
                position: place,
                count: reacts.depth,
                per_mm: 1000,
                mode: Some(keymap::reacting(reacts.on) | job),
                steps: Some(reacts.distances),
                ends: None,
                top: None,
                deep: None,
                job: Some(RawJob { partner, hold, tap }),
            })
        };
        self.places().into_iter().map(one).collect()
    }

    /// Whether everything in it is known, and there are as many keys as such a keyboard has.
    pub(super) fn is_known(&self) -> bool {
        (self.table.len(), self.map.len(), self.factory.len()) == (TABLE, MAP, MAP)
            && [(0, 0), (MODTAP, TOGGLE)].contains(&(self.modtap.len(), self.toggle.len()))
            && self.places().len() >= LEAST
            && self.raw_keys().is_some()
            && self.raw_depths().is_some()
    }

    /// The first two keys with half of a second job.
    fn half(&self) -> [Option<dc_core::input_keys::KeyPosition>; 2] {
        let mut half = self.places().into_iter().filter(|p| self.is_half(*p));
        [half.next(), half.next()].map(|p| p.map(dc_core::input_keys::KeyPosition::from))
    }

    /// The number a copy of this has: the profile, and 4 more for its keys for a Mac, which are kept apart.
    pub(super) fn number(&self) -> u8 {
        let mac = self.layer.is_some_and(|layer| layer % 4 == 2);
        self.profile.saturating_add(if mac { PROFILES } else { 0 })
    }

    pub(super) fn to_store(&self) -> Vec<u8> {
        [
            &[self.profile][..],
            &self.table,
            &self.map,
            &self.factory,
            &self.modtap,
            &self.toggle,
            self.layer.as_slice(),
            &self.earlier,
        ]
        .concat()
    }

    pub(super) fn stored(copy: &[u8]) -> Option<Self> {
        let (profile, rest) = copy.split_first()?;
        let (table, rest) = rest.split_at_checked(TABLE)?;
        let (map, rest) = rest.split_at_checked(MAP)?;
        let (factory, mut slots) = rest.split_at_checked(MAP)?;
        // Behind the slots: the layer, and in some copies an earlier keymap of no known layer.
        let both = MODTAP.saturating_add(TOGGLE);
        let (mut layer, mut earlier): (Option<u8>, &[u8]) = (None, &[]);
        let more = slots.len().saturating_sub(both);
        if more == 1 || more == MAP.saturating_add(1) {
            let (before, after) = slots.split_at_checked(both)?;
            let (first, rest) = after.split_first()?;
            (slots, layer, earlier) = (before, Some(*first), rest);
        }
        let (modtap, toggle) = slots.split_at_checked(MODTAP).unwrap_or((slots, &[]));
        let values = Self {
            profile: *profile,
            layer,
            table: table.to_vec(),
            map: map.to_vec(),
            factory: factory.to_vec(),
            modtap: modtap.to_vec(),
            toggle: toggle.to_vec(),
            earlier: earlier.to_vec(),
            other: Vec::new(),
        };
        values.is_known().then_some(values)
    }

    /// The keys that do not react or do the same in both.
    pub(super) fn differing(&self, now: &Self) -> Vec<u8> {
        let places = self.places().into_iter();
        places
            .filter(|p| {
                self.record(*p) != now.record(*p)
                    || entry(&self.map, *p) != entry(&now.map, *p)
                    || self.job(*p) != now.job(*p)
            })
            .collect()
    }

    /// What is printed on a key, and where it comes in a list: along the rows, and what no small keyboard has behind that.
    fn cap(&self, place: u8) -> (String, usize) {
        let was = entry(&self.factory, place).map_or(KeyAction::Off, |e| decode(block(e)));
        let label = match was {
            KeyAction::Other(OtherAction::Layer) => Some("Fn".to_owned()),
            KeyAction::Other(_)
            | KeyAction::Key(_)
            | KeyAction::Mouse(_)
            | KeyAction::Media(_)
            | KeyAction::Function(_)
            | KeyAction::Off => crate::input::via::keycode::label(was),
        };
        let usage = entry(&self.factory, place).map(|e| e[2]);
        let rank = ROWS.iter().position(|u| Some(*u) == usage);
        let number = u16::from(place).saturating_add(1);
        (
            label.unwrap_or_else(|| format!("Key {number}")),
            rank.unwrap_or(ROWS.len()),
        )
    }
}

/// What its keys can do besides, and what is to be known of the keymap in use.
fn more(values: &Values) -> MoreKeys {
    MoreKeys {
        mouse: true,
        held: 3,
        layers: None,
        // Of the entries only one that types a key was seen to be written.
        not_tried: true,
        profiles: None,
        half: values.half(),
        keys_for: if values.is_for_a_mac() {
            dc_core::input_keys::KeysFor::Mac
        } else {
            dc_core::input_keys::KeysFor::Windows
        },
        no_keys_in_copy: false,
        unfinished: dc_core::input_keys::KeySet::default(),
    }
}

/// Everything about a keyboard, to show and to change. `tried`: whether somebody was seen to change depths on this model, and rapid trigger.
pub(super) fn reading(
    (vendor, product): (u16, u16),
    firmware: u16,
    tried: [bool; 3],
    values: &Values,
) -> KeyReading {
    let raw = values.raw_keys().unwrap_or_default();
    let depths = values.raw_depths().unwrap_or_default();
    let mut shown: Vec<(&RawKey, (String, usize))> = raw
        .iter()
        .map(|key| (key, values.cap(key.position)))
        .collect();
    shown.sort_by_key(|(_, (_, rank))| *rank);
    let offers = shown.iter().map(|(key, (name, _))| {
        let read_only = values.is_its_own(key.position).then(|| {
            let is_fn = decode(key.block) == KeyAction::Other(OtherAction::Layer);
            if is_fn { FN } else { NOT_THIS }.to_owned()
        });
        KeyOffer {
            position: key.position.into(),
            name: name.clone(),
            read_only,
        }
    });
    KeyReading {
        layout: Some(Layout::MchoseHe { vendor, product }),
        offers: offers.collect(),
        map: KeyMap {
            profile: values.number(),
            keys: raw
                .iter()
                .map(|key| KeyBinding {
                    position: key.position.into(),
                    action: decode(key.block),
                })
                .collect(),
        },
        depths: depths
            .iter()
            .map(|d| KeyDepth {
                position: d.position.into(),
                press: PressDepth(d.count / 10),
                rapid: keymap::is_rapid(d.mode.unwrap_or(0)),
                moves: keymap::moves(d),
                ends: values.record(d.position).map(Record::ends),
                job: values.shown_job(d.position),
            })
            .collect(),
        limits: Some(LIMITS),
        not_tried: !tried[2],
        fixed: None,
        rapid_needs_one: false,
        let_go: false,
        top: true,
        farthest_move: None,
        one_move: false,
        more: more(values),
        layer_not_tried: false,
        layer_unsure: false,
        media_not_tried: true,
        functions: Vec::new(),
        depths_not_tried: !tried[0],
        rapid_not_tried: !tried[1],
        letter_jobs: Vec::new(),
        jobs: KeyJobs {
            last_wins: true,
            one_of: Some(PairWays::Known),
            tap_hold: true,
            stays: true,
            // Their entries were written, and no second job was seen at work.
            not_tried: true,
            ..KeyJobs::default()
        },
        kept: true,
        firmware: Some(firmware),
        raw,
        raw_depths: depths,
        stored: values.to_store(),
        name: String::new(),
    }
}

/// The dead zones of every key in what was read or is in a copy. They are not in the depths, so that the copies of older versions are whole.
pub(in crate::input) fn ends(copy: &[u8]) -> Vec<(u8, KeyEnds)> {
    let values = Values::stored(copy).unwrap_or_default();
    let one = |place: u8| Some((place, values.record(place)?.ends()));
    values.places().into_iter().filter_map(one).collect()
}

/// A copy of the keys of one layer, as `keys` has them, with what belongs to the whole profile as an older copy `profile` of the same
/// profile has it: how the keys react, and the slots that no key of the layer names. Both are bytes of copies.
pub(in crate::input) fn joined(
    keys: &[u8],
    profile: &[u8],
) -> Option<(Vec<u8>, Vec<RawKey>, Vec<RawDepth>)> {
    let mut new = Values::stored(keys)?;
    let old = Values::stored(profile).filter(|old| old.profile == new.profile)?;
    new.table.clone_from(&old.table);
    // A keymap of no known layer stays in the file.
    new.earlier = match old.layer {
        None => old.map.clone(),
        Some(_) => old.earlier.clone(),
    };
    for (toggle, size) in [(false, 6), (true, 3)] {
        let (from, kinds): (&[u8], &[u8]) = if toggle {
            (&old.toggle, &[0x91])
        } else {
            (&old.modtap, &[0x92, 0x93, 0x94, 0x95])
        };
        let named: Vec<u8> = new
            .map
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|[kind, ..]| kinds.contains(kind))
            .map(|[_, slot, _]| *slot)
            .collect();
        let to = if toggle {
            &mut new.toggle
        } else {
            &mut new.modtap
        };
        for (slot, (to, was)) in (0_u8..32).zip(to.chunks_mut(size).zip(from.chunks(size))) {
            if !named.contains(&slot) && to.len() == was.len() {
                to.copy_from_slice(was);
            }
        }
    }
    let (raw, depths) = (new.raw_keys()?, new.raw_depths()?);
    Some((new.to_store(), raw, depths))
}

/// Whether the bytes of a copy say which layer its keymap is of.
pub(in crate::input) fn has_layer(copy: &[u8]) -> bool {
    Values::stored(copy).is_some_and(|v| v.layer.is_some())
}

/// Whether a copy is whole.
pub(in crate::input) fn is_whole(
    profile: u8,
    keys: &[RawKey],
    copy: &[u8],
    depths: &[RawDepth],
) -> bool {
    Values::stored(copy).is_some_and(|v| {
        v.number() == profile
            && v.raw_keys().as_deref() == Some(keys)
            && v.raw_depths().as_deref() == Some(depths)
    })
}
