//! What the buttons of a Razer mouse and the keys of a Razer keyboard do, for those in `tables` and `keyboards`.
//!
//! `02/8C` asks for one button and `02/0C` sets it: profile, button, layer, then seven bytes: what it does, how
//! many bytes follow, and up to five of them. Profile 0 is what the mouse does now and is lost without power; 1 to 5
//! are stored. Writing the stored profile in use changes profile 0 too. `05/84` says which one is in use; a mouse
//! that stores only one does not know that question.
//!
//! Byte 2 of an answer is not the layer that was asked, so an answer cannot be told from one about the other layer.
//! All buttons of one layer are therefore asked before the other layer: a late answer is then always about another
//! button, and is not taken.
//!
//! Mice with one stored profile refuse `05/84`, and `05/81`, which lists the profiles. So a refusal means the first
//! profile where the maker's own list of models gives the mouse one. Another mouse that refuses is asked for the list;
//! when that has the first alone, it is the one in use. When it has not, nothing is written: a change of a profile that
//! is not in use would be kept, and do nothing. A mouse that nobody was seen to change is also asked only for buttons that the
//! maker's own list gives it, and one that it refuses is left out.
//!
//! A keyboard has the same with `02/8D` and `02/0D`. Before one of its keys is changed, most keys must type what is
//! printed on them where our table has them.
//!
//! Sources, facts only: `docs/research/input/remapping.md`.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    ComputerKey, KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, MouseFunction,
};

use super::settings::{Command, PROFILE, PROFILES, profiles};
use super::{AGAIN, CHECKSUM, CLASS, ID, LENGTH, QUESTIONS, READS, REPORT, STATUS, TRANSACTION};
use super::{VENDOR, checksum, report};
use crate::input::clicks::{ordered, takes_the_right_click};
use crate::input::guard::{Frame, Refused};
use crate::input::keys::printed;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, PLAYS_MACRO, RawKey,
    RestorePlan,
};
use crate::input::macros::{ButtonTo, MacroCopy};
use crate::input::{Exchange, Family, Model, Plug, find};

pub(super) use blocks::can_write_key;
pub(in crate::input) use blocks::decode;
use blocks::{FUNCTIONS, HOLD, PROFILE_FUNCTIONS, SYSTEM, can_write, decode_key, encode};
use keyboards::KEYBOARDS;
use macros::MacroUse;
use tables::{Button, Kind, MICE, Mouse, Profile, Second, Slots};

/// What one button does: what, how many bytes follow, and those bytes.
pub type Block = [u8; 7];

pub(super) const GET: u16 = 0x028C;
pub(super) const SET: u16 = 0x020C;
pub(super) const GET_KEY: u16 = 0x028D;
pub(super) const SET_KEY: u16 = 0x020D;

const MOVED: &str = "this keyboard does not have its keys where they are expected";

const UNSURE: &str = "the mouse does not say which of its stored profiles it uses";

/// The transaction id of nearly every mouse, and of a keyboard on its cable.
const OURS: u8 = 0x1F;
/// The same for a keyboard behind its receiver.
const RECEIVER: u8 = 0x9F;
/// Where the arguments of a report start.
const ARGS: usize = 8;
/// How many a question or answer about a button has.
const ARGS_LEN: u8 = 10;
/// The profile that is what the mouse does now.
const LIVE: u8 = 0;
/// The layer that is always there, and what buttons do while a layer button is held. The second one is changed only on
/// the mice of `docs/popular-mice.md`.
const NORMAL: u8 = 0;
const HELD: u8 = 1;
const BOTH: &[u8] = &[NORMAL, HELD];
const ONE: &[u8] = &[NORMAL];
/// The only stored profile of a mouse that has one.
const ONLY: u8 = 1;
const LEFT: Block = [1, 1, 1, 0, 0, 0, 0];
/// How often a button is asked for that the mouse refuses to tell. One refusal can be of the moment.
const REFUSALS: u8 = 2;
/// The buttons a finger can press for a click; the wheel's steps are not.
const PRESSED: std::ops::RangeInclusive<u8> = 1..=5;
/// How long the mouse gets to store a change before it is asked anything.
const STORE: Duration = Duration::from_millis(100);

/// The buttons of `model`, when they are known.
fn mouse(model: &Model) -> Option<&'static Mouse> {
    let known = |m: &&Mouse| m.products.contains(&model.product);
    known_ones().find(known).filter(|_| model.vendor == VENDOR)
}

fn known_ones() -> impl Iterator<Item = &'static Mouse> {
    MICE.iter().chain(KEYBOARDS)
}

/// The one whose backups are called `layout`.
fn of_layout(layout: Layout) -> Option<&'static Mouse> {
    known_ones().find(|m| m.layout == Some(layout))
}

/// How a place in a backup called `layout` is called outside.
pub(in crate::input) fn place(layout: Layout, key: &RawKey) -> KeyPosition {
    of_layout(layout).map_or_else(|| key.position.into(), |m| m.place(key))
}

/// The numbers of the keys of the model with this product id, in the order they are asked.
pub(super) fn numbers_of(product: u16) -> Vec<u8> {
    let known = known_ones().find(|m| m.products.contains(&product));
    known.map_or_else(Vec::new, |m| m.buttons.iter().map(|b| b.0).collect())
}

#[cfg(test)]
pub(super) fn name_of(product: u16, number: u8) -> Option<&'static str> {
    let known = known_ones().find(|m| m.products.contains(&product))?;
    known.buttons.iter().find(|b| b.0 == number).map(|b| b.1)
}

/// Whether these are the keys of the model with this product id, each once.
pub(in crate::input) fn has_every_key(product: u16, keys: &[RawKey]) -> bool {
    let have = keys.iter().map(|k| (k.layer, k.position));
    have.eq(numbers_of(product).into_iter().map(|n| (NORMAL, n)))
}

/// What the backups of a keyboard are called of which only is changed how its keys react.
pub(super) fn hall_layout(product: u16) -> Option<Layout> {
    let known = known_ones().find(|m| m.products.contains(&product))?;
    Some(Layout::Razer(*known.products.first()?))
}

/// What the backups of `model` are called; `None` when none of its buttons is changed.
#[must_use]
pub fn layout(model: &Model) -> Option<Layout> {
    mouse(model)?.layout
}

impl Mouse {
    /// What asks for a button or key, what sets it, and how many bytes of arguments both announce.
    fn commands(&self) -> (u16, u16, u8) {
        match self.kind {
            Kind::Mouse => (GET, SET, ARGS_LEN),
            Kind::Keyboard(length) => (GET_KEY, SET_KEY, length),
        }
    }

    /// The transaction id of its questions when it is plugged in as `model`.
    fn transaction(&self, model: &Model) -> u8 {
        match (self.kind, model.plug) {
            // None of them is listed on Bluetooth.
            (Kind::Keyboard(_), Plug::Receiver | Plug::Bluetooth) => RECEIVER,
            (Kind::Keyboard(_), Plug::Cable) => OURS,
            // The one that its battery is asked with, unless buttons were changed with another.
            (Kind::Mouse, _) => self.id.unwrap_or(model.variant),
        }
    }

    /// Whether one of its models is asked with this transaction id.
    fn answers(&self, id: u8) -> bool {
        let mut models = self.products.iter().filter_map(|p| find(VENDOR, *p));
        models.any(|m| self.transaction(m) == id)
    }

    /// The layers a backup has.
    fn kept(&self) -> &'static [u8] {
        match self.kind {
            Kind::Mouse => BOTH,
            Kind::Keyboard(_) if self.second.is_open() => BOTH,
            Kind::Keyboard(_) => ONE,
        }
    }

    /// Whether a copy of `keys` can be from before the second layer of this keyboard was read.
    fn may_be_older(&self, keys: &[RawKey]) -> bool {
        self.kind != Kind::Mouse && !keys.iter().any(|k| k.layer == HELD)
    }

    /// Whether the mouse may lack buttons of the table.
    fn may_lack(&self) -> bool {
        matches!(self.profile, Profile::Found(_))
    }

    /// Whether a person can still click, which only a mouse is for.
    fn can_click(&self, keys: &[RawKey]) -> bool {
        self.kind != Kind::Mouse || has_left(keys)
    }

    /// The bytes of a button after `change`, when it had `original` first.
    fn after(&self, original: Block, change: KeyChange) -> Result<Block, NotChanged> {
        match change {
            KeyChange::Original => Ok(original),
            KeyChange::Off
            | KeyChange::Mouse(_)
            | KeyChange::Key(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_) => self.encode(change).ok_or(NotChanged::NotPossible),
        }
    }

    /// The bytes for `change`; `None` when it has no such function, or for the original.
    fn encode(&self, change: KeyChange) -> Option<Block> {
        let has = match change {
            // Any number in its range, not only those that are shown.
            KeyChange::Mouse(_) | KeyChange::Function(MouseFunction::DpiHeld(_)) => {
                self.kind == Kind::Mouse
            }
            KeyChange::Function(function) => self.functions().contains(&function),
            KeyChange::Key(_) | KeyChange::Media(_) | KeyChange::Off | KeyChange::Original => true,
        };
        encode(change).filter(|_| has)
    }

    /// What a button of it can do to the mouse itself.
    fn functions(&self) -> Vec<MouseFunction> {
        let several = !matches!(self.profile, Profile::Only | Profile::Found(Slots::One));
        let profiles = PROFILE_FUNCTIONS.into_iter().filter(|_| several);
        let computer = ComputerKey::OF_MEDIA.map(MouseFunction::Computer);
        match self.kind {
            Kind::Keyboard(_) => {
                let system = SYSTEM.map(|(key, _)| MouseFunction::Computer(key));
                profiles.chain(computer).chain(system).collect()
            }
            Kind::Mouse => {
                let holds = (self.second.is_open()).then_some(MouseFunction::LayerHeld);
                let own = FUNCTIONS.into_iter().chain(profiles).chain(holds);
                own.chain(computer).collect()
            }
        }
    }

    /// Whether what its buttons do in this layer is changed.
    fn changes(&self, layer: u8) -> bool {
        layer == NORMAL || (layer == HELD && self.second.is_open())
    }

    /// How a place is called outside: the second layer has places of its own where it is changed.
    fn place(&self, key: &RawKey) -> KeyPosition {
        if self.changes(key.layer) {
            KeyPosition::in_layer(key.layer, key.position)
        } else {
            key.position.into()
        }
    }

    fn decode(&self, block: Block) -> KeyAction {
        match self.kind {
            Kind::Mouse => decode(block),
            Kind::Keyboard(_) => decode_key(block),
        }
    }

    fn can_write(&self, block: Block) -> bool {
        match self.kind {
            Kind::Mouse => can_write(block),
            Kind::Keyboard(_) => can_write_key(block),
        }
    }

    /// Whether more than half of the keys of a keyboard still type what is printed on them.
    fn agrees(&self, keys: &[RawKey]) -> bool {
        if self.kind == Kind::Mouse {
            return true;
        }
        let known = self
            .buttons
            .iter()
            .filter_map(|b| Some((b.0, printed::usage(b.1)?)));
        let (same, other): (Vec<_>, Vec<_>) = known.partition(|(position, usage)| {
            let printed = decode_key([2, 2, 0, *usage, 0, 0, 0]);
            let key = keys.iter().find(|k| k.position == *position);
            key.is_some_and(|k| decode_key(k.block) == printed)
        });
        same.len() > other.len()
    }

    fn has(&self, position: u8) -> bool {
        self.buttons.iter().any(|b| b.0 == position)
    }

    fn can_change(&self, position: u8) -> bool {
        let free = |b: &Button| b.0 == position && b.2.is_none();
        self.layout.is_some() && self.buttons.iter().any(free)
    }

    /// Every button in these layers, in the order they are asked.
    fn places(&self, layers: &'static [u8]) -> impl Iterator<Item = (u8, u8)> + use<> {
        let buttons = self.buttons;
        let layer = move |l: &'static u8| buttons.iter().map(move |b| (*l, b.0));
        layers.iter().flat_map(layer)
    }
}

fn stored(profile: u8) -> bool {
    (1..=5).contains(&profile)
}

/// The command with these arguments, all of which it announces.
fn command(id: u16, arguments: Vec<u8>) -> Command {
    let length = u8::try_from(arguments.len()).unwrap_or(u8::MAX);
    Command::new(id, length, arguments)
}

/// The command of `bytes`, when it is exactly a question or a change of this module, for a place of a model that is
/// asked with this transaction id. Which mouse it goes to is not in it: that a button is one of the mouse in hand is
/// checked where the dialog is made.
pub(super) fn command_of(bytes: &[u8]) -> Option<u16> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let transaction = *bytes.get(TRANSACTION)?;
    let built = |arguments: &[u8]| bytes == report(transaction, &command(id, arguments.to_vec()));
    let mut mice = MICE.iter().filter(|m| m.answers(transaction));
    let args = bytes.get(ARGS..)?.first_chunk::<10>()?;
    let &[profile, position, layer, ref block @ ..] = args;
    let fits = match id {
        // The form of the V3 Pro; the other mice are asked as for the settings.
        PROFILE => transaction == OURS && built(&[0, 0]),
        GET => {
            (stored(profile) || profile == LIVE)
                && BOTH.contains(&layer)
                && mice.any(|m| m.has(position))
                && *block == [0; 7]
                && built(args)
        }
        SET => {
            stored(profile)
                && mice.any(|m| m.changes(layer) && m.can_change(position))
                && can_write(*block)
                && built(args)
        }
        GET_KEY | SET_KEY => {
            let length = *bytes.get(LENGTH)?;
            let command = Command::new(id, length, args.to_vec());
            let built = bytes == report(transaction, &command);
            let one = |k: &&Mouse| k.kind == Kind::Keyboard(length) && k.answers(transaction);
            let mut ones = KEYBOARDS.iter().filter(one);
            let allowed = if id == GET_KEY {
                ones.any(|k| k.kept().contains(&layer) && k.has(position)) && *block == [0; 7]
            } else {
                ones.any(|k| k.changes(layer) && k.can_change(position)) && can_write_key(*block)
            };
            // What a key does now is asked of those whose keys are only shown, and never set.
            let now = id == GET_KEY && profile == LIVE;
            (stored(profile) || now) && allowed && built
        }
        _ => false,
    };
    fits.then_some(id)
}

/// Whether some button does the left click.
fn has_left(keys: &[RawKey]) -> bool {
    let left = |k: &RawKey| k.layer == NORMAL && PRESSED.contains(&k.position) && k.block == LEFT;
    keys.iter().any(left)
}

/// Whether these are all the buttons of one stored profile, with a left click.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    let have = keys.iter().map(|k| (k.layer, k.position));
    let Some(mouse) = of_layout(layout) else {
        return false;
    };
    let kept = if mouse.may_be_older(keys) {
        ONE
    } else {
        mouse.kept()
    };
    let mut all = mouse.places(kept);
    let fits = match mouse.profile {
        Profile::Asked(_) => stored(profile) && have.eq(all),
        // In the same order, and without those it does not have.
        Profile::Found(_) => stored(profile) && have.into_iter().all(|k| all.any(|p| p == k)),
        Profile::Only => profile == ONLY && have.eq(all),
        Profile::Now => false,
    };
    fits && mouse.can_click(keys)
}

/// What `now` has of the second layer, when the copy `keys` is from before it was read. Without another copy that says something
/// else, nothing of ours changed it.
pub(in crate::input) fn second_layer(
    layout: Layout,
    keys: &[RawKey],
    now: &[RawKey],
    others: &[&[RawKey]],
) -> Vec<RawKey> {
    if !of_layout(layout).is_some_and(|m| m.may_be_older(keys)) {
        return Vec::new();
    }
    let above = |keys: &[RawKey]| -> Vec<RawKey> {
        let keys = keys.iter().filter(|k| k.layer == HELD);
        keys.copied().collect()
    };
    let new = above(now);
    let told = others.iter().map(|o| above(o));
    let same = told.filter(|o| !o.is_empty()).all(|o| o == new);
    if same { new } else { Vec::new() }
}

/// Sets one place in `keys`, which has every place.
pub(in crate::input) fn put(keys: &mut [RawKey], new: RawKey) {
    let same = |k: &&mut RawKey| (k.layer, k.position) == (new.layer, new.position);
    if let Some(key) = keys.iter_mut().find(same) {
        *key = new;
    }
}

pub(in crate::input) fn same_place(one: &RawKey, other: &RawKey) -> bool {
    (one.layer, one.position) == (other.layer, other.position)
}

/// The places where the two differ, as `asked` has them. A place that `held` does not have differs.
pub(in crate::input) fn differing(asked: &[RawKey], held: &[RawKey]) -> Vec<RawKey> {
    // Both are nearly always in the same order.
    let of = |(index, key): (usize, &RawKey)| {
        let there = held.get(index).filter(|h| same_place(h, key));
        there.or_else(|| held.iter().find(|h| same_place(h, key)))
    };
    let changed = |pair: &(usize, &RawKey)| of(*pair) != Some(pair.1);
    let pairs = asked.iter().enumerate().filter(changed);
    pairs.map(|(_, key)| *key).collect()
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(layout: Layout, backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mouse = of_layout(layout);
    let mut wanted = differing(backup, current);
    // A button that gets the left click goes first, so that the others can lose it.
    wanted.sort_by_key(|k| k.block != LEFT || !PRESSED.contains(&k.position));
    let click = |k: &RawKey| {
        let pressed = k.layer == NORMAL && PRESSED.contains(&k.position);
        if pressed {
            decode(k.block)
        } else {
            KeyAction::Off
        }
    };
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    let mut keys = current.to_vec();
    for key in wanted {
        let mut after = keys.clone();
        put(&mut after, key);
        let allowed = mouse.is_some_and(|m| {
            m.changes(key.layer)
                && current.iter().any(|c| same_place(c, &key))
                && m.can_change(key.position)
                && m.can_write(key.block)
                && m.can_click(&after)
        });
        if allowed {
            plan.writes.push(key);
            keys = after;
        } else {
            add(
                &mut plan.left_out,
                mouse.map_or(key.position.into(), |m| m.place(&key)),
            );
        }
    }
    // Halfway through there is still a click of each kind.
    if mouse.is_some_and(|m| m.kind == Kind::Mouse) {
        plan.writes = ordered(current, plan.writes, click);
    }
    plan
}

pub(in crate::input) fn add(positions: &mut Vec<KeyPosition>, position: impl Into<KeyPosition>) {
    let position = position.into();
    if !positions.contains(&position) {
        positions.push(position);
    }
}

/// What was found out about the device in hand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Found {
    /// It has the first profile alone, and does not know the question for the one in use.
    only: bool,
    /// It does not say which profile it uses: what it does now was read, and is not changed.
    unsure: bool,
    /// The places it does not have.
    missing: Vec<(u8, u8)>,
}

fn reading(mouse: &Mouse, found: &Found, profile: u8, raw: &[RawKey]) -> KeyReading {
    let shown = |k: &&RawKey| k.layer == NORMAL || (mouse.changes(k.layer) && !found.unsure);
    let agrees = mouse.agrees(raw);
    let kept = if !agrees {
        Some(MOVED)
    } else if found.unsure {
        Some(UNSURE)
    } else {
        None
    };
    let offer = |k: &RawKey| {
        let button = mouse.buttons.iter().find(|b| b.0 == k.position)?;
        let macros = mouse.kind == Kind::Mouse && macros::played(k.block).is_some();
        let plays = macros.then_some(PLAYS_MACRO);
        Some(KeyOffer {
            position: mouse.place(k),
            name: if k.layer == NORMAL {
                button.1.to_owned()
            } else {
                format!("Layer 2, {}", button.1)
            },
            read_only: button.2.or(kept).or(plays).map(str::to_owned),
        })
    };
    let layout = mouse.layout.filter(|_| kept.is_none());
    KeyReading {
        layout,
        map: KeyMap {
            profile,
            keys: raw
                .iter()
                .filter(shown)
                .map(|k| KeyBinding {
                    position: mouse.place(k),
                    action: mouse.decode(k.block),
                })
                .collect(),
        },
        not_tried: layout.is_some() && !mouse.tried,
        media_not_tried: false,
        firmware: None,
        layer_not_tried: layout.is_some() && mouse.tried && mouse.second == Second::NotTried,
        layer_unsure: mouse.second == Second::Unsure,
        functions: if layout.is_some() {
            mouse.functions()
        } else {
            Vec::new()
        },
        depths_not_tried: false,
        rapid_not_tried: false,
        letter_jobs: Vec::new(),
        jobs: dc_core::input_keys::KeyJobs::default(),
        offers: raw.iter().filter(shown).filter_map(offer).collect(),
        depths: Vec::new(),
        limits: None,
        kept: true,
        raw: raw.to_vec(),
        raw_depths: Vec::new(),
        fixed: None,
        rapid_needs_one: false,
        let_go: false,
        top: false,
        farthest_move: None,
        one_move: false,
        more: dc_core::input_keys::MoreKeys::default(),
        stored: Vec::new(),
        name: String::new(),
    }
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change {
        new: RawKey,
        /// What the same button did in the second layer, for one of the first layer of a mouse that has both.
        beside: Option<Block>,
    },
    Restore {
        backup: Vec<RawKey>,
    },
}

impl Job {
    /// Which layers are read. A change is of the normal one where the other is not changed, and a mouse can take a
    /// tenth of a second for each button. What a copy does not have does not go back.
    fn layers(&self, mouse: &Mouse) -> &'static [u8] {
        match self {
            Self::Restore { backup } if mouse.may_be_older(backup) => ONE,
            Self::Change { .. } if mouse.changes(HELD) => BOTH,
            Self::Read if mouse.layout.is_some() => mouse.kept(),
            Self::Restore { .. } => mouse.kept(),
            Self::Read | Self::Change { .. } => ONE,
        }
    }
}

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which profile is in use.
    Profile,
    /// Which profiles there are, when it does not say which is in use.
    Profiles,
    /// The whole map, before anything is changed: which of [`Buttons::places`].
    Before(usize),
    /// Whether the same profile is still in use.
    SameProfile,
    /// The length of the macro that a button is to get, right before the button is written.
    Length,
    /// Its part that begins here.
    Part(usize),
    /// Which of the writes.
    Write(usize),
    /// The whole map again.
    After(usize),
    /// What the mouse does now, for each of the writes.
    Live(usize),
    Done,
}

/// What an answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reply {
    Args([u8; 10]),
    /// Not answered yet, or an answer to something else.
    NotYet,
    Asleep,
    Refused,
}

/// Reads the buttons, and changes them when that is its job.
#[derive(Debug)]
pub struct Buttons {
    model: &'static Model,
    mouse: &'static Mouse,
    job: Job,
    /// The profile of the backup, then the one in use.
    profile: Option<u8>,
    step: Step,
    /// Whether the question went out and only its answer is missing.
    sent: bool,
    questions: u8,
    reads: u8,
    /// What was read in this round.
    raw: Vec<RawKey>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    /// Whether a write went out.
    wrote: bool,
    /// Places where the mouse does something else now than it stored.
    not_live: Vec<KeyPosition>,
    found: Found,
    /// The macros of ours that were just read back: a button may be changed to one of them, and from one.
    macros: Vec<MacroCopy>,
    /// The one of them that the button is to get. It is read back once more before the button is written.
    gives: Option<MacroCopy>,
    /// What is still to be read back right before the write: the macro that the button plays now, and the one it gets.
    checks: Vec<MacroCopy>,
    /// Nothing is written.
    only_looks: bool,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Option<Self> {
        let mouse = mouse(model)?;
        let (profile, step) = match mouse.profile {
            Profile::Asked(_) | Profile::Found(_) => {
                (backup.map(KeyBackup::profile), Step::Profile)
            }
            Profile::Only => (Some(ONLY), Step::Before(0)),
            Profile::Now => (Some(LIVE), Step::Before(0)),
        };
        Some(Self {
            model,
            mouse,
            job,
            profile,
            step,
            sent: false,
            questions: 0,
            reads: 0,
            raw: Vec::new(),
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
            not_live: Vec::new(),
            found: Found::default(),
            macros: Vec::new(),
            gives: None,
            checks: Vec::new(),
            only_looks: false,
            outcome: None,
        })
    }

    /// The buttons this dialog reads, in the order they are asked.
    fn places(&self) -> impl Iterator<Item = (u8, u8)> + use<> {
        let layers = if self.found.unsure {
            ONE
        } else {
            self.job.layers(self.mouse)
        };
        self.mouse.places(layers)
    }

    /// The first place from this one on that the mouse has.
    fn next_place(&self, from: usize) -> Option<usize> {
        let there = |(_, place): &(usize, (u8, u8))| !self.found.missing.contains(place);
        let mut places = self.places().enumerate().skip(from);
        places.find(there).map(|(index, _)| index)
    }

    /// The numbers of the keys it asks for.
    pub(super) fn numbers(&self) -> Vec<u8> {
        self.mouse.buttons.iter().map(|b| b.0).collect()
    }

    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        Self::new(model, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        Self::change_to(model, (backup, false), position, |mouse, original| {
            mouse.after(original, change)
        })
    }

    /// The same for a macro of `ours`, or for a button that plays one of them. Any other macro is one that could not be put
    /// back, as before.
    pub(in crate::input) fn with_macros(
        model: &'static Model,
        (backup, no_original): (&KeyBackup, bool),
        position: KeyPosition,
        to: ButtonTo<'_>,
        ours: &[&MacroCopy],
    ) -> Result<Self, NotChanged> {
        let mut talk = match to {
            ButtonTo::Key(change) => {
                Self::change_to(model, (backup, no_original), position, |mouse, original| {
                    mouse.after(original, change)
                })?
            }
            ButtonTo::Macro(new) => {
                Self::change_to(model, (backup, no_original), position, |mouse, _| {
                    let of_a_mouse = mouse.kind == Kind::Mouse;
                    let block = macros::block(new.copy()).filter(|_| of_a_mouse);
                    block.ok_or(NotChanged::NotPossible)
                })?
            }
        };
        talk.macros = ours.iter().map(|c| (*c).clone()).collect();
        if let ButtonTo::Macro(new) = to {
            talk.macros.push(new.copy().clone());
            talk.gives = Some(new.copy().clone());
        }
        Ok(talk)
    }

    /// With `true` it ends before its first write: the button can be changed then.
    pub(in crate::input) fn only_looks(mut self, only_looks: bool) -> Self {
        self.only_looks = only_looks;
        self
    }

    /// Changes a button to what `to` makes of the original.
    fn change_to(
        model: &'static Model,
        (backup, no_original): (&KeyBackup, bool),
        position: KeyPosition,
        to: impl FnOnce(&Mouse, Block) -> Result<Block, NotChanged>,
    ) -> Result<Self, NotChanged> {
        let mouse = mouse(model).ok_or(NotChanged::Model)?;
        let (layer, position) = position.of_layer();
        let button = mouse.buttons.iter().find(|b| b.0 == position);
        let button = button.filter(|_| mouse.changes(layer));
        let (position, _, read_only) = button.ok_or(NotChanged::NoSuchKey)?;
        if let Some(why) = read_only {
            return Err(NotChanged::ReadOnly(why));
        }
        let original = backup.block_in(layer, *position);
        // A button that the mouse in hand did not have is not in its backup.
        let original = original.ok_or(NotChanged::BadBackup)?;
        if !mouse.can_write(original) && !no_original {
            return Err(NotChanged::NoWayBack);
        }
        let block = to(mouse, original)?;
        let both = layer == NORMAL && mouse.changes(HELD);
        let beside = both
            .then(|| backup.block_in(HELD, *position))
            .flatten()
            .filter(|b| mouse.can_write(*b));
        if both && block == HOLD && beside.is_none() {
            return Err(NotChanged::NoWayBack);
        }
        let new = RawKey {
            layer,
            position: *position,
            block,
        };
        Self::new(model, Job::Change { new, beside }, Some(backup)).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Option<Self> {
        let keys = backup.keys().to_vec();
        Self::new(model, Job::Restore { backup: keys }, Some(backup))
    }

    /// The command of this step and its arguments.
    fn asking(&self) -> Option<(u16, Vec<u8>)> {
        let (get, set, _) = self.mouse.commands();
        let ask = |profile: u8, (layer, position): (u8, u8)| {
            (get, vec![profile, position, layer, 0, 0, 0, 0, 0, 0, 0])
        };
        let length = match self.mouse.profile {
            Profile::Asked(length) => length,
            Profile::Found(_) => 1,
            Profile::Only | Profile::Now => 0,
        };
        let profile = self.profile.unwrap_or(LIVE);
        match self.step {
            Step::Profile | Step::SameProfile => Some((PROFILE, vec![0; length.into()])),
            Step::Profiles => Some((PROFILES, vec![0; 6])),
            Step::Before(i) | Step::After(i) => self.places().nth(i).map(|p| ask(profile, p)),
            Step::Length | Step::Part(_) => self.about_macro().map(|k| (k.id, k.arguments)),
            Step::Write(i) => self.writes.get(i).map(|k| {
                let place = [profile, k.position, k.layer];
                (set, place.into_iter().chain(k.block).collect())
            }),
            Step::Live(i) => {
                let key = self.writes.get(i)?;
                Some(ask(LIVE, (key.layer, key.position)))
            }
            Step::Done => None,
        }
    }

    /// The question about the macro that is read back.
    fn about_macro(&self) -> Option<macros::Key> {
        let copy = self.checks.first()?;
        let (id, arguments) = match self.step {
            // Its number, and how long it is.
            Step::Length => (
                macros::SIZE,
                macros::part(copy, 0, false)?.get(..2)?.to_vec(),
            ),
            Step::Part(from) => (macros::READ, macros::part(copy, from, false)?),
            Step::Profile
            | Step::Profiles
            | Step::Before(_)
            | Step::SameProfile
            | Step::Write(_)
            | Step::After(_)
            | Step::Live(_)
            | Step::Done => return None,
        };
        Some(macros::Key {
            id,
            arguments,
            round: 0,
        })
    }

    /// Takes in what the mouse says of that macro: the button is written once all of it was the same.
    fn take_macro(&mut self, said: &[u8]) {
        let Some(copy) = self.checks.first() else {
            return;
        };
        let same = match self.step {
            Step::Length => {
                let size = said.get(2..).and_then(<[u8]>::first_chunk::<4>);
                size.is_some_and(|s| {
                    usize::try_from(u32::from_be_bytes(*s)) == Ok(copy.bytes().len())
                })
            }
            Step::Part(from) => {
                let part = copy
                    .bytes()
                    .get(from..)
                    .and_then(|b| b.chunks(macros::PART).next());
                part.is_some_and(|p| said.get(7..).is_some_and(|s| s.starts_with(p)))
            }
            Step::Profile
            | Step::Profiles
            | Step::Before(_)
            | Step::SameProfile
            | Step::Write(_)
            | Step::After(_)
            | Step::Live(_)
            | Step::Done => return,
        };
        if !same {
            return self.end(KeyOutcome::Refused(NotChanged::MacroGone));
        }
        let next = if let Step::Part(from) = self.step {
            macros::parts(copy).find(|p| *p > from)
        } else {
            Some(0)
        };
        if next.is_none() {
            self.checks.remove(0);
        }
        match next {
            Some(from) => self.go_to(Step::Part(from)),
            None if self.checks.is_empty() => self.write_or_compare(),
            None => self.go_to(Step::Length),
        }
    }

    fn hear_macro(&mut self, key: &macros::Key, report: &[u8]) {
        match macros::hear(self.mouse.transaction(self.model), key, report) {
            macros::Heard::Said(said) => self.take_macro(&said),
            macros::Heard::Refused if self.questions < REFUSALS => self.sent = false,
            // It gives no length for a macro that is not there. One that has a length and refuses its bytes is there.
            macros::Heard::Refused => {
                let why = if matches!(self.step, Step::Part(_)) {
                    NotChanged::MacroUnread
                } else {
                    NotChanged::MacroGone
                };
                self.end(KeyOutcome::Refused(why));
            }
            macros::Heard::Busy | macros::Heard::Asleep => self.ask_again(),
            macros::Heard::NotYet => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.ask_again();
                }
            }
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.sent = false;
        self.questions = 0;
        self.reads = 0;
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.outcome = Some(outcome);
        self.go_to(Step::Done);
    }

    /// The question of this step has no answer.
    fn give_up(&mut self, error: ReadError) {
        let refused = error == ReadError::NotReported;
        match self.step {
            // It may have arrived all the same. Nothing more is written; the map says what became of it.
            Step::Write(_) => self.read_again(),
            Step::Profile if refused && self.mouse.may_lack() => self.find_profile(),
            Step::Profiles if refused => self.is_unsure(),
            Step::Before(0) if refused && !self.mouse.tried => {
                self.end(KeyOutcome::NotRead(ReadError::ModelNotRecognised));
            }
            Step::Before(i) if refused && i > 0 && self.mouse.may_lack() => self.lacks(i),
            // It has no answer to what it does now apart from what it stored.
            Step::Live(i) if refused && self.mouse.may_lack() => self.live(i.saturating_add(1)),
            Step::Profile
            | Step::Profiles
            | Step::Before(_)
            | Step::SameProfile
            | Step::Length
            | Step::Part(_)
            | Step::After(_)
            | Step::Live(_)
            | Step::Done => self.end(self.broken_off(error)),
        }
    }

    /// It does not say which profile it uses. Are there others than the first?
    fn find_profile(&mut self) {
        if self.mouse.profile == Profile::Found(Slots::One) {
            self.uses_the_only_one();
        } else {
            self.go_to(Step::Profiles);
        }
    }

    fn uses_the_only_one(&mut self) {
        self.found.only = true;
        let mut answer = [0; 10];
        answer[0] = ONLY;
        self.go_to(Step::Profile);
        self.take_profile(answer);
    }

    /// It does not say which profile it uses. What it does now can still be shown.
    fn is_unsure(&mut self) {
        match self.job {
            Job::Read => {
                self.found.unsure = true;
                self.profile = Some(LIVE);
                self.go_to(Step::Before(0));
            }
            Job::Change { .. } | Job::Restore { .. } => {
                self.end(KeyOutcome::Refused(NotChanged::OtherProfile));
            }
        }
    }

    /// The mouse does not have this place.
    fn lacks(&mut self, index: usize) {
        self.found.missing.extend(self.places().nth(index));
        self.read_on(index);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn read_again(&mut self) {
        self.raw.clear();
        self.go_to(Step::After(self.next_place(0).unwrap_or(0)));
    }

    fn take(&mut self, args: [u8; 10]) {
        match self.step {
            Step::Profile | Step::SameProfile => self.take_profile(args),
            Step::Profiles => self.take_profiles(args),
            Step::Before(i) | Step::After(i) => self.take_key(i, args),
            Step::Write(i) => {
                let next = i.saturating_add(1);
                if next < self.writes.len() {
                    self.go_to(Step::Write(next));
                } else {
                    self.read_again();
                }
            }
            Step::Live(i) => {
                let [_, position, _, held @ ..] = args;
                if self.writes.get(i).is_some_and(|k| k.block != held) {
                    add(&mut self.not_live, position);
                }
                self.live(i.saturating_add(1));
            }
            // These are taken in by `take_macro`.
            Step::Length | Step::Part(_) | Step::Done => {}
        }
    }

    fn take_profile(&mut self, args: [u8; 10]) {
        let [profile, ..] = args;
        if !stored(profile) {
            self.end(KeyOutcome::NotRead(ReadError::InvalidValue {
                what: "profile",
                raw: profile.into(),
            }));
        } else if self.profile.is_some_and(|p| p != profile) {
            self.end(match self.job {
                // Its button was pressed while the map was read, which is then of neither.
                Job::Read => KeyOutcome::NotRead(ReadError::NotReadYet),
                Job::Change { .. } | Job::Restore { .. } => {
                    KeyOutcome::Refused(NotChanged::OtherProfile)
                }
            });
        } else if self.step == Step::Profile {
            self.profile = Some(profile);
            self.go_to(Step::Before(0));
        } else {
            self.decide(profile);
        }
    }

    /// Which profiles there are. When there is one, it is the one in use.
    fn take_profiles(&mut self, args: [u8; 10]) {
        if profiles(&args).is_ok_and(|all| all == [ONLY]) {
            self.uses_the_only_one();
        } else {
            self.is_unsure();
        }
    }

    fn take_key(&mut self, index: usize, args: [u8; 10]) {
        let [_, position, _, block @ ..] = args;
        let Some((layer, _)) = self.places().nth(index) else {
            return;
        };
        self.raw.push(RawKey {
            layer,
            position,
            block,
        });
        self.read_on(index);
    }

    /// Goes on after this place.
    fn read_on(&mut self, index: usize) {
        let next = self.next_place(index.saturating_add(1));
        let before = matches!(self.step, Step::Before(_));
        match (before, next) {
            (true, Some(next)) => self.go_to(Step::Before(next)),
            (true, None) if self.is_odd() => {
                self.end(KeyOutcome::NotRead(ReadError::ModelNotRecognised));
            }
            (true, None) if self.says_profile() => self.go_to(Step::SameProfile),
            (true, None) => self.decide(self.profile.unwrap_or(LIVE)),
            (false, Some(next)) => self.go_to(Step::After(next)),
            (false, None) => self.live(0),
        }
    }

    /// Whether it answered which profile it uses.
    fn says_profile(&self) -> bool {
        match self.mouse.profile {
            Profile::Asked(_) => true,
            Profile::Found(_) => !self.found.only && !self.found.unsure,
            Profile::Only | Profile::Now => false,
        }
    }

    /// Whether these are no buttons or keys: neither main button of a mouse clicks, no key of a keyboard types. A
    /// device that does not know the question can answer it with zeros, which would read as keys that do nothing.
    fn is_odd(&self) -> bool {
        let works = |k: &RawKey| match self.mouse.kind {
            Kind::Mouse => {
                let main = k.layer == NORMAL && (1..=2).contains(&k.position);
                main && matches!(decode(k.block), KeyAction::Mouse(_))
            }
            Kind::Keyboard(_) => matches!(decode_key(k.block), KeyAction::Key(_)),
        };
        !self.mouse.tried && !self.raw.iter().any(works)
    }

    /// The map is read: what is to be written?
    fn decide(&mut self, profile: u8) {
        match self.job.clone() {
            Job::Read => {
                return self.end(KeyOutcome::Read(self.reading(profile)));
            }
            Job::Change { new, beside } => {
                if self.found.missing.contains(&(new.layer, new.position)) {
                    return self.end(KeyOutcome::Refused(NotChanged::NoSuchKey));
                }
                self.asked.clone_from(&self.raw);
                put(&mut self.asked, new);
                self.put_beside(new, beside);
                self.writes = differing(&self.asked, &self.raw);
                let back = |new: &RawKey| {
                    let now = self.raw.iter().find(|k| same_place(k, new));
                    now.is_some_and(|k| self.mouse.can_write(k.block) || self.is_ours(k.block))
                };
                if !self.writes.iter().all(back) {
                    return self.end(KeyOutcome::Refused(NotChanged::NoWayBack));
                }
                let now = self.raw.iter().find(|k| same_place(k, &new));
                let plays = |c: &&MacroCopy| macros::block(c) == now.map(|k| k.block);
                let old = self.macros.iter().find(plays).cloned();
                self.checks = old.into_iter().chain(self.gives.clone()).collect();
                if !self.writes.is_empty() && !self.mouse.can_click(&self.asked) {
                    return self.end(KeyOutcome::Refused(NotChanged::LeftClick));
                }
                if !self.writes.is_empty() && !self.mouse.agrees(&self.raw) {
                    return self.end(KeyOutcome::Refused(NotChanged::OtherPlaces));
                }
            }
            Job::Restore { backup } => {
                let same = |(b, now): (&RawKey, &RawKey)| same_place(b, now);
                if backup.len() != self.raw.len() || !backup.iter().zip(&self.raw).all(same) {
                    return self.end(KeyOutcome::Refused(NotChanged::OtherPlaces));
                }
                if let Some(layout) = self.mouse.layout {
                    self.writes = plan(layout, &backup, &self.raw).writes;
                }
                self.asked = backup;
            }
        }
        let mut after = self.raw.clone();
        for key in &self.writes {
            put(&mut after, *key);
        }
        let clicked = |k: &RawKey| {
            let pressed = k.layer == NORMAL && PRESSED.contains(&k.position);
            if pressed {
                decode(k.block)
            } else {
                KeyAction::Off
            }
        };
        if self.mouse.kind == Kind::Mouse && takes_the_right_click(&self.raw, &after, clicked) {
            return self.end(KeyOutcome::Refused(NotChanged::RightClick));
        }
        if self.only_looks {
            self.end(KeyOutcome::Read(self.reading(profile)));
        } else if !self.checks.is_empty() && (!self.writes.is_empty() || self.gives.is_some()) {
            // Also when the button plays the one it is given already: "done" says that this one is there.
            self.go_to(Step::Length);
        } else {
            self.write_or_compare();
        }
    }

    fn write_or_compare(&mut self) {
        if self.writes.is_empty() {
            self.compare(self.profile.unwrap_or(LIVE));
        } else {
            self.go_to(Step::Write(0));
        }
    }

    /// The button that holds the second layer does so in both, or letting it go could be missed. When it does something
    /// else again, it has back what it did there before.
    fn put_beside(&mut self, new: RawKey, beside: Option<Block>) {
        let Some(before) = beside.filter(|_| new.layer == NORMAL) else {
            return;
        };
        let place = RawKey {
            layer: HELD,
            position: new.position,
            block: if new.block == HOLD { HOLD } else { before },
        };
        let now = self.raw.iter().find(|k| same_place(k, &place));
        if new.block == HOLD || now.is_some_and(|k| k.block == HOLD) {
            put(&mut self.asked, place);
        }
    }

    /// The next check of what the mouse does now, or the end. A mouse with one stored profile, and a keyboard, were
    /// not seen to answer for it apart.
    fn live(&mut self, from: usize) {
        // No source asked a mouse what it does now in the second layer.
        let mut normal = self.writes.iter().skip(from);
        let next = normal.position(|k| k.layer == NORMAL);
        let index = next.map_or(self.writes.len(), |n| from.saturating_add(n));
        let apart = match self.mouse.profile {
            Profile::Asked(_) | Profile::Found(_) => self.mouse.kind == Kind::Mouse,
            Profile::Only | Profile::Now => false,
        };
        if apart && index < self.writes.len() {
            self.go_to(Step::Live(index));
        } else {
            self.compare(self.profile.unwrap_or(LIVE));
        }
    }

    /// Whether these are the bytes of a button that plays a macro of ours.
    fn is_ours(&self, block: Block) -> bool {
        self.macros.iter().any(|m| macros::block(m) == Some(block))
    }

    /// The report of this step. A macro is put on a button only with the proof that it is ours.
    fn frame(&self, bytes: Vec<u8>) -> Result<Frame, Refused> {
        let key = match self.step {
            Step::Write(i) => self.writes.get(i),
            Step::Profile
            | Step::Profiles
            | Step::Before(_)
            | Step::SameProfile
            | Step::Length
            | Step::Part(_)
            | Step::After(_)
            | Step::Live(_)
            | Step::Done => None,
        };
        let Some(key) = key.filter(|k| self.is_ours(k.block)) else {
            return Frame::new(Family::Razer, bytes);
        };
        let profile = self.profile.unwrap_or(LIVE);
        let of = (self.mouse, self.model);
        let by = MacroUse::button(of, profile, *key, &self.macros).ok_or(Refused)?;
        Frame::razer_macro(bytes, &by)
    }

    fn reading(&self, profile: u8) -> KeyReading {
        reading(self.mouse, &self.found, profile, &self.raw)
    }

    fn compare(&mut self, profile: u8) {
        let reading = self.reading(profile);
        let mut wrong = Vec::new();
        for key in differing(&self.asked, &self.raw) {
            add(&mut wrong, self.mouse.place(&key));
        }
        for position in &self.not_live {
            add(&mut wrong, *position);
        }
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    fn reply(&self, answer: &[u8]) -> Reply {
        let Some((command, asked)) = self.asking() else {
            return Reply::NotYet;
        };
        let at = |i: usize| answer.get(i).copied();
        let [class, id] = command.to_be_bytes();
        let ours = answer.len() == REPORT
            && at(TRANSACTION) == Some(self.mouse.transaction(self.model))
            && (at(CLASS), at(ID)) == (Some(class), Some(id));
        let args = answer.get(ARGS..).and_then(<[u8]>::first_chunk::<10>);
        let (true, Some(args)) = (ours, args) else {
            return Reply::NotYet;
        };
        // An answer about a button names its profile and button; one about the profiles names nothing.
        let same = matches!(command, PROFILE | PROFILES)
            || (at(LENGTH) == Some(self.mouse.commands().2)
                && args.first_chunk::<2>() == asked.first_chunk());
        match at(STATUS) {
            Some(2) if same && at(CHECKSUM) == Some(checksum(answer)) => Reply::Args(*args),
            Some(4) => Reply::Asleep,
            Some(3 | 5) => Reply::Refused,
            _ => Reply::NotYet,
        }
    }

    /// Whether a refusal may be of the moment: a button that is left out for it would be missing in the backup.
    fn is_worth_asking_again(&self) -> bool {
        let button = matches!(self.step, Step::Before(_));
        button && self.mouse.may_lack() && self.questions < REFUSALS
    }

    /// Asks the same again, or gives up. A write is never sent twice.
    fn ask_again(&mut self) {
        self.sent = false;
        self.reads = 0;
        if matches!(self.step, Step::Write(_)) || self.questions >= QUESTIONS {
            self.give_up(ReadError::NoReply);
        }
    }
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        let (id, args) = self.asking()?;
        if self.sent {
            return Some(Exchange {
                frame: None,
                wait: AGAIN,
                read: true,
            });
        }
        let (_, set, length) = self.mouse.commands();
        let command = match self.mouse.kind {
            Kind::Keyboard(_) if !matches!(id, PROFILE | PROFILES) => {
                Command::new(id, length, args)
            }
            Kind::Mouse if let Some(key) = self.about_macro() => {
                Command::new(id, macros::length(&key), args)
            }
            Kind::Mouse | Kind::Keyboard(_) => command(id, args),
        };
        let bytes = report(self.mouse.transaction(self.model), &command);
        let Ok(frame) = self.frame(bytes) else {
            self.end(self.broken_off(ReadError::FeatureNotOnModel));
            return None;
        };
        let write = id == set;
        self.wrote |= write;
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: if write { STORE } else { self.model.wait },
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if let Some(key) = self.about_macro() {
            return self.hear_macro(&key, report);
        }
        match self.reply(report) {
            Reply::Args(args) => self.take(args),
            Reply::Asleep => self.ask_again(),
            Reply::Refused if self.is_worth_asking_again() => self.sent = false,
            Reply::Refused => self.give_up(ReadError::NotReported),
            Reply::NotYet => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.ask_again();
                }
            }
        }
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

mod blocks;
#[cfg(test)]
mod keyboard_tests;
mod keyboards;
pub(in crate::input) mod macros;
mod tables;
#[cfg(test)]
mod tests;
