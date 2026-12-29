//! What the keys of a VIA keyboard do, in every layer.
//!
//! The map is read in pieces (`12`), one layer after the other and row by row. Where a key is in it depends on the
//! number of rows and columns, which VIA does not tell: it comes from `boards`, by the USB ids, or from a Vial keyboard
//! itself. USB ids are not unique. So before the map is believed, the first key of every row and of the next layers is asked for by its row and
//! column (`04`) and must be the same, and so must every key that is about to be changed. With another size they would
//! be other keys. Where even that leaves another size possible ([`super::size`]), only the keys that are the same with
//! both are changed: as a rule those of the first layer.
//!
//! A key is set with `05`, which keeps it at once. The answer repeats the change whether or not it was made, so the whole
//! map is read again. When it then shows that another key was changed, nothing more is sent. The commands that write a part of the map or all of it (`13`, `06`) are never sent.
//!
//! What is printed on a key is not known either. A key has the name of what it types in the first layer, with its row
//! and column, which never change.

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, MoreKeys, OtherAction,
};
use dc_core::layers::{self, KeyLayers, asked};

use super::boards::{self, Board};
use super::he;
use super::keycode::{LAYERS_SINCE, can_write, decode, encode, functions, is_for_computer, label};
use super::size::{self, Map, Question as Edge};
use super::vial::{self, Part};
use super::{Ask, At, MOST, Outcome, PIECE, Question, letters, version};
use crate::input::Exchange;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawDepth, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, differing};

/// Keyboards whose owner changed a key and read it back: a Keychron K3 Pro (puppe1990/keychron-control 068ecf25,
/// `README.md` L15-L16 and L56). For every other one two separate sources say how: for all versions spoken here the VIA
/// app has one way (the-via/app f97a6738, `src/utils/keyboard-api.ts` L249-L268), and Remap, which is not from it, has
/// the same (`src/services/hid/Commands.ts`; below 12 in an edition of its own, `src/actions/hid.action.ts` L340-L346).
const SEEN: [(u16, u16); 1] = [(0x3434, 0x0230)];
/// From this version on, a place outside the matrix is asked for.
const CHECKS: u8 = 12;
/// The version of VIA that every Vial keyboard says it has.
const VIAL: u8 = 9;
/// The version whose numbers its keys have.
const VIALS: u8 = 12;
/// A map with more keys than this is not read.
const MOST_KEYS: usize = 4096;
/// The profile. What the keys do is the same in all.
const PROFILE: u8 = 0;

const NOT_CERTAIN: &str = "this keyboard does not show for certain where it keeps this key, so a change could reach \
                           another one";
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

    fn index_of(self, [layer, row, col]: At) -> Option<usize> {
        let position = row.checked_mul(self.cols)?.checked_add(col)?;
        Some(self.index(&RawKey {
            layer,
            position,
            block: Block::default(),
        }))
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

/// The number of the plain key that a key types, and `None` when it does something else, also with others held.
pub(super) fn plain_code(key: &RawKey) -> Option<u8> {
    let code = u8::try_from(code(key.block)?).ok()?;
    match decode(code.into(), 0) {
        KeyAction::Key(_) => Some(code),
        KeyAction::Mouse(_)
        | KeyAction::Media(_)
        | KeyAction::Function(_)
        | KeyAction::Off
        | KeyAction::Other(_) => None,
    }
}

fn may_write(block: Block) -> bool {
    code(block).is_some_and(can_write)
}

/// Whether these are all the keys of the keyboard `layout` names.
///
/// `magnetic` and `depths` say how magnetic keys react; on others `magnetic` has their pairs, or nothing.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    magnetic: &[u8],
    depths: &[RawDepth],
) -> bool {
    let Some(shape) = Shape::of(layout).filter(|s| s.is_sound()) else {
        return false;
    };
    let have = keys.iter().map(|k| Some((k.layer, k.position)));
    let beside = if letters::is(shape.ids) {
        profile == PROFILE && depths.is_empty() && letters::is_whole(magnetic)
    } else {
        he::is_whole(
            shape.ids,
            (shape.rows, shape.cols),
            profile,
            magnetic,
            depths,
        )
    };
    beside
        && have.eq((0..shape.keys()).map(|i| shape.key(i)))
        && keys.iter().all(|k| code(k.block).is_some())
}

/// The USB ids of the keyboard that `layout` names.
pub(in crate::input) fn ids(layout: Layout) -> Option<(u16, u16)> {
    Shape::of(layout).map(|s| s.ids)
}

/// The place of a key, counted through all layers.
pub(in crate::input) fn position(layout: Layout, key: &RawKey) -> KeyPosition {
    Shape::of(layout).map_or(key.position.into(), |shape| shape.position(key))
}

/// The version whose numbers the keys of such a keyboard have. One that is not in the list and says 9 speaks Vial, which has the new ones.
fn codes_of(shape: Shape) -> u8 {
    if shape.version == VIAL && boards::find(shape.ids).is_none() {
        VIALS
    } else {
        shape.version
    }
}

/// What these keys do, in every layer.
pub(in crate::input) fn changed(layout: Layout, keys: &[RawKey]) -> Vec<KeyBinding> {
    let version = Shape::of(layout).map_or(0, codes_of);
    let action = |block| {
        let unknown = KeyAction::Other(OtherAction::Unknown);
        code(block).map_or(unknown, |c| decode(c, version))
    };
    let binding = |k: &RawKey| KeyBinding {
        position: position(layout, k),
        action: action(k.block),
    };
    keys.iter().map(binding).collect()
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(layout: Layout, backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let (writes, left): (Vec<_>, Vec<_>) = differing(backup, current)
        .into_iter()
        .partition(|k| may_write(k.block));
    let shape = Shape::of(layout);
    RestorePlan {
        writes,
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: shape.map_or_else(Vec::new, |s| left.iter().map(|k| s.position(k)).collect()),
    }
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    /// The key at this index gets this code, and whether that is its original.
    Change(usize, Block, bool),
    Restore,
}

/// Where the dialog stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    /// The definition of a Vial keyboard.
    Vial(Part),
    Layers,
    Map,
    /// Which of the questions that show where the matrix ends.
    Edge(usize),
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
    /// `None` until a keyboard that is not in the list told its own.
    board: Option<Board>,
    /// The packed definition of a Vial keyboard as far as it is read, and its length.
    packed: (Vec<u8>, u16),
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
    edges: Vec<Edge>,
    /// Whether it is certain which key each one is.
    certain: Vec<bool>,
    /// Whether it is decided what is written.
    decided: bool,
    /// What every key should do in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    wrote: bool,
    /// How many of the writes went out.
    sent: usize,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    fn new(job: Job, ids: (u16, u16), backup: Option<&KeyBackup>) -> Self {
        Self {
            job,
            ids,
            board: boards::find(ids),
            packed: (Vec::new(), 0),
            backup: backup.map(|b| (b.layout(), b.keys().to_vec())),
            version: 0,
            shape: None,
            step: Step::Version,
            question: Some(Question::new(Ask::Version)),
            bytes: Vec::new(),
            raw: Vec::new(),
            proof: Vec::new(),
            edges: Vec::new(),
            certain: Vec::new(),
            decided: false,
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
            sent: 0,
            outcome: None,
        }
    }

    /// The USB ids of the keyboard it is about.
    pub(in crate::input) fn ids(&self) -> (u16, u16) {
        self.ids
    }

    /// Reads the keyboard with these USB ids.
    pub(in crate::input) fn read(ids: (u16, u16)) -> Self {
        Self::new(Job::Read, ids, None)
    }

    pub(in crate::input) fn change(
        backup: &KeyBackup,
        KeyPosition(position): KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let shape = Shape::of(backup.layout()).ok_or(NotChanged::OtherDevice)?;
        let index = usize::from(position);
        let original = backup.keys().get(index).ok_or(NotChanged::NoSuchKey)?;
        if !may_write(original.block) {
            return Err(NotChanged::NoWayBack);
        }
        // Before this version their numbers are those of other keys.
        let layered = asked(change).is_some_and(|action| layers::of(action).is_some());
        if layered && codes_of(shape) < LAYERS_SINCE {
            return Err(NotChanged::NotPossible);
        }
        let new = if change == KeyChange::Original {
            original.block
        } else {
            block(encode(change).ok_or(NotChanged::NotPossible)?)
        };
        let original = change == KeyChange::Original;
        let job = Job::Change(index, new, original);
        Ok(Self::new(job, shape.ids, Some(backup)))
    }

    pub(in crate::input) fn restore(backup: &KeyBackup) -> Option<Self> {
        let shape = Shape::of(backup.layout())?;
        Some(Self::new(Job::Restore, shape.ids, Some(backup)))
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
            let next = index.saturating_add(1);
            // After the first of several, the map shows whether they reach the right keys.
            return if next == 1 && self.writes.len() > 1 {
                self.read_map()
            } else {
                self.write(next)
            };
        }
        let values = match outcome {
            Outcome::Values(values) => values.as_slice(),
            // It is no Vial keyboard, and its size is not known.
            Outcome::Refused if matches!(self.step, Step::Vial(_)) => {
                return self.fail(ReadError::ModelNotRecognised);
            }
            Outcome::Refused => return self.fail(ReadError::NotReported),
            Outcome::Silent => return self.fail(ReadError::NoReply),
        };
        match self.step {
            Step::Version => {
                let Some(version) = version(outcome) else {
                    return self.fail(ReadError::ModelNotRecognised);
                };
                self.version = version;
                if self.board.is_some() {
                    Some(self.ask_layers())
                } else if version == VIAL {
                    Some(self.ask_vial(Part::Id))
                } else {
                    self.fail(ReadError::ModelNotRecognised)
                }
            }
            Step::Vial(part) => self.take_vial(part, values),
            Step::Layers => self.take_layers(values.first().copied().unwrap_or(0)),
            Step::Map => {
                let left = self.left();
                let taken = values.iter().take(left.min(usize::from(PIECE)));
                self.bytes.extend(taken);
                self.piece()
            }
            Step::Edge(index) => {
                let said = values.first_chunk().map(|c| u16::from_be_bytes(*c));
                if self.edges.get(index).map(|e| e.1) == said {
                    return self.edge(index.saturating_add(1));
                }
                // It has another size, or it does not check. The keys show which.
                self.doubt()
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

    fn ask_layers(&mut self) -> Ask {
        self.step = Step::Layers;
        Ask::Layers
    }

    fn ask_vial(&mut self, part: Part) -> Ask {
        self.step = Step::Vial(part);
        Ask::Vial(part)
    }

    fn take_vial(&mut self, part: Part, answer: &[u8]) -> Option<Ask> {
        match part {
            Part::Id if vial::is_known(answer) => return Some(self.ask_vial(Part::Size)),
            Part::Id => {}
            Part::Size => {
                if let Some(size) = vial::size(answer) {
                    self.packed.1 = size;
                    return Some(self.ask_vial(Part::Definition(0)));
                }
            }
            Part::Definition(part) => {
                let (packed, size) = &mut self.packed;
                packed.extend(answer);
                let next = part.saturating_add(1);
                if next < vial::parts(*size) {
                    return Some(self.ask_vial(Part::Definition(next)));
                }
                packed.truncate(usize::from(*size));
                self.board = vial::board(packed);
                if self.board.is_some() {
                    return Some(self.ask_layers());
                }
            }
        }
        self.fail(ReadError::ModelNotRecognised)
    }

    /// Whether `new` is a function whose number this version is not known to have. What the copy has for the key at `index` goes back all the same.
    fn is_unnamed(&self, index: usize, new: Block) -> bool {
        let backup = self.backup.as_ref();
        let old = backup.and_then(|(_, keys)| keys.get(index));
        code(new).is_some_and(is_for_computer)
            && functions(self.codes()).is_empty()
            && old.is_none_or(|k| k.block != new)
    }

    /// The version whose numbers its keys have.
    fn codes(&self) -> u8 {
        if self.packed.0.is_empty() {
            self.version
        } else {
            // Vial has the new ones and says 9.
            VIALS
        }
    }

    fn take_layers(&mut self, layers: u8) -> Option<Ask> {
        let Some(board) = &self.board else {
            return self.fail(ReadError::ModelNotRecognised);
        };
        let shape = Shape {
            ids: self.ids,
            version: self.version,
            layers,
            rows: board.rows,
            cols: board.cols,
        };
        if !shape.is_sound() {
            return self.fail(ReadError::InvalidValue {
                what: "number of layers",
                raw: layers.into(),
            });
        }
        let other = |(layout, _): &(Layout, Vec<RawKey>)| *layout != shape.layout();
        if self.backup.as_ref().is_some_and(other) {
            return self.end(KeyOutcome::Refused(NotChanged::OtherDevice));
        }
        self.shape = Some(shape);
        self.read_map()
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
        let before = std::mem::take(&mut self.raw);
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
            return self.after_writing(shape, &before);
        }
        if self.packed.0.is_empty() {
            let codes = self.all_codes();
            let map = Map {
                rows: shape.rows,
                cols: shape.cols,
                codes: &codes,
            };
            let edges = size::edges(map).filter(|_| self.version >= CHECKS);
            match edges {
                Some(edges) => self.edges = edges.into(),
                None => return self.doubt(),
            }
        }
        self.edge(0)
    }

    fn all_codes(&self) -> Vec<u16> {
        self.raw
            .iter()
            .map(|k| code(k.block).unwrap_or(0))
            .collect()
    }

    /// The next question that shows where the matrix ends. After the last, the size is certain. A Vial keyboard told it
    /// and is not asked.
    fn edge(&mut self, index: usize) -> Option<Ask> {
        if let Some((at, _)) = self.edges.get(index) {
            self.step = Step::Edge(index);
            return Some(Ask::Key(*at));
        }
        self.certain = vec![true; self.raw.len()];
        self.proof = self.shape?.proof();
        self.prove(0)
    }

    /// The size is not certain: which keys are, all the same?
    fn doubt(&mut self) -> Option<Ask> {
        let shape = self.shape?;
        let codes = self.all_codes();
        let found = size::doubts(Map {
            rows: shape.rows,
            cols: shape.cols,
            codes: &codes,
        });
        self.certain = found.certain;
        self.proof = shape.proof();
        let ask = found.ask.into_iter();
        self.proof.extend(ask.filter_map(|at| shape.index_of(at)));
        self.prove(0)
    }

    fn is_certain(&self, index: usize) -> bool {
        self.certain.get(index).copied().unwrap_or(false)
    }

    /// The map was read after a change; `before` is what it was.
    fn after_writing(&mut self, shape: Shape, before: &[RawKey]) -> Option<Ask> {
        let told = |key: &RawKey| {
            let same = |w: &RawKey| (w.layer, w.position) == (key.layer, key.position);
            self.writes.iter().take(self.sent).any(same)
        };
        let others: Vec<_> = differing(&self.raw, before)
            .iter()
            .filter(|k| !told(k))
            .map(|k| shape.position(k))
            .collect();
        if !others.is_empty() {
            let reading = self.reading(shape);
            return self.end(KeyOutcome::OtherChanged(reading, others));
        }
        if self.sent < self.writes.len() {
            return self.write(self.sent);
        }
        self.compare(shape)
    }

    /// What is to be written, from what the keys do now.
    fn decide(&mut self) -> Result<(), NotChanged> {
        self.asked.clone_from(&self.raw);
        match self.job {
            Job::Read => {}
            Job::Change(index, new, original) => {
                let place = self.shape.and_then(|s| s.key(index)).map(|k| k.1);
                if !place.is_some_and(|p| self.has(p)) {
                    return Err(NotChanged::NoSuchKey);
                }
                let unnamed = self.is_unnamed(index, new);
                let way = self.way_back(index, new, original);
                let now = self.asked.get_mut(index).ok_or(NotChanged::NoSuchKey)?;
                if now.block != new {
                    if unnamed {
                        return Err(NotChanged::NotPossible);
                    }
                    if !may_write(now.block) {
                        return Err(NotChanged::NoWayBack);
                    }
                    way?;
                    if !self.certain.get(index).is_some_and(|c| *c) {
                        return Err(NotChanged::ReadOnly(NOT_CERTAIN));
                    }
                    now.block = new;
                    self.writes.push(*now);
                }
            }
            Job::Restore => {
                if let Some((layout, keys)) = &self.backup {
                    let mut writes = plan(*layout, keys, &self.raw).writes;
                    if let Some(shape) = self.shape {
                        writes.retain(|k| self.is_certain(shape.index(k)));
                    }
                    self.writes = writes;
                    self.asked.clone_from(keys);
                }
            }
        }
        Ok(())
    }

    /// The layers of the keyboard; `None` before the version from which its keys for them are known.
    fn layers(&self) -> Option<KeyLayers> {
        let shape = self.shape.filter(|_| self.codes() >= LAYERS_SINCE)?;
        Some(KeyLayers {
            count: shape.layers,
            places: u16::try_from(shape.places()).ok()?,
        })
    }

    /// Whether the key at `index` can get this and every layer still has a way back, by the map that was read just now.
    fn way_back(&self, index: usize, new: Block, original: bool) -> Result<(), NotChanged> {
        let action = |block| code(block).map(|c| decode(c, self.codes()));
        let Some(to) = action(new) else {
            return Err(NotChanged::NotPossible);
        };
        let Some(layers) = self.layers() else {
            // No key for them is asked for there ([`Self::change`]).
            return Ok(());
        };
        let of = |keys: &[RawKey], KeyPosition(at): KeyPosition| {
            action(keys.get(usize::from(at))?.block)
        };
        let now = |at| of(&self.raw, at);
        let position = KeyPosition(u16::try_from(index).unwrap_or(u16::MAX));
        let way = if original {
            let was = |at| self.backup.as_ref().and_then(|(_, keys)| of(keys, at));
            layers.back(now, was, position, to)
        } else {
            layers.way_back(now, position, to)
        };
        way.map_err(|why| NotChanged::ReadOnly(why.reason()))
    }

    /// Whether there is a key at this place of a layer.
    fn has(&self, place: u8) -> bool {
        let board = self.board.as_ref();
        board.is_some_and(|b| b.has(usize::from(place)))
    }

    fn prove(&mut self, index: usize) -> Option<Ask> {
        let shape = self.shape?;
        let Some(key) = self.proof.get(index) else {
            if self.decided {
                return self.write(0);
            }
            self.decided = true;
            if let Err(why) = self.decide() {
                return self.end(KeyOutcome::Refused(why));
            }
            if self.writes.is_empty() {
                return self.compare(shape);
            }
            // Those that are about to be changed, too.
            self.proof = self.writes.iter().map(|k| shape.index(k)).collect();
            return self.prove(0);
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
        self.sent = index.saturating_add(1);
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
            code(k.block).map_or(unknown, |c| decode(c, self.codes()))
        };
        let there = |k: &&RawKey| self.has(k.position);
        let keys = || self.raw.iter().filter(there);
        let offer = |k: &RawKey| KeyOffer {
            position: shape.position(k),
            name: self.name(shape, k),
            read_only: if !may_write(k.block) {
                Some(NO_WAY_BACK.to_owned())
            } else if !self.is_certain(shape.index(k)) {
                Some(NOT_CERTAIN.to_owned())
            } else {
                None
            },
        };
        KeyReading {
            layout: Some(shape.layout()),
            map: KeyMap {
                profile: PROFILE,
                keys: keys()
                    .map(|k| KeyBinding {
                        position: shape.position(k),
                        action: action(k),
                    })
                    .collect(),
            },
            not_tried: !SEEN.contains(&self.ids),
            functions: functions(self.codes()),
            media_not_tried: false,
            firmware: None,
            layer_not_tried: false,
            layer_unsure: false,
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
            offers: keys().map(offer).collect(),
            depths: Vec::new(),
            limits: None,
            kept: true,
            raw: self.raw.clone(),
            raw_depths: Vec::new(),
            fixed: None,
            rapid_needs_one: false,
            let_go: false,
            top: false,
            farthest_move: None,
            one_move: false,
            more: MoreKeys {
                layers: self.layers(),
                not_tried: self.layers().is_some(),
                ..MoreKeys::default()
            },
            stored: Vec::new(),
            name: String::new(),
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
        match first.and_then(|c| label(decode(c, self.codes()))) {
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
