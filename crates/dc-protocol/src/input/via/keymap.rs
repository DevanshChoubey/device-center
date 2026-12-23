//! What the keys of a VIA keyboard do, in every layer.
//!
//! The map is read in pieces (`12`), one layer after the other and row by row. Where a key is in it depends on the
//! number of rows and columns, which the protocol does not tell: it comes from `boards`, by the USB ids. Those are not
//! unique. So before the map is believed, the first key of every row and of the next layers is asked for by its row and
//! column (`04`) and must be the same, and so must every key that is about to be changed. With another size they would
//! be other keys.
//!
//! A key is set with `05`, which keeps it at once. The answer repeats the change whether or not it was made, so the whole
//! map is read again. The commands that write a part of the map or all of it (`13`, `06`) are never sent.
//!
//! What is printed on a key is not known either. A key has the name of what it types in the first layer, with its row
//! and column, which never change.

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, OtherAction,
};

use super::boards::{self, Board};
use super::keycode::{can_write, decode, encode, label};
use super::{Ask, At, MOST, Outcome, PIECE, Question, version};
use crate::input::Exchange;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, differing};

/// The versions whose keys are changed: 9 and 12 were, by their owners; 13 has the same commands in
/// `qmk/qmk_firmware` 8994cbeb and juarendra/VIA-Arduino 17b5d097. Nobody shows a keyboard with 10 or 11.
const CHANGED: [u8; 3] = [9, 12, 13];
/// A map with more keys than this is not read.
const MOST_KEYS: usize = 4096;
/// The profile. There is only one.
const PROFILE: u8 = 0;

const VERSION: &str =
    "nobody showed that the keys of a keyboard with this version of VIA can be changed";
const NO_WAY_BACK: &str = "what this key does could not be put back later";

/// Whose map it is. All of it must fit before a stored one is written back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    ids: (u16, u16),
    version: u8,
    layers: u8,
    rows: u8,
    cols: u8,
}

impl Shape {
    fn layout(self) -> Layout {
        let Self {
            ids: (vendor, product),
            version,
            layers,
            rows,
            cols,
        } = self;
        Layout::Via {
            vendor,
            product,
            version,
            layers,
            rows,
            cols,
        }
    }

    fn of(layout: Layout) -> Option<Self> {
        let Layout::Via {
            vendor,
            product,
            version,
            layers,
            rows,
            cols,
        } = layout
        else {
            return None;
        };
        Some(Self {
            ids: (vendor, product),
            version,
            layers,
            rows,
            cols,
        })
    }

    /// How many places one layer has.
    fn places(self) -> usize {
        usize::from(self.rows).saturating_mul(usize::from(self.cols))
    }

    fn keys(self) -> usize {
        self.places().saturating_mul(usize::from(self.layers))
    }

    fn is_sound(self) -> bool {
        let size = |n: u8| (1..=MOST).contains(&n);
        [self.layers, self.rows, self.cols].into_iter().all(size)
            && self.places() <= 256
            && self.keys() <= MOST_KEYS
    }

    /// The layer and the place in it of the key at `index` in the map.
    fn key(self, index: usize) -> Option<(u8, u8)> {
        let places = self.places();
        let layer = u8::try_from(index.checked_div(places)?).ok()?;
        let place = u8::try_from(index.checked_rem(places)?).ok()?;
        (layer < self.layers).then_some((layer, place))
    }

    /// The layer, row and column of the key at `index` in the map.
    fn at(self, index: usize) -> Option<At> {
        let (layer, place) = self.key(index)?;
        let row = place.checked_div(self.cols)?;
        Some([layer, row, place.checked_rem(self.cols)?])
    }

    fn index(self, key: &RawKey) -> usize {
        let before = self.places().saturating_mul(usize::from(key.layer));
        before.saturating_add(usize::from(key.position))
    }

    fn position(self, key: &RawKey) -> KeyPosition {
        KeyPosition(u16::try_from(self.index(key)).unwrap_or(u16::MAX))
    }

    /// The keys that show whether the size is right: the first of every row, then of every other layer.
    fn proof(self) -> Vec<usize> {
        let rows = (0..usize::from(self.rows)).map(|r| r.saturating_mul(usize::from(self.cols)));
        let layers = (1..usize::from(self.layers)).map(|l| l.saturating_mul(self.places()));
        rows.chain(layers).collect()
    }
}

fn block(code: u16) -> Block {
    let [high, low] = code.to_be_bytes();
    [high, low, 0, 0, 0, 0, 0]
}

/// The code of a key, when the rest is empty.
fn code(block: Block) -> Option<u16> {
    match block {
        [high, low, 0, 0, 0, 0, 0] => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}

fn may_write(block: Block) -> bool {
    code(block).is_some_and(can_write)
}

/// Whether these are all the keys of the keyboard `layout` names.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    let Some(shape) = Shape::of(layout).filter(|s| s.is_sound()) else {
        return false;
    };
    let have = keys.iter().map(|k| Some((k.layer, k.position)));
    profile == PROFILE
        && have.eq((0..shape.keys()).map(|i| shape.key(i)))
        && keys.iter().all(|k| code(k.block).is_some())
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(layout: Layout, backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let (writes, left): (Vec<_>, Vec<_>) = differing(backup, current)
        .into_iter()
        .partition(|k| may_write(k.block));
    let shape = Shape::of(layout);
    RestorePlan {
        writes,
        left_out: shape.map_or_else(Vec::new, |s| left.iter().map(|k| s.position(k)).collect()),
    }
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    /// The key at this index gets this code.
    Change(usize, Block),
    Restore,
}

/// Where the dialog stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    Layers,
    Map,
    /// Which of the keys that show the size.
    Proof(usize),
    /// Which of the writes.
    Write(usize),
}

/// Reads the keys, and changes them when that is its job.
#[derive(Debug)]
pub(in crate::input) struct Keys {
    job: Job,
    ids: (u16, u16),
    board: Board,
    /// Of the backup.
    backup: Option<(Layout, Vec<RawKey>)>,
    version: u8,
    shape: Option<Shape>,
    step: Step,
    question: Option<Question>,
    /// The map as far as it is read.
    bytes: Vec<u8>,
    /// The map before the change.
    raw: Vec<RawKey>,
    proof: Vec<usize>,
    /// What every key should do in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(job: Job, ids: (u16, u16), backup: Option<&KeyBackup>) -> Option<Self> {
        Some(Self {
            job,
            ids,
            board: boards::find(ids)?,
            backup: backup.map(|b| (b.layout(), b.keys().to_vec())),
            version: 0,
            shape: None,
            step: Step::Version,
            question: Some(Question::new(Ask::Version)),
            bytes: Vec::new(),
            raw: Vec::new(),
            proof: Vec::new(),
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
            outcome: None,
        })
    }

    /// Reads the keyboard with these USB ids; `None` when its size is not known.
    pub(in crate::input) fn read(ids: (u16, u16)) -> Option<Self> {
        Self::new(Job::Read, ids, None)
    }

    pub(in crate::input) fn change(
        backup: &KeyBackup,
        KeyPosition(position): KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let shape = Shape::of(backup.layout()).ok_or(NotChanged::OtherDevice)?;
        let index = usize::from(position);
        let (_, place) = shape.key(index).ok_or(NotChanged::NoSuchKey)?;
        let original = backup.keys().get(index).ok_or(NotChanged::BadBackup)?;
        if !may_write(original.block) {
            return Err(NotChanged::NoWayBack);
        }
        let new = if change == KeyChange::Original {
            original.block
        } else {
            block(encode(change).ok_or(NotChanged::NotPossible)?)
        };
        let keys = Self::new(Job::Change(index, new), shape.ids, Some(backup));
        keys.filter(|k| k.board.has(usize::from(place)))
            .ok_or(NotChanged::NoSuchKey)
    }

    pub(in crate::input) fn restore(backup: &KeyBackup) -> Option<Self> {
        let shape = Shape::of(backup.layout())?;
        Self::new(Job::Restore, shape.ids, Some(backup))
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    fn end(&mut self, outcome: KeyOutcome) -> Option<Ask> {
        self.outcome = Some(outcome);
        None
    }

    fn fail(&mut self, error: ReadError) -> Option<Ask> {
        self.end(self.broken_off(error))
    }

    /// Takes in what came of the last question, and says what is next.
    fn after(&mut self, outcome: &Outcome) -> Option<Ask> {
        if let Step::Write(index) = self.step {
            // Whatever it says to a change, only the map counts.
            return self.write(index.saturating_add(1));
        }
        let values = match outcome {
            Outcome::Values(values) => values.as_slice(),
            Outcome::Refused => return self.fail(ReadError::NotReported),
            Outcome::Silent => return self.fail(ReadError::NoReply),
        };
        match self.step {
            Step::Version => {
                let Some(version) = version(outcome) else {
                    return self.fail(ReadError::ModelNotRecognised);
                };
                self.version = version;
                self.step = Step::Layers;
                Some(Ask::Layers)
            }
            Step::Layers => self.take_layers(values.first().copied().unwrap_or(0)),
            Step::Map => {
                let left = self.left();
                let taken = values.iter().take(left.min(usize::from(PIECE)));
                self.bytes.extend(taken);
                self.piece()
            }
            Step::Proof(index) => {
                let shown = self.proof.get(index).and_then(|i| self.raw.get(*i));
                let shown = shown.and_then(|k| code(k.block));
                let said = values.first_chunk().map(|c| u16::from_be_bytes(*c));
                if shown.is_none() || shown != said {
                    // Its size is another one.
                    return self.fail(ReadError::ModelNotRecognised);
                }
                self.prove(index.saturating_add(1))
            }
            Step::Write(_) => None,
        }
    }

    fn take_layers(&mut self, layers: u8) -> Option<Ask> {
        let shape = Shape {
            ids: self.ids,
            version: self.version,
            layers,
            rows: self.board.rows,
            cols: self.board.cols,
        };
        if !shape.is_sound() {
            return self.fail(ReadError::InvalidValue {
                what: "number of layers",
                raw: layers.into(),
            });
        }
        let other = |(layout, _): &(Layout, Vec<RawKey>)| *layout != shape.layout();
        if self.backup.as_ref().is_some_and(other) || self.job != Job::Read && !self.changes() {
            return self.end(KeyOutcome::Refused(NotChanged::OtherDevice));
        }
        self.shape = Some(shape);
        self.read_map()
    }

    /// Whether this version's keys are changed.
    fn changes(&self) -> bool {
        CHANGED.contains(&self.version)
    }

    fn read_map(&mut self) -> Option<Ask> {
        self.bytes.clear();
        self.step = Step::Map;
        self.piece()
    }

    /// How many bytes of the map are still to be read.
    fn left(&self) -> usize {
        let all = self.shape.map_or(0, |s| s.keys().saturating_mul(2));
        all.saturating_sub(self.bytes.len())
    }

    /// The next part of the map.
    fn piece(&mut self) -> Option<Ask> {
        let left = self.left();
        if left == 0 {
            return self.map_is_read();
        }
        let from = u16::try_from(self.bytes.len()).ok()?;
        let count = u8::try_from(left).unwrap_or(PIECE).min(PIECE);
        Some(Ask::Keys(from, count))
    }

    fn map_is_read(&mut self) -> Option<Ask> {
        let shape = self.shape?;
        let (codes, _) = self.bytes.as_chunks::<2>();
        let keys = codes.iter().enumerate().filter_map(|(index, code)| {
            let (layer, position) = shape.key(index)?;
            Some(RawKey {
                layer,
                position,
                block: block(u16::from_be_bytes(*code)),
            })
        });
        self.raw = keys.collect();
        if self.wrote {
            return self.compare(shape);
        }
        if let Err(why) = self.decide() {
            return self.end(KeyOutcome::Refused(why));
        }
        self.proof = shape.proof();
        let changed = self.writes.iter().map(|k| shape.index(k));
        self.proof.extend(changed);
        self.prove(0)
    }

    /// What is to be written, from what the keys do now.
    fn decide(&mut self) -> Result<(), NotChanged> {
        self.asked.clone_from(&self.raw);
        match self.job {
            Job::Read => {}
            Job::Change(index, new) => {
                let now = self.asked.get_mut(index).ok_or(NotChanged::NoSuchKey)?;
                if now.block != new {
                    if !may_write(now.block) {
                        return Err(NotChanged::NoWayBack);
                    }
                    now.block = new;
                    self.writes.push(*now);
                }
            }
            Job::Restore => {
                if let Some((layout, keys)) = &self.backup {
                    self.writes = plan(*layout, keys, &self.raw).writes;
                    self.asked.clone_from(keys);
                }
            }
        }
        Ok(())
    }

    fn prove(&mut self, index: usize) -> Option<Ask> {
        let shape = self.shape?;
        let Some(key) = self.proof.get(index) else {
            return if self.writes.is_empty() {
                self.compare(shape)
            } else {
                self.write(0)
            };
        };
        self.step = Step::Proof(index);
        shape.at(*key).map(Ask::Key)
    }

    fn write(&mut self, index: usize) -> Option<Ask> {
        let shape = self.shape?;
        let Some(key) = self.writes.get(index) else {
            return self.read_map();
        };
        let ask = shape
            .at(shape.index(key))
            .zip(code(key.block))
            .map(|(at, code)| Ask::SetKey(at, code));
        self.step = Step::Write(index);
        self.wrote = true;
        ask
    }

    fn compare(&mut self, shape: Shape) -> Option<Ask> {
        let wrong: Vec<_> = differing(&self.asked, &self.raw)
            .iter()
            .map(|k| shape.position(k))
            .collect();
        let reading = self.reading(shape);
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        })
    }

    fn reading(&self, shape: Shape) -> KeyReading {
        let action = |k: &RawKey| {
            let unknown = KeyAction::Other(OtherAction::Unknown);
            code(k.block).map_or(unknown, |c| decode(c, self.version))
        };
        let there = |k: &&RawKey| self.board.has(usize::from(k.position));
        let keys = || self.raw.iter().filter(there);
        let offer = |k: &RawKey| KeyOffer {
            position: shape.position(k),
            name: self.name(shape, k),
            read_only: if self.changes() {
                (!may_write(k.block)).then(|| NO_WAY_BACK.to_owned())
            } else {
                Some(VERSION.to_owned())
            },
        };
        KeyReading {
            layout: self.changes().then(|| shape.layout()),
            map: KeyMap {
                profile: PROFILE,
                keys: keys()
                    .map(|k| KeyBinding {
                        position: shape.position(k),
                        action: action(k),
                    })
                    .collect(),
            },
            offers: keys().map(offer).collect(),
            depths: Vec::new(),
            limits: None,
            raw: self.raw.clone(),
        }
    }

    /// Layers, rows and columns are counted from 1 here.
    fn name(&self, shape: Shape, key: &RawKey) -> String {
        let count = |n: u8| u16::from(n).saturating_add(1);
        let [_, row, col] = shape.at(shape.index(key)).unwrap_or_default();
        let place = format!(
            "Layer {}, row {}, column {}",
            count(key.layer),
            count(row),
            count(col)
        );
        let first = self.raw.get(usize::from(key.position));
        let first = first.and_then(|k| code(k.block));
        match first.and_then(|c| label(decode(c, self.version))) {
            Some(label) => format!("{place}: {label}"),
            None => place,
        }
    }

    fn done(&mut self, outcome: &Outcome) {
        self.question = self.after(outcome).map(Question::new);
        if self.question.is_none() && self.outcome.is_none() {
            // It cannot come here: every end has an outcome.
            self.fail(ReadError::NotReported);
        }
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            if let Some(exchange) = self.question.as_mut()?.next() {
                return Some(exchange);
            }
            self.done(&Outcome::Silent);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let outcome = self.question.as_mut().and_then(|q| q.answer(report));
        if let Some(outcome) = outcome {
            self.done(&outcome);
        }
    }

    fn outcome(&self) -> KeyOutcome {
        let unfinished = || self.broken_off(ReadError::NotReadYet);
        self.outcome.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
