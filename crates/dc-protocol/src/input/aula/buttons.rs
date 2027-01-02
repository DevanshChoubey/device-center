//! What the buttons of the V9 and X9 series do, by their cable.
//!
//! The mouse has a table of eleven buttons of three bytes each, and one with what each did when it was new. Which slot is which
//! button shows in the second. A table is read and written between a beginning and an end. By the cable the whole table fits in one
//! report, so it can be checked as one; through a receiver it goes in two pieces, and there nothing is read or written. A change
//! writes the table as it was read, with the one button changed, and then reads it again.
//!
//! The left and the right button keep their bytes: the guard refuses a table that has not exactly one of each, the left in the
//! first slot and the right in the second.
//!
//! derived-upstream, facts only: `shDavlatbek/aulaar` `564ad4e8` (GPL-2.0), `docs/PROTOCOL.md`, "Commands" and "Button matrix",
//! which reads AULA HUB, the module `vision` of its SDK. Nobody is known to have changed a button on one.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

use super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, PLAYS_MACRO, RawKey,
    RestorePlan,
};
use super::super::razer::buttons::{Block, add, differing, put};
use super::super::{Exchange, Family, Frame, Model, Plug};
use super::{
    BEGIN, BUTTONS_NEW, BUTTONS_NOW, END, SET_BUTTONS, VISION_LENGTH, reply, table_report,
};

/// These mice have one layer.
const LAYER: u8 = 0;
/// The slots of the table.
pub(super) const SLOTS: usize = 11;
/// The bytes of the table.
pub(super) const TABLE: usize = SLOTS * 3;
/// How often the table is asked for, and the most reports read for it.
const SENDS: u8 = 3;
const READS: u8 = 6;
/// The rest after the parts of a transfer, which are not answered by all.
const SETTLE: Duration = Duration::from_millis(100);

/// The bytes that a left and a right click have.
const LEFT: [u8; 3] = [0x10, 0x01, 0x00];
const RIGHT: [u8; 3] = [0x10, 0x02, 0x00];
const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";

/// The buttons that are shown, by what each did when it was new.
const NAMES: [([u8; 3], &str); 6] = [
    (LEFT, "Left button"),
    (RIGHT, "Right button"),
    ([0x10, 0x04, 0x00], "Wheel click"),
    ([0x10, 0x08, 0x00], "Back button"),
    ([0x10, 0x10, 0x00], "Forward button"),
    ([0x13, 0x03, 0x00], "DPI button"),
];

/// Whether these bytes are something that a button is set to: by this app, or back as it was read.
fn may_do(bytes: [u8; 3]) -> bool {
    match bytes {
        [0x10, mask, 0] => matches!(mask, 1 | 2 | 4 | 8 | 0x10),
        [0x13, way, 0] => matches!(way, 1..=3),
        [0, 0, 0] | [0x20 | 0x30 | 0x70 | 0x71 | 0x14 | 0xA0, _, _] => true,
        _ => false,
    }
}

/// Whether a whole table can be written: every slot is something a button is set to, and exactly one does the left click and one
/// the right.
pub(super) fn may_write(table: &[u8]) -> bool {
    let (slots, rest) = table.as_chunks::<3>();
    let one = |wanted: [u8; 3]| slots.iter().filter(|s| **s == wanted).count() == 1;
    // No source gives the order of the slots; a mouse is told apart by what it had when new. The guard sees only the report, so it
    // takes the ordinary order alone: a mouse with another one has none of its buttons changed.
    let placed = slots.first() == Some(&LEFT) && slots.get(1) == Some(&RIGHT);
    rest.is_empty()
        && slots.len() == SLOTS
        && slots.iter().all(|s| may_do(*s))
        && placed
        && one(LEFT)
        && one(RIGHT)
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [kind, a, b, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let other = |o| Some(KeyAction::Other(o));
    let known = match (kind, a, b) {
        (0, 0, 0) => Some(KeyAction::Off),
        (0x10, 0x01, 0) => mouse(MouseButton::Left),
        (0x10, 0x02, 0) => mouse(MouseButton::Right),
        (0x10, 0x04, 0) => mouse(MouseButton::Middle),
        (0x10, 0x08, 0) => mouse(MouseButton::Back),
        (0x10, 0x10, 0) => mouse(MouseButton::Forward),
        (0x13, 1, 0) => function(MouseFunction::DpiUp),
        (0x13, 2, 0) => function(MouseFunction::DpiDown),
        (0x13, 3, 0) => function(MouseFunction::DpiNext),
        (0x20, held, usage) => KeyStroke::new(held, usage).map(KeyAction::Key),
        (0x30, low, high) => {
            MediaKey::from_usage(u16::from_le_bytes([low, high])).map(KeyAction::Media)
        }
        (0x70 | 0x71, ..) => other(OtherAction::Macro),
        (0x14, ..) => other(OtherAction::Repeat),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The three bytes that make a button do `change`.
fn encode(change: KeyChange) -> Option<[u8; 3]> {
    Some(match change {
        KeyChange::Mouse(button) => {
            let mask = match button {
                MouseButton::Left => 0x01,
                MouseButton::Right => 0x02,
                MouseButton::Middle => 0x04,
                MouseButton::Back => 0x08,
                MouseButton::Forward => 0x10,
                MouseButton::WheelUp | MouseButton::WheelDown => return None,
            };
            [0x10, mask, 0]
        }
        // Modifiers alone nobody was seen to put on a button.
        KeyChange::Key(key) if key.usage() != 0 => [0x20, key.modifiers(), key.usage()],
        KeyChange::Media(key) => {
            let [low, high] = key.usage().to_le_bytes();
            [0x30, low, high]
        }
        KeyChange::Function(MouseFunction::DpiUp) => [0x13, 1, 0],
        KeyChange::Function(MouseFunction::DpiDown) => [0x13, 2, 0],
        KeyChange::Function(MouseFunction::DpiNext) => [0x13, 3, 0],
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
        // Nothing says how a button is turned off.
        | KeyChange::Off
        | KeyChange::Key(_)
        | KeyChange::Original => return None,
    })
}

fn three(block: Block) -> [u8; 3] {
    block.first_chunk().copied().unwrap_or_default()
}

fn block(bytes: [u8; 3]) -> Block {
    let mut block = [0; 7];
    for (to, from) in block.iter_mut().zip(bytes) {
        *to = from;
    }
    block
}

/// What the button in the slot `position` did when it was new, from the bytes a copy keeps.
fn new_one(defaults: &[u8], position: u8) -> Option<[u8; 3]> {
    let all = defaults.as_chunks::<3>().0;
    all.get(usize::from(position)).copied()
}

/// Why the button in a slot is not changed; `None` when it can be.
fn read_only(defaults: &[u8], key: &RawKey) -> Option<&'static str> {
    let new = new_one(defaults, key.position)?;
    let bytes = three(key.block);
    if new == LEFT || new == RIGHT || bytes == LEFT || bytes == RIGHT {
        Some(MAIN)
    } else if matches!(bytes[0], 0x70 | 0x71) {
        Some(PLAYS_MACRO)
    } else {
        (!may_do(bytes)).then_some(NO_WAY_BACK)
    }
}

/// Whether these are all the slots of such a mouse, with exactly one left and one right click.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    defaults: &[u8],
) -> bool {
    let places = keys.iter().map(|k| (k.layer, usize::from(k.position)));
    let table: Vec<u8> = keys.iter().flat_map(|k| three(k.block)).collect();
    matches!(layout, Layout::Aula(_))
        && profile == 0
        && places.eq((0..SLOTS).map(|p| (LAYER, p)))
        && keys.iter().all(|k| k.block[3..] == [0; 4])
        && defaults.len() == TABLE
        && may_write(&table)
}

/// What puts the buttons back.
pub(in crate::input) fn plan(
    defaults: &[u8],
    backup: &[RawKey],
    current: &[RawKey],
) -> RestorePlan {
    let (mut writes, mut left_out) = (Vec::new(), Vec::new());
    for key in differing(backup, current) {
        let now = current.iter().find(|k| k.position == key.position);
        let changeable = read_only(defaults, &key).is_none()
            && now.is_some_and(|k| read_only(defaults, k).is_none());
        if changeable {
            writes.push(key);
        } else {
            add(&mut left_out, key.position);
        }
    }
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

/// One step of a transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// A part of a transfer that is only sent.
    Send(u16),
    /// A table that is read.
    Read(u16),
    /// The table that is written.
    Write(Vec<u8>),
}

/// The steps that read `command`.
fn reading_of(command: u16) -> [Step; 3] {
    [Step::Send(BEGIN), Step::Read(command), Step::Send(END)]
}

/// Reads the buttons, and changes them when that is its job.
pub(in crate::input) struct Buttons {
    model: &'static Model,
    job: Job,
    /// The copy that the change or the way back is made with.
    backup: Option<(Layout, Vec<RawKey>)>,
    steps: VecDeque<Step>,
    /// The table of when it was new, and the one of now.
    defaults: Vec<u8>,
    now: Vec<u8>,
    /// What the whole table should be in the end.
    asked: Vec<RawKey>,
    wrote: bool,
    sends: u8,
    reads: u8,
    /// The command whose answer is looked for.
    waiting: Option<u16>,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        let steps = reading_of(BUTTONS_NEW)
            .into_iter()
            .chain(reading_of(BUTTONS_NOW));
        Self {
            model,
            job,
            backup: backup.map(|b| (b.layout(), b.keys().to_vec())),
            steps: steps.collect(),
            defaults: Vec::new(),
            now: Vec::new(),
            asked: Vec::new(),
            wrote: false,
            sends: 0,
            reads: 0,
            waiting: None,
            outcome: None,
        }
    }

    /// `None` through a receiver: the table would go in two pieces.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        (model.plug == Plug::Cable).then(|| Self::new(model, Job::Read, None))
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        if model.plug != Plug::Cable {
            return Err(NotChanged::Model);
        }
        let mut keys = backup.keys().iter();
        let original = keys.find(|k| KeyPosition::from(k.position) == position);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if read_only(backup.stored(), original) == Some(MAIN) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        match change {
            KeyChange::Original if read_only(backup.stored(), original).is_none() => {}
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => {
                // A second left or right click is refused: one of each is what the guard holds on to.
                let bytes = encode(change).filter(|b| *b != LEFT && *b != RIGHT);
                bytes.ok_or(NotChanged::NotPossible)?;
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

    fn end(&mut self, outcome: KeyOutcome) {
        self.steps.clear();
        self.waiting = None;
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn raw(table: &[u8]) -> Vec<RawKey> {
        let slots = table.as_chunks::<3>().0.iter();
        (0..)
            .zip(slots)
            .map(|(position, bytes)| RawKey {
                layer: LAYER,
                position,
                block: block(*bytes),
            })
            .collect()
    }

    fn reading(&self) -> Option<KeyReading> {
        let raw = Self::raw(&self.now);
        let layout = Layout::Aula(self.model.product);
        if raw.len() != SLOTS || self.defaults.len() != TABLE {
            return None;
        }
        let whole = is_whole(layout, 0, &raw, &self.defaults);
        let offers = raw.iter().filter_map(|key| {
            let new = new_one(&self.defaults, key.position)?;
            let name = NAMES.iter().find(|n| n.0 == new)?.1;
            let why = read_only(&self.defaults, key).or((!whole).then_some(NO_WAY_BACK));
            Some(KeyOffer {
                position: key.position.into(),
                name: name.to_owned(),
                read_only: why.map(str::to_owned),
            })
        });
        let offers: Vec<KeyOffer> = offers.collect();
        // A table of when it was new that has no left and right button is not this one.
        let has = |name: &str| offers.iter().any(|o| o.name == name);
        if !has("Left button") || !has("Right button") {
            return None;
        }
        Some(KeyReading {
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
            not_tried: true,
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
            stored: self.defaults.clone(),
            name: String::new(),
        })
    }

    /// Everything that was to be read is.
    fn finish(&mut self) {
        let Some(reading) = self.reading() else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        if self.job == Job::Read {
            return self.end(KeyOutcome::Read(reading));
        }
        if !self.wrote {
            return match self.decide(&reading) {
                Err(why) => self.end(KeyOutcome::Refused(why)),
                Ok(table) if table == self.now => self.compare(reading),
                Ok(table) => {
                    self.wrote = true;
                    let write = [Step::Send(BEGIN), Step::Write(table), Step::Send(END)];
                    self.steps = write.into_iter().chain(reading_of(BUTTONS_NOW)).collect();
                }
            };
        }
        self.compare(reading);
    }

    /// The table is read: what is it to be?
    fn decide(&mut self, reading: &KeyReading) -> Result<Vec<u8>, NotChanged> {
        let (layout, keys) = self.backup.clone().ok_or(NotChanged::BadBackup)?;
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
                if let Some(why) = read_only(&self.defaults, now) {
                    return Err(NotChanged::ReadOnly(why));
                }
                let bytes = match change {
                    KeyChange::Original => keys
                        .iter()
                        .find(|k| k.position == now.position)
                        .map(|k| three(k.block)),
                    KeyChange::Key(_)
                    | KeyChange::Mouse(_)
                    | KeyChange::Media(_)
                    | KeyChange::Function(_)
                    | KeyChange::Off => encode(*change),
                };
                let bytes = bytes.ok_or(NotChanged::NotPossible)?;
                // A second left or right click would leave the guard nothing to hold on to.
                if bytes == LEFT || bytes == RIGHT {
                    return Err(NotChanged::NotPossible);
                }
                put(
                    &mut self.asked,
                    RawKey {
                        block: block(bytes),
                        ..*now
                    },
                );
            }
            Job::Restore => {
                for key in plan(&self.defaults, &keys, &reading.raw).writes {
                    put(&mut self.asked, key);
                }
            }
        }
        let table: Vec<u8> = self.asked.iter().flat_map(|k| three(k.block)).collect();
        if !may_write(&table) {
            return Err(NotChanged::LeftClick);
        }
        Ok(table)
    }

    fn compare(&mut self, reading: KeyReading) {
        let mut wrong = Vec::new();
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

    /// The report of a step, and whether its answer is read.
    fn report(step: &Step) -> (Vec<u8>, bool) {
        match step {
            Step::Send(command) => (table_report(*command, &[]), false),
            Step::Read(command) => (table_report(*command, &[]), true),
            Step::Write(table) => (table_report(SET_BUTTONS, table), false),
        }
    }
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if self.waiting.is_some() {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        if self.steps.is_empty() && self.outcome.is_none() {
            self.finish();
        }
        let step = self.steps.front()?.clone();
        let (bytes, read) = Self::report(&step);
        let Ok(frame) = Frame::new(Family::Aula, bytes) else {
            // The guard did not let it through.
            self.end(self.broken_off(ReadError::NotReported));
            return None;
        };
        if let Step::Read(command) = step {
            self.waiting = Some(command);
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
        } else {
            self.steps.pop_front();
        }
        Some(Exchange {
            frame: Some(frame),
            wait: if read { Duration::ZERO } else { SETTLE },
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(command) = self.waiting else {
            return;
        };
        let asked = table_report(command, &[]);
        let table = reply(&asked, report).and_then(|said| said.get(..TABLE));
        if let Some(table) = table.filter(|_| report.len() == VISION_LENGTH) {
            if command == BUTTONS_NEW {
                self.defaults = table.to_vec();
            } else {
                self.now = table.to_vec();
            }
            self.waiting = None;
            self.sends = 0;
            self.steps.pop_front();
            return;
        }
        self.reads = self.reads.saturating_add(1);
        if report.is_empty() || self.reads >= READS {
            self.waiting = None;
            if self.sends >= SENDS {
                self.end(self.broken_off(ReadError::NoReply));
            }
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}
