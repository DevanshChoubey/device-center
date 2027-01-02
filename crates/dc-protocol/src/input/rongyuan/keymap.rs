//! What the keys of a `RongYuan` keyboard do and how far they are pressed, only on its cable. The models in `boards`
//! and `listed` are read and changed. Two separate sources say how, for either command set; what was seen on the model
//! itself is in `Tried`.
//!
//! The same number means different things on different boards, so the keyboard is first asked which model and
//! firmware it is (`8F`). For any other model nothing more is sent. Then `8A` gives the four bytes of each key, in
//! eight pages, for the profile in use (`84`). `0A` sets one key and is not answered.
//!
//! A page has no mark of its own, and a keyboard that is busy gives back the question, or the answer before. So the
//! profile is asked before every page and once at the end: an old answer is then one that can be recognised. The
//! last of those questions is also what comes right before a change. A key set in a profile that is not in use would
//! copy the one in use over it.
//!
//! The older boards (`Board::old`) have other commands: `89` for a page, `85` for the profile, `13` for one key, which
//! is stored at once. Their answer about profile 0 is the question itself. So `8F` is asked before each of these, and
//! the profile twice: only when both say the same after another answer came between is it taken.
//!
//! Of several changed keys only the last says that they are to be stored, and the same for depths. Until it arrives
//! nothing is used or stored.
//!
//! Before anything is written, most keys must type what is printed on them where our table has them: with a wrong
//! table hardly one would. Where the table is only the maker's list, three of four must have when the keyboard was first
//! read, and the key itself, too. Sources, and what is missing: `docs/research/input/remapping.md`.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    ComputerKey, DepthChange, DepthLimits, KeyAction, KeyBinding, KeyChange, KeyDepth, KeyEnds,
    KeyJob, KeyJobs, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey, MoreKeys, MouseButton,
    MouseFunction, OtherAction, PressDepth, RapidDistances, RapidMove, RapidMoves,
};

use super::wire::{
    GET_PROFILE as PROFILE, GET_PROFILE_OLD as PROFILE_OLD, INFO, packet, packet_with,
};
use super::{REPORT, magnetic, model_id};
use crate::input::guard::Frame;
use crate::input::keys::printed;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawDepth, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, add, differing, put};
use crate::input::trial::{Opened, Permit, Trial};
use crate::input::{Exchange, Family, Model};

mod boards;
pub(super) mod deep;
pub(in crate::input) mod jobs;
mod listed;
pub(in crate::input) mod trial;

use boards::{BOARDS, Board, Place, Tried};
use listed::LISTED;

pub(super) const KEYS: u8 = 0x8A;
pub(super) const SET: u8 = 0x0A;
pub(super) const KEYS_OLD: u8 = 0x89;
pub(super) const SET_OLD: u8 = 0x13;

/// The argument of [`PROFILE`]. It means nothing: an answer has the profile in its place, and a question that comes
/// back unanswered still has this.
const MARK: u8 = 0xEE;
/// How many profiles these keyboards have, from 0.
const PROFILES: u8 = 4;
/// How many pages the keys have.
const PAGES: u8 = 8;
/// What the second argument of [`KEYS`] is for a page.
const PAGE: u8 = 0xFF;
/// The layer of a key that is simply pressed.
const LAYER: u8 = 0;
/// How often a question is sent before it is given up.
const TRIES: u8 = 3;
/// The time the keyboard gets for an answer, and between two changes.
const WAIT: Duration = Duration::from_millis(20);
/// And when it was busy.
const BUSY: Duration = Duration::from_millis(350);
/// And when it stores something. One gave the new value back after about 400 ms
/// (`PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux` 1f28144e, `ui/PROTOCOLLO.md` lines 161 to 163).
const STORE: Duration = Duration::from_millis(600);

const NOT_SHOWN: &str = "this key did not do what is printed on it when it was first read, so it is not certain which \
                         key it is";
const MOVED: &str = "this keyboard does not have its keys where they are expected";
const BY_PRESS: &str = "this key does different things depending on how it is pressed";
const NOT_WITH_RAPID: &str = "a key with rapid trigger does not use the number for letting go; turn rapid trigger off for it first";
const FN: &str = "the Fn key always stays the Fn key";

/// The places of a model.
fn board(id: u32) -> Option<&'static Board> {
    all_boards().find(|b| b.ids.contains(&id))
}

fn all_boards() -> impl Iterator<Item = &'static Board> {
    BOARDS.iter().chain(LISTED)
}

impl Board {
    /// Every key in the order it is shown, Fn last.
    fn keys(&self) -> impl Iterator<Item = Place> + use<> {
        let places = self.places;
        let all = places.iter().flat_map(|p| p.iter().copied());
        all.chain(self.fn_key.map(|place| (place, "Fn")))
    }

    /// Whether it is known how this firmware counts a depth, when the keyboard has any.
    fn has_known_units(&self, firmware: u16) -> bool {
        !self.magnetic || magnetic::FIRMWARE.contains(&firmware)
    }

    /// The depths the model `id` with these places takes.
    fn limits(&self, id: u32) -> Option<DepthLimits> {
        Tried::limits(id).filter(|_| self.magnetic)
    }

    fn can_change(&self, position: u8) -> bool {
        Some(position) != self.fn_key && self.keys().any(|k| k.0 == position)
    }

    /// Whether `block` types what is printed on the key at `place`.
    fn types(&self, place: u8, block: Block) -> bool {
        let name = self.keys().find(|k| k.0 == place).map(|k| k.1);
        let usage = name.and_then(printed::usage);
        usage.is_some_and(|u| block == [0, 0, u, 0, 0, 0, 0] || block == [0, u, 0, 0, 0, 0, 0])
    }

    /// How many keys type what is printed on them, and how many do not.
    fn count(&self, keys: &[RawKey]) -> (usize, usize) {
        let mut count = (0_usize, 0_usize);
        for (place, _) in self.keys().filter(|k| printed::usage(k.1).is_some()) {
            let block = keys.iter().find(|k| k.position == place).map(|k| k.block);
            if block.is_some_and(|b| self.types(place, b)) {
                count.0 = count.0.saturating_add(1);
            } else {
                count.1 = count.1.saturating_add(1);
            }
        }
        count
    }

    /// Whether more than half of the keys still type what is printed on them.
    fn agrees(&self, keys: &[RawKey]) -> bool {
        let (same, other) = self.count(keys);
        same > other
    }

    /// Why the key at `place` is not changed, by what the keyboard said when it was `first` read. Where only a list
    /// says which key is there, the keyboard has to say the same, and three of four keys in all.
    fn doubt(&self, place: u8, first: &[RawKey]) -> Option<&'static str> {
        let (same, other) = self.count(first);
        let block = first.iter().find(|k| k.position == place).map(|k| k.block);
        if !self.listed || Some(place) == self.fn_key {
            None
        } else if same < other.saturating_mul(3) {
            Some(MOVED)
        } else if block.is_some_and(|b| self.types(place, b)) {
            None
        } else {
            Some(NOT_SHOWN)
        }
    }
}

/// The model id of a layout; `None` for one of another family.
fn id_of(layout: Layout) -> Option<u32> {
    match layout {
        Layout::Keyboard(id) => Some(id),
        Layout::BasiliskV3Pro
        | Layout::BasiliskV3Pro35k
        | Layout::NagaPro
        | Layout::NagaV2Pro
        | Layout::NagaV3Pro
        | Layout::NagaV2HyperSpeed
        | Layout::ViperV3Pro
        | Layout::HuntsmanV2
        | Layout::BlackWidowV4Pro75
        | Layout::Razer(_)
        | Layout::Aerox9Wireless
        | Layout::Aerox3WirelessGen2
        | Layout::RivalPro
        | Layout::Rival3Gen2
        | Layout::ApexProTkl2023
        | Layout::ApexProTklGen3
        | Layout::ApexPro(_)
        | Layout::Via { .. }
        | Layout::Logitech { .. }
        | Layout::Atk { .. }
        | Layout::Mchose(_)
        | Layout::Asus(_)
        | Layout::Lamzu { .. }
        | Layout::Rapoo(_)
        | Layout::Glorious(_)
        | Layout::Aula(_)
        | Layout::Wooting(_)
        | Layout::MchoseHe { .. } => None,
    }
}

/// The same for an older board, which stores it at once.
fn set_key_old(profile: u8, position: u8, value: [u8; 4]) -> Vec<u8> {
    let mut report = packet_with(SET_OLD, [profile, position, 0, 0]);
    report.truncate(8);
    report.extend(value);
    report.resize(REPORT, 0);
    report
}

/// Whether `write` is for a key that is changed on the model `id` with this firmware. The guard does not know the
/// keyboard, so this is asked right before each report is made.
fn may_send(id: u32, firmware: u16, write: Write) -> bool {
    let Some(board) = board(id).filter(|b| b.has_known_units(firmware)) else {
        return false;
    };
    match write {
        Write::Key(key) => board.can_change(key.position) && may_write(key.block),
        Write::Depth(depth) => {
            board.can_change(depth.position) && magnetic::fits(depth, board.limits(id))
        }
        Write::Rapid(position, _) => board.can_change(position) && board.limits(id).is_some(),
        Write::Step(_, position, step) => {
            board.can_change(position)
                && board.limits(id).is_some()
                && step.per_mm == magnetic::per_mm(firmware)
                && (step.count == 0 || step.is_known())
        }
        Write::Bottom(position, zone) => {
            let most = magnetic::MOST_DEAD.0.saturating_mul(zone.per_mm) / 100;
            board.can_change(position)
                && board.limits(id).is_some()
                && zone.per_mm == magnetic::per_mm(firmware)
                && zone.count <= most
        }
        Write::Top(position, zone) => {
            board.can_change(position)
                && can_try_top(id, firmware)
                && zone.per_mm == magnetic::per_mm(firmware)
                && zone.thousandths() <= 1000
        }
        Write::LetGo(position, count) => {
            board.can_change(position)
                && board.limits(id).is_some()
                && count.per_mm == magnetic::per_mm(firmware)
                && (100..=3300).contains(&count.thousandths())
        }
        Write::Mode(position, mode) => {
            let deep = !jobs::is_by_depth(mode) || deep::can(id, firmware).is_some();
            board.can_change(position) && deep
        }
        Write::Partner(position, _) | Write::Hold(position, _) | Write::Tap(position, _) => {
            board.can_change(position)
        }
        Write::First(position, _) | Write::Does(position, _) | Write::Type(_, position, _) => {
            board.can_change(position) && deep::can(id, firmware).is_some()
        }
    }
}

/// Whether `position` can be changed on some keyboard of this command set. [`may_send`] is about the one that is
/// there.
fn can_change_somewhere(old: bool, position: u8) -> bool {
    all_boards().any(|b| b.old == old && b.can_change(position))
}

/// Whether the dead zone at the top can be tried on the model `id` with this firmware: only from the one on that has its table. No model is known on which
/// a try of it did harm.
pub(in crate::input::rongyuan) fn can_try_top(id: u32, firmware: u16) -> bool {
    firmware >= magnetic::TOP_SINCE && can_try_let_go(id, firmware)
}

/// Whether the number for letting go can be tried on the model `id` with this firmware: the key of the trial must be there.
pub(in crate::input::rongyuan) fn can_try_let_go(id: u32, firmware: u16) -> bool {
    let has = |b: &Board| b.keys().any(|k| k.1 == trial::LET_GO);
    let known = |b: &&Board| b.magnetic && b.has_known_units(firmware) && has(b);
    board(id)
        .filter(known)
        .is_some_and(|b| b.limits(id).is_some())
}

/// The report that sets one key. Its value is not part of the checksum.
fn set_key(profile: u8, position: u8, store: bool, value: [u8; 4]) -> Vec<u8> {
    let sum = [profile, position, u8::from(store), LAYER]
        .iter()
        .fold(SET, |sum, a| sum.wrapping_add(*a));
    let check = 0xFF_u8.wrapping_sub(sum);
    let mut report = vec![SET, profile, position, 0, 0, u8::from(store), LAYER, check];
    report.extend(value);
    report.resize(REPORT, 0);
    report
}

/// Whether `bytes` sets the number for letting go of a key that exists. [`is_ours`] does not know it: it takes a permit.
pub(super) fn is_let_go(bytes: &[u8]) -> bool {
    magnetic::let_go_of(bytes).is_some_and(|position| can_change_somewhere(false, position))
}

/// The same for the dead zone at the top.
pub(super) fn is_top(bytes: &[u8]) -> bool {
    magnetic::top_of(bytes).is_some_and(|position| can_change_somewhere(false, position))
}

/// Whether `bytes` is exactly a question for a page that exists, or a change of a key that may be changed.
pub(super) fn is_ours(bytes: &[u8]) -> bool {
    let Some(&[command, a, b, c, d, store, _, _, v0, v1, v2, v3]) = bytes.first_chunk::<12>()
    else {
        return false;
    };
    match command {
        PROFILE => bytes == packet(PROFILE, MARK),
        KEYS => {
            a < PROFILES
                && b == PAGE
                && c < PAGES
                && (matches!(d, LAYER | jobs::TAP_LAYER) || deep::LAYERS.contains(&d))
                && bytes == packet_with(KEYS, [a, b, c, d])
        }
        magnetic::TABLE => {
            magnetic::is_ours(a, c)
                && b == 1
                && d == 0
                && bytes == packet_with(magnetic::TABLE, [a, b, c, d])
        }
        magnetic::SET => {
            can_change_somewhere(false, c)
                && (magnetic::set_depth(c, d == 1, u16::from_le_bytes([v0, v1]))
                    .is_some_and(|built| bytes == built)
                    || magnetic::set_bottom(c, d == 1, u16::from_le_bytes([v0, v1]))
                        .is_some_and(|built| bytes == built)
                    || magnetic::set_first(c, d == 1, u16::from_le_bytes([v0, v1]))
                        .is_some_and(|built| bytes == built)
                    || magnetic::set_does(c, d == 1, [v0, v1, v2, v3])
                        .is_some_and(|built| bytes == built)
                    || [false, true]
                        .iter()
                        .any(|on| bytes == magnetic::set_rapid(c, d == 1, *on))
                    || jobs::is_ours(v0)
                        && bytes == magnetic::set_byte(magnetic::MODE.0, c, d == 1, v0)
                    || jobs::is_partner(v0)
                        && bytes == magnetic::set_byte(magnetic::PARTNER.0, c, d == 1, v0)
                    || jobs::is_hold(v0)
                        && bytes == magnetic::set_byte(magnetic::HOLD.0, c, d == 1, v0)
                    || [0, 1].iter().any(|table| {
                        magnetic::set_step(*table, c, d == 1, u16::from_le_bytes([v0, v1]))
                            .is_some_and(|built| bytes == built)
                    }))
        }
        SET => {
            let value = [v0, v1, v2, v3];
            a < PROFILES
                && can_change_somewhere(false, b)
                // The command and nothing else: what an empty buffer looks like.
                && bytes != packet(SET, 0)
                && (can_write(value) && bytes == set_key(a, b, store == 1, value)
                    || jobs::is_tap(value) && bytes == jobs::set_tap(a, b, store == 1, value)
                    || deep::is_type(value)
                        && deep::LAYERS.iter().any(|layer| {
                            bytes == jobs::set_layer(*layer, (a, b), store == 1, value)
                        }))
        }
        KEYS_OLD => a < PROFILES && b < PAGES && bytes == packet_with(KEYS_OLD, [a, b, 0, 0]),
        SET_OLD => {
            let value = [v0, v1, v2, v3];
            a < PROFILES
                && can_change_somewhere(true, b)
                && bytes != packet(SET_OLD, 0)
                && can_write(value)
                && bytes == set_key_old(a, b, value)
        }
        _ => false,
    }
}

/// One of the pages that are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Keys(u8),
    Mode(u8),
    Depth(u8),
    /// Of one of the two tables of distances for rapid trigger.
    Step(usize, u8),
    /// Of one of the two tables of what counts at the bottom.
    End(usize, u8),
    /// Of the dead zones at the top.
    Top(u8),
    /// The other key of a pair.
    Partner(u8),
    /// How long a tap is at most.
    Hold(u8),
    /// What a tap types.
    Tap(u8),
    /// The first points of keys that do several things by depth.
    First(u8),
    /// What happens then.
    Does(u8),
    /// The third or the fourth key.
    Type(u8, u8),
}

/// What a key asks the computer for that is on no page for keys or media: 3 with a number of the consumer page, or 2 with one of the system page. Each is
/// in the tables of the maker's web app: PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux e805f865, `ui/js/protocol.js` L669-L689, and `ui/PROTOCOLLO.md`
/// L133-L139. What stands in the row between, 81, switches the computer off, and is never offered.
const SLEEP: [(u8, ComputerKey); 2] = [(0x82, ComputerKey::Sleep), (0x83, ComputerKey::Wake)];

/// The clicks and the steps of the wheel: `1, 0` and these two. The buttons are the same in three readings of the maker's web app, each made apart:
/// `PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux` e805f865, `ui/PROTOCOLLO.md` L138, `GKihlstadius/hallboard` e44694eb,
/// `hallboard/tests/test_keys.py` L81-L82, and `inarisound/OpenFun60` 3f2e28f1, `docs/PROTOCOL.md` L57. The wheel is in the first two.
const MOUSE: [([u8; 2], MouseButton); 7] = [
    ([240, 0], MouseButton::Left),
    ([241, 0], MouseButton::Right),
    ([242, 0], MouseButton::Middle),
    ([243, 0], MouseButton::Back),
    ([244, 0], MouseButton::Forward),
    ([245, 1], MouseButton::WheelUp),
    ([245, 0xFF], MouseButton::WheelDown),
];
/// How many keys a key can hold beside another one: `0` and three numbers (`PROTOCOLLO.md` L137, `OpenFun60` L56).
const HELD: u8 = 2;

/// Whether only the newer boards are given this: the tables of the maker's app that name it are theirs.
fn is_newer(change: KeyChange) -> bool {
    match change {
        KeyChange::Function(_) | KeyChange::Mouse(_) => true,
        KeyChange::Key(key) => key.modifiers().count_ones() > 1,
        KeyChange::Media(_) | KeyChange::Off | KeyChange::Original => false,
    }
}

/// What a key of these keyboards can do besides keys and media keys.
fn functions() -> Vec<MouseFunction> {
    let of_media = ComputerKey::OF_MEDIA.into_iter();
    let all = of_media.chain(SLEEP.map(|(_, key)| key));
    all.map(MouseFunction::Computer).collect()
}

/// The bytes for such a function.
fn computer(key: ComputerKey) -> Option<[u8; 4]> {
    if let Some(usage) = key.usage() {
        let [low, high] = usage.to_le_bytes();
        return Some([3, 0, low, high]);
    }
    let system = SLEEP.iter().find(|(_, k)| *k == key);
    system.map(|(number, _)| [2, 0, *number, 0])
}

fn modifier(usage: u8) -> u8 {
    1_u8.checked_shl(u32::from(usage & 7)).unwrap_or(0)
}

/// What four bytes mean, for a key that does one thing.
fn decode(bytes: [u8; 4]) -> KeyAction {
    let unknown = KeyAction::Other(OtherAction::Unknown);
    let stroke = match bytes {
        [0, 0, 0, 0] => return KeyAction::Off,
        [0, 0, usage @ 0xE0..=0xE7, 0] => KeyStroke::new(modifier(usage), 0),
        [0, 0, usage, 0] => KeyStroke::new(0, usage),
        [0, held @ 0xE0..=0xE7, usage, 0] | [0, 0, held @ 0xE0..=0xE7, usage] => {
            KeyStroke::new(modifier(held), usage).filter(|_| usage != 0)
        }
        [0, one @ 0xE0..=0xE7, two @ 0xE0..=0xE7, usage] if one != two => {
            KeyStroke::new(modifier(one) | modifier(two), usage).filter(|_| usage != 0)
        }
        [1, 0, button, step] => {
            let found = MOUSE.iter().find(|(b, _)| *b == [button, step]);
            return found.map_or(unknown, |(_, button)| KeyAction::Mouse(*button));
        }
        [3, 0, low, high] => {
            let usage = u16::from_le_bytes([low, high]);
            let computer = || ComputerKey::from_usage(usage).map(MouseFunction::Computer);
            let media = MediaKey::from_usage(usage).map(KeyAction::Media);
            return media
                .or_else(|| computer().map(KeyAction::Function))
                .unwrap_or(unknown);
        }
        [2, 0, number, 0] => {
            let key = SLEEP.iter().find(|(n, _)| *n == number);
            return key.map_or(unknown, |(_, key)| {
                KeyAction::Function(MouseFunction::Computer(*key))
            });
        }
        [9, ..] => return KeyAction::Other(OtherAction::Macro),
        [0x0A, 1, 0, 0] => return KeyAction::Other(OtherAction::Layer),
        _ => None,
    };
    stroke.map_or(unknown, KeyAction::Key)
}

/// The bytes for `change`; `None` when a key cannot do it, or for the original, which is in the backup. A key holds
/// two modifiers at most, with another key.
pub(in crate::input) fn encode(change: KeyChange) -> Option<[u8; 4]> {
    Some(match change {
        KeyChange::Off => [0; 4],
        KeyChange::Media(key) => {
            let [low, high] = key.usage().to_le_bytes();
            [3, 0, low, high]
        }
        KeyChange::Key(key) if key.modifiers() == 0 => [0, 0, key.usage(), 0],
        KeyChange::Key(key) if key.modifiers().is_power_of_two() => {
            let bit = u8::try_from(key.modifiers().trailing_zeros()).ok()?;
            let held = 0xE0_u8.checked_add(bit)?;
            if key.usage() == 0 {
                [0, 0, held, 0]
            } else {
                [0, held, key.usage(), 0]
            }
        }
        KeyChange::Key(key) if key.modifiers().count_ones() == 2 && key.usage() != 0 => {
            let all = key.modifiers();
            let held = |bit: u32| 0xE0_u8.checked_add(u8::try_from(bit).ok()?);
            let (low, high) = (
                all.trailing_zeros(),
                7_u32.checked_sub(all.leading_zeros())?,
            );
            [0, held(low)?, held(high)?, key.usage()]
        }
        KeyChange::Mouse(button) => {
            let ([code, step], _) = MOUSE.iter().find(|(_, b)| *b == button)?;
            [1, 0, *code, *step]
        }
        KeyChange::Function(MouseFunction::Computer(key)) => computer(key)?,
        KeyChange::Key(_) | KeyChange::Function(_) | KeyChange::Original => {
            return None;
        }
    })
}

/// Whether these bytes may be written: what a person can choose. Never a macro.
fn can_write(value: [u8; 4]) -> bool {
    match decode(value) {
        KeyAction::Off
        | KeyAction::Key(_)
        | KeyAction::Media(_)
        | KeyAction::Mouse(_)
        | KeyAction::Function(MouseFunction::Computer(_)) => true,
        KeyAction::Function(_) | KeyAction::Other(_) => false,
    }
}

/// The same for what a tap types: no click, and one modifier at most.
fn can_tap(value: [u8; 4]) -> bool {
    let plain = match decode(value) {
        KeyAction::Mouse(_) => false,
        KeyAction::Key(key) => key.modifiers().count_ones() <= 1,
        KeyAction::Off | KeyAction::Media(_) | KeyAction::Function(_) | KeyAction::Other(_) => true,
    };
    plain && can_write(value)
}

fn block([a, b, c, d]: [u8; 4]) -> Block {
    [a, b, c, d, 0, 0, 0]
}

/// The four bytes of a key, when the rest is empty.
fn value(block: Block) -> Option<[u8; 4]> {
    match block {
        [a, b, c, d, 0, 0, 0] => Some([a, b, c, d]),
        _ => None,
    }
}

/// What a key with these bytes does when it does one thing.
pub(in crate::input) fn action(block: Block) -> KeyAction {
    value(block).map_or(KeyAction::Other(OtherAction::Unknown), decode)
}

fn may_write(block: Block) -> bool {
    value(block).is_some_and(can_write)
}

/// Whether these are all the keys of one profile of a keyboard that is changed, and all its depths when it has some.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    depths: &[RawDepth],
) -> bool {
    let Some(board) = id_of(layout).and_then(board) else {
        return false;
    };
    let deep = depths.iter().map(|d| d.position);
    let deep_fits = if board.magnetic {
        deep.eq(board.keys().map(|k| k.0)) && depths.iter().all(|d| magnetic::is_depth(*d))
    } else {
        depths.is_empty()
    };
    let have = keys.iter().map(|k| (k.layer, k.position));
    deep_fits
        && profile < PROFILES
        && have.eq(board.keys().map(|k| (LAYER, k.0)))
        && keys.iter().all(|k| value(k.block).is_some())
}

/// How far a key moves for rapid trigger; `None` when that was not read.
pub(in crate::input) fn moves(depth: &RawDepth) -> Option<RapidMoves> {
    magnetic::moves(depth)
}

/// What counts at the bottom of a key; `None` when that was not read.
pub(in crate::input) fn ends(depth: &RawDepth) -> Option<KeyEnds> {
    magnetic::ends(depth)
}

/// Whether a key that reacts like this has rapid trigger.
pub(in crate::input) fn is_rapid(mode: u8) -> bool {
    magnetic::is_rapid(mode)
}

/// The mode of a key that does one thing, with rapid trigger or without.
pub(in crate::input) fn reacting(rapid: bool) -> u8 {
    magnetic::mode(rapid)
}

/// The same for what counts at the ends of the way of one key: what it has in the backup, and `now`.
fn plan_ends(
    plan: &mut RestorePlan,
    backup: &KeyBackup,
    (depth, now): (&RawDepth, &RawDepth),
    can_change: bool,
) {
    let place = depth.position;
    let can = can_change && now.per_mm == depth.per_mm;
    // The number for letting go is that of now, unless it was set from here.
    let let_go = |then: KeyEnds, is: KeyEnds| {
        if backup.let_go().contains(&place) {
            then
        } else {
            KeyEnds {
                bottom: then.bottom,
                ..is
            }
        }
    };
    if let (Some(then), Some(is)) = (ends(depth), ends(now)) {
        let to = let_go(then, is);
        if (to.bottom, to.release) != (is.bottom, is.release) {
            if can && to.most().is_some() {
                plan.ends.push(*depth);
            } else {
                add(&mut plan.left_out, place);
            }
        }
    }
    let ours = backup.tops().contains(&place);
    let tops = depth.top.zip(now.top).filter(|_| ours);
    if tops.is_some_and(|(then, is)| then != is) {
        if can {
            plan.tops.push(*depth);
        } else {
            add(&mut plan.left_out, place);
        }
    }
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(
    backup: &KeyBackup,
    current: &[RawKey],
    depths: &[RawDepth],
) -> RestorePlan {
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    let id = id_of(backup.layout()).unwrap_or(0);
    let board = board(id);
    let changes = |position| board.is_some_and(|b| b.can_change(position));
    for key in differing(backup.keys(), current) {
        if changes(key.position) && may_write(key.block) {
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    // The key at place 0 is the one that says to store, so that no report is the command and nothing else.
    plan.writes.sort_by_key(|k| k.position == 0);
    for depth in backup.depths() {
        let now = depths.iter().find(|d| d.position == depth.position);
        let Some(now) = now else { continue };
        if let (Some(then), Some(is)) = (depth.mode, now.mode)
            && then != is
        {
            // Of a key that does several things, only what was read is known.
            let simple = magnetic::is_plain(then) && magnetic::is_plain(is);
            if simple && changes(depth.position) {
                let on = magnetic::is_rapid(then);
                plan.rapid.push((depth.position.into(), on));
            } else {
                add(&mut plan.left_out, depth.position);
            }
        }
        let same_unit = now.per_mm == depth.per_mm;
        if let (Some(then), Some(is)) = (moves(depth), moves(now))
            && then != is
        {
            // With rapid trigger on, a key needs both; without, they do nothing, and 0 is what it can have had.
            let rapid = depth.mode.or(now.mode).is_some_and(magnetic::is_rapid);
            let safe = then.can_change() && (!rapid || then.are_known());
            if same_unit && safe && changes(depth.position) {
                plan.steps.push(*depth);
            } else {
                add(&mut plan.left_out, depth.position);
            }
        }
        plan_ends(&mut plan, backup, (depth, now), changes(depth.position));
        if (now.count, now.per_mm) == (depth.count, depth.per_mm) {
            continue;
        }
        let limits = board.and_then(|b| b.limits(id));
        let fits = magnetic::fits(*depth, limits);
        if same_unit && fits && changes(depth.position) {
            plan.depths.push(*depth);
        } else {
            add(&mut plan.left_out, depth.position);
        }
    }
    plan
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change {
        new: RawKey,
    },
    /// With what the backup has for each of these keys.
    Depths {
        to: Depth,
        old: Vec<RawDepth>,
    },
    /// One key gets a second job, or loses it.
    Second {
        position: u8,
        to: jobs::Second,
        backup: KeyBackup,
    },
    Restore {
        backup: KeyBackup,
    },
}

/// A depth to be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    /// This one, which the unit of the keyboard decides how to count.
    New(PressDepth),
    /// The same depth, with rapid trigger or without.
    Rapid(bool),
    /// The same depth, with these distances for it.
    Distances(RapidDistances),
    /// The same depth, with this dead zone at the bottom.
    Bottom(PressDepth),
    /// The same depth, with this number for letting go.
    LetGo(PressDepth),
    /// The same depth, or this one, with this dead zone at the top.
    Top {
        press: Option<PressDepth>,
        top: PressDepth,
    },
    /// The one of the backup.
    Old,
}

/// One write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    Key(RawKey),
    Depth(RawDepth),
    Rapid(u8, bool),
    /// The first or the second distance for rapid trigger.
    Step(usize, u8, RapidMove),
    /// The dead zone at the bottom.
    Bottom(u8, RapidMove),
    /// The number for letting go, which takes a permit.
    LetGo(u8, RapidMove),
    /// The dead zone at the top, which takes one, too.
    Top(u8, RapidMove),
    /// The whole mode of a key: its second job, or none any more, and rapid trigger as it is.
    Mode(u8, u8),
    /// The other key of a pair.
    Partner(u8, u8),
    /// How long a tap is at most.
    Hold(u8, u8),
    /// What a tap types.
    Tap(u8, [u8; 4]),
    /// The first point of a key that does several things by depth.
    First(u8, u16),
    /// What happens then.
    Does(u8, [u8; 4]),
    /// The key of a layer that is typed then.
    Type(u8, u8, [u8; 4]),
}

/// Whether the key at `position` has rapid trigger, as the keyboard said.
fn has_rapid(now: &KeyReading, position: u8) -> bool {
    let mut depths = now.raw_depths.iter();
    let depth = depths.find(|d| d.position == position);
    depth.is_none_or(|d| d.mode.is_none_or(magnetic::is_rapid))
}

/// The writes that make the distances of `now` those of `to`.
fn steps_to(to: &RawDepth, now: &RawDepth) -> Vec<Write> {
    let (Some(then), Some(now)) = (moves(to), moves(now)) else {
        return Vec::new();
    };
    let position = to.position;
    let both = |m: RapidMoves| [m.press, m.release];
    let pairs = both(then).into_iter().zip(both(now)).enumerate();
    pairs
        .filter(|(_, (then, now))| then != now)
        .map(|(table, (step, _))| Write::Step(table, position, step))
        .collect()
}

/// The write that makes the dead zone at the bottom of `now` that of `to`.
fn bottom_to(to: &RawDepth, now: &RawDepth) -> Option<Write> {
    let (then, is) = (ends(to)?.bottom, ends(now)?.bottom);
    (then != is).then_some(Write::Bottom(to.position, then))
}

/// The same for the number for letting go.
fn let_go_to(to: &RawDepth, now: &RawDepth) -> Option<Write> {
    let (then, is) = (ends(to)?.release, ends(now)?.release);
    (then != is).then_some(Write::LetGo(to.position, then?))
}

/// The same for the dead zone at the top.
fn top_to(to: &RawDepth, now: &RawDepth) -> Option<Write> {
    let (then, is) = (ends(to)?.top?, ends(now)?.top?);
    (then != is).then_some(Write::Top(to.position, then))
}

/// Whether a key has rapid trigger.
fn on(depth: &RawDepth) -> bool {
    depth.mode.is_some_and(magnetic::is_rapid)
}

/// What of a copy goes back only where it was set from here: the number for letting go, and the dead zone at the top.
#[derive(Debug, Clone, Copy)]
struct Ours {
    let_go: bool,
    top: bool,
}

/// What a key that says `before` should say after a change; `old` is what the backup has for it.
fn depth_after(
    to: Depth,
    ours: Ours,
    old: &RawDepth,
    before: &RawDepth,
) -> Result<RawDepth, NotChanged> {
    let mut after = *before;
    let count = |PressDepth(d): PressDepth| d.saturating_mul(before.per_mm) / 100;
    match to {
        Depth::New(new) => after.count = count(new),
        Depth::Rapid(on) => after.mode = Some(magnetic::mode(on)),
        Depth::Distances(new) => {
            let [press, release] = before.steps.ok_or(NotChanged::NoWayBack)?;
            after.steps = Some([
                new.press.map_or(press, count),
                new.release.map_or(release, count),
            ]);
            if !moves(&after).is_some_and(RapidMoves::are_known) {
                return Err(NotChanged::Steps);
            }
        }
        Depth::Bottom(new) => {
            let [release, _] = before.ends.ok_or(NotChanged::NoWayBack)?;
            after.ends = Some([release, count(new)]);
        }
        Depth::Top { press, top } => {
            before.top.ok_or(NotChanged::NoWayBack)?;
            after.count = press.map_or(before.count, count);
            after.top = Some(u8::try_from(count(top)).map_err(|_| NotChanged::Depth)?);
        }
        Depth::LetGo(new) => {
            let [_, bottom] = before.ends.ok_or(NotChanged::NoWayBack)?;
            after.ends = Some([count(new), bottom]);
        }
        Depth::Old if old.per_mm == before.per_mm => {
            (after.count, after.mode) = (old.count, old.mode.or(before.mode));
            after.steps = old.steps.or(before.steps);
            after.ends = ends_back(ours.let_go, old.ends, before.ends);
            after.top = old
                .top
                .filter(|_| ours.top)
                .and(before.top)
                .and(old.top)
                .or(before.top);
        }
        Depth::Old => return Err(NotChanged::OtherDevice),
    }
    Ok(after)
}

/// The numbers of the bottom of a key that has `now`, once it is as in `old`. The one for letting go goes back only when it was set from here
/// (`ours`).
fn ends_back(ours: bool, old: Option<[u16; 2]>, now: Option<[u16; 2]>) -> Option<[u16; 2]> {
    let [is, bottom] = now?;
    let [release, zone] = old.unwrap_or([is, bottom]);
    Some([if ours { release } else { is }, zone])
}

/// Whether a key can go from `before` to `after`: it never has rapid trigger with a distance nobody knows, and one that
/// had it in the backup, `old`, can have it again.
fn keeps_working(old: &RawDepth, before: &RawDepth, after: &RawDepth) -> Result<(), NotChanged> {
    let known = |d: &RawDepth| moves(d).is_some_and(RapidMoves::are_known);
    let back = RawDepth {
        steps: old.steps.or(before.steps),
        ..*old
    };
    let (turned, moved) = (after.mode != before.mode, after.steps != before.steps);
    if after.ends != before.ends && ends(after).and_then(KeyEnds::most).is_none() {
        return Err(NotChanged::Depth);
    }
    let unsafe_on = on(after) && (turned || moved) && !known(after);
    let not_back = turned && !on(after) && on(old) && !known(&back);
    let not_sent = moved && !moves(after).is_some_and(RapidMoves::can_change);
    if unsafe_on || not_back || not_sent {
        Err(NotChanged::Steps)
    } else {
        Ok(())
    }
}

/// What brings a keyboard that says `now` back to `backup`, and whether that should turn rapid trigger on for some key.
fn writes_back(backup: &KeyBackup, now: &KeyReading) -> (Vec<Write>, bool) {
    let mut plan = plan(backup, &now.raw, &now.raw_depths);
    // Keys with a second job, now or in the backup, have an order of their own.
    let (seconds, busy) = jobs::back(backup, &now.raw_depths);
    let free = |place: KeyPosition| u8::try_from(place.0).is_ok_and(|p| !busy.contains(&p));
    plan.depths.retain(|d| free(d.position.into()));
    plan.steps.retain(|d| free(d.position.into()));
    plan.rapid.retain(|(place, _)| free(*place));
    let turns_on = plan.rapid.iter().any(|(_, on)| *on);
    let at = |all: &[RawDepth], position: u8| all.iter().find(|d| d.position == position).copied();
    let rapid = plan.rapid.iter().filter_map(|(position, on)| {
        let position = u8::try_from(position.0).ok()?;
        let then = at(&plan.steps, position).or(at(&now.raw_depths, position));
        // The comparison afterwards names one that is left out.
        let then = then.as_ref().and_then(moves);
        let safe = !on || then.is_some_and(RapidMoves::are_known);
        safe.then_some(Write::Rapid(position, *on))
    });
    let steps = plan.steps.iter().filter_map(|then| {
        let now = at(&now.raw_depths, then.position)?;
        Some(steps_to(then, &now))
    });
    let bottoms = plan.ends.iter().filter_map(|then| {
        let now = at(&now.raw_depths, then.position)?;
        let ours = backup.let_go().contains(&then.position);
        let release = let_go_to(then, &now).filter(|_| ours);
        Some(bottom_to(then, &now).into_iter().chain(release))
    });
    let tops = plan.tops.iter().filter_map(|then| {
        let now = at(&now.raw_depths, then.position)?;
        top_to(then, &now)
    });
    // Those of one kind stay together: the last of them says to store.
    let mut bottoms: Vec<Write> = bottoms.flatten().collect();
    bottoms.sort_by_key(|w| matches!(w, Write::LetGo(..)));
    let keys = plan.writes.iter().copied().map(Write::Key);
    let depths = plan.depths.iter().copied().map(Write::Depth);
    let all = keys.chain(depths).chain(rapid).chain(steps.flatten());
    let all = all.chain(bottoms).chain(tops).chain(seconds);
    (all.collect(), turns_on)
}

/// The depths of `backup`, with the numbers for letting go that a keyboard has `now` where they do not go back.
fn depths_back(now: &KeyReading, backup: &KeyBackup) -> Vec<RawDepth> {
    let one = |then: &RawDepth| {
        let is = now.raw_depths.iter().find(|d| d.position == then.position);
        let ours = backup.let_go().contains(&then.position);
        let ends = ends_back(ours, then.ends, is.and_then(|d| d.ends)).or(then.ends);
        let ends = then.ends.and(ends);
        let own = backup.tops().contains(&then.position);
        let top = if own {
            then.top
        } else {
            is.and_then(|d| d.top)
        };
        RawDepth { ends, top, ..*then }
    };
    backup.depths().iter().map(one).collect()
}

/// Where the dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which model and firmware it is.
    Info,
    /// An older board: which model it is, only so that another answer comes between, before the next at this index.
    Between(usize),
    /// Which profile is in use, before the page at this index, or after the last.
    Profile(usize),
    /// The page at this index.
    Page(usize),
    /// Which of the writes.
    Write(usize),
    Done,
}

/// Which second jobs a keyboard says nothing about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum SilentJobs {
    /// It answered whatever was asked.
    #[default]
    None,
    /// Several things by depth.
    ByDepth,
    /// Any of them.
    All,
}

/// What a keyboard says nothing about.
#[derive(Debug, Clone, Copy, Default)]
struct Silent {
    /// Second jobs.
    jobs: SilentJobs,
    /// What counts at the bottom.
    ends: bool,
    /// The dead zones at the top.
    tops: bool,
}

/// Reads the keys and the depths, and changes keys when that is its job.
#[derive(Debug)]
pub struct Keys {
    model: &'static Model,
    job: Job,
    step: Step,
    tries: u8,
    board: Option<(&'static Board, u32)>,
    firmware: u16,
    /// The profile of the backup, then the one in use.
    profile: Option<u8>,
    /// The profile an older board named the first time.
    heard: Option<u8>,
    /// The answer before this one.
    last: Vec<u8>,
    blocks: Vec<u8>,
    modes: Vec<u8>,
    depths: Vec<u8>,
    /// How far each key moves for rapid trigger, down and up; empty when that is not read.
    steps: [Vec<u8>; 2],
    /// What belongs to second jobs: the other keys, the times, and what taps type; empty when that is not read.
    seconds: [Vec<u8>; 3],
    /// What belongs to keys that do several things by depth: the first points, what happens, and the keys of two layers. Empty when that is not
    /// read.
    deep: [Vec<u8>; 4],
    /// The numbers for letting go and the dead zones at the bottom; empty when that is not read.
    ends: [Vec<u8>; 2],
    /// What the person found out about second jobs, and the one that is tried now.
    opened: Vec<Opened>,
    trying: Option<Trial>,
    /// The dead zones at the top; empty when they are not read.
    tops: Vec<u8>,
    /// They have two bytes each, which only a trial can find out: then what it gave goes back from there.
    wide_tops: bool,
    /// The keys whose number for letting go was set from here, and those whose dead zone at the top was.
    ours: [Vec<u8>; 2],
    /// What it did not answer a question about: nothing more is asked about that.
    silent: Silent,
    /// Every write that went out: none goes out twice.
    sent: Vec<Write>,
    /// What every key should do in the end.
    asked: Vec<RawKey>,
    /// And the depth of every key; empty when none is read.
    asked_depths: Vec<RawDepth>,
    writes: Vec<Write>,
    /// The model the dialog is for; `None` for a reading.
    wanted: Option<u32>,
    /// What is written once the first writes are seen to be there.
    later: Vec<Write>,
    /// Whether a write went out that stores something.
    wrote: bool,
    /// The change before was cut off: this one stores, also when nothing is left to be written.
    stores_anyway: bool,
    outcome: Option<KeyOutcome>,
}

/// What keeps a key of `layout` from being changed that everything else allows, by what it did when the keyboard was
/// `first` read.
pub(in crate::input) fn not_shown(
    layout: Layout,
    position: KeyPosition,
    first: &[RawKey],
) -> Option<&'static str> {
    let board = id_of(layout).and_then(board)?;
    let place = u8::try_from(position.0).ok()?;
    board.doubt(place, first)
}

/// The place, when the model of `backup` has such a key.
fn place(backup: &KeyBackup, position: KeyPosition) -> Result<u8, NotChanged> {
    let layout = backup.layout();
    let board = id_of(layout).and_then(board).ok_or(NotChanged::Model)?;
    let place = u8::try_from(position.0).map_err(|_| NotChanged::NoSuchKey)?;
    if Some(place) == board.fn_key {
        Err(NotChanged::ReadOnly(FN))
    } else if !board.can_change(place) {
        Err(NotChanged::NoSuchKey)
    } else if let Some(why) = not_shown(layout, position, backup.keys()) {
        Err(NotChanged::ReadOnly(why))
    } else {
        Ok(place)
    }
}

/// What `backup` has for the key at `position`, when `change` can be asked for with it.
fn changeable(
    backup: &KeyBackup,
    position: KeyPosition,
    change: DepthChange,
) -> Result<RawDepth, NotChanged> {
    let position = place(backup, position)?;
    let id = id_of(backup.layout()).ok_or(NotChanged::Model)?;
    let limits = board(id).and_then(|b| b.limits(id));
    if limits.is_none() {
        return Err(NotChanged::Model);
    }
    let mut depths = backup.depths().iter();
    let old = depths.find(|d| d.position == position);
    let old = *old.ok_or(NotChanged::BadBackup)?;
    // What is there now must be one that can be written back.
    if !magnetic::fits(old, limits) {
        return Err(NotChanged::NoWayBack);
    }
    match change {
        // Without it there is no way back.
        DepthChange::Rapid(_) if !old.mode.is_some_and(magnetic::is_plain) => {
            return Err(NotChanged::NoWayBack);
        }
        DepthChange::Distances(new) => {
            let then = moves(&old).ok_or(NotChanged::NoWayBack)?;
            let mode = old.mode.filter(|m| magnetic::is_plain(*m));
            let rapid = mode.is_some_and(magnetic::is_rapid);
            if mode.is_none() {
                return Err(NotChanged::NoWayBack);
            }
            if !then.can_change() || (rapid && !then.are_known()) {
                return Err(NotChanged::Steps);
            }
            if !new.fit() {
                return Err(NotChanged::Depth);
            }
        }
        DepthChange::Top(new) => {
            if !old.mode.is_some_and(magnetic::is_plain) || old.top.is_none() {
                return Err(NotChanged::NoWayBack);
            }
            if new > magnetic::MOST_DEAD {
                return Err(NotChanged::Depth);
            }
        }
        DepthChange::LetGo(new) => {
            let then = ends(&old).filter(|_| old.mode.is_some_and(magnetic::is_plain));
            if then.and_then(KeyEnds::let_go).is_none() {
                return Err(NotChanged::NoWayBack);
            }
            // Whether it fits the dead zone of now is seen when that is read ([`keeps_working`]).
            if !KeyEnds::LET_GO.contains(new) {
                return Err(NotChanged::Depth);
            }
        }
        DepthChange::Bottom(new) => {
            let then = ends(&old).filter(|_| old.mode.is_some_and(magnetic::is_plain));
            if then.and_then(KeyEnds::most).is_none() {
                return Err(NotChanged::NoWayBack);
            }
            // The same, next to the number for letting go of now.
            if new > magnetic::MOST_DEAD {
                return Err(NotChanged::Depth);
            }
        }
        DepthChange::To(depth) if !limits.is_some_and(|l| l.contains(depth)) => {
            return Err(NotChanged::Depth);
        }
        DepthChange::Original | DepthChange::Rapid(_) | DepthChange::To(_) => {}
    }
    Ok(old)
}

impl Keys {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            model,
            job,
            step: Step::Info,
            tries: 0,
            board: None,
            firmware: 0,
            profile: backup.map(KeyBackup::profile),
            wanted: backup.and_then(|b| id_of(b.layout())),
            heard: None,
            last: Vec::new(),
            blocks: Vec::new(),
            modes: Vec::new(),
            depths: Vec::new(),
            steps: [Vec::new(), Vec::new()],
            seconds: [Vec::new(), Vec::new(), Vec::new()],
            deep: [const { Vec::new() }; 4],
            opened: Vec::new(),
            trying: None,
            tops: Vec::new(),
            wide_tops: false,
            ours: backup.map_or_default(|b| [b.let_go().to_vec(), b.tops().to_vec()]),
            ends: [Vec::new(), Vec::new()],
            silent: Silent::default(),
            sent: Vec::new(),
            asked: Vec::new(),
            asked_depths: Vec::new(),
            writes: Vec::new(),
            later: Vec::new(),
            wrote: false,
            stores_anyway: backup.is_some_and(KeyBackup::is_cut_off),
            outcome: None,
        }
    }

    pub(in crate::input) fn read(model: &'static Model) -> Self {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let position = place(backup, position)?;
        let original = backup.block(position).ok_or(NotChanged::BadBackup)?;
        if !may_write(original) {
            return Err(NotChanged::NoWayBack);
        }
        // The tables of the maker's app that name them are of a newer board.
        let old = id_of(backup.layout()).and_then(board).is_none_or(|b| b.old);
        if old && is_newer(change) {
            return Err(NotChanged::NotPossible);
        }
        let new = RawKey {
            layer: LAYER,
            position,
            block: if change == KeyChange::Original {
                original
            } else {
                block(encode(change).ok_or(NotChanged::NotPossible)?)
            },
        };
        Ok(Self::new(model, Job::Change { new }, Some(backup)))
    }

    pub(in crate::input) fn change_depths(
        model: &'static Model,
        backup: &KeyBackup,
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        let keys = positions.iter();
        let old = keys.map(|position| changeable(backup, *position, change));
        let old = old.collect::<Result<Vec<RawDepth>, NotChanged>>()?;
        if old.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        if matches!(change, DepthChange::LetGo(_) | DepthChange::Top(_)) && old.len() > 1 {
            return Err(NotChanged::NotPossible);
        }
        let to = match change {
            DepthChange::Original => Depth::Old,
            DepthChange::Rapid(on) => Depth::Rapid(on),
            DepthChange::Distances(new) => Depth::Distances(new),
            DepthChange::Bottom(new) => Depth::Bottom(new),
            DepthChange::LetGo(new) => Depth::LetGo(new),
            DepthChange::Top(top) => Depth::Top { press: None, top },
            DepthChange::To(depth) => Depth::New(depth),
        };
        Ok(Self::new(model, Job::Depths { to, old }, Some(backup)))
    }

    /// A trial of the dead zone at the top: the key gets `press` with it, so that a person can notice it.
    fn try_top(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        (press, top): (PressDepth, PressDepth),
    ) -> Result<Self, NotChanged> {
        let old = changeable(backup, position, DepthChange::Top(top))?;
        let to = Depth::Top {
            press: Some(press),
            top,
        };
        let old = vec![old];
        Ok(Self::new(model, Job::Depths { to, old }, Some(backup)))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        let job = Job::Restore {
            backup: backup.clone(),
        };
        Self::new(model, job, Some(backup))
    }

    /// The pages in the order they are read: the depths not when only a key is changed.
    fn all_pages(&self) -> Vec<Page> {
        let mut all: Vec<Page> = (0..PAGES).map(Page::Keys).collect();
        if !self.board.is_none_or(|(b, _)| b.magnetic) {
            return all;
        }
        all.extend((0..magnetic::MODE.1).map(Page::Mode));
        if matches!(self.job, Job::Change { .. }) {
            return all;
        }
        all.extend((0..magnetic::DEPTH.1).map(Page::Depth));
        for (table, (_, pages)) in magnetic::STEPS.iter().enumerate() {
            all.extend((0..*pages).map(|p| Page::Step(table, p)));
        }
        if !self.silent.ends {
            for (table, (_, pages)) in magnetic::ENDS.iter().enumerate() {
                all.extend((0..*pages).map(|p| Page::End(table, p)));
            }
        }
        if self.reads_tops() {
            all.extend((0..magnetic::TOP.1).map(Page::Top));
        }
        // Last, so that a keyboard that does not answer for them is asked nothing further.
        if self.has_jobs() {
            all.extend((0..magnetic::PARTNER.1).map(Page::Partner));
            all.extend((0..magnetic::HOLD.1).map(Page::Hold));
            all.extend((0..PAGES).map(Page::Tap));
            if self.has_deep() {
                all.extend((0..magnetic::FIRST.1).map(Page::First));
                all.extend((0..magnetic::DOES.1).map(Page::Does));
                for layer in deep::LAYERS {
                    all.extend((0..PAGES).map(|page| Page::Type(layer, page)));
                }
            }
        }
        all
    }

    fn page(&self, index: usize) -> Option<Page> {
        self.all_pages().get(index).copied()
    }

    fn pages(&self) -> usize {
        self.all_pages().len()
    }

    /// The second jobs that are known on this keyboard.
    fn kinds(&self) -> KeyJobs {
        self.board.map_or_else(KeyJobs::default, |(_, id)| {
            jobs::kinds(id, self.firmware, &self.opened, self.trying)
        })
    }

    /// Whether what belongs to second jobs is read. Also for a copy that has it: what a trial opened can be put back once that is closed again.
    fn has_jobs(&self) -> bool {
        let had = |b: &KeyBackup| b.depths().iter().any(|d| d.job.is_some());
        let had = match &self.job {
            Job::Second { backup, .. } | Job::Restore { backup } => had(backup),
            Job::Read | Job::Change { .. } | Job::Depths { .. } => false,
        };
        self.silent.jobs != SilentJobs::All && (self.kinds().any() || had)
    }

    /// The same for keys that do several things by depth.
    fn has_deep(&self) -> bool {
        self.silent.jobs == SilentJobs::None && self.kinds().by_depth.is_some()
    }

    /// A question was not answered. One about second jobs, or about what counts at the bottom, ends only what is asked about those: what
    /// else was read stands, and no such change is offered. Not where the conversation is about them.
    fn no_reply(&mut self) {
        let Step::Page(index) = self.step else {
            return self.fail(ReadError::NoReply);
        };
        let goes_on = match self.page(index) {
            Some(
                Page::Partner(_)
                | Page::Hold(_)
                | Page::Tap(_)
                | Page::First(_)
                | Page::Does(_)
                | Page::Type(..),
            ) => matches!(self.job, Job::Read | Job::Depths { .. }) && self.trying.is_none(),
            Some(Page::End(..)) => !self.needs_ends(),
            Some(Page::Top(_)) => !self.needs_tops(),
            Some(Page::Keys(_) | Page::Mode(_) | Page::Depth(_) | Page::Step(..)) | None => false,
        };
        if !goes_on {
            return self.fail(ReadError::NoReply);
        }
        if matches!(self.page(index), Some(Page::Top(_))) {
            let is_top = |p: &Page| matches!(p, Page::Top(_));
            let first = self.all_pages().iter().position(is_top);
            self.silent.tops = true;
            self.tops.clear();
            self.before_page(first.unwrap_or(index));
        } else if matches!(self.page(index), Some(Page::End(..))) {
            let is_end = |p: &Page| matches!(p, Page::End(..));
            let first = self.all_pages().iter().position(is_end);
            self.silent.ends = true;
            self.ends.iter_mut().for_each(Vec::clear);
            // Without them the pages after them come where they were.
            self.before_page(first.unwrap_or(index));
        } else if matches!(
            self.page(index),
            Some(Page::First(_) | Page::Does(_) | Page::Type(..))
        ) {
            // The last ones: the other second jobs stand.
            self.silent.jobs = SilentJobs::ByDepth;
            self.deep.iter_mut().for_each(Vec::clear);
            self.before_page(self.pages());
        } else {
            self.silent.jobs = SilentJobs::All;
            self.seconds.iter_mut().for_each(Vec::clear);
            self.before_page(self.pages());
        }
    }

    /// Whether the dead zones at the top are asked for: only where the person tries that now or opened it, or where one was set from here.
    fn reads_tops(&self) -> bool {
        let [_, ours] = &self.ours;
        let known = self.board.is_some_and(|(_, id)| {
            self.is_open(Trial::Top, id) || (!ours.is_empty() && can_try_top(id, self.firmware))
        });
        known && !self.silent.tops
    }

    /// Whether one is changed or can go back in this conversation.
    fn needs_tops(&self) -> bool {
        let [_, ours] = &self.ours;
        match &self.job {
            Job::Read => self.trying == Some(Trial::Top),
            Job::Change { .. } | Job::Second { .. } => false,
            Job::Depths { to, old } => match to {
                Depth::Top { .. } => true,
                Depth::Old => old.iter().any(|d| ours.contains(&d.position)),
                Depth::New(_)
                | Depth::Rapid(_)
                | Depth::Distances(_)
                | Depth::Bottom(_)
                | Depth::LetGo(_) => false,
            },
            Job::Restore { .. } => !ours.is_empty(),
        }
    }

    /// Whether what counts at the bottom is changed or can go back in this conversation, so that it has to be read.
    fn needs_ends(&self) -> bool {
        match &self.job {
            Job::Read => self.trying == Some(Trial::LetGo),
            Job::Change { .. } | Job::Second { .. } => false,
            Job::Depths { to, old } => match to {
                Depth::Bottom(_) | Depth::LetGo(_) => true,
                Depth::Old => old.iter().any(|d| d.ends.is_some()),
                Depth::New(_) | Depth::Rapid(_) | Depth::Distances(_) | Depth::Top { .. } => false,
            },
            Job::Restore { backup } => backup.depths().iter().any(|d| d.ends.is_some()),
        }
    }

    /// The report of the write at `index`; `None` for one that is not sent to this keyboard.
    fn question_of(&self, index: usize) -> Option<Vec<u8>> {
        let profile = self.profile.unwrap_or(0);
        let report = match self.allowed(index)? {
            Write::Key(key) if self.is_old() => {
                set_key_old(profile, key.position, value(key.block)?)
            }
            Write::Key(key) => {
                set_key(profile, key.position, self.stores(index), value(key.block)?)
            }
            Write::Depth(depth) => {
                magnetic::set_depth(depth.position, self.stores(index), depth.count)?
            }
            Write::Rapid(position, on) => magnetic::set_rapid(position, self.stores(index), on),
            Write::Step(table, position, step) => {
                magnetic::set_step(table, position, self.stores(index), step.count)?
            }
            Write::Bottom(position, zone) => {
                magnetic::set_bottom(position, self.stores(index), zone.count)?
            }
            Write::LetGo(position, count) => {
                return magnetic::set_let_go(position, self.stores(index), count.count)
                    .filter(|report| is_let_go(report));
            }
            Write::Top(position, zone) => {
                return magnetic::set_top(position, self.stores(index), zone.count)
                    .filter(|report| is_top(report));
            }
            Write::Mode(position, mode) => {
                magnetic::set_byte(magnetic::MODE.0, position, self.stores(index), mode)
            }
            Write::Partner(position, other) => {
                magnetic::set_byte(magnetic::PARTNER.0, position, self.stores(index), other)
            }
            Write::Hold(position, time) => {
                magnetic::set_byte(magnetic::HOLD.0, position, self.stores(index), time)
            }
            Write::Tap(position, value) => {
                jobs::set_tap(profile, position, self.stores(index), value)
            }
            Write::First(position, count) => {
                magnetic::set_first(position, self.stores(index), count)?
            }
            Write::Does(position, does) => magnetic::set_does(position, self.stores(index), does)?,
            Write::Type(layer, position, value) => {
                jobs::set_layer(layer, (profile, position), self.stores(index), value)
            }
        };
        // What the guard refuses is refused before the first write, not between two.
        is_ours(&report).then_some(report)
    }

    /// The report of this step.
    fn question(&self) -> Option<Vec<u8>> {
        let profile = self.profile.unwrap_or(0);
        let table = |table: u8, page: u8| packet_with(magnetic::TABLE, [table, 1, page, 0]);
        Some(match self.step {
            Step::Info | Step::Between(_) => packet(INFO, 0),
            Step::Profile(_) if self.is_old() => packet(PROFILE_OLD, 0),
            Step::Profile(_) => packet(PROFILE, MARK),
            Step::Page(index) => match self.page(index)? {
                Page::Keys(page) if self.is_old() => packet_with(KEYS_OLD, [profile, page, 0, 0]),
                Page::Keys(page) => packet_with(KEYS, [profile, PAGE, page, LAYER]),
                Page::Depth(page) => table(magnetic::DEPTH.0, page),
                Page::Mode(page) => table(magnetic::MODE.0, page),
                Page::Step(of, page) => table(magnetic::STEPS.get(of)?.0, page),
                Page::End(of, page) => table(magnetic::ENDS.get(of)?.0, page),
                Page::Top(page) => table(magnetic::TOP.0, page),
                Page::Partner(page) => table(magnetic::PARTNER.0, page),
                Page::Hold(page) => table(magnetic::HOLD.0, page),
                Page::Tap(page) => packet_with(KEYS, [profile, PAGE, page, jobs::TAP_LAYER]),
                Page::First(page) => table(magnetic::FIRST.0, page),
                Page::Does(page) => table(magnetic::DOES.0, page),
                Page::Type(layer, page) => packet_with(KEYS, [profile, PAGE, page, layer]),
            },
            Step::Write(index) => self.question_of(index)?,
            Step::Done => return None,
        })
    }

    /// The write at `index`, when this keyboard takes it.
    fn allowed(&self, index: usize) -> Option<Write> {
        let (_, id) = self.board?;
        let write = *self.writes.get(index)?;
        self.takes(id, write).then_some(write)
    }

    fn takes(&self, id: u32, write: Write) -> bool {
        let second = matches!(
            write,
            Write::Mode(..) | Write::Partner(..) | Write::Hold(..) | Write::Tap(..)
        );
        let deep = matches!(write, Write::First(..) | Write::Does(..) | Write::Type(..));
        may_send(id, self.firmware, write)
            && (!second || self.has_jobs())
            && (!deep || self.has_jobs() && self.has_deep())
    }

    /// Whether the write at `index` is the last of its kind, the one that says to store.
    fn stores(&self, index: usize) -> bool {
        let kind = |at: usize| self.writes.get(at).map(std::mem::discriminant);
        self.is_old() || kind(index) != kind(index.saturating_add(1))
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.tries = 0;
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.outcome = Some(outcome);
        self.go_to(Step::Done);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn fail(&mut self, error: ReadError) {
        self.end(self.broken_off(error));
    }

    fn is_old(&self) -> bool {
        self.board.is_some_and(|(b, _)| b.old)
    }

    /// Before the page at `index`, or after the last.
    fn before_page(&mut self, index: usize) {
        self.heard = None;
        self.go_to(if self.is_old() {
            Step::Between(index)
        } else {
            Step::Profile(index)
        });
    }

    /// The round of pages, from the first.
    fn read_pages(&mut self) {
        self.blocks.clear();
        self.modes.clear();
        self.depths.clear();
        self.steps.iter_mut().for_each(Vec::clear);
        self.seconds.iter_mut().for_each(Vec::clear);
        self.deep.iter_mut().for_each(Vec::clear);
        self.ends.iter_mut().for_each(Vec::clear);
        self.tops.clear();
        self.before_page(0);
    }

    fn take_info(&mut self, report: &[u8]) {
        if let Some(&[.., low, high]) = report.first_chunk::<9>() {
            self.firmware = u16::from_le_bytes([low, high]);
        }
        self.board = model_id(report).and_then(|id| Some((board(id)?, id)));
        // A model whose places, or a firmware whose units, are not known is asked nothing more.
        let Some((_, id)) = self.board.filter(|(b, _)| b.has_known_units(self.firmware)) else {
            return self.fail(ReadError::ModelNotRecognised);
        };
        if self.job == Job::Read || self.wanted == Some(id) {
            self.read_pages();
        } else {
            self.end(KeyOutcome::Refused(NotChanged::OtherDevice));
        }
    }

    fn take_profile(&mut self, next: usize, profile: u8) {
        if profile >= PROFILES {
            self.fail(ReadError::InvalidValue {
                what: "profile",
                raw: profile.into(),
            });
        } else if self.profile.is_some_and(|p| p != profile) {
            // Changed on the keyboard meanwhile: the pages are of two profiles.
            if self.job == Job::Read || self.wrote {
                self.fail(ReadError::NotReadYet);
            } else {
                self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
            }
        } else {
            self.profile = Some(profile);
            if next < self.pages() {
                self.go_to(Step::Page(next));
            } else {
                self.finish(profile);
            }
        }
    }

    fn take_page(&mut self, index: usize, report: &[u8]) {
        let page = self.page(index);
        let [partners, holds, taps] = &mut self.seconds;
        let [firsts, does, third, fourth] = &mut self.deep;
        let [three, _] = deep::LAYERS;
        match page {
            Some(Page::First(_)) => firsts.extend(report),
            Some(Page::Does(_)) => does.extend(report),
            Some(Page::Type(layer, _)) if layer == three => third.extend(report),
            Some(Page::Type(..)) => fourth.extend(report),
            Some(Page::Partner(_)) => partners.extend(report),
            Some(Page::Hold(_)) => holds.extend(report),
            Some(Page::Tap(_)) => taps.extend(report),
            Some(Page::Keys(_)) => self.blocks.extend(report),
            Some(Page::Depth(_)) => self.depths.extend(report),
            Some(Page::Mode(_)) => self.modes.extend(report),
            Some(Page::Step(of, _)) => {
                if let Some(steps) = self.steps.get_mut(of) {
                    steps.extend(report);
                }
            }
            Some(Page::Top(_)) => self.tops.extend(report),
            Some(Page::End(of, _)) => {
                if let Some(ends) = self.ends.get_mut(of) {
                    ends.extend(report);
                }
            }
            None => {}
        }
        self.before_page(index.saturating_add(1));
    }

    /// An older board answered what lay between: now what is really asked.
    fn take_between(&mut self, next: usize, report: &[u8]) {
        if model_id(report) != self.board.map(|(_, id)| id) {
            self.fail(ReadError::ModelNotRecognised);
        } else if next == 0 || next == self.pages() {
            self.go_to(Step::Profile(next));
        } else {
            self.go_to(Step::Page(next));
        }
    }

    /// An older board named a profile. The first time it is asked again.
    fn take_profile_old(&mut self, next: usize, profile: u8) {
        match self.heard.replace(profile) {
            None => self.go_to(Step::Between(next)),
            Some(before) if before == profile => self.take_profile(next, profile),
            Some(_) => self.fail(ReadError::NotReadYet),
        }
    }

    /// The bytes of every key of the board.
    fn raw(&self, board: &Board) -> Result<Vec<RawKey>, ReadError> {
        let (blocks, _) = self.blocks.as_chunks::<4>();
        let key = |(position, _): Place| {
            let value = blocks.get(usize::from(position));
            Ok(RawKey {
                layer: LAYER,
                position,
                block: block(*value.ok_or(ReadError::NotReported)?),
            })
        };
        board.keys().map(key).collect()
    }

    /// Whether the key does one thing, however it is pressed.
    fn is_plain(&self, position: u8) -> bool {
        let mode = self.modes.get(usize::from(position));
        let magnetic = self.board.is_none_or(|(b, _)| b.magnetic);
        !magnetic || mode.is_some_and(|m| magnetic::is_plain(*m))
    }

    /// The writes that must wait until the others are seen to be there, so that no key ever has rapid trigger with a
    /// distance nobody knows: it is turned on after its distances. It is turned off before them, and the depth is last.
    fn put_off(&mut self, now: &KeyReading) {
        let all = std::mem::take(&mut self.writes);
        let sets = |p: u8| {
            let step = |w: &Write| matches!(w, Write::Step(_, of, _) if *of == p);
            all.iter().any(step)
        };
        let off = |p: u8| all.contains(&Write::Rapid(p, false));
        let (mut later, mut first): (Vec<Write>, Vec<Write>) =
            all.iter().copied().partition(|write| match write {
                Write::Rapid(p, true) => sets(*p),
                Write::Step(_, p, step) => off(*p) || !step.is_known() && has_rapid(now, *p),
                Write::Depth(depth) => off(depth.position),
                // Those of a second job are in an order of their own (`jobs::back`).
                Write::Key(_)
                | Write::Rapid(_, false)
                | Write::Bottom(..)
                | Write::LetGo(..)
                | Write::Top(..)
                | Write::Mode(..)
                | Write::Partner(..)
                | Write::Hold(..)
                | Write::First(..)
                | Write::Does(..)
                | Write::Type(..)
                | Write::Tap(..) => false,
            });
        // Those of one kind stay together: the last of them says to store.
        let order = |write: &Write| match write {
            Write::Key(_) => 0,
            Write::Rapid(..) => 1,
            Write::Step(..) => 2,
            Write::Depth(_) => 3,
            Write::Tap(..) => 4,
            Write::Partner(..) => 5,
            Write::Hold(..) => 6,
            Write::First(..) => 7,
            Write::Does(..) => 8,
            Write::Type(..) => 9,
            Write::Mode(..) => 10,
            Write::Bottom(..) => 11,
            Write::LetGo(..) => 12,
            Write::Top(..) => 13,
        };
        first.sort_by_key(order);
        later.sort_by_key(order);
        (self.writes, self.later) = (first, later);
    }

    /// The first writes are there, or not: which of the others are safe now?
    fn take_later(&mut self, now: &KeyReading) {
        let known = |p: u8| {
            let mut depths = now.raw_depths.iter();
            let depth = depths.find(|d| d.position == p);
            depth.and_then(moves).is_some_and(RapidMoves::are_known)
        };
        if matches!(self.job, Job::Second { .. }) {
            let ready = self.job_is_ready(now);
            self.writes = std::mem::take(&mut self.later);
            self.writes.retain(|_| ready);
            return;
        }
        self.writes = std::mem::take(&mut self.later);
        self.writes.retain(|write| match write {
            Write::Rapid(p, true) => known(*p),
            Write::Step(_, p, _) => !has_rapid(now, *p),
            Write::Key(_)
            | Write::Depth(_)
            | Write::Rapid(_, false)
            | Write::Bottom(..)
            | Write::LetGo(..)
            | Write::Top(..)
            | Write::Mode(..)
            | Write::Partner(..)
            | Write::Hold(..)
            | Write::First(..)
            | Write::Does(..)
            | Write::Type(..)
            | Write::Tap(..) => true,
        });
    }

    /// What of a restore can be written only now, because second jobs go off first and on last. Nothing that went out before.
    fn next_of_restore(&mut self, now: &KeyReading) {
        let Job::Restore { backup } = &self.job else {
            return;
        };
        if self.has_jobs() {
            let (mut writes, _) = writes_back(backup, now);
            writes.retain(|w| !self.sent.contains(w));
            self.writes = writes;
            self.put_off(now);
        }
    }

    /// Everything is read: is something to be written, or was it?
    fn finish(&mut self, profile: u8) {
        let Some((board, id)) = self.board else {
            return self.fail(ReadError::ModelNotRecognised);
        };
        let raw = match self.raw(board) {
            Ok(raw) => raw,
            Err(error) => return self.fail(error),
        };
        let reading = match self.reading(board, id, profile, raw) {
            Ok(reading) => reading,
            Err(error) => return self.fail(error),
        };
        if !self.wrote {
            if let Err(why) = self.decide(board, id, &reading) {
                return self.end(KeyOutcome::Refused(why));
            }
            if (0..self.writes.len()).any(|i| self.question_of(i).is_none()) {
                return self.end(KeyOutcome::Refused(NotChanged::NotPossible));
            }
            if !matches!(self.job, Job::Second { .. }) {
                self.put_off(&reading);
            }
        } else if self.later.is_empty() {
            self.writes.clear();
            self.next_of_restore(&reading);
        } else {
            self.take_later(&reading);
        }
        if self.writes.is_empty() {
            self.compare(reading);
        } else {
            self.go_to(Step::Write(0));
        }
    }

    /// What is to be written to a keyboard that says `now`, and what it should say afterwards.
    fn decide(&mut self, board: &Board, id: u32, now: &KeyReading) -> Result<(), NotChanged> {
        self.asked.clone_from(&now.raw);
        self.asked_depths.clone_from(&now.raw_depths);
        match self.job.clone() {
            Job::Read => return Ok(()),
            Job::Change { new } => {
                put(&mut self.asked, new);
                let writes = differing(&self.asked, &now.raw);
                self.writes = writes.into_iter().map(Write::Key).collect();
                let before = now.raw.iter().find(|k| k.position == new.position);
                let lost = !before.is_some_and(|k| may_write(k.block));
                if !self.writes.is_empty() && (lost || !self.is_plain(new.position)) {
                    return Err(NotChanged::NoWayBack);
                }
            }
            Job::Depths { to, old } => {
                self.may_use(id, to, now)?;
                for old in &old {
                    self.decide_depth(board, id, to, old)?;
                }
                self.store_anyway(id, now);
            }
            Job::Second {
                position,
                to,
                backup,
            } => return self.decide_job((board, id), (position, to), &backup, now),
            Job::Restore { backup } => {
                let turns_on;
                (self.writes, turns_on) = writes_back(&backup, now);
                self.asked = backup.keys().to_vec();
                self.asked_depths = depths_back(now, &backup);
                if turns_on && self.writes.is_empty() {
                    return Err(NotChanged::Steps);
                }
                self.store_anyway(id, now);
                // The keys can all have been changed; each goes back to the place it was read from.
                return Ok(());
            }
        }
        if self.writes.is_empty() || board.agrees(&now.raw) {
            Ok(())
        } else {
            Err(NotChanged::OtherPlaces)
        }
    }

    /// Whether the number for letting go, or the dead zone at the top, can be changed on this keyboard: the person opened that, or tries it now. With rapid
    /// trigger a key does not use the number.
    fn may_use(&self, id: u32, to: Depth, now: &KeyReading) -> Result<(), NotChanged> {
        if let Depth::Top { .. } = to {
            let open = self.is_open(Trial::Top, id);
            return open.then_some(()).ok_or(NotChanged::Model);
        }
        let Depth::LetGo(_) = to else { return Ok(()) };
        let Job::Depths { old, .. } = &self.job else {
            return Ok(());
        };
        if !self.is_open(Trial::LetGo, id) {
            Err(NotChanged::Model)
        } else if old.iter().any(|d| has_rapid(now, d.position)) {
            Err(NotChanged::ReadOnly(NOT_WITH_RAPID))
        } else {
            Ok(())
        }
    }

    /// Whether the person opened what `trial` is about on this model and firmware, or tries it now.
    fn is_open(&self, trial: Trial, id: u32) -> bool {
        let ours = |o: &Opened| (o.trial, o.model, o.firmware) == (trial, id, self.firmware);
        let has = if trial == Trial::Top {
            can_try_top(id, self.firmware)
        } else {
            can_try_let_go(id, self.firmware)
        };
        has && (self.trying == Some(trial) || self.opened.iter().any(ours))
    }

    /// After a change that was cut off: some depth is written again as it is, so that everything the keyboard holds is stored and in effect.
    fn store_anyway(&mut self, id: u32, now: &KeyReading) {
        let stores = |w: &Write| !matches!(w, Write::Key(_) | Write::Tap(..) | Write::Type(..));
        let mut writes = self.writes.iter().chain(&self.later);
        if !self.stores_anyway || writes.any(stores) {
            return;
        }
        let mut depths = now.raw_depths.iter().copied().map(Write::Depth);
        self.writes
            .extend(depths.find(|w| may_send(id, self.firmware, *w)));
    }

    /// What of the key at `position` was set from here.
    fn ours(&self, position: u8) -> Ours {
        let [let_go, tops] = &self.ours;
        Ours {
            let_go: let_go.contains(&position),
            top: tops.contains(&position),
        }
    }

    /// The same for one key and its depth; `old` is what the backup has for it.
    fn decide_depth(
        &mut self,
        board: &Board,
        id: u32,
        to: Depth,
        old: &RawDepth,
    ) -> Result<(), NotChanged> {
        let position = old.position;
        let ours = self.ours(position);
        let mut depths = self.asked_depths.iter_mut();
        let depth = depths.find(|d| d.position == position);
        let depth = depth.ok_or(NotChanged::NoSuchKey)?;
        let before = *depth;
        let after = depth_after(to, ours, old, &before)?;
        *depth = after;
        if after != before {
            if !self.is_plain(position) || !after.mode.is_some_and(magnetic::is_plain) {
                return Err(NotChanged::ReadOnly(BY_PRESS));
            }
            if !magnetic::fits(before, board.limits(id)) {
                return Err(NotChanged::NoWayBack);
            }
        }
        keeps_working(old, &before, &after)?;
        if after.count != before.count {
            self.writes.push(Write::Depth(after));
        }
        if after.mode != before.mode {
            self.writes.push(Write::Rapid(position, on(&after)));
        }
        self.writes.extend(steps_to(&after, &before));
        self.writes.extend(bottom_to(&after, &before));
        self.writes.extend(let_go_to(&after, &before));
        self.writes.extend(top_to(&after, &before));
        Ok(())
    }

    fn compare(&mut self, reading: KeyReading) {
        let mut wrong = Vec::new();
        for depth in &self.asked_depths {
            if !reading.raw_depths.iter().any(|d| d.agrees(depth)) {
                add(&mut wrong, depth.position);
            }
        }
        for key in differing(&self.asked, &reading.raw) {
            add(&mut wrong, key.position);
        }
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    /// How every key reacts, to show and as it was read; nothing for a keyboard without magnetic keys.
    fn how_keys_react(&self, board: &Board) -> Result<(Vec<KeyDepth>, Vec<RawDepth>), ReadError> {
        let (mut depths, mut raw_depths) = (Vec::new(), Vec::new());
        for (place, _) in board.keys().filter(|_| !self.depths.is_empty()) {
            let mut raw = magnetic::raw_depth(
                place,
                self.firmware,
                &self.depths,
                &self.modes,
                &self.steps,
                &self.ends,
            )?;
            raw.job = self.raw_job(place);
            raw.deep = self.raw_deep(place);
            let at = usize::from(place).saturating_mul(if self.wide_tops { 2 } else { 1 });
            raw.top = self.tops.get(at).copied();
            let mut depth = magnetic::depth(&raw, self.firmware)?;
            if let (Some(depth), Some(job)) = (&mut depth, self.by_depth(&raw)) {
                depth.job = Some(KeyJob::ByDepth(job));
            }
            depths.extend(depth);
            raw_depths.push(raw);
        }
        Ok((depths, raw_depths))
    }

    fn reading(
        &self,
        board: &Board,
        id: u32,
        profile: u8,
        raw: Vec<RawKey>,
    ) -> Result<KeyReading, ReadError> {
        let agrees = board.agrees(&raw);
        let tried = Tried::of(id, self.firmware);
        let action = |k: &RawKey| match value(k.block) {
            Some(value) if self.is_plain(k.position) => decode(value),
            Some(_) => KeyAction::Other(OtherAction::ByPress),
            None => KeyAction::Other(OtherAction::Unknown),
        };
        let (depths, raw_depths) = self.how_keys_react(board)?;
        let offer = |(place, name): Place| KeyOffer {
            position: place.into(),
            name: name.to_owned(),
            read_only: if Some(place) == board.fn_key {
                Some(FN.to_owned())
            } else {
                (!agrees).then(|| MOVED.to_owned())
            },
        };
        Ok(KeyReading {
            layout: agrees.then_some(Layout::Keyboard(id)),
            map: KeyMap {
                profile,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: action(k),
                    })
                    .collect(),
            },
            not_tried: !tried.is_some_and(|t| t.keys),
            functions: if board.old { Vec::new() } else { functions() },
            media_not_tried: false,
            firmware: Some(self.firmware),
            layer_not_tried: false,
            layer_unsure: false,
            depths_not_tried: board.magnetic && tried.is_none_or(|t| t.depths.is_none()),
            rapid_not_tried: board.magnetic && !Tried::rapid(id, self.firmware),
            letter_jobs: Vec::new(),
            jobs: if self.seconds.iter().any(Vec::is_empty) {
                KeyJobs::default()
            } else {
                let kinds = self.kinds();
                KeyJobs {
                    by_depth: kinds.by_depth.filter(|_| self.has_deep()),
                    ..kinds
                }
            },
            offers: board.keys().map(offer).collect(),
            depths,
            limits: board.limits(id).filter(|_| agrees),
            kept: true,
            raw,
            fixed: None,
            rapid_needs_one: false,
            let_go: self.is_open(Trial::LetGo, id),
            top: self.is_open(Trial::Top, id) && !self.tops.is_empty(),
            farthest_move: None,
            one_move: false,
            more: besides(board),
            raw_depths,
            stored: Vec::new(),
            name: String::new(),
        })
    }

    /// Whether `report` can be the answer to this step's question: not the question itself, and for a page not the
    /// answer before, not the FF of older boards, and not a page where a whole block of keys does nothing.
    fn is_answer(&self, report: &[u8]) -> bool {
        let asked = self.question().unwrap_or_default();
        let new = report.len() == REPORT && report.first_chunk::<8>() != asked.first_chunk();
        match self.step {
            Step::Info | Step::Between(_) => new && report.first() == Some(&INFO),
            Step::Profile(_) if self.is_old() => {
                report.len() == REPORT && report.first() == Some(&PROFILE_OLD)
            }
            Step::Profile(_) => new && report.first() == Some(&PROFILE),
            Step::Page(index) => {
                let empty = matches!(self.page(index), Some(Page::Keys(0..=4)))
                    && report.iter().all(|b| *b == 0);
                // 255 is no other key: at first the whole table says so.
                let may_be_ff = matches!(self.page(index), Some(Page::Partner(_)));
                let said = may_be_ff || report.iter().any(|b| *b != 0xFF);
                new && report != self.last && !empty && said
            }
            Step::Write(_) | Step::Done => false,
        }
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        let question = self.question()?;
        // Only what `question_of` made of a write that `may_use` or the copy allows gets here.
        let frame = if is_let_go(&question) {
            Permit::new(Trial::LetGo, question).frame(Family::RongYuan)
        } else if is_top(&question) {
            Permit::new(Trial::Top, question).frame(Family::RongYuan)
        } else {
            Frame::new(Family::RongYuan, question)
        };
        let Ok(frame) = frame else {
            self.fail(ReadError::FeatureNotOnModel);
            return None;
        };
        if let Step::Write(index) = self.step {
            // A write is not answered, and is never sent twice.
            let next = index.saturating_add(1);
            let stores = self.stores(index);
            self.wrote |= stores;
            self.sent.extend(self.writes.get(index).copied());
            if next == self.writes.len() {
                self.read_pages();
            } else {
                self.go_to(Step::Write(next));
            }
            return Some(Exchange {
                frame: Some(frame),
                wait: if stores { STORE } else { WAIT },
                read: false,
            });
        }
        let wait = if self.tries == 0 { WAIT } else { BUSY };
        self.tries = self.tries.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: wait.max(self.model.wait),
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if !self.is_answer(report) {
            if self.tries >= TRIES {
                self.no_reply();
            }
            return;
        }
        match self.step {
            Step::Info => self.take_info(report),
            Step::Between(next) => self.take_between(next, report),
            Step::Profile(next) => {
                let profile = report.get(1).copied().unwrap_or(u8::MAX);
                if self.is_old() {
                    self.take_profile_old(next, profile);
                } else {
                    self.take_profile(next, profile);
                }
            }
            Step::Page(index) => self.take_page(index, report),
            Step::Write(_) | Step::Done => {}
        }
        self.last = report.to_vec();
    }

    fn open(&mut self, opened: &[Opened]) {
        self.opened = opened.to_vec();
    }

    fn is_in_a_round(&self) -> bool {
        let Step::Write(index) = self.step else {
            return false;
        };
        index.checked_sub(1).is_some_and(|sent| !self.stores(sent))
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

/// What a key of this board can do besides.
fn besides(board: &Board) -> MoreKeys {
    MoreKeys {
        mouse: !board.old,
        held: if board.old { 0 } else { HELD },
        layers: None,
        not_tried: true,
        profiles: None,
        half: [None; 2],
        keys_for: dc_core::input_keys::KeysFor::Windows,
        no_keys_in_copy: false,
        unfinished: dc_core::input_keys::KeySet::default(),
    }
}

#[cfg(test)]
mod tests;
