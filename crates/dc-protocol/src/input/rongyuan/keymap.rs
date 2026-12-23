//! What the keys of a `RongYuan` keyboard do, only on its cable. The models in `boards` are read. Only the
//! `MonsGeek` FUN60 Ultra with model id 2307 is changed.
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
//! Of several changes only the last says that they are to be stored. Until it arrives nothing is used or stored,
//! so a restore that is broken off changes nothing.
//!
//! Setting depths (`65`) stays on [`super::NEVER_SENT`]. Sources, and what is missing:
//! `docs/research/input/remapping.md`.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    OtherAction,
};

use super::wire::{GET_PROFILE as PROFILE, INFO, packet, packet_with};
use super::{REPORT, magnetic, model_id};
use crate::input::guard::Frame;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, add, differing, put};
use crate::input::{Exchange, Family, Model};

mod boards;

use boards::{BOARDS, Board, Place};

pub(super) const KEYS: u8 = 0x8A;
pub(super) const SET: u8 = 0x0A;

/// The model id of the one keyboard that is changed.
const FUN60_ULTRA: u32 = 2307;
/// The firmware versions it is changed with: those of the one that was tried, 3.06, up to the next change of units.
const TRIED: std::ops::Range<u16> = 0x0300..0x0500;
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
/// And when it was busy, or stores something, which takes it about a quarter of a second.
const BUSY: Duration = Duration::from_millis(350);

const READ_ONLY: &str = "no second source changed the keys of this keyboard";
const FN: &str = "the Fn key always stays the Fn key";

/// The places of a model.
fn board(id: u32) -> Option<&'static Board> {
    BOARDS.iter().find(|b| b.ids.contains(&id))
}

impl Board {
    /// Every key in the order it is shown, Fn last.
    fn keys(&self) -> impl Iterator<Item = Place> + use<> {
        let places = self.places;
        let all = places.iter().flat_map(|p| p.iter().copied());
        all.chain([(self.fn_key, "Fn")])
    }

    fn can_change(&self, position: u8) -> bool {
        self.ids.contains(&FUN60_ULTRA)
            && position != self.fn_key
            && self.keys().any(|k| k.0 == position)
    }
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
                && d == LAYER
                && bytes == packet_with(KEYS, [a, b, c, d])
        }
        magnetic::TABLE => {
            magnetic::is_ours(a, c)
                && b == 1
                && d == 0
                && bytes == packet_with(magnetic::TABLE, [a, b, c, d])
        }
        SET => {
            let value = [v0, v1, v2, v3];
            a < PROFILES
                && board(FUN60_ULTRA).is_some_and(|k| k.can_change(b))
                && can_write(value)
                && bytes == set_key(a, b, store == 1, value)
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
}

/// The page at `index`, in the order they are read.
fn page(index: usize) -> Option<Page> {
    let keys = (0..PAGES).map(Page::Keys);
    let modes = (0..magnetic::MODE.1).map(Page::Mode);
    let depths = (0..magnetic::DEPTH.1).map(Page::Depth);
    keys.chain(modes).chain(depths).nth(index)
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
        [0, held @ 0xE0..=0xE7, usage, 0] => {
            KeyStroke::new(modifier(held), usage).filter(|_| usage != 0)
        }
        [3, 0, low, high] => {
            let key = MediaKey::from_usage(u16::from_le_bytes([low, high]));
            return key.map_or(unknown, KeyAction::Media);
        }
        [9, ..] => return KeyAction::Other(OtherAction::Macro),
        [0x0A, 1, 0, 0] => return KeyAction::Other(OtherAction::Layer),
        // A mouse button among them: the sources number those differently.
        _ => None,
    };
    stroke.map_or(unknown, KeyAction::Key)
}

/// The bytes for `change`; `None` when a key cannot do it, or for the original, which is in the backup. A key holds
/// one modifier at most.
fn encode(change: KeyChange) -> Option<[u8; 4]> {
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
        KeyChange::Key(_) | KeyChange::Mouse(_) | KeyChange::Original => return None,
    })
}

/// Whether these bytes may be written: what a person can choose. Never a macro.
fn can_write(value: [u8; 4]) -> bool {
    match decode(value) {
        KeyAction::Off | KeyAction::Key(_) | KeyAction::Media(_) => true,
        KeyAction::Mouse(_) | KeyAction::Other(_) => false,
    }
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

/// Whether these are all the keys of one profile of a FUN60 Ultra.
pub(in crate::input) fn is_whole(profile: u8, keys: &[RawKey]) -> bool {
    let Some(board) = board(FUN60_ULTRA) else {
        return false;
    };
    let have = keys.iter().map(|k| (k.layer, k.position));
    profile < PROFILES
        && have.eq(board.keys().map(|k| (LAYER, k.0)))
        && keys.iter().all(|k| value(k.block).is_some())
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mut plan = RestorePlan {
        writes: Vec::new(),
        left_out: Vec::new(),
    };
    let board = board(FUN60_ULTRA);
    for key in differing(backup, current) {
        if board.is_some_and(|b| b.can_change(key.position)) && may_write(key.block) {
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    plan
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change { new: RawKey },
    Restore { backup: Vec<RawKey> },
}

/// Where the dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which model and firmware it is.
    Info,
    /// Which profile is in use, before the page at this index, or after the last.
    Profile(usize),
    /// The page at this index.
    Page(usize),
    /// Which of the writes.
    Write(usize),
    Done,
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
    /// The answer before this one.
    last: Vec<u8>,
    blocks: Vec<u8>,
    modes: Vec<u8>,
    depths: Vec<u8>,
    /// What every key should do in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    /// Whether the write went out that stores them.
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(model: &'static Model, job: Job, profile: Option<u8>) -> Self {
        Self {
            model,
            job,
            step: Step::Info,
            tries: 0,
            board: None,
            firmware: 0,
            profile,
            last: Vec::new(),
            blocks: Vec::new(),
            modes: Vec::new(),
            depths: Vec::new(),
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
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
        let board = board(FUN60_ULTRA).ok_or(NotChanged::Model)?;
        let KeyPosition(position) = position;
        if position == board.fn_key {
            return Err(NotChanged::ReadOnly(FN));
        }
        if !board.can_change(position) {
            return Err(NotChanged::NoSuchKey);
        }
        let original = backup.block(position).ok_or(NotChanged::BadBackup)?;
        if !may_write(original) {
            return Err(NotChanged::NoWayBack);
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
        Ok(Self::new(
            model,
            Job::Change { new },
            Some(backup.profile()),
        ))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        let keys = backup.keys().to_vec();
        let profile = Some(backup.profile());
        Self::new(model, Job::Restore { backup: keys }, profile)
    }

    /// How many pages are read: the depths only for a reading.
    fn pages(&self) -> usize {
        let depths = if self.job == Job::Read {
            magnetic::DEPTH.1
        } else {
            0
        };
        [PAGES, magnetic::MODE.1, depths]
            .iter()
            .fold(0, |sum, n| sum.saturating_add(usize::from(*n)))
    }

    /// The report of this step.
    fn question(&self) -> Option<Vec<u8>> {
        let profile = self.profile.unwrap_or(0);
        let table = |table: u8, page: u8| packet_with(magnetic::TABLE, [table, 1, page, 0]);
        Some(match self.step {
            Step::Info => packet(INFO, 0),
            Step::Profile(_) => packet(PROFILE, MARK),
            Step::Page(index) => match page(index)? {
                Page::Keys(page) => packet_with(KEYS, [profile, PAGE, page, LAYER]),
                Page::Depth(page) => table(magnetic::DEPTH.0, page),
                Page::Mode(page) => table(magnetic::MODE.0, page),
            },
            Step::Write(index) => {
                let key = self.writes.get(index)?;
                let last = index.saturating_add(1) == self.writes.len();
                set_key(profile, key.position, last, value(key.block)?)
            }
            Step::Done => return None,
        })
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

    /// The round of pages, from the first.
    fn read_pages(&mut self) {
        self.blocks.clear();
        self.modes.clear();
        self.depths.clear();
        self.go_to(Step::Profile(0));
    }

    fn take_info(&mut self, report: &[u8]) {
        if let Some(&[.., low, high]) = report.first_chunk::<9>() {
            self.firmware = u16::from_le_bytes([low, high]);
        }
        self.board = model_id(report).and_then(|id| Some((board(id)?, id)));
        // A model whose places, or a firmware whose units, were not seen on a real one is asked nothing more.
        let Some((_, id)) = self
            .board
            .filter(|_| magnetic::FIRMWARE.contains(&self.firmware))
        else {
            return self.fail(ReadError::ModelNotRecognised);
        };
        if self.job == Job::Read || (id == FUN60_ULTRA && TRIED.contains(&self.firmware)) {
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
        match page(index) {
            Some(Page::Keys(_)) => self.blocks.extend(report),
            Some(Page::Depth(_)) => self.depths.extend(report),
            Some(Page::Mode(_)) => self.modes.extend(report),
            None => {}
        }
        self.go_to(Step::Profile(index.saturating_add(1)));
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
        mode.is_some_and(|m| magnetic::is_plain(*m))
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
        if !self.wrote {
            match self.job.clone() {
                Job::Read => {}
                Job::Change { new } => {
                    self.asked.clone_from(&raw);
                    put(&mut self.asked, new);
                    self.writes = differing(&self.asked, &raw);
                    let now = raw.iter().find(|k| k.position == new.position);
                    let lost = !now.is_some_and(|k| may_write(k.block));
                    if !self.writes.is_empty() && (lost || !self.is_plain(new.position)) {
                        return self.end(KeyOutcome::Refused(NotChanged::NoWayBack));
                    }
                }
                Job::Restore { backup } => {
                    self.writes = plan(&backup, &raw).writes;
                    self.asked = backup;
                }
            }
            if !self.writes.is_empty() {
                return self.go_to(Step::Write(0));
            }
        }
        match self.reading(board, id, profile, raw) {
            Ok(reading) => self.compare(reading),
            Err(error) => self.fail(error),
        }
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

    fn reading(
        &self,
        board: &Board,
        id: u32,
        profile: u8,
        raw: Vec<RawKey>,
    ) -> Result<KeyReading, ReadError> {
        let changes = id == FUN60_ULTRA && TRIED.contains(&self.firmware);
        let action = |k: &RawKey| match value(k.block) {
            Some(value) if self.is_plain(k.position) => decode(value),
            Some(_) => KeyAction::Other(OtherAction::ByPress),
            None => KeyAction::Other(OtherAction::Unknown),
        };
        let mut depths = Vec::new();
        if self.job == Job::Read {
            for (place, _) in board.keys() {
                let depth = magnetic::depth(place, self.firmware, &self.depths, &self.modes)?;
                depths.extend(depth);
            }
        }
        let offer = |(place, name): Place| KeyOffer {
            position: KeyPosition(place),
            name: name.to_owned(),
            read_only: if place == board.fn_key {
                Some(FN.to_owned())
            } else {
                (!changes).then(|| READ_ONLY.to_owned())
            },
        };
        Ok(KeyReading {
            layout: changes.then_some(Layout::Fun60Ultra),
            map: KeyMap {
                profile,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: KeyPosition(k.position),
                        action: action(k),
                    })
                    .collect(),
            },
            offers: board.keys().map(offer).collect(),
            depths,
            limits: (id == FUN60_ULTRA).then_some(magnetic::LIMITS),
            raw,
        })
    }

    /// Whether `report` can be the answer to this step's question: not the question itself, and for a page not the
    /// answer before, not the FF of older boards, and not a page where a whole block of keys does nothing.
    fn is_answer(&self, report: &[u8]) -> bool {
        let asked = self.question().unwrap_or_default();
        let new = report.len() == REPORT && report.first_chunk::<8>() != asked.first_chunk();
        match self.step {
            Step::Info => new && report.first() == Some(&INFO),
            Step::Profile(_) => new && report.first() == Some(&PROFILE),
            Step::Page(index) => {
                let empty = matches!(page(index), Some(Page::Keys(0..=4)))
                    && report.iter().all(|b| *b == 0);
                new && report != self.last && !empty && report.iter().any(|b| *b != 0xFF)
            }
            Step::Write(_) | Step::Done => false,
        }
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        let question = self.question()?;
        let Ok(frame) = Frame::new(Family::RongYuan, question) else {
            self.fail(ReadError::FeatureNotOnModel);
            return None;
        };
        if let Step::Write(index) = self.step {
            // A write is not answered, and is never sent twice.
            let next = index.saturating_add(1);
            let last = next == self.writes.len();
            if last {
                self.wrote = true;
                self.read_pages();
            } else {
                self.go_to(Step::Write(next));
            }
            return Some(Exchange {
                frame: Some(frame),
                wait: if last { BUSY } else { WAIT },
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
                self.fail(ReadError::NoReply);
            }
            return;
        }
        match self.step {
            Step::Info => self.take_info(report),
            Step::Profile(next) => {
                let profile = report.get(1).copied().unwrap_or(u8::MAX);
                self.take_profile(next, profile);
            }
            Step::Page(index) => self.take_page(index, report),
            Step::Write(_) | Step::Done => {}
        }
        self.last = report.to_vec();
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
