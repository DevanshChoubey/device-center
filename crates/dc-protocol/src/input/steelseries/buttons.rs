//! What the buttons of a `SteelSeries` mouse do, for those that tell it.
//!
//! A button is five bytes: what it does, then up to four more. `00` is nothing, `01` to `08` a mouse button, `30` the
//! next DPI stage, `31` and `32` a step of the wheel, `33` and `34` its tilt, `51` a key (the modifiers first, by
//! their numbers of the keyboard page) and `61` a media key. After the others the mouse can leave bytes of what the
//! button did before; they mean nothing.
//!
//! | Mouse | Sent | Answer |
//! | --- | --- | --- |
//! | Aerox 9 Wireless | `EA page`, `AA page` by cable | the command, then the 6, 6 or 8 buttons of that page |
//! | Aerox 3 Wireless Gen 2 | `EA`, `AA` by cable | the command, then 8 buttons |
//! | Rival Pro | `AA` | `AA 00`, then 8 buttons |
//! | Rival 3 Gen 2 | `AA` | the command, then 8 buttons |
//!
//! The change is the same without bit 7, and always of a whole page. The buttons that are not to be changed go back in it
//! as they were read a moment before, without the bytes that mean nothing. An answer does not name its page: a page is asked only when no answer about the
//! one before can come any more.
//!
//! The command that saves is never sent, so a mouse can forget a change when it is switched off. A Rival 3 Gen 2 stores
//! its buttons together with its DPI, so there a change can stay (`docs/input-id-audit.md`).
//!
//! Sources, facts only: `docs/input-id-audit.md`, `docs/research/input/steelseries.md`.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey,
    MouseButton, OtherAction,
};

use super::{READS, SENDS, SETTLE, body, packet};
use crate::input::clicks::takes_the_right_click;
use crate::input::guard::Frame;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use crate::input::razer::buttons::{Block, add, differing, put};
use crate::input::{Exchange, Family, Model, Plug};

/// The question, by cable and to a base station.
pub(super) const GET: u8 = 0xAA;
/// The change.
pub(super) const SET: u8 = 0x2A;
/// Both have this bit too when a receiver passes them on to the mouse.
const RADIO: u8 = 0x40;
pub(super) const GET_RADIO: u8 = GET | RADIO;
pub(super) const SET_RADIO: u8 = SET | RADIO;

/// How many bytes a button has.
const FIELD: usize = 5;
/// These mice have one layer.
const LAYER: u8 = 0;
/// The profile of a backup: these mice were asked what they do now.
const LIVE: u8 = 0;
/// The left button, and with it the click.
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
/// The buttons a finger can press for a click, on every one of these mice.
const PRESSED: std::ops::Range<u8> = 0..6;
/// Those of them where a click counts: the sixth is the DPI button.
const CLICKS: std::ops::Range<u8> = 0..5;
/// How long a mouse gets to take a change before it is asked.
const TAKES: Duration = Duration::from_millis(300);

const MAIN: Option<&str> = Some("the left and right buttons stay as they are");

/// One mouse.
#[derive(Debug, PartialEq, Eq)]
struct Mouse {
    products: &'static [u16],
    /// Those of them on which somebody was seen to change a button.
    seen: &'static [u16],
    layout: Layout,
    /// How many buttons each page has. One page is asked for without a number.
    pages: &'static [u8],
    /// How many bytes come between the command and the buttons in an answer.
    status: usize,
    /// Its buttons, in the order it has them.
    names: &'static [&'static str],
}

static MICE: &[Mouse] = &[
    Mouse {
        // Not the `WoW` Edition: [`super::left_out`].
        products: &[0x1858, 0x185A],
        seen: &[0x1858, 0x185A],
        layout: Layout::Aerox9Wireless,
        pages: &[6, 6, 8],
        status: 0,
        names: &[
            "Left button",
            "Right button",
            "Wheel click",
            "Wheel tilt left",
            "Wheel tilt right",
            "DPI button",
            "Side button 3",
            "Side button 6",
            "Side button 9",
            "Side button 12",
            "Side button 2",
            "Side button 5",
            "Side button 8",
            "Side button 11",
            "Side button 1",
            "Side button 4",
            "Side button 7",
            "Side button 10",
            "Wheel up",
            "Wheel down",
        ],
    },
    Mouse {
        products: &[0x1890, 0x1892],
        seen: &[],
        layout: Layout::Aerox3WirelessGen2,
        pages: &[8],
        status: 0,
        names: EIGHT,
    },
    Mouse {
        products: &[0x1880],
        seen: &[0x1880],
        layout: Layout::RivalPro,
        pages: &[8],
        status: 1,
        names: EIGHT,
    },
    Mouse {
        products: &[0x1870],
        seen: &[],
        layout: Layout::Rival3Gen2,
        pages: &[8],
        status: 0,
        names: EIGHT,
    },
];

const EIGHT: &[&str] = &[
    "Left button",
    "Right button",
    "Wheel click",
    "Back button",
    "Forward button",
    "DPI button",
    "Wheel up",
    "Wheel down",
];

fn mouse(model: &Model) -> Option<&'static Mouse> {
    let ours = model.family == Family::SteelSeries;
    let mut mice = MICE.iter();
    mice.find(|m| ours && m.products.contains(&model.product))
}

/// What the backups of `model` are called; `None` when its buttons are not known.
pub(in crate::input) fn layout(model: &Model) -> Option<Layout> {
    mouse(model).map(|m| m.layout)
}

impl Mouse {
    /// The command that asks and the one that changes, by the way `model` is connected. The base station of a Rival
    /// Pro takes them without the bit.
    fn commands(&self, model: &Model) -> (u8, u8) {
        if model.plug == Plug::Receiver && self.layout != Layout::RivalPro {
            (GET_RADIO, SET_RADIO)
        } else {
            (GET, SET)
        }
    }

    /// The places of page `index`.
    fn page(&self, index: usize) -> Option<std::ops::Range<u8>> {
        let count = *self.pages.get(index)?;
        let before = self.pages.iter().take(index);
        let first = before.fold(0_u8, |sum, n| sum.saturating_add(*n));
        Some(first..first.saturating_add(count))
    }

    /// `command` for page `index`, without the buttons.
    fn start(&self, command: u8, index: usize) -> Vec<u8> {
        let number = u8::try_from(index).ok().filter(|_| self.pages.len() > 1);
        std::iter::once(command).chain(number).collect()
    }

    fn places(&self) -> std::ops::Range<u8> {
        0..self
            .pages
            .iter()
            .fold(0, |sum: u8, n| sum.saturating_add(*n))
    }
}

/// Why the button at `position` is not changed.
fn read_only(position: u8) -> Option<&'static str> {
    MAIN.filter(|_| position < 2)
}

/// Whether a button can be told and written back.
fn known(field: &[u8]) -> bool {
    matches!(field, [0x00..=0x08 | 0x30..=0x34 | 0x51 | 0x61, ..])
}

/// What the bytes of a button say, without those that mean nothing.
fn block(field: &[u8]) -> Block {
    let mut block = [0; 7];
    let means = match field {
        [0x51, ..] => FIELD,
        [0x61, ..] => 2,
        _ => 1,
    };
    for (to, from) in block.iter_mut().zip(field.iter().take(means)) {
        *to = *from;
    }
    block
}

fn mouse_number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => LEFT,
        MouseButton::Right => 2,
        MouseButton::Middle => 3,
        MouseButton::Back => 4,
        MouseButton::Forward => 5,
        MouseButton::WheelUp => 0x31,
        MouseButton::WheelDown => 0x32,
    }
}

/// The bytes that ask for `change`; `None` for the original, which is in the backup, and for more than the three
/// modifiers that fit beside a key.
pub(super) fn encode(change: KeyChange) -> Option<Block> {
    let mut block = [0; 7];
    match change {
        KeyChange::Off => {}
        KeyChange::Mouse(button) => block[0] = mouse_number(button),
        KeyChange::Media(key) => {
            block[0] = 0x61;
            block[1] = u8::try_from(key.usage()).ok()?;
        }
        KeyChange::Key(key) => {
            let held = (0..8_u8).filter(|bit| key.modifiers() >> bit & 1 == 1);
            let held = held.map(|bit| 0xE0 | bit);
            let keys: Vec<u8> = held.chain(Some(key.usage()).filter(|u| *u != 0)).collect();
            block[0] = 0x51;
            block
                .get_mut(1..FIELD)?
                .get_mut(..keys.len())?
                .copy_from_slice(&keys);
        }
        KeyChange::Function(_) | KeyChange::Original => return None,
    }
    Some(block)
}

/// A key with the modifiers before it.
fn stroke(keys: &[u8]) -> Option<KeyStroke> {
    let end = keys.iter().position(|k| *k == 0).unwrap_or(keys.len());
    let (keys, rest) = keys.split_at_checked(end)?;
    let held = keys.iter().take_while(|k| matches!(k, 0xE0..=0xE7)).count();
    let (held, key) = keys.split_at_checked(held)?;
    let bits = held.iter().fold(0_u8, |bits, k| bits | 1 << (k & 7));
    let usage = match key {
        [] => 0,
        [usage] => *usage,
        _ => return None,
    };
    let clean = rest.iter().all(|k| *k == 0);
    KeyStroke::new(bits, usage).filter(|_| clean)
}

/// What the bytes mean.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let known = match block {
        [0x00, ..] => Some(KeyAction::Off),
        [LEFT, ..] => Some(KeyAction::Mouse(MouseButton::Left)),
        [2, ..] => Some(KeyAction::Mouse(MouseButton::Right)),
        [3, ..] => Some(KeyAction::Mouse(MouseButton::Middle)),
        [4, ..] => Some(KeyAction::Mouse(MouseButton::Back)),
        [5, ..] => Some(KeyAction::Mouse(MouseButton::Forward)),
        [0x31, ..] => Some(KeyAction::Mouse(MouseButton::WheelUp)),
        [0x32, ..] => Some(KeyAction::Mouse(MouseButton::WheelDown)),
        [0x30, ..] => Some(KeyAction::Other(OtherAction::Dpi)),
        [0x33 | 0x34, ..] => Some(KeyAction::Other(OtherAction::Tilt)),
        [0x51, a, b, c, d, ..] => stroke(&[a, b, c, d]).map(KeyAction::Key),
        [0x61, code, ..] => MediaKey::from_usage(code.into()).map(KeyAction::Media),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// Whether one of `fields`, the first buttons of a mouse, does the left click.
fn clicks<'a>(fields: impl Iterator<Item = &'a [u8]>) -> bool {
    fields.take(PRESSED.len()).any(|f| f.first() == Some(&LEFT))
}

/// Whether some button that can be pressed does the left click.
fn has_left(keys: &[RawKey]) -> bool {
    let mut keys = keys.iter();
    keys.any(|k| CLICKS.contains(&k.position) && k.block.first() == Some(&LEFT))
}

/// Whether `bytes`, a report with its number, is exactly a question or a change of this module. That it is one of the
/// mouse in hand is checked where the dialog is made.
pub(super) fn fits(bytes: &[u8]) -> bool {
    let Some((0, rest)) = bytes.split_first() else {
        return false;
    };
    let is = |start: &[u8]| bytes == packet(start);
    match rest {
        [command @ (GET | GET_RADIO), page, ..] => {
            is(&[*command, *page]) && MICE.iter().any(|m| m.page((*page).into()).is_some())
        }
        [SET | SET_RADIO, data @ ..] => MICE.iter().any(|mouse| change_of(mouse, data)),
        _ => false,
    }
}

/// Whether `data` is a page of buttons of `mouse`, after the command that sets it. Without this strictness about the
/// bytes that mean nothing, the page of one mouse could pass as that of another.
fn change_of(mouse: &Mouse, data: &[u8]) -> bool {
    let (page, fields) = match data {
        [page, rest @ ..] if mouse.pages.len() > 1 => (usize::from(*page), rest),
        _ => (0, data),
    };
    let length = mouse.page(page).map(|p| p.len().saturating_mul(FIELD));
    let Some((fields, rest)) = length.and_then(|l| fields.split_at_checked(l)) else {
        return false;
    };
    rest.iter().all(|b| *b == 0)
        && fields
            .chunks(FIELD)
            .all(|f| known(f) && block(f).starts_with(f))
        && (page > 0 || clicks(fields.chunks(FIELD)))
}

/// Whether these are all the buttons of such a mouse, with a left click.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    let Some(mouse) = MICE.iter().find(|m| m.layout == layout) else {
        return false;
    };
    let have = keys.iter().map(|k| (k.layer, k.position));
    let clean = |k: &RawKey| known(&k.block) && block(&k.block) == k.block;
    profile == LIVE
        && have.eq(mouse.places().map(|p| (LAYER, p)))
        && keys.iter().all(clean)
        && has_left(keys)
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    let mut after = current.to_vec();
    for key in differing(backup, current) {
        if read_only(key.position).is_none() {
            put(&mut after, key);
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    if !has_left(&after) {
        for key in plan.writes.drain(..) {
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

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which page, before anything is changed.
    Before(usize),
    /// Which of the pages that are written.
    Write(usize),
    /// Which page, afterwards.
    After(usize),
    Done,
}

/// Reads the buttons, and changes them when that is its job.
#[derive(Debug)]
pub struct Buttons {
    model: &'static Model,
    mouse: &'static Mouse,
    job: Job,
    step: Step,
    /// Whether the report went out and only its answer is missing.
    sent: bool,
    /// Whether answers to a question that was sent more than once can still come.
    late: bool,
    questions: u8,
    reads: u8,
    /// The buttons as they were read in this round, with the bytes that mean nothing.
    fields: Vec<u8>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    /// The pages that are written.
    writes: Vec<usize>,
    /// The buttons to write, all of them.
    new: Vec<u8>,
    /// Whether a write went out.
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job) -> Option<Self> {
        Some(Self {
            model,
            mouse: mouse(model)?,
            job,
            step: Step::Before(0),
            sent: false,
            late: false,
            questions: 0,
            reads: 0,
            fields: Vec::new(),
            asked: Vec::new(),
            writes: Vec::new(),
            new: Vec::new(),
            wrote: false,
            outcome: None,
        })
    }

    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        Self::new(model, Job::Read)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let mouse = mouse(model).ok_or(NotChanged::Model)?;
        let mut places = mouse.places();
        let position = places
            .find(|p| KeyPosition::from(*p) == position)
            .ok_or(NotChanged::NoSuchKey)?;
        if let Some(why) = read_only(position) {
            return Err(NotChanged::ReadOnly(why));
        }
        let original = backup.block(position).ok_or(NotChanged::BadBackup)?;
        let block = match change {
            KeyChange::Original => original,
            KeyChange::Off
            | KeyChange::Mouse(_)
            | KeyChange::Key(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_) => encode(change).ok_or(NotChanged::NotPossible)?,
        };
        let new = RawKey {
            layer: LAYER,
            position,
            block,
        };
        Self::new(model, Job::Change { new }).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Option<Self> {
        let backup = backup.keys().to_vec();
        Self::new(model, Job::Restore { backup })
    }

    /// The map as it was read in this round.
    fn raw(&self) -> Vec<RawKey> {
        let fields = self.fields.chunks(FIELD);
        let raw = |(position, field)| RawKey {
            layer: LAYER,
            position,
            block: block(field),
        };
        self.mouse.places().zip(fields).map(raw).collect()
    }

    fn reading(&self) -> KeyReading {
        let raw = self.raw();
        let offers = self.mouse.places().zip(self.mouse.names);
        KeyReading {
            layout: Some(self.mouse.layout),
            map: KeyMap {
                profile: LIVE,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: decode(k.block),
                    })
                    .collect(),
            },
            offers: offers
                .map(|(position, name)| KeyOffer {
                    position: position.into(),
                    name: (*name).to_owned(),
                    read_only: read_only(position).map(str::to_owned),
                })
                .collect(),
            depths: Vec::new(),
            limits: None,
            kept: false,
            not_tried: !self.mouse.seen.contains(&self.model.product),
            functions: Vec::new(),
            media_not_tried: false,
            firmware: None,
            layer_not_tried: false,
            layer_unsure: false,
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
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
        }
    }

    /// The report of this step.
    fn report(&self) -> Option<Vec<u8>> {
        let (get, set) = self.mouse.commands(self.model);
        match self.step {
            Step::Before(page) | Step::After(page) => {
                self.mouse.page(page)?;
                Some(packet(&self.mouse.start(get, page)))
            }
            Step::Write(at) => {
                let page = *self.writes.get(at)?;
                let mut bytes = self.mouse.start(set, page);
                bytes.extend(self.new.get(bytes_of(&self.mouse.page(page)?))?);
                Some(packet(&bytes))
            }
            Step::Done => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.late = self.questions > 1;
        self.step = step;
        (self.sent, self.questions, self.reads) = (false, 0, 0);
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

    /// No answer came. A write may have arrived all the same; it is never sent twice, and the map says what became
    /// of it.
    fn silence(&mut self) {
        (self.sent, self.reads) = (false, 0);
        match self.step {
            Step::Write(at) => self.wrote_page(at),
            Step::Before(_) | Step::After(_) if self.questions >= SENDS => {
                self.end(self.broken_off(ReadError::NoReply));
            }
            Step::Before(_) | Step::After(_) | Step::Done => {}
        }
    }

    fn wrote_page(&mut self, at: usize) {
        let next = at.saturating_add(1);
        if next < self.writes.len() {
            self.go_to(Step::Write(next));
        } else {
            self.fields.clear();
            self.go_to(Step::After(0));
        }
    }

    /// Takes the answer about `page`; `false` when it is something else.
    fn take_page(&mut self, page: usize, body: &[u8]) -> bool {
        let (get, _) = self.mouse.commands(self.model);
        let length = self.mouse.page(page).map(|p| p.len().saturating_mul(FIELD));
        let fields = body
            .split_first()
            .filter(|(first, _)| **first == get)
            .and_then(|(_, rest)| rest.split_at_checked(self.mouse.status))
            .filter(|(status, _)| status.iter().all(|s| *s == 0))
            .and_then(|(_, rest)| rest.split_at_checked(length?));
        let Some((fields, _)) = fields else {
            return false;
        };
        if let Some(odd) = fields.chunks(FIELD).find(|f| !known(f)) {
            let raw = odd.first().copied().unwrap_or(0);
            self.end(self.broken_off(ReadError::InvalidValue {
                what: "button",
                raw: raw.into(),
            }));
            return true;
        }
        self.fields.extend_from_slice(fields);
        let next = page.saturating_add(1);
        let more = next < self.mouse.pages.len();
        match self.step {
            Step::Before(_) if more => self.go_to(Step::Before(next)),
            Step::Before(_) => self.decide(),
            Step::After(_) if more => self.go_to(Step::After(next)),
            Step::After(_) | Step::Write(_) | Step::Done => self.compare(),
        }
        true
    }

    /// The map is read: what is to be written?
    fn decide(&mut self) {
        let raw = self.raw();
        let writes = match self.job.clone() {
            Job::Read => return self.end(KeyOutcome::Read(self.reading())),
            Job::Change { new } => {
                self.asked.clone_from(&raw);
                put(&mut self.asked, new);
                differing(&self.asked, &raw)
            }
            Job::Restore { backup } => {
                let writes = plan(&backup, &raw).writes;
                self.asked = backup;
                writes
            }
        };
        if writes.is_empty() {
            return self.compare();
        }
        let mut after = raw.clone();
        for key in &writes {
            put(&mut after, *key);
        }
        if !has_left(&after) {
            return self.end(KeyOutcome::Refused(NotChanged::LeftClick));
        }
        let clicked = |k: &RawKey| {
            if CLICKS.contains(&k.position) && k.block.first() == Some(&RIGHT) {
                KeyAction::Mouse(MouseButton::Right)
            } else {
                KeyAction::Off
            }
        };
        if takes_the_right_click(&raw, &after, clicked) {
            return self.end(KeyOutcome::Refused(NotChanged::RightClick));
        }
        let touched = |page: &usize| {
            let places = self.mouse.page(*page);
            places.is_some_and(|p| writes.iter().any(|k| p.contains(&k.position)))
        };
        let fields = after.iter().flat_map(|k| k.block.into_iter().take(FIELD));
        self.new = fields.collect();
        self.writes = (0..self.mouse.pages.len()).filter(touched).collect();
        self.go_to(Step::Write(0));
    }

    fn compare(&mut self) {
        let reading = self.reading();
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
}

/// Where the bytes of these buttons are.
fn bytes_of(places: &std::ops::Range<u8>) -> std::ops::Range<usize> {
    let at = |place: u8| usize::from(place).saturating_mul(FIELD);
    at(places.start)..at(places.end)
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        let report = self.report()?;
        if self.sent || self.late {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let Ok(frame) = Frame::new(Family::SteelSeries, report) else {
            self.end(self.broken_off(ReadError::NotReported));
            return None;
        };
        let writes = matches!(self.step, Step::Write(_));
        self.wrote |= writes;
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: if writes { TAKES } else { SETTLE },
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        self.reads = self.reads.saturating_add(1);
        let last = report.is_empty() || self.reads >= READS;
        if self.late {
            // Whatever it is, it is not about the page that is asked next.
            if last {
                (self.late, self.reads) = (false, 0);
            }
            return;
        }
        if !self.sent {
            return;
        }
        let body = body(self.model.channel, report).unwrap_or_default();
        let taken = match self.step {
            Step::Before(page) | Step::After(page) => self.take_page(page, body),
            Step::Write(at) => {
                let (_, set) = self.mouse.commands(self.model);
                let ours = body.first() == Some(&set);
                if ours {
                    self.wrote_page(at);
                }
                ours
            }
            Step::Done => true,
        };
        if !taken && last {
            self.silence();
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}

#[cfg(test)]
mod tests;
