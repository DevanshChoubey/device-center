//! What the buttons of an L7, A7, A7 V2, K7 or A5 V3 do.
//!
//! In the configuration a button has four bytes: its place and the kind of thing it does in one, then three bytes about it.
//! One button is written with a command of its own, so no other one is in it. The left and the right button are read and
//! never written; the guard refuses it. A button that plays a macro stays as it is: whether the macro would still be there
//! afterwards no source says.
//!
//! Sources: `docs/input-id-audit.md`, "MCHOSE". The bytes are of `Bagareal/myL7PRO` `3e825fd8` `PROTOCOL.md` 10.19, which
//! recorded the maker's app; `OpenMouse-Project/mouse-protocol` `da38edb5` `src/mchose/buttons.ts` has the same.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

use super::super::clicks::{ordered, takes_the_right_click};
use super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, PLAYS_MACRO, RawKey,
    RestorePlan,
};
use super::super::razer::buttons::{Block, add, differing, put};
use super::super::{Exchange, Model, Plug};
use super::HUB;
use super::battery::{first_question, identified};
use super::hub::{AT_BUTTONS, BUTTON, CONFIG, SETTLE, WRITABLE, report};
use super::models::{BUTTONS, Traits, traits};
use super::talk::{Ask, Heard, Pending};

/// These mice have one layer.
const LAYER: u8 = 0;
/// The places in the order they are shown, with their names.
const PLACES: [(u8, &str); 6] = [
    (0, "Left button"),
    (2, "Right button"),
    (1, "Wheel click"),
    (4, "Back button"),
    (3, "Forward button"),
    (5, "DPI button"),
];
const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";
/// How often the buttons are read after a change, until the mouse says the new ones, and the rest before each.
const ROUNDS: u8 = 5;
const REST: Duration = Duration::from_millis(400);
/// How many stored profiles they have.
const PROFILES: u8 = 3;

/// The kinds.
const DEFAULT: u8 = 0;
const MOUSE: u8 = 1;
const KEY: u8 = 2;
const MEDIA: u8 = 3;
const MACRO: u8 = 4;
const DPI: u8 = 5;
const REPEAT: u8 = 7;
const SYSTEM: u8 = 8;
const OFF: u8 = 9;
const PROFILE: u8 = 10;

/// Whether the mouse has a button for the resolution: only the A7 V2 family is known to have one of these places.
fn has_dpi_button(product: u16) -> bool {
    matches!(product, 0x4018 | 0x4019 | 0x4021 | 0x4023)
}

/// How many buttons are read.
fn count(product: u16) -> u8 {
    if has_dpi_button(product) { 6 } else { 5 }
}

/// What a button at `place` does when it was never changed.
fn usual(place: u8) -> KeyAction {
    match place {
        0 => KeyAction::Mouse(MouseButton::Left),
        1 => KeyAction::Mouse(MouseButton::Middle),
        2 => KeyAction::Mouse(MouseButton::Right),
        3 => KeyAction::Mouse(MouseButton::Forward),
        4 => KeyAction::Mouse(MouseButton::Back),
        _ => KeyAction::Function(MouseFunction::DpiNext),
    }
}

/// The bytes a copy keeps: the kind, the three bytes, and the place, which a button that was never changed needs to be shown.
fn kept(place: u8, record: [u8; 4]) -> Block {
    [
        record[0] & 0x0F,
        record[1],
        record[2],
        record[3],
        place,
        0,
        0,
    ]
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [kind, a, b, c, place, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let other = |o| Some(KeyAction::Other(o));
    let known = match (kind, a, b, c) {
        (DEFAULT, 0, 0, 0) => Some(usual(place)),
        (MOUSE, 0x01, 0, 0) => mouse(MouseButton::Left),
        (MOUSE, 0x02, 0, 0) => mouse(MouseButton::Right),
        (MOUSE, 0x04, 0, 0) => mouse(MouseButton::Middle),
        (MOUSE, 0x08, 0, 0) => mouse(MouseButton::Back),
        (MOUSE, 0x10, 0, 0) => mouse(MouseButton::Forward),
        (MOUSE, 0, 0x02, 0) => mouse(MouseButton::WheelUp),
        (MOUSE, 0, 0xFE, 0) => mouse(MouseButton::WheelDown),
        // Copy, cut and paste are keys with Ctrl.
        (KEY, held, usage, 0) | (SYSTEM, 7, held, usage) => {
            KeyStroke::new(held, usage).map(KeyAction::Key)
        }
        (MEDIA, usage, 0, 0) => MediaKey::from_usage(usage.into()).map(KeyAction::Media),
        (DPI, 1, 0, 0) => function(MouseFunction::DpiNext),
        (DPI, 2, 0, 0) => function(MouseFunction::DpiUp),
        (DPI, 3, 0, 0) => function(MouseFunction::DpiDown),
        (MACRO, ..) => other(OtherAction::Macro),
        (REPEAT, ..) => other(OtherAction::Repeat),
        (OFF, ..) => Some(KeyAction::Off),
        (PROFILE, ..) => other(OtherAction::Profile),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The bytes that make the button at `place` do `change`.
fn encode(place: u8, change: KeyChange) -> Option<Block> {
    let record = match change {
        KeyChange::Off => [OFF, 0xFF, 0xFF, 0xFF],
        KeyChange::Mouse(button) => match button {
            MouseButton::Left => [MOUSE, 0x01, 0, 0],
            MouseButton::Right => [MOUSE, 0x02, 0, 0],
            MouseButton::Middle => [MOUSE, 0x04, 0, 0],
            MouseButton::Back => [MOUSE, 0x08, 0, 0],
            MouseButton::Forward => [MOUSE, 0x10, 0, 0],
            MouseButton::WheelUp => [MOUSE, 0, 0x02, 0],
            MouseButton::WheelDown => [MOUSE, 0, 0xFE, 0],
        },
        // Modifiers alone nobody was seen to put on a button.
        KeyChange::Key(key) if key.usage() != 0 => [KEY, key.modifiers(), key.usage(), 0],
        KeyChange::Media(key) => [MEDIA, u8::try_from(key.usage()).ok()?, 0, 0],
        KeyChange::Function(MouseFunction::DpiNext) => [DPI, 1, 0, 0],
        KeyChange::Function(MouseFunction::DpiUp) => [DPI, 2, 0, 0],
        KeyChange::Function(MouseFunction::DpiDown) => [DPI, 3, 0, 0],
        KeyChange::Function(
            MouseFunction::DpiShift
            | MouseFunction::DpiHeld(_)
            | MouseFunction::ProfileNext
            | MouseFunction::ProfilePrevious
            | MouseFunction::Computer(_)
            | MouseFunction::ScrollLeft
            | MouseFunction::ScrollRight
            | MouseFunction::Layers(_)
            | MouseFunction::LayerHeld,
        )
        | KeyChange::Key(_)
        | KeyChange::Original => return None,
    };
    Some(kept(place, record))
}

/// Whether the bytes of a button can be written back.
fn can_go_back(block: Block) -> bool {
    match block[0] {
        DEFAULT => block[1..4] == [0; 3],
        MOUSE | KEY | MEDIA | DPI | SYSTEM | OFF | PROFILE => true,
        _ => false,
    }
}

/// Why the button at a place is not changed; `None` when it can be.
fn read_only(key: &RawKey) -> Option<&'static str> {
    if !WRITABLE.contains(&key.position) {
        Some(MAIN)
    } else if key.block[0] == MACRO {
        Some(PLAYS_MACRO)
    } else {
        (!can_go_back(key.block)).then_some(NO_WAY_BACK)
    }
}

/// What a button does where a hand can click it: the two main ones, the wheel pressed and the two at the side. A click anywhere else does not count as one.
fn usable(key: &RawKey) -> KeyAction {
    if key.position < 5 {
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
    let mut mice = super::models::TRAITS.iter().map(|t| t.product);
    let Some(product) = mice.find(|p| Layout::Mchose(*p) == layout) else {
        return false;
    };
    let places = keys.iter().map(|k| (k.layer, k.position, k.block[4]));
    profile < PROFILES
        && places.eq((0..count(product)).map(|p| (LAYER, p, p)))
        && keys.iter().all(|k| k.block[5..] == [0, 0])
        && has_left(keys)
}

/// What puts the buttons back: a new left click first.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let (mut writes, mut left_out) = (Vec::new(), Vec::new());
    for key in differing(backup, current) {
        let now = current.iter().find(|k| k.position == key.position);
        let changeable = read_only(&key).is_none() && now.is_some_and(|k| read_only(k).is_none());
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

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change(RawKey),
    Restore,
}

/// Reads the buttons, and changes them when that is its job.
pub(in crate::input) struct Buttons {
    model: &'static Model,
    job: Job,
    /// The copy that the change or the way back is made with.
    backup: Option<(Layout, u8, Vec<RawKey>)>,
    traits: Option<&'static Traits>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    /// How often the buttons were read since they were written; 0 before it.
    rounds: u8,
    rest: bool,
    pending: Option<Pending>,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        Self {
            model,
            job,
            backup: backup.map(|b| (b.layout(), b.profile(), b.keys().to_vec())),
            traits: None,
            asked: Vec::new(),
            writes: Vec::new(),
            rounds: 0,
            rest: false,
            pending: Some(Pending::new(model, first_question(model))),
            outcome: None,
        }
    }

    /// `None` for a model whose buttons are not read.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        let known = model.plug == Plug::Receiver || traits(model.product).is_some();
        (model.variant == HUB && known).then(|| Self::new(model, Job::Read, None))
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let mut keys = backup.keys().iter();
        let original = keys.find(|k| KeyPosition::from(k.position) == position);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if !WRITABLE.contains(&original.position) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        let block = match change {
            KeyChange::Original if read_only(original).is_none() => original.block,
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => encode(original.position, change).ok_or(NotChanged::NotPossible)?,
        };
        let new = RawKey { block, ..*original };
        Ok(Self::new(model, Job::Change(new), Some(backup)))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn reading(&self, block: &[u8]) -> Option<KeyReading> {
        let traits = self.traits?;
        let profile = *block.first()?;
        let records = block.get(AT_BUTTONS..)?.as_chunks::<4>().0;
        let mut raw = Vec::new();
        for (place, record) in (0..count(traits.product)).zip(records) {
            // Each says its place itself.
            if record[0] >> 4 != place {
                return None;
            }
            raw.push(RawKey {
                layer: LAYER,
                position: place,
                block: kept(place, *record),
            });
        }
        let layout = Layout::Mchose(traits.product);
        let whole = is_whole(layout, profile, &raw);
        let of = |place: u8| raw.iter().find(|k| k.position == place);
        let offers = PLACES.iter().filter_map(|(place, name)| {
            let why = read_only(of(*place)?).or((!whole).then_some(NO_WAY_BACK));
            Some(KeyOffer {
                position: (*place).into(),
                name: (*name).to_owned(),
                read_only: why.map(str::to_owned),
            })
        });
        Some(KeyReading {
            // Without a whole copy nothing is changed.
            layout: whole.then_some(layout),
            map: KeyMap {
                profile,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: decode(k.block),
                    })
                    .collect(),
            },
            offers: offers.collect(),
            depths: Vec::new(),
            limits: None,
            not_tried: traits.tried & BUTTONS == 0,
            layer_not_tried: false,
            layer_unsure: false,
            media_not_tried: false,
            functions: vec![
                MouseFunction::DpiNext,
                MouseFunction::DpiUp,
                MouseFunction::DpiDown,
            ],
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

    /// The first answer: which mouse is there?
    fn meet(&mut self, value: &[u8]) {
        let Some(product) = identified(self.model, value) else {
            return self.end(self.broken_off(ReadError::NotConnected));
        };
        self.traits = traits(product);
        if self.traits.is_none() {
            return self.end(self.broken_off(ReadError::NotReported));
        }
        self.look();
    }

    fn look(&mut self) {
        let ask = Ask::question(CONFIG, report(CONFIG, &[]));
        self.pending = Some(Pending::new(self.model, ask));
    }

    fn take(&mut self, block: &[u8]) {
        let Some(reading) = self.reading(block) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        if self.job == Job::Read {
            return self.end(KeyOutcome::Read(reading));
        }
        if self.rounds == 0 {
            return match self.decide(&reading) {
                Err(why) => self.end(KeyOutcome::Refused(why)),
                Ok(()) if self.writes.is_empty() => self.compare(reading),
                Ok(()) => {
                    self.rounds = 1;
                    self.write_next();
                }
            };
        }
        let there = differing(&self.asked, &reading.raw).is_empty();
        if there || self.rounds >= ROUNDS {
            return self.compare(reading);
        }
        self.rounds = self.rounds.saturating_add(1);
        self.rest = true;
        self.look();
    }

    /// The map is read: what is to be written?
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
        match self.job {
            Job::Read => {}
            Job::Change(new) => {
                let now = reading.raw.iter().find(|k| k.position == new.position);
                let now = now.ok_or(NotChanged::NoSuchKey)?;
                if let Some(why) = read_only(now) {
                    return Err(NotChanged::ReadOnly(why));
                }
                if now.block != new.block {
                    self.writes.push(new);
                }
            }
            Job::Restore => self.writes = plan(&keys, &reading.raw).writes,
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
        // They are taken from the end.
        self.writes.reverse();
        Ok(())
    }

    fn write_next(&mut self) {
        let Some(key) = self.writes.pop() else {
            return self.look();
        };
        let [kind, a, b, c, ..] = key.block;
        let data = report(BUTTON, &[key.position, 0, kind, a, b, c]);
        let ask = Ask::change(BUTTON, data, SETTLE);
        self.pending = Some(Pending::new(self.model, ask));
    }

    fn compare(&mut self, reading: KeyReading) {
        let mut wrong = Vec::new();
        for key in differing(&self.asked, &reading.raw) {
            add(&mut wrong, key.position);
        }
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.rounds > 0 {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if self.rest {
            self.rest = false;
            return Some(Exchange {
                frame: None,
                wait: REST,
                read: false,
            });
        }
        let pending = self.pending.as_mut()?;
        let changes = pending.command() == BUTTON;
        let next = pending.next();
        if next.is_none() {
            // The guard did not let it through.
            self.end(self.broken_off(ReadError::NotReported));
        } else if changes {
            self.write_next();
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            Heard::Value(value) if pending.command() == CONFIG => self.take(&value),
            Heard::Value(value) => self.meet(&value),
            Heard::Silence => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}
