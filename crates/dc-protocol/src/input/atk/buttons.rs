//! What the buttons of these mice do.
//!
//! | Protocol | A button | Where |
//! | --- | --- | --- |
//! | first | kind, two bytes about it, check byte | `60`, four bytes each |
//! | second | kind, modifiers, mouse button, key, 0 | `52` (82), five bytes each |
//!
//! In the first protocol a button that presses keys has them in a place of its own (`0100`, 32 bytes each): how many
//! events, three bytes for each, a check byte. A copy keeps those bytes too, so they can be put back.
//!
//! The left and the right button are read and never written; the guard refuses it. A button that plays a macro can get
//! something else: its macro stays in the mouse, and with its record it plays it again.
//!
//! Sources: `docs/input-id-audit.md`, "ATK, VXE and VGN", and `basis.rs`.

use std::collections::VecDeque;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

use super::basis::{Part, is_based, is_tried};
use super::battery::{first_identity, first_question, second_identity, who};
use super::series::{self, Series};
use super::talk::{
    Ask, Heard, Pending, SETTLE, SHORTCUT, WRITABLE_BUTTONS, check, shortcut_at, sums,
};
use super::{AT_BUTTONS, Identity, V2, V2_BUTTONS, V2_PIECE, identities, protocol};
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, add, differing, put};
use crate::input::{Exchange, Model, Plug};

mod bytes;

use bytes::{
    KEYS, MAIN, NAMES, NO_WAY_BACK, PRESSED, SECOND_MOUSE, ZERO_IS_DEFAULT, can_go_back, count,
    encode_first, encode_second, has_left, layout, loses_right, pressed, read_only, written,
};
pub(in crate::input) use bytes::{decode_first, decode_second, is_whole, plan};

/// These mice have one layer.
const LAYER: u8 = 0;
/// How many stored profiles they have.
const PROFILES: u8 = 4;
/// How often the buttons are read after a change, until the mouse says the new ones.
const ROUNDS: u8 = 3;
/// Whether `change` turns the wheel or scrolls sideways.
fn scrolls(change: KeyChange) -> bool {
    matches!(
        change,
        KeyChange::Mouse(MouseButton::WheelUp | MouseButton::WheelDown)
            | KeyChange::Function(MouseFunction::ScrollLeft | MouseFunction::ScrollRight)
    )
}

/// What a button of `model` can do to the mouse itself.
fn functions(model: &Model) -> Vec<MouseFunction> {
    let mut all = vec![
        MouseFunction::DpiNext,
        MouseFunction::DpiUp,
        MouseFunction::DpiDown,
    ];
    if series::of(model).is_none_or(Series::scrolls_by_button) {
        all.extend([MouseFunction::ScrollLeft, MouseFunction::ScrollRight]);
    }
    all
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change { new: RawKey, keys: Option<Vec<u8>> },
    Restore,
}

/// Reads the buttons, and changes them when that is its job.
pub struct Buttons {
    model: &'static Model,
    job: Job,
    /// The copy that the change or the way back is made with: its layout, profile, buttons and their keys.
    backup: Option<(Layout, u8, Vec<RawKey>, Vec<u8>)>,
    identity: Option<Identity>,
    profile: u8,
    /// The buttons and the keys they press, as they were read in this round.
    records: Vec<u8>,
    shortcuts: Vec<u8>,
    reads: VecDeque<Ask>,
    writes: VecDeque<Ask>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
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
            backup: backup.map(|b| {
                let (keys, bytes) = (b.keys().to_vec(), b.stored().to_vec());
                (b.layout(), b.profile(), keys, bytes)
            }),
            identity: None,
            profile: 0,
            records: Vec::new(),
            shortcuts: Vec::new(),
            reads: VecDeque::new(),
            writes: VecDeque::new(),
            asked: Vec::new(),
            rounds: 0,
            rest: false,
            pending: Some(Pending::new(first_question(model))),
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
        let second = protocol(model) == V2;
        let Layout::Atk { cid, mid, .. } = backup.layout() else {
            return Err(NotChanged::OtherDevice);
        };
        let mut places = 0..count(second, cid, mid);
        let position = places
            .find(|p| KeyPosition::from(*p) == position)
            .ok_or(NotChanged::NoSuchKey)?;
        let original = backup.block(position).ok_or(NotChanged::BadBackup)?;
        if !WRITABLE_BUTTONS.contains(&position) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        let (block, keys) = match change {
            KeyChange::Original if can_go_back(second, original) => {
                (original, keys_in(backup.stored(), position, original))
            }
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => {
                if series::of(model).is_some_and(|s| !s.scrolls_by_button()) && scrolls(change) {
                    return Err(NotChanged::NotPossible);
                }
                let bytes = if second {
                    encode_second(change).map(|block| (block, None))
                } else {
                    encode_first(change)
                };
                bytes.ok_or(NotChanged::NotPossible)?
            }
        };
        let new = RawKey {
            layer: LAYER,
            position,
            block,
        };
        Ok(Self::new(model, Job::Change { new, keys }, Some(backup)))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn second(&self) -> bool {
        protocol(self.model) == V2
    }

    fn behind(&self) -> bool {
        self.model.plug == Plug::Receiver
    }

    fn places(&self) -> std::ops::Range<u8> {
        let count = self.identity.map(|i| count(self.second(), i.cid, i.mid));
        0..count.unwrap_or(0)
    }

    /// The map as it was read in this round.
    fn raw(&self) -> Vec<RawKey> {
        let size = if self.second() { 5 } else { 4 };
        let places = self.places().zip(self.records.chunks_exact(size));
        places
            .map(|(position, bytes)| {
                let mut block = [0; 7];
                for (to, from) in block.iter_mut().zip(bytes) {
                    *to = *from;
                }
                if self.second() {
                    block = self.as_new(position, block);
                } else if block[0] == KEYS
                    && let Some(place) = place_of(&self.shortcuts, position)
                {
                    block[4..].copy_from_slice(&pressed(place));
                }
                RawKey {
                    layer: LAYER,
                    position,
                    block,
                }
            })
            .collect()
    }

    /// `block`, or what 0 stands for on a mouse that says it for a button that does what it did when it was new.
    fn as_new(&self, position: u8, block: Block) -> Block {
        let numbers = self.identity.map(|i| (i.cid, i.mid));
        if block != [0; 7] || !ZERO_IS_DEFAULT.iter().any(|m| Some(*m) == numbers) {
            return block;
        }
        if PRESSED.contains(&position) {
            [SECOND_MOUSE, 0, position, 0, 0, 0, 0]
        } else {
            [10, 0, 0, 0, 0, 0, 0]
        }
    }

    fn reading(&self) -> Option<KeyReading> {
        let identity = self.identity?;
        let (second, raw) = (self.second(), self.raw());
        let numbers = (identity.cid, identity.mid);
        let layout = layout(self.model, identity);
        // Without a whole copy nothing is changed.
        let whole = is_whole(layout, self.profile, &raw, &self.shortcuts);
        let decode = if second { decode_second } else { decode_first };
        let tried = |part| is_tried(second, numbers, part);
        let offer = |k: &RawKey| {
            let name = NAMES.get(usize::from(k.position))?;
            let why = read_only(second, k.position, k.block);
            Some(KeyOffer {
                position: k.position.into(),
                name: (*name).to_owned(),
                read_only: why.or((!whole).then_some(NO_WAY_BACK)).map(str::to_owned),
            })
        };
        Some(KeyReading {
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
            offers: raw.iter().filter_map(offer).collect(),
            depths: Vec::new(),
            limits: None,
            not_tried: !tried(Part::Buttons),
            layer_not_tried: false,
            layer_unsure: false,
            media_not_tried: tried(Part::Buttons) && !tried(Part::Keys),
            functions: functions(self.model),
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
            // See the same of the settings.
            kept: second || numbers != (1, 3),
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
            stored: self.shortcuts.clone(),
            name: String::new(),
        })
    }

    fn begin_round(&mut self) {
        self.records.clear();
        self.shortcuts.clear();
        let behind = self.behind();
        self.reads = if self.second() {
            let places = (V2_BUTTONS..V2_BUTTONS + 30).step_by(V2_PIECE.into());
            let buttons = places.map(|address| Ask::Memory { behind, address });
            std::iter::once(Ask::Config { behind })
                .chain(buttons)
                .collect()
        } else {
            let buttons = (AT_BUTTONS..AT_BUTTONS + 24).step_by(8);
            let buttons = buttons.map(|address| Ask::Read { address, length: 8 });
            let changed = self.places().filter(|p| WRITABLE_BUTTONS.contains(p));
            let keys = changed.flat_map(|p| {
                [0, 10].map(|at| Ask::Read {
                    address: shortcut_at(p).saturating_add(at),
                    length: 10,
                })
            });
            std::iter::once(Ask::Profile)
                .chain(buttons)
                .chain(keys)
                .collect()
        };
        self.go_on();
    }

    fn go_on(&mut self) {
        match self.reads.pop_front() {
            Some(ask) => self.pending = Some(Pending::new(ask)),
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
                Ok(writes) if writes.is_empty() => self.compare(reading),
                Ok(writes) => {
                    self.writes = writes.into();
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
        self.begin_round();
    }

    /// The map is read: what is to be written?
    fn decide(&mut self, reading: &KeyReading) -> Result<Vec<Ask>, NotChanged> {
        let (layout, profile, keys, bytes) = self.backup.clone().ok_or(NotChanged::BadBackup)?;
        if reading.layout.is_none() {
            return Err(NotChanged::NoWayBack);
        }
        if reading.layout != Some(layout) {
            return Err(NotChanged::OtherDevice);
        }
        if reading.map.profile != profile {
            return Err(NotChanged::OtherProfile);
        }
        let second = self.second();
        let writes: Vec<(RawKey, Option<Vec<u8>>)> = match self.job.clone() {
            Job::Read => Vec::new(),
            Job::Change { new, keys } => {
                let mut now = reading.raw.iter();
                let now = now.find(|k| k.position == new.position);
                let now = now.ok_or(NotChanged::NoSuchKey)?;
                if !can_go_back(second, now.block) {
                    return Err(NotChanged::NoWayBack);
                }
                self.asked.clone_from(&reading.raw);
                put(&mut self.asked, new);
                (now.block != new.block)
                    .then_some((new, keys))
                    .into_iter()
                    .collect()
            }
            Job::Restore => {
                let writes = plan(layout, &keys, &reading.raw).writes;
                self.asked = keys;
                let with_keys = |k: RawKey| (k, keys_in(&bytes, k.position, k.block));
                writes.into_iter().map(with_keys).collect()
            }
        };
        let mut after = reading.raw.clone();
        for (key, _) in &writes {
            put(&mut after, *key);
        }
        if !has_left(second, &after) {
            return Err(NotChanged::LeftClick);
        }
        if loses_right(second, &reading.raw, &after) {
            return Err(NotChanged::RightClick);
        }
        let asks = writes
            .into_iter()
            .map(|(key, keys)| self.reports(key, keys));
        let asks: Option<Vec<Vec<Ask>>> = asks.collect();
        asks.map(|a| a.concat()).ok_or(NotChanged::NotPossible)
    }

    /// The reports that set one button: the keys it presses first, so that it never points at others.
    fn reports(&self, key: RawKey, keys: Option<Vec<u8>>) -> Option<Vec<Ask>> {
        if self.second() {
            let [kind, a, b, c] = written(key.block)?;
            return Some(vec![Ask::SetButton {
                behind: self.behind(),
                button: [key.position, kind, a, b, c],
            }]);
        }
        let mut reports = Vec::new();
        for (piece, data) in [0, 10].into_iter().zip(keys.unwrap_or_default().chunks(10)) {
            reports.push(Ask::Write {
                address: shortcut_at(key.position).saturating_add(piece),
                data: data.to_vec(),
            });
        }
        reports.push(Ask::Write {
            address: AT_BUTTONS.saturating_add(u16::from(key.position).saturating_mul(4)),
            data: key.block.get(..4)?.to_vec(),
        });
        Some(reports)
    }

    fn write_next(&mut self) {
        match self.writes.pop_front() {
            Some(write) => self.pending = Some(Pending::new(write)),
            None => self.begin_round(),
        }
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

    /// Takes the value of `asked`.
    fn take(&mut self, asked: &Ask, value: Vec<u8>) {
        match asked {
            Ask::Online | Ask::Link => {
                let behind = self.behind();
                let next = if *asked == Ask::Online {
                    who(self.model)
                } else {
                    Ask::IdentityAt { behind }
                };
                match value.first() {
                    Some(1) => self.pending = Some(Pending::new(next)),
                    Some(0) => self.end(self.broken_off(ReadError::NotConnected)),
                    _ => self.end(self.broken_off(ReadError::NoReply)),
                }
            }
            Ask::Identity | Ask::Handshake | Ask::IdentityAt { .. } => {
                self.identity = if *asked == Ask::Identity {
                    first_identity(&value)
                } else if *asked == Ask::Handshake {
                    series::identity(&value)
                } else {
                    second_identity(&value)
                };
                let list = series::of(self.model).map_or(protocol(self.model), Series::bases);
                let based = |p| is_based(list, p);
                match self.identity {
                    None => self.end(self.broken_off(ReadError::NoReply)),
                    Some(i) if i.row(self.model).is_none() || !based(Part::Buttons) => {
                        self.end(self.broken_off(ReadError::NotReported));
                    }
                    Some(_) => self.begin_round(),
                }
            }
            Ask::Profile | Ask::Config { .. } => match value.first() {
                Some(profile) if *profile < PROFILES => {
                    self.profile = *profile;
                    self.go_on();
                }
                other => {
                    let raw = other.copied().unwrap_or(0).into();
                    self.end(self.broken_off(ReadError::InvalidValue {
                        what: "profile",
                        raw,
                    }));
                }
            },
            Ask::Read { address, .. } if *address >= shortcut_at(0) => {
                self.shortcuts.extend(value);
                self.go_on();
            }
            Ask::Read { .. } | Ask::Memory { .. } => {
                self.records.extend(value);
                self.go_on();
            }
            Ask::Battery
            | Ask::SetProfile(_)
            | Ask::Firmware
            | Ask::Range
            | Ask::SetRange { .. }
            | Ask::Write { .. }
            | Ask::BatteryAt { .. }
            | Ask::Charging { .. }
            | Ask::SetRate { .. }
            | Ask::SetStage { .. }
            | Ask::SetLift { .. }
            | Ask::SetStraight { .. }
            | Ask::SetMotion { .. }
            | Ask::SetRipple { .. }
            | Ask::SetSleep { .. }
            | Ask::SetDebounce { .. }
            | Ask::SetButton { .. } => self.go_on(),
        }
    }
}

/// The bytes of the keys that button `position` presses, in those of all buttons.
fn place_of(shortcuts: &[u8], position: u8) -> Option<&[u8]> {
    let n = usize::from(position.checked_sub(WRITABLE_BUTTONS.start)?);
    shortcuts.chunks_exact(SHORTCUT.into()).nth(n)
}

/// The keys to write with `block` when it presses some.
fn keys_in(shortcuts: &[u8], position: u8, block: Block) -> Option<Vec<u8>> {
    let place = place_of(shortcuts, position)?;
    (block[0] == KEYS).then(|| place.to_vec())
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if self.rest {
            self.rest = false;
            return Some(Exchange {
                frame: None,
                wait: SETTLE,
                read: false,
            });
        }
        let pending = self.pending.as_mut()?;
        let changes = pending.ask().is_change();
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
            Heard::Value(value) => self.take(pending.ask(), value),
            // It does not say which mouse of its series it is.
            Heard::Refused if *pending.ask() == Ask::Handshake => {
                self.identity = series::of(self.model).map(Series::unnamed);
                self.begin_round();
            }
            Heard::Refused | Heard::Silence => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}
