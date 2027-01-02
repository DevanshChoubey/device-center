//! What the buttons of the Glorious Model O 3 Wireless and Model D 3 Wireless do.
//!
//! One button is read and set by itself (command `18` of the mouse): its number, then five bytes about what it does. A change is one
//! report, so no other button is in it. Then every button is read again, and only what the mouse says counts. The left and the right
//! button are read and never written; the guard refuses it.
//!
//! derived-upstream, facts only: `Virel0/glorious-linux` `821955be` (GPL-3.0), which reads Glorious CORE 2.1.23
//! (`ModelV3DeviceHandler`, `MouseFunctionToHIDMap`) and covers both mice; and for the Model O 3 alone
//! `andrewandneil/glorious-model-o3-tools` `518282c7` (MIT), made from recordings of Glorious CORE with one (`o3.py`, `BUTTONS`,
//! `ACTIONS`). The Model D 3 rests on the first, an official reading.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

use super::super::clicks::{ordered, takes_the_right_click};
use super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use super::super::razer::buttons::{Block, add, differing, put};
use super::super::{Exchange, Model, Plug};
use super::models::{Mouse, by_cable, that_says};
use super::talk::{Heard, Pending, resting};
use super::{ASKS, BUTTON, NAME};

/// These mice have one layer.
const LAYER: u8 = 0;
/// How often the buttons are read after a change, until the mouse says the new ones, and the rest before each.
const ROUNDS: u8 = 3;
const REST: Duration = Duration::from_millis(250);

/// The numbers of the buttons, in the order they are shown. The one of the dock is not shown: it is there only with a dock.
const LEFT: u8 = 0x00;
const RIGHT: u8 = 0x01;
const PLACES: [(u8, &str); 6] = [
    (LEFT, "Left button"),
    (RIGHT, "Right button"),
    (0x02, "Wheel click"),
    (0x08, "Back button"),
    (0x07, "Forward button"),
    (0x13, "DPI button"),
];
const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";

/// The kinds.
const OFF: u8 = 0;
const MOUSE: u8 = 1;
const SCROLL: u8 = 2;
const KEY: u8 = 4;
const MODIFIERS: u8 = 5;
const COMBO: u8 = 6;
const MEDIA: u8 = 7;
const FUNCTION: u8 = 8;

/// The numbers of the buttons that are written.
pub(super) fn writable(button: u8) -> bool {
    PLACES
        .iter()
        .any(|p| p.0 == button && button != LEFT && button != RIGHT)
}

/// The numbers of the buttons that are read.
pub(super) fn readable(button: u8) -> bool {
    PLACES.iter().any(|p| p.0 == button)
}

/// Whether the five bytes are something that a button is set to: by this app, or back as it was read.
pub(super) fn may_do(action: [u8; 5]) -> bool {
    matches!(action[0], OFF | MOUSE | SCROLL | KEY..=FUNCTION)
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [kind, one, two, three, four, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let other = |o| Some(KeyAction::Other(o));
    let key = |held, usage| KeyStroke::new(held, usage).map(KeyAction::Key);
    let known = match (kind, one, two, three, four) {
        (OFF, 0, 0, 0, 0) => Some(KeyAction::Off),
        (MOUSE, 0, 0, 0, 0) => mouse(MouseButton::Left),
        (MOUSE, 0, 1, 0, 0) => mouse(MouseButton::Right),
        (MOUSE, 0, 2, 0, 0) => mouse(MouseButton::Middle),
        (MOUSE, 0, 3, 0, 0) => mouse(MouseButton::Back),
        (MOUSE, 0, 4, 0, 0) => mouse(MouseButton::Forward),
        (SCROLL, 0, 0, 0, 0) => mouse(MouseButton::WheelUp),
        (SCROLL, 0, 1, 0, 0) => mouse(MouseButton::WheelDown),
        (KEY, 0, usage, 0, again) if again == usage && usage != 0 => key(0, usage),
        (MODIFIERS, 0, held, 0, 0) if held != 0 => key(held, 0),
        (COMBO, 0, held, 0, usage) if usage != 0 => key(held, usage),
        (MEDIA, high, low, 0, 0) => {
            MediaKey::from_usage(u16::from_be_bytes([high, low])).map(KeyAction::Media)
        }
        (FUNCTION, 0, 9, 0, 0) => function(MouseFunction::DpiUp),
        (FUNCTION, 0, 10, 0, 0) => function(MouseFunction::DpiDown),
        (FUNCTION, 0, 14, 0, 0) => other(OtherAction::Dpi),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The five bytes that make a button do `change`.
fn encode(change: KeyChange) -> Option<[u8; 5]> {
    Some(match change {
        KeyChange::Off => [OFF, 0, 0, 0, 0],
        KeyChange::Mouse(button) => match button {
            MouseButton::Left => [MOUSE, 0, 0, 0, 0],
            MouseButton::Right => [MOUSE, 0, 1, 0, 0],
            MouseButton::Middle => [MOUSE, 0, 2, 0, 0],
            MouseButton::Back => [MOUSE, 0, 3, 0, 0],
            MouseButton::Forward => [MOUSE, 0, 4, 0, 0],
            MouseButton::WheelUp => [SCROLL, 0, 0, 0, 0],
            MouseButton::WheelDown => [SCROLL, 0, 1, 0, 0],
        },
        // Modifiers alone have a kind of their own that only one of the two writes.
        KeyChange::Key(key) if key.usage() != 0 => match key.modifiers() {
            0 => [KEY, 0, key.usage(), 0, key.usage()],
            held => [COMBO, 0, held, 0, key.usage()],
        },
        KeyChange::Media(key) => {
            let [high, low] = key.usage().to_be_bytes();
            [MEDIA, high, low, 0, 0]
        }
        KeyChange::Function(MouseFunction::DpiUp) => [FUNCTION, 0, 9, 0, 0],
        KeyChange::Function(MouseFunction::DpiDown) => [FUNCTION, 0, 10, 0, 0],
        KeyChange::Function(
            MouseFunction::DpiNext
            | MouseFunction::DpiShift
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
    })
}

fn block(action: [u8; 5]) -> Block {
    let mut block = [0; 7];
    for (to, from) in block.iter_mut().zip(action) {
        *to = from;
    }
    block
}

fn action(block: Block) -> [u8; 5] {
    block.first_chunk().copied().unwrap_or_default()
}

fn can_go_back(block: Block) -> bool {
    may_do(action(block)) && block[5..] == [0; 2]
}

fn read_only(key: &RawKey) -> Option<&'static str> {
    if writable(key.position) {
        (!can_go_back(key.block)).then_some(NO_WAY_BACK)
    } else {
        Some(MAIN)
    }
}

/// What a button does where a hand can click it: not the DPI button, which is under the mouse. A click anywhere else does not count as one.
fn usable(key: &RawKey) -> KeyAction {
    if key.position == 0x13 {
        KeyAction::Off
    } else {
        decode(key.block)
    }
}

fn has_left(keys: &[RawKey]) -> bool {
    let left = KeyAction::Mouse(MouseButton::Left);
    keys.iter().any(|k| usable(k) == left)
}

/// Whether these are all the buttons of such a mouse, with a left click.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    matches!(layout, Layout::Glorious(product) if super::models::MICE.iter().any(|m| m.product == product))
        && profile == 0
        && keys
            .iter()
            .map(|k| (k.layer, k.position))
            .eq(PLACES.iter().map(|p| (LAYER, p.0)))
        && keys.iter().all(|k| k.block[5..] == [0; 2])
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
    Change(KeyPosition, KeyChange),
    Restore,
}

/// Reads the buttons, and changes them when that is its job.
pub(in crate::input) struct Buttons {
    job: Job,
    /// The copy that the change or the way back is made with.
    backup: Option<(Layout, u8, Vec<RawKey>)>,
    mouse: Option<&'static Mouse>,
    /// The buttons of this round that are still asked, and the answers.
    asks: VecDeque<u8>,
    raw: Vec<RawKey>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: VecDeque<RawKey>,
    /// How often the buttons were read since they were written; 0 before it.
    rounds: u8,
    rest: Option<Duration>,
    pending: Option<Pending>,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        let mut dialog = Self {
            job,
            backup: backup.map(|b| (b.layout(), b.profile(), b.keys().to_vec())),
            mouse: by_cable(model),
            asks: VecDeque::new(),
            raw: Vec::new(),
            asked: Vec::new(),
            writes: VecDeque::new(),
            rounds: 0,
            rest: None,
            pending: None,
            outcome: None,
        };
        if dialog.mouse.is_some() {
            dialog.look();
        } else {
            dialog.pending = Some(Pending::question(NAME, &[1]));
        }
        dialog
    }

    /// `None` for something that is not one of these mice.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        let known = by_cable(model).is_some() || model.plug == Plug::Receiver;
        known.then(|| Self::new(model, Job::Read, None))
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
        if !writable(original.position) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        match change {
            KeyChange::Original if read_only(original).is_none() => {}
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => {
                encode(change).ok_or(NotChanged::NotPossible)?;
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

    /// Reads every button.
    fn look(&mut self) {
        self.raw.clear();
        self.asks = PLACES.iter().map(|p| p.0).collect();
        self.ask_next();
    }

    fn ask_next(&mut self) {
        match self.asks.pop_front() {
            Some(button) => self.pending = Some(Pending::question(BUTTON, &[button])),
            None => self.finish_round(),
        }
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

    fn reading(&self) -> Option<KeyReading> {
        let mouse = self.mouse?;
        let raw = self.raw.clone();
        let layout = Layout::Glorious(mouse.product);
        let whole = is_whole(layout, 0, &raw);
        let offers = raw.iter().filter_map(|key| {
            let name = PLACES.iter().find(|p| p.0 == key.position)?.1;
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
                profile: 0,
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
            // The author of the recordings changed buttons on a Model O 3.
            not_tried: mouse.product != O3,
            layer_not_tried: false,
            layer_unsure: false,
            media_not_tried: false,
            functions: vec![MouseFunction::DpiUp, MouseFunction::DpiDown],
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

    fn finish_round(&mut self) {
        let Some(reading) = self.reading() else {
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
        self.rest = Some(REST);
        self.look();
    }

    /// The buttons are read: what is to be written?
    fn decide(&mut self, reading: &KeyReading) -> Result<(), NotChanged> {
        let (layout, _, keys) = self.backup.clone().ok_or(NotChanged::BadBackup)?;
        match reading.layout {
            None => return Err(NotChanged::NoWayBack),
            Some(l) if l != layout => return Err(NotChanged::OtherDevice),
            Some(_) => {}
        }
        self.asked.clone_from(&reading.raw);
        match &self.job {
            Job::Read => {}
            Job::Change(position, change) => {
                let mut now = reading.raw.iter();
                let now = now.find(|k| KeyPosition::from(k.position) == *position);
                let now = now.ok_or(NotChanged::NoSuchKey)?;
                if let Some(why) = read_only(now) {
                    return Err(NotChanged::ReadOnly(why));
                }
                let new = match change {
                    KeyChange::Original => keys
                        .iter()
                        .find(|k| k.position == now.position)
                        .map(|k| k.block),
                    KeyChange::Key(_)
                    | KeyChange::Mouse(_)
                    | KeyChange::Media(_)
                    | KeyChange::Function(_)
                    | KeyChange::Off => encode(*change).map(block),
                };
                let new = new.ok_or(NotChanged::NotPossible)?;
                if now.block != new {
                    self.writes.push_back(RawKey { block: new, ..*now });
                }
            }
            Job::Restore => self.writes = plan(&keys, &reading.raw).writes.into(),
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
        let mut data = vec![key.position];
        data.extend(action(key.block));
        self.pending = Some(Pending::change(BUTTON ^ ASKS, &data));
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

    fn take(&mut self, command: u16, value: &[u8]) {
        if command == NAME {
            self.mouse = that_says(value);
            return match self.mouse {
                Some(_) => self.look(),
                None => self.end(self.broken_off(ReadError::NotReported)),
            };
        }
        let asked = PLACES.get(self.raw.len()).map(|p| p.0);
        let Some((button, rest)) = value.split_first() else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let Some(five) = rest.first_chunk::<5>() else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        if asked != Some(*button) {
            return self.end(self.broken_off(ReadError::NotReported));
        }
        self.raw.push(RawKey {
            layer: LAYER,
            position: *button,
            block: block(*five),
        });
        self.ask_next();
    }
}

/// The product id of a Model O 3.
const O3: u16 = 0xA312;

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        let pending = self.pending.as_mut()?;
        let changes = pending.is_change();
        let next = pending.next();
        if next.is_none() {
            // The guard did not let it through.
            self.end(self.broken_off(ReadError::NotReported));
        } else if changes {
            // Only what the mouse says afterwards counts.
            self.write_next();
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let command = pending.command;
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            Heard::Value(value) => self.take(command, &value),
            Heard::Silence => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}
