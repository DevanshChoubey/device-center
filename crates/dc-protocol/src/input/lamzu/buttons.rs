//! What the buttons of Lamzu and `WLmouse` mice do.
//!
//! A button is read and set by itself, for the profile in use (class 3, command 0): its number, a kind, how many bytes belong to it and
//! those bytes. One change is one report, so no other button is in it. Then every button is read again, and only what the mouse says
//! counts.
//!
//! The left and the right button are read and never written; the guard refuses them. A button that plays a macro stays as it is.
//!
//! Sources, both of the makers' web apps: `DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md` 12 (Lamzu's Aurora 1.0.40, `index-CG8bcIP7.js`),
//! and `ARTJ1/WLMouseHub` `3166992d`, `docs/PROTOCOL.md` (WL MOUSE HUB 1.0.47). Lamzu's app names the five buttons once, for all the
//! mice it serves (12.3, its list `Q2`), not model by model. `WLmouse`'s data file `env-models.json` gives each of its 13 mice the
//! same five (`KeyBindingSeq` `01;04;05;02;03`); it has no Lamzu mouse in it. The Thorn V2 of the 54H20, revision 2 (id 0040), has
//! a sixth, the DPI button, changed on a real one by `ak4duy/lamzu-hub-linux` `f0755ac6`.

use std::collections::VecDeque;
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
use super::super::{Exchange, Model};
use super::battery::{first_question, who};
use super::models::{Mouse, is_shared, mouse};
use super::report::PROFILES;
use super::talk::{Heard, Pending, resting};
use super::{ASKS, BUTTON, PAIRED, PROFILE};

/// These mice have one layer.
const LAYER: u8 = 0;
/// How often the buttons are read after a change, until the mouse says the new ones, and the rest before each.
const ROUNDS: u8 = 5;
const REST: Duration = Duration::from_millis(300);

/// The numbers of the buttons, in the order they are shown.
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const DPI_BUTTON: u8 = 0x14;
const FIVE: [(u8, &str); 5] = [
    (LEFT, "Left button"),
    (RIGHT, "Right button"),
    (3, "Wheel click"),
    (4, "Back button"),
    (5, "Forward button"),
];
const SIXTH: (u8, &str) = (DPI_BUTTON, "DPI button");
/// The Thorn V2 of the 54H20, revision 2, by its cable: the one mouse whose sixth button somebody was seen to change
/// (`lamzu-hub-linux` `f0755ac6`, `model.rs` 4). The older Thorn V2, 0021, is another mouse.
const THORN_V2: (u16, u16) = (0x37B0, 0x0040);
const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";

/// The kinds.
const OFF: u8 = 0;
const MOUSE: u8 = 1;
const REPEAT: u8 = 2;
const KEY: u8 = 4;
const MEDIA: u8 = 5;
const DPI: u8 = 7;
const PROFILE_KIND: u8 = 8;
const POLLING: u8 = 0x0D;
const LIFT_KIND: u8 = 0x0E;
const MACRO_TIMES: u8 = 0x10;
const MACRO_TOGGLE: u8 = 0x12;
const PERFORMANCE: u8 = 0x14;
/// The most bytes a copy keeps with a kind.
const MOST_DATA: u8 = 5;

/// The buttons of a mouse.
fn places(known: &Mouse) -> impl Iterator<Item = (u8, &'static str)> {
    let sixth = (known.vendor, known.product) == THORN_V2;
    FIVE.into_iter().chain(sixth.then_some(SIXTH))
}

/// The numbers of buttons that are written: every one but the left and the right.
pub(super) fn writable(button: u8) -> bool {
    matches!(button, 3..=5 | DPI_BUTTON)
}

/// The numbers of buttons that are read.
pub(super) fn readable(button: u8) -> bool {
    matches!(button, LEFT..=5 | DPI_BUTTON)
}

/// Whether a kind with `length` bytes is something that can be written back.
pub(super) fn may_do(kind: u8, length: u8) -> bool {
    let known = matches!(
        kind,
        OFF | MOUSE | REPEAT | KEY | MEDIA | DPI | PROFILE_KIND | POLLING | LIFT_KIND | PERFORMANCE
    );
    known && length <= MOST_DATA
}

/// The bytes that a copy keeps of the answer `[profile, button, 0, kind, length, data]`.
fn kept(said: &[u8]) -> Option<(u8, u8, Block)> {
    let [profile, button, 0, kind, length, data @ ..] = said else {
        return None;
    };
    let mut block = [0; 7];
    block[0] = *kind;
    block[1] = *length;
    let there = usize::from((*length).min(MOST_DATA));
    for (to, from) in block.iter_mut().skip(2).zip(data.get(..there)?) {
        *to = *from;
    }
    Some((*profile, *button, block))
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [kind, length, a, b, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let other = |o| Some(KeyAction::Other(o));
    let known = match (kind, length) {
        (OFF, 0) => Some(KeyAction::Off),
        (MOUSE, 1) => match a {
            1 => mouse(MouseButton::Left),
            2 => mouse(MouseButton::Right),
            3 => mouse(MouseButton::Middle),
            4 => mouse(MouseButton::Back),
            5 => mouse(MouseButton::Forward),
            16 => mouse(MouseButton::WheelUp),
            17 => mouse(MouseButton::WheelDown),
            _ => None,
        },
        (KEY, 2) => KeyStroke::new(a, b).map(KeyAction::Key),
        (MEDIA, 2) => MediaKey::from_usage(u16::from_be_bytes([a, b])).map(KeyAction::Media),
        (DPI, 1) => match a {
            1 => function(MouseFunction::DpiUp),
            2 => function(MouseFunction::DpiDown),
            6 => function(MouseFunction::DpiNext),
            _ => other(OtherAction::Dpi),
        },
        (DPI, _) => other(OtherAction::Dpi),
        (REPEAT, _) => other(OtherAction::Repeat),
        (PROFILE_KIND, _) => other(OtherAction::Profile),
        (MACRO_TIMES..=MACRO_TOGGLE, _) => other(OtherAction::Macro),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

fn block(kind: u8, data: &[u8]) -> Block {
    let mut block = [kind, 0, 0, 0, 0, 0, 0];
    block[1] = u8::try_from(data.len()).unwrap_or(0);
    for (to, from) in block.iter_mut().skip(2).zip(data) {
        *to = *from;
    }
    block
}

/// The bytes that make a button do `change`.
fn encode(change: KeyChange) -> Option<Block> {
    Some(match change {
        KeyChange::Off => block(OFF, &[]),
        KeyChange::Mouse(button) => {
            let code = match button {
                MouseButton::Left => 1,
                MouseButton::Right => 2,
                MouseButton::Middle => 3,
                MouseButton::Back => 4,
                MouseButton::Forward => 5,
                MouseButton::WheelUp => 16,
                MouseButton::WheelDown => 17,
            };
            block(MOUSE, &[code])
        }
        // Modifiers alone nobody was seen to put on a button.
        KeyChange::Key(key) if key.usage() != 0 => block(KEY, &[key.modifiers(), key.usage()]),
        KeyChange::Media(key) => block(MEDIA, &key.usage().to_be_bytes()),
        KeyChange::Function(MouseFunction::DpiUp) => block(DPI, &[1]),
        KeyChange::Function(MouseFunction::DpiDown) => block(DPI, &[2]),
        KeyChange::Function(MouseFunction::DpiNext) => block(DPI, &[6]),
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
    })
}

fn can_go_back(block: Block) -> bool {
    may_do(block[0], block[1])
}

fn read_only(key: &RawKey) -> Option<&'static str> {
    if !writable(key.position) {
        Some(MAIN)
    } else if (MACRO_TIMES..=MACRO_TOGGLE).contains(&key.block[0]) {
        Some(PLAYS_MACRO)
    } else {
        (!can_go_back(key.block)).then_some(NO_WAY_BACK)
    }
}

/// What a button does where a hand can click it: the five of every model, not the DPI button. A click anywhere else does not count as one.
fn usable(key: &RawKey) -> KeyAction {
    if (LEFT..=5).contains(&key.position) {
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
    let Layout::Lamzu { vendor, product } = layout else {
        return false;
    };
    let Some(known) = super::models::that_is((vendor, product)) else {
        return false;
    };
    (1..=PROFILES).contains(&profile)
        && keys
            .iter()
            .map(|k| (k.layer, k.position))
            .eq(places(known).map(|(p, _)| (LAYER, p)))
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
    profile: u8,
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
            mouse: mouse(model),
            profile: 0,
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
            dialog.pending = Some(first_question(model));
        }
        dialog
    }

    /// `None` for a mouse that is not one of these.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        let known = mouse(model).is_some() || is_shared(model);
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

    /// Reads the profile in use, and then every button of it.
    fn look(&mut self) {
        self.raw.clear();
        self.pending = Some(Pending::question(PROFILE, &[0]));
    }

    fn ask_next(&mut self) {
        match self.asks.pop_front() {
            Some(button) => {
                let data = [self.profile, button, 0, 0xFF, 10];
                self.pending = Some(Pending::question(BUTTON, &data));
            }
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
        let known = self.mouse?;
        let raw = self.raw.clone();
        let layout = Layout::Lamzu {
            vendor: known.vendor,
            product: known.product,
        };
        let whole = is_whole(layout, self.profile, &raw);
        let offers = places(known).filter_map(|(position, name)| {
            let key = raw.iter().find(|k| k.position == position)?;
            let why = read_only(key).or((!whole).then_some(NO_WAY_BACK));
            Some(KeyOffer {
                position: position.into(),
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
            not_tried: (known.vendor, known.product) != THORN_V2,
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
                let mut now = reading.raw.iter();
                let now = now.find(|k| KeyPosition::from(k.position) == *position);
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
                    | KeyChange::Off => encode(*change),
                };
                let block = block.ok_or(NotChanged::NotPossible)?;
                if now.block != block {
                    self.writes.push_back(RawKey { block, ..*now });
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
        let [kind, length, data @ ..] = key.block;
        let mut report = vec![self.profile, key.position, 0, kind, length];
        report.extend(data.iter().take(usize::from(length)));
        self.pending = Some(Pending::change(BUTTON ^ ASKS, &report));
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

    fn take(&mut self, command: u16, said: &[u8]) {
        match command {
            PAIRED => {
                self.mouse = who(said);
                match self.mouse {
                    Some(_) => self.look(),
                    None => self.end(self.broken_off(ReadError::NotReported)),
                }
            }
            PROFILE => match (said.first(), self.mouse) {
                (Some(profile @ 1..=PROFILES), Some(known)) => {
                    self.profile = *profile;
                    self.asks = places(known).map(|(p, _)| p).collect();
                    self.ask_next();
                }
                // 0 is what is said of a mouse that sleeps.
                (Some(0), _) => self.end(self.broken_off(ReadError::NotConnected)),
                _ => self.end(self.broken_off(ReadError::NotReported)),
            },
            _ => {
                let Some((profile, button, block)) = kept(said) else {
                    return self.end(self.broken_off(ReadError::NotReported));
                };
                // The answer must be of the button that was asked, of the profile in use.
                let due = self.raw.len();
                let wanted = self
                    .mouse
                    .and_then(|m| places(m).nth(due))
                    .map(|(position, _)| position);
                if profile != self.profile || wanted != Some(button) {
                    return self.end(self.broken_off(ReadError::NotReported));
                }
                self.raw.push(RawKey {
                    layer: LAYER,
                    position: button,
                    block,
                });
                self.ask_next();
            }
        }
    }
}

impl KeyDialog for Buttons {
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
        let command = pending.command;
        let changes = command & ASKS == 0;
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            // Only what the mouse says afterwards counts. After one that it did not take the others are not sent.
            Heard::Value(_) if changes => self.write_next(),
            Heard::Busy | Heard::Refused if changes => {
                self.writes.clear();
                self.look();
            }
            Heard::Value(said) => self.take(command, &said),
            Heard::Busy => self.end(self.broken_off(ReadError::NotConnected)),
            Heard::Refused => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}
