//! What the buttons of ASUS ROG and TUF mice do.
//!
//! `12 05` answers with two bytes for each button, what it does and what kind of thing that is, in a fixed order: left, right, wheel
//! click, back, forward, DPI, wheel up, wheel down. `51 21` sets one of them, and says which by the code of what it did when it
//! was new. Then the buttons are read again, and only what the mouse then says is stored (`50 03`).
//!
//! The left and the right button are read and never written; the guard refuses them. The buttons that a mouse has beside these eight
//! (a joystick, a second row of side buttons) are not shown.
//!
//! Sources: `docs/input-id-audit.md`, "ASUS ROG and TUF". derived-upstream, facts only.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MouseButton,
    MouseFunction, OtherAction,
};

use super::super::clicks::{ordered, takes_the_right_click};
use super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use super::super::razer::buttons::{Block, add, differing, put};
use super::super::{Exchange, Model};
use super::battery::{first_question, paired};
use super::models::{OMNI_RECEIVER, behind_omni, gear_link, ghelper, openmouse, ratbag, squire};
use super::models::{Traits, ratbag_python, traits};
use super::talk::{Ask, Heard, Pending, resting, settled};
use super::{BUTTONS, PAIRS, PROFILE, SAVE, SET_BUTTON, carries_a_keyboard};
use crate::sources;
use crate::wire::Basis;

/// These mice have one layer of buttons.
const LAYER: u8 = 0;
/// How often the buttons are read after a change, until the mouse says the new ones, and the rest before each.
const ROUNDS: u8 = 4;
const REST: Duration = Duration::from_millis(300);

/// The kinds of what a button does.
const KEYBOARD: u8 = 0;
const MOUSE: u8 = 1;

/// The eight buttons in the order of the answer to `12 05`: the code each has when it is new, and its name.
const PLACES: [(u8, &str); 8] = [
    (0xF0, "Left button"),
    (0xF1, "Right button"),
    (0xF2, "Wheel click"),
    (0xE4, "Back button"),
    (0xE5, "Forward button"),
    (0xE6, "DPI button"),
    (0xE8, "Wheel up"),
    (0xE9, "Wheel down"),
];
/// The last place: wheel down. It is never turned off, so that a reply that was only partly filled, which ends in zeros, is not
/// taken for buttons that are off.
const LAST: u8 = COUNT - 1;
/// The places a hand can click: the two main ones, the wheel pressed and the two at the side. The DPI button is under some mice.
const CLICKS: std::ops::Range<u8> = 0..5;
/// The places that are written.
const WRITABLE: std::ops::Range<u8> = 2..8;
const COUNT: u8 = 8;
const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";

/// The codes of the buttons that are written; the guard takes no other source.
pub(super) fn writable_source(code: u8) -> bool {
    let places = PLACES.iter().skip(usize::from(WRITABLE.start));
    places.map(|p| p.0).any(|c| c == code)
}

/// Whether `code` of `kind` is something a button is ever set to: by one of the sources, or put back as it was read.
pub(super) fn may_do(code: u8, kind: u8) -> bool {
    match kind {
        KEYBOARD => code == 0 || matches!(code, 0x04..=0x73 | 0xF0..=0xF6),
        MOUSE => matches!(code, 0xE3..=0xE9 | 0xF0..=0xF2 | 0xFF),
        _ => false,
    }
}

/// The keys that both sources give the same number: G-Helper `ddece35f`, `KeyboardBindings`, and libratbag `f77322f9`,
/// `ASUS_KEY_MAPPING`. Letters, digits, the keys beside them up to minus, F1 to F12, Home, Page up, Delete, Page down, the arrows and
/// the digits 1 to 3 of the number pad.
fn is_key(usage: u8) -> bool {
    matches!(
        usage,
        0x04..=0x2D | 0x3A..=0x45 | 0x4A | 0x4B | 0x4C | 0x4E..=0x52 | 0x59..=0x61
    )
}

/// How a button of a model is turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Off {
    /// The sources disagree: not offered.
    Closed,
    /// A real mouse did it with no key at all (`RIGStats` `0cc3106d`, lines 1881-1895).
    NoKey,
    /// ASUS Gear Link sends `01 FF` (`OpenMouse` `ef29e64d`, `docs/asus-harpe-ace-mini.md`), as libratbag does.
    Disabled,
}

impl Off {
    fn block(self) -> Option<Block> {
        match self {
            Self::Closed => None,
            Self::NoKey => Some(bytes(0, KEYBOARD)),
            Self::Disabled => Some(bytes(0xFF, MOUSE)),
        }
    }
}

/// A mouse whose buttons are read and changed.
struct Offered {
    /// Its number by cable.
    product: u16,
    off: Off,
    /// Somebody changed a button on a real one.
    tried: bool,
    /// How many of the eight places are shown and changed, from the first: as many as the source lists for the model.
    places: u8,
    /// Two separate sources for this model, or an official one and another.
    sources: [&'static str; 2],
}

const fn offered(product: u16, sources: [&'static str; 2]) -> Offered {
    Offered {
        product,
        off: Off::Closed,
        tried: false,
        places: COUNT,
        sources,
    }
}

/// The mice whose buttons G-Helper lays out in these eight places, and for which libratbag (or ratbag-python, by the same
/// author) has the same eight places, or a reading of ASUS Gear Link or a recording of a real one shows them.
#[rustfmt::skip]
const OFFERED: &[Offered] = &[
    // A recording of a Keris II Origin answered `12 05` with these eight, in this order.
    offered(0x1C0C, [squire!("protocol.json#L235"), ghelper!("Models/KerisIIOrigin.cs#L6")]),
    Offered { off: Off::NoKey, tried: true,
        ..offered(0x1A92, [gear_link!("L1881"), ghelper!("Models/HarpeAceAimLab.cs#L6")]) },
    Offered { off: Off::Disabled, tried: true,
        ..offered(0x1B63, [openmouse!("docs/asus-harpe-ace-mini.md#L136"), ghelper!("Models/HarpeAceMini.cs#L7")]) },
    offered(0x1A70, [ratbag_python!("asus-rog-gladius3-wireless-aimpoint.device#L3"), ghelper!("Models/GladiusIIIAimpoint.cs#L6")]),
    // libratbag lists seven and does not say which the seventh is: the six that are certain.
    Offered { places: 6, ..offered(0x1A66, [ratbag!("data/devices/asus-rog-keris-wireless-aimpoint.device#L3"), ghelper!("Models/KerisWirelssAimpoint.cs#L6")]) },
    offered(0x1AD7, [ratbag!("data/devices/asus-rog-strix-impact3-wireless.device#L3"), ghelper!("Models/StrixImpactIIIWireless.cs#L7")]),
    offered(0x1A88, [ratbag!("data/devices/asus-rog-strix-impact3.device#L3"), ghelper!("Models/StrixImpactIII.cs#L6")]),
    offered(0x197B, [ratbag_python!("asus-rog-gladius3.device#L3"), ghelper!("Models/GladiusIIIWireless.cs#L96")]),
    offered(0x197D, [ratbag_python!("asus-rog-gladius3-wireless.device#L3"), ghelper!("Models/GladiusIIIWireless.cs#L6")]),
    offered(0x195E, [ratbag!("data/devices/asus-rog-keris-wireless.device#L3"), ghelper!("Models/KerisWireless.cs#L6")]),
    offered(0x195C, [ratbag!("data/devices/asus-rog-keris.device#L3"), ghelper!("Models/KerisWireless.cs#L165")]),
    offered(0x18DD, [ratbag_python!("asus-rog-gladius2-core.device#L3"), ghelper!("Models/GladiusII.cs#L478")]),
    offered(0x18CD, [ratbag!("data/devices/asus-rog-gladius2-origin-pink.device#L3"), ghelper!("Models/GladiusII.cs#L304")]),
    offered(0x18E1, [ratbag!("data/devices/asus-rog-strix-impact2.device#L3"), ghelper!("Models/StrixImpactII.cs#L6")]),
    offered(0x1956, [ratbag_python!("asus-rog-strix-impact2-electro-punk.device#L3"), ghelper!("Models/StrixImpactII.cs#L185")]),
    offered(0x1947, [ratbag!("data/devices/asus-rog-strix-impact2-wireless.device#L3"), ghelper!("Models/StrixImpactIIWireless.cs#L6")]),
    Offered { places: 6, ..offered(0x1A03, [ratbag!("data/devices/asus-tuf-gaming-m4-air.device#L3"), ghelper!("Models/TUFM4Air.cs#L6")]) },
];

impl Offered {
    fn basis(&self) -> Basis {
        sources::basis(self.product, "the buttons of the model", self.sources)
    }
}

fn row(product: u16) -> Option<&'static Offered> {
    let mut all = OFFERED.iter();
    all.find(|o| o.product == product && o.basis().lacks(product).is_none())
}

/// What is offered for the mouse of `traits`; `None` when its buttons are not read.
fn offered_for(traits: &Traits) -> Option<&'static Offered> {
    // Its profiles are how the copy is known to be the right one.
    (traits.profiles > 0).then(|| row(traits.product)).flatten()
}

const fn bytes(code: u8, kind: u8) -> Block {
    [code, kind, 0, 0, 0, 0, 0]
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [code, kind, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let known = match (kind, code) {
        (KEYBOARD, 0) | (MOUSE, 0xFF) => Some(KeyAction::Off),
        (KEYBOARD, usage) if is_key(usage) => KeyStroke::new(0, usage).map(KeyAction::Key),
        (MOUSE, 0xF0) => mouse(MouseButton::Left),
        (MOUSE, 0xF1) => mouse(MouseButton::Right),
        (MOUSE, 0xF2) => mouse(MouseButton::Middle),
        (MOUSE, 0xE4) => mouse(MouseButton::Back),
        (MOUSE, 0xE5) => mouse(MouseButton::Forward),
        (MOUSE, 0xE8) => mouse(MouseButton::WheelUp),
        (MOUSE, 0xE9) => mouse(MouseButton::WheelDown),
        (MOUSE, 0xE6) => Some(KeyAction::Function(MouseFunction::DpiNext)),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The bytes that make a button of this mouse do `change`.
fn encode(off: Off, place: u8, change: KeyChange) -> Option<Block> {
    match change {
        KeyChange::Off => off.block().filter(|_| place != LAST),
        KeyChange::Mouse(button) => {
            let code = match button {
                MouseButton::Left => 0xF0,
                MouseButton::Right => 0xF1,
                MouseButton::Middle => 0xF2,
                MouseButton::Back => 0xE4,
                MouseButton::Forward => 0xE5,
                MouseButton::WheelUp => 0xE8,
                MouseButton::WheelDown => 0xE9,
            };
            Some(bytes(code, MOUSE))
        }
        KeyChange::Function(MouseFunction::DpiNext) => Some(bytes(0xE6, MOUSE)),
        // A button types one key, without Ctrl or Shift.
        KeyChange::Key(key) if key.modifiers() == 0 && is_key(key.usage()) => {
            Some(bytes(key.usage(), KEYBOARD))
        }
        KeyChange::Function(_) | KeyChange::Key(_) | KeyChange::Media(_) | KeyChange::Original => {
            None
        }
    }
}

/// Whether the bytes of a button can be written back: rapid fire needs a second command, which is not sent.
fn can_go_back(block: Block) -> bool {
    may_do(block[0], block[1]) && block[2..] == [0; 5]
}

fn read_only(key: &RawKey) -> Option<&'static str> {
    if WRITABLE.contains(&key.position) {
        (!can_go_back(key.block)).then_some(NO_WAY_BACK)
    } else {
        Some(MAIN)
    }
}

/// What a button does where a hand can click it: the two main ones, the wheel pressed and the two at the side. A click anywhere else does not count as one.
fn usable(key: &RawKey) -> KeyAction {
    if CLICKS.contains(&key.position) {
        decode(key.block)
    } else {
        KeyAction::Off
    }
}

fn has_left(keys: &[RawKey]) -> bool {
    let left = KeyAction::Mouse(MouseButton::Left);
    keys.iter().any(|k| usable(k) == left)
}

/// Whether these are all the buttons of such a mouse, with a left click.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    let Layout::Asus(product) = layout else {
        return false;
    };
    let profiles = traits(product).map_or(0, |t| t.profiles);
    let places = keys.iter().map(|k| (k.layer, k.position));
    row(product).is_some()
        && profile < profiles
        && places.eq((0..COUNT).map(|p| (LAYER, p)))
        && keys
            .iter()
            .all(|k| k.block[2..] == [0; 5] && matches!(k.block[1], KEYBOARD | MOUSE))
        && has_left(keys)
}

/// What puts the buttons back.
pub(in crate::input) fn plan(layout: Layout, backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mut places = 0;
    if let Layout::Asus(product) = layout {
        places = row(product).map_or(0, |r| r.places);
    }
    let (mut writes, mut left_out) = (Vec::new(), Vec::new());
    for key in differing(backup, current) {
        let now = current.iter().find(|k| k.position == key.position);
        let changeable = key.position < places
            && read_only(&key).is_none()
            && now.is_some_and(|k| read_only(k).is_none());
        if changeable {
            writes.push(key);
        } else {
            add(&mut left_out, key.position);
        }
    }
    let writes = ordered(current, writes, usable);
    RestorePlan {
        writes,
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out,
    }
}

/// The answer to `12 05`: after what it repeats, two bytes for each button. `None` when it is not that of a mouse with these buttons.
fn buttons(answer: &[u8]) -> Option<Vec<RawKey>> {
    let mut pairs = answer.get(4..)?.as_chunks::<2>().0.iter();
    let keys: Option<Vec<RawKey>> = (0..COUNT)
        .map(|position| {
            let [code, kind] = *pairs.next()?;
            matches!(kind, KEYBOARD | MOUSE).then_some(RawKey {
                layer: LAYER,
                position,
                block: bytes(code, kind),
            })
        })
        .collect();
    keys.filter(|k| {
        k.last()
            .is_some_and(|last| last.block != bytes(0, KEYBOARD))
    })
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change(KeyPosition, KeyChange),
    Restore,
}

/// Where the dialog is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Receiver,
    Profile,
    Buttons,
    Write,
    /// Which profile is in use, asked once more before the change is stored.
    Check,
    Store,
    /// Reading once more after the change was stored.
    Stored,
}

/// Reads the buttons, and changes them when that is its job.
pub(in crate::input) struct Buttons {
    model: &'static Model,
    job: Job,
    /// The copy that the change or the way back is made with.
    backup: Option<(Layout, u8, Vec<RawKey>)>,
    offered: Option<&'static Offered>,
    traits: Option<&'static Traits>,
    profile: u8,
    at: At,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: VecDeque<RawKey>,
    /// How often the buttons were read since they were written; 0 before it.
    rounds: u8,
    rest: Option<Duration>,
    pending: Option<Pending>,
    outcome: Option<KeyOutcome>,
    /// Whether the mouse said that it stored the change.
    saved: bool,
    /// What each profile did not store ([`KeyDialog::hear_unstored`]).
    unstored: Vec<(u8, Layout, Vec<RawKey>)>,
    /// Every button that is to be written.
    planned: Vec<RawKey>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        let mut dialog = Self {
            model,
            job,
            backup: backup.map(|b| (b.layout(), b.profile(), b.keys().to_vec())),
            offered: None,
            traits: None,
            profile: 0,
            at: At::Receiver,
            asked: Vec::new(),
            writes: VecDeque::new(),
            rounds: 0,
            rest: None,
            pending: None,
            outcome: None,
            saved: false,
            unstored: Vec::new(),
            planned: Vec::new(),
        };
        if model.product == OMNI_RECEIVER {
            dialog.ask(first_question(model));
        } else {
            dialog.mouse(traits(model.product));
        }
        dialog
    }

    /// `None` for a mouse whose buttons are not read.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        let known = model.product == OMNI_RECEIVER
            || traits(model.product).is_some_and(|t| offered_for(t).is_some());
        known.then(|| Self::new(model, Job::Read, None))
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let Layout::Asus(product) = backup.layout() else {
            return Err(NotChanged::OtherDevice);
        };
        let row = row(product).ok_or(NotChanged::Model)?;
        let mut keys = backup.keys().iter();
        let original = keys.find(|k| KeyPosition::from(k.position) == position);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if original.position >= row.places {
            return Err(NotChanged::NoSuchKey);
        }
        if !WRITABLE.contains(&original.position) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        let off = row.off;
        match change {
            KeyChange::Original if read_only(original).is_none() => {}
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => {
                encode(off, original.position, change).ok_or(NotChanged::NotPossible)?;
            }
        }
        Ok(Self::new(
            model,
            Job::Change(position, change),
            Some(backup),
        ))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn ask(&mut self, ask: Ask) {
        self.pending = Some(Pending::new(self.model, ask, false));
    }

    /// The mouse is known, or not.
    fn mouse(&mut self, traits: Option<&'static Traits>) {
        self.traits = traits;
        self.offered = traits.and_then(offered_for);
        if self.offered.is_none() {
            return self.end(self.broken_off(ReadError::NotReported));
        }
        self.at = At::Profile;
        self.ask(Ask::question(PROFILE, 0));
    }

    fn look(&mut self) {
        self.at = At::Buttons;
        self.ask(Ask::question(BUTTONS, 0));
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.pending = None;
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.rounds > 0 {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn reading(&self, raw: Vec<RawKey>) -> Option<KeyReading> {
        let offered = self.offered?;
        let layout = Layout::Asus(offered.product);
        let whole = is_whole(layout, self.profile, &raw);
        let places = self.offered.map_or(0, |o| o.places);
        let shown = raw.iter().filter(|key| key.position < places);
        let offers = shown.filter_map(|key| {
            let name = PLACES.get(usize::from(key.position))?.1;
            let why = read_only(key).or((!whole).then_some(NO_WAY_BACK));
            Some(KeyOffer {
                position: key.position.into(),
                name: name.to_owned(),
                read_only: why.map(str::to_owned),
            })
        });
        let offers = offers.collect();
        Some(KeyReading {
            // Without a whole copy nothing is changed.
            layout: whole.then_some(layout),
            map: KeyMap {
                profile: self.profile,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: decode(k.block),
                    })
                    .collect(),
            },
            offers,
            depths: Vec::new(),
            limits: None,
            not_tried: !offered.tried,
            layer_not_tried: false,
            layer_unsure: false,
            media_not_tried: false,
            functions: vec![MouseFunction::DpiNext],
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
            kept: true,
            firmware: None,
            raw,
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
        })
    }

    fn take_profile(&mut self, answer: &[u8]) {
        let profiles = self.traits.map_or(0, |t| t.profiles);
        match answer.get(10) {
            Some(profile) if *profile < profiles => {
                self.profile = *profile;
                self.look();
            }
            other => {
                let raw = other.copied().unwrap_or(0).into();
                self.end(self.broken_off(ReadError::InvalidValue {
                    what: "profile",
                    raw,
                }));
            }
        }
    }

    fn take_buttons(&mut self, answer: &[u8]) {
        let reading = buttons(answer).and_then(|raw| self.reading(raw));
        let Some(reading) = reading else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        if self.job == Job::Read {
            return self.end(KeyOutcome::Read(reading));
        }
        if self.rounds == 0 {
            return match self.decide(&reading) {
                Err(why) => self.end(KeyOutcome::Refused(why)),
                Ok(()) if self.writes.is_empty() && self.holds(&reading.raw) => {
                    // The same question before it as after a change.
                    self.rounds = 1;
                    self.at = At::Check;
                    self.ask(Ask::question(PROFILE, 0));
                }
                Ok(()) if self.writes.is_empty() => self.compare(reading),
                Ok(()) => {
                    self.planned = self.writes.iter().copied().collect();
                    self.rounds = 1;
                    self.write_next();
                }
            };
        }
        let there = differing(&self.asked, &reading.raw).is_empty();
        if there && self.at == At::Buttons {
            // Only what the mouse confirms is stored, and only in the profile that was changed.
            self.at = At::Check;
            return self.ask(Ask::question(PROFILE, 0));
        }
        if there || self.rounds >= ROUNDS {
            return self.compare(reading);
        }
        self.rounds = self.rounds.saturating_add(1);
        self.rest = Some(REST);
        self.look();
    }

    /// Whether the profile in use still does a change of ours that it did not store.
    fn holds(&self, now: &[RawKey]) -> bool {
        let here = self.offered.map(|o| Layout::Asus(o.product));
        self.unstored.iter().any(|(profile, whose, keys)| {
            *profile == self.profile && Some(*whose) == here && keys.iter().any(|k| now.contains(k))
        })
    }

    /// The buttons are read: what is to be written?
    fn decide(&mut self, reading: &KeyReading) -> Result<(), NotChanged> {
        let (layout, profile, keys) = self.backup.clone().ok_or(NotChanged::BadBackup)?;
        match reading.layout {
            None => return Err(NotChanged::NoWayBack),
            Some(l) if l != layout => return Err(NotChanged::OtherDevice),
            Some(_) => {}
        }
        if reading.map.profile != profile {
            return Err(NotChanged::OtherProfile);
        }
        self.asked.clone_from(&reading.raw);
        match &self.job {
            Job::Read => {}
            Job::Change(position, change) => {
                let off = self.offered.ok_or(NotChanged::Model)?.off;
                let now = reading
                    .raw
                    .iter()
                    .find(|k| KeyPosition::from(k.position) == *position);
                let now = now.ok_or(NotChanged::NoSuchKey)?;
                if let Some(why) = read_only(now) {
                    return Err(NotChanged::ReadOnly(why));
                }
                let block = match change {
                    KeyChange::Original => keys
                        .iter()
                        .find(|k| k.position == now.position)
                        .map(|k| k.block),
                    KeyChange::Key(_)
                    | KeyChange::Mouse(_)
                    | KeyChange::Media(_)
                    | KeyChange::Function(_)
                    | KeyChange::Off => encode(off, now.position, *change),
                };
                let block = block.ok_or(NotChanged::NotPossible)?;
                if now.block != block {
                    self.writes.push_back(RawKey { block, ..*now });
                }
            }
            Job::Restore => self.writes = plan(layout, &keys, &reading.raw).writes.into(),
        }
        for key in &self.writes {
            put(&mut self.asked, *key);
            if !has_left(&self.asked) {
                return Err(NotChanged::LeftClick);
            }
        }
        if takes_the_right_click(&reading.raw, &self.asked, usable) {
            return Err(NotChanged::RightClick);
        }
        if self.job == Job::Restore {
            self.asked = keys;
        }
        Ok(())
    }

    fn write_next(&mut self) {
        let Some(key) = self.writes.pop_front() else {
            return self.look();
        };
        let Some(source) = PLACES.get(usize::from(key.position)) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let rest = vec![0, 0, source.0, MOUSE, key.block[0], key.block[1]];
        self.at = At::Write;
        self.ask(Ask::change(SET_BUTTON, rest));
    }

    /// The mouse repeated a change, or did not. Only what it says afterwards counts. Silence is no refusal where the helper program
    /// may be between: that gives no answer to a change.
    fn wrote(&mut self, heard: &Heard) {
        let silent = *heard == Heard::Silence;
        let repeated = matches!(heard, Heard::Value(_)) || silent && carries_a_keyboard(self.model);
        self.rest = Some(settled(!silent));
        if self.at == At::Store {
            // Here silence does not count, also where a change is never answered: what is stored cannot be read.
            self.saved = matches!(heard, Heard::Value(_));
        }
        match self.at {
            At::Write if repeated => self.write_next(),
            At::Write => {
                self.writes.clear();
                self.look();
            }
            At::Receiver | At::Profile | At::Buttons | At::Check | At::Store | At::Stored => {
                self.look();
                self.at = At::Stored;
            }
        }
    }

    fn compare(&mut self, reading: KeyReading) {
        let mut wrong = Vec::new();
        for key in differing(&self.asked, &reading.raw) {
            add(&mut wrong, key.position);
        }
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.rounds > 0 && !self.saved {
            KeyOutcome::NotStored(reading)
        } else if self.rounds > 0 {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    fn take(&mut self, what: u16, answer: &[u8]) {
        if what == PAIRS {
            let mouse = paired(answer).and_then(behind_omni).and_then(traits);
            return self.mouse(mouse);
        }
        if what == PROFILE && self.at == At::Check {
            if answer.get(10) != Some(&self.profile) {
                return self.end(self.broken_off(ReadError::NotReported));
            }
            self.at = At::Store;
            return self.ask(Ask::change(SAVE, Vec::new()));
        }
        if what == PROFILE {
            return self.take_profile(answer);
        }
        self.take_buttons(answer);
    }
}

impl KeyDialog for Buttons {
    fn hear_unstored(&mut self, held: Vec<(u8, Layout, Vec<RawKey>)>) {
        self.unstored = held;
    }

    fn writing(&self) -> Option<(u8, Layout, &[RawKey])> {
        let whose = Layout::Asus(self.offered?.product);
        (!self.planned.is_empty()).then_some((self.profile, whose, &self.planned))
    }

    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        let next = self.pending.as_mut()?.next();
        if next.is_none() {
            // The guard did not let it through.
            self.end(self.broken_off(ReadError::NotReported));
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let changes = matches!(self.at, At::Write | At::Store);
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            heard @ (Heard::Value(_) | Heard::Refused | Heard::Silence) if changes => {
                self.wrote(&heard);
            }
            Heard::Value(answer) => self.take(pending.ask.what.0, &answer),
            Heard::Refused => self.end(self.broken_off(ReadError::NotConnected)),
            Heard::Silence => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}

/// The mice with buttons and the sources of each, for the tests.
#[cfg(test)]
pub(super) fn offered_products() -> Vec<(u16, [&'static str; 2], bool)> {
    let all = OFFERED.iter();
    all.map(|o| (o.product, o.sources, row(o.product).is_some()))
        .collect()
}

#[cfg(test)]
pub(super) fn is_offered(product: u16) -> bool {
    traits(product).is_some_and(|t| offered_for(t).is_some())
}
