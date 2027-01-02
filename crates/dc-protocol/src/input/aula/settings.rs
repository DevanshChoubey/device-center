//! The settings of the V9 and X9 series, by their cable or their receiver: one block of 128 bytes.
//!
//! `05` reads the block and `06` writes it, whole, in pieces between `01` and `02`: by the cable 56 bytes in a piece, through a
//! receiver 24. Which model it is (byte 7) and which firmware (bytes 20 and 21) is read the same way with `03`, 10 and 22
//! bytes long. An answer repeats the command, the length and the place. There is no checksum and no version. A change reads the block twice just before it, changes only the bytes of the
//! one setting, writes all 128 and reads them again. Every other byte goes back as it was read. A block of another length, or with
//! a value outside what the source gives, is never written.
//!
//! derived-upstream, facts only: `shDavlatbek/aulaar` `564ad4e8` (GPL-2.0), `docs/PROTOCOL.md`, "Block transfer", "Commands" and
//! "Config block", which read AULA HUB, the module `vision` of its SDK. Opened by the owner on 2027-01-02. Nobody is known to
//! have tried it on any of these mice.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::settings::{Dialog, Settings, WholeBlock};
use super::super::{Exchange, Family, Frame, Model, Plug};
use super::{BEGIN, END, INFO, ONLINE, READ_SETTINGS, SET_SETTINGS, VISION_LENGTH, report};

/// The bytes of the block.
pub const BLOCK: usize = 128;

/// Where each setting is.
const PROFILE: usize = 0;
const RATE_AIR: usize = 10;
const RATE_CABLE: usize = 11;
const ACTIVE: usize = 12;
const LIFT: usize = 13;
const STAGES: usize = 14;
const STAGE: usize = 9;
const STAGE_COUNT: usize = 6;
const SLEEP: usize = 68;
const SLEEP_END: usize = 69;
const DEBOUNCE: usize = 70;
const MOTION: usize = 71;
const STRAIGHT: usize = 72;

const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
const HEIGHTS: [u8; 2] = [10, 20];
const SLEEPS: [u16; 6] = [180, 240, 300, 600, 900, 1200];
const DEBOUNCES: [u8; 6] = [1, 2, 4, 6, 8, 10];
const DPI_LOWEST: u16 = 100;
const DPI_MOST: u16 = 42000;
const DPI_STEP: u16 = 50;
/// The models the source names, by byte 7 of what the mouse says of itself.
const MODELS: u8 = 12;
/// How long the base information is read for the model, and for the firmware (`docs/PROTOCOL.md`, "Commands").
pub(super) const INFO_MODEL: usize = 10;
pub(super) const INFO_FIRMWARE: usize = 22;
/// The older receiver. No source says that it takes the fast rates: it is offered those up to 1000.
const OLDER_RECEIVER: u16 = 0x22BA;

/// How often a question is sent, each further time only after a silence; what writes is sent once.
const SENDS: u8 = 3;
/// The most reports read after one of them.
const READS: u8 = 6;
const REST: Duration = Duration::from_millis(100);

/// What the page and `dcx` say when nothing of the block is changed.
pub const NOT_UNDERSTOOD: &str =
    "this mouse holds a value that is not known here, so none of its settings is written";

/// Whether these bytes are a value of the field.
type Right = fn(&[u8]) -> bool;

/// The parts of the block that have a range: where each begins, how long it is, and whether these bytes are in it.
fn fields() -> impl Iterator<Item = (usize, usize, Right)> {
    let one: [(usize, usize, Right); 17] = [
        (PROFILE, 1, |b| b == [0]),
        (1, 1, |b| b < [6].as_slice()),
        (2, 1, |b| b <= [4].as_slice()),
        (3, 1, |b| b <= [4].as_slice()),
        (4, 1, |b| matches!(b, [1 | 2])),
        (RATE_AIR, 1, |b| b < [7].as_slice()),
        (RATE_CABLE, 1, |b| b < [7].as_slice()),
        (ACTIVE, 1, |b| b < [6].as_slice()),
        (LIFT, 1, |b| b < [2].as_slice()),
        (SLEEP, 2, |b| word(b).is_some_and(|s| SLEEPS.contains(&s))),
        (DEBOUNCE, 1, |b| {
            b.first().is_some_and(|d| DEBOUNCES.contains(d))
        }),
        (MOTION, 1, |b| b <= [1].as_slice()),
        (STRAIGHT, 1, |b| b <= [1].as_slice()),
        // The sensor turned, -30 to 30 degrees.
        (74, 1, |b| matches!(b, [0..=30 | 226..=255])),
        (76, 1, |b| b < [3].as_slice()),
        (77, 1, |b| b <= [2].as_slice()),
        (78, 1, |b| b <= [2].as_slice()),
    ];
    let dpi: Right = |b| word(b).is_some_and(is_dpi);
    let stages = (0..STAGE_COUNT).flat_map(move |i| {
        let at = stage_at(i);
        [
            (at.saturating_add(2), 2, dpi),
            (at.saturating_add(4), 2, dpi),
        ]
    });
    one.into_iter().chain(stages)
}

const fn stage_at(index: usize) -> usize {
    STAGES.saturating_add(STAGE.saturating_mul(index))
}

fn word(bytes: &[u8]) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

fn is_dpi(value: u16) -> bool {
    (DPI_LOWEST..=DPI_MOST).contains(&value) && value.is_multiple_of(DPI_STEP)
}

/// Whether every field that lies in these bytes, which begin at `offset` of the block, is in its range.
pub(super) fn fits(offset: usize, bytes: &[u8]) -> bool {
    fields().all(|(at, length, right)| {
        let from = at.checked_sub(offset);
        let part = from.and_then(|from| bytes.get(from..from.checked_add(length)?));
        part.is_none_or(right)
    })
}

/// Whether this is a block that may be written.
#[must_use]
pub fn is_whole(block: &[u8]) -> bool {
    block.len() == BLOCK && fits(0, block)
}

/// Whether `now` is a block that was written here: `written`, or, where writing it from `from` was cut off, each byte of one of
/// the two. The stage in use is not compared: the button on the mouse changes it without a word.
#[must_use]
pub fn is_ours(now: &[u8], written: &[u8], from: Option<&[u8]>) -> bool {
    now.len() == BLOCK
        && written.len() == BLOCK
        && now.iter().enumerate().all(|(at, byte)| {
            at == ACTIVE
                || written.get(at) == Some(byte)
                || from.is_some_and(|from| from.get(at) == Some(byte))
        })
}

/// The offsets and lengths of the pieces of a block.
pub(super) fn pieces(by_cable: bool) -> impl Iterator<Item = (usize, usize)> {
    let piece = if by_cable { 56 } else { 24 };
    (0..BLOCK)
        .step_by(piece)
        .map(move |at| (at, piece.min(BLOCK.saturating_sub(at))))
}

/// The report of a piece: the question for it, or with `data` what writes it.
pub(super) fn piece_report(command: u16, at: usize, length: usize, data: &[u8]) -> Vec<u8> {
    let number = u8::try_from(command).unwrap_or(0);
    let length = u8::try_from(length).unwrap_or(0);
    let [low, high] = u16::try_from(at).unwrap_or(0).to_le_bytes();
    let mut report = vec![super::VISION, 0, 0, number, length, low, high, 0];
    report.extend_from_slice(data);
    report.resize(VISION_LENGTH, 0);
    report
}

fn active_of(block: &[u8]) -> Option<u8> {
    block.get(ACTIVE).copied()
}

/// The stages in use: the switched-on ones at the front. `None` when others are on as well, or the one in use is none of them.
fn stages(block: &[u8]) -> Option<DpiStages> {
    let on = |i: usize| block.get(stage_at(i)).is_some_and(|b| *b != 0);
    let count = (0..STAGE_COUNT).take_while(|i| on(*i)).count();
    let active = active_of(block)?;
    if count == 0 || (count..STAGE_COUNT).any(on) || usize::from(active) >= count {
        return None;
    }
    let dpi = |i: usize| {
        let at = stage_at(i);
        Some(Dpi {
            x: word(block.get(at.saturating_add(2)..at.saturating_add(4))?)?,
            y: word(block.get(at.saturating_add(4)..at.saturating_add(6))?)?,
        })
    };
    let stages: Option<Vec<Dpi>> = (0..count).map(dpi).collect();
    Some(DpiStages {
        stages: stages?,
        active,
    })
}

const fn rate_at(by_cable: bool) -> usize {
    if by_cable { RATE_CABLE } else { RATE_AIR }
}

/// The settings of the block that are offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Stages,
    Rate,
    Lift,
    Sleep,
    Debounce,
    Motion,
    Straight,
}

const ITEMS: [(InputField, Item); 7] = [
    (InputField::DpiStages, Item::Stages),
    (InputField::PollingRate, Item::Rate),
    (InputField::LiftOff, Item::Lift),
    (InputField::SleepAfter, Item::Sleep),
    (InputField::Debounce, Item::Debounce),
    (InputField::MotionSync, Item::Motion),
    (InputField::StraightLines, Item::Straight),
];

fn item(field: InputField) -> Option<Item> {
    ITEMS.iter().find(|i| i.0 == field).map(|i| i.1)
}

/// What the block says of `field`.
fn value(block: &[u8], by_cable: bool, field: InputField) -> Option<InputSetting> {
    let byte = |at: usize| block.get(at).copied();
    let switch = |at: usize| byte(at).filter(|b| *b <= 1).map(|b| b == 1);
    match item(field)? {
        Item::Stages => stages(block).map(InputSetting::DpiStages),
        Item::Rate => {
            let code = usize::from(byte(rate_at(by_cable))?);
            RATES.get(code).copied().map(InputSetting::PollingRate)
        }
        Item::Lift => {
            let height = HEIGHTS.get(usize::from(byte(LIFT)?))?;
            Some(InputSetting::LiftOff(LiftOff::Height(*height)))
        }
        Item::Sleep => {
            let seconds = word(block.get(SLEEP..=SLEEP_END)?)?;
            SLEEPS
                .contains(&seconds)
                .then_some(InputSetting::SleepAfter(seconds))
        }
        Item::Debounce => byte(DEBOUNCE)
            .filter(|d| DEBOUNCES.contains(d))
            .map(InputSetting::Debounce),
        Item::Motion => switch(MOTION).map(InputSetting::MotionSync),
        Item::Straight => switch(STRAIGHT).map(InputSetting::StraightLines),
    }
}

/// `block` with `wanted` in it, and nothing else changed. `None` for what is not one of these settings, or not a value the
/// source has.
#[must_use]
pub fn patched(block: &[u8], by_cable: bool, wanted: &InputSetting) -> Option<Vec<u8>> {
    let mut new = block.to_vec();
    let mut put = |at: usize, bytes: &[u8]| {
        let part = new.get_mut(at..at.checked_add(bytes.len())?)?;
        part.copy_from_slice(bytes);
        Some(())
    };
    let place = |found: Option<usize>| found.and_then(|i| u8::try_from(i).ok());
    match (item(wanted.field())?, wanted) {
        (Item::Stages, InputSetting::DpiStages(wanted)) => {
            let now = stages(block)?;
            if wanted.stages.len() != now.stages.len()
                || usize::from(wanted.active) >= now.stages.len()
            {
                return None;
            }
            for (i, (to, from)) in wanted.stages.iter().zip(&now.stages).enumerate() {
                if to == from {
                    continue;
                }
                // Without the switch for two resolutions there is one.
                let split = block
                    .get(stage_at(i).saturating_add(1))
                    .is_some_and(|b| *b != 0);
                if !is_dpi(to.x) || !is_dpi(to.y) || (!split && to.x != to.y) {
                    return None;
                }
                put(stage_at(i).saturating_add(2), &to.x.to_le_bytes())?;
                put(stage_at(i).saturating_add(4), &to.y.to_le_bytes())?;
            }
            put(ACTIVE, &[wanted.active])?;
        }
        (Item::Rate, InputSetting::PollingRate(hertz)) => {
            let code = place(RATES.iter().position(|r| r == hertz))?;
            put(rate_at(by_cable), &[code])?;
        }
        (Item::Lift, InputSetting::LiftOff(LiftOff::Height(tenths))) => {
            let code = place(HEIGHTS.iter().position(|h| h == tenths))?;
            put(LIFT, &[code])?;
        }
        (Item::Sleep, InputSetting::SleepAfter(seconds)) if SLEEPS.contains(seconds) => {
            put(SLEEP, &seconds.to_le_bytes())?;
        }
        (Item::Debounce, InputSetting::Debounce(ms)) if DEBOUNCES.contains(ms) => {
            put(DEBOUNCE, &[*ms])?;
        }
        (Item::Motion, InputSetting::MotionSync(on)) => put(MOTION, &[u8::from(*on)])?,
        (Item::Straight, InputSetting::StraightLines(on)) => put(STRAIGHT, &[u8::from(*on)])?,
        _ => return None,
    }
    Some(new)
}

fn rates_of(product: u16) -> &'static [u16] {
    let older = product == OLDER_RECEIVER;
    RATES
        .get(..if older { 4 } else { RATES.len() })
        .unwrap_or(&[])
}

fn offer(block: &[u8], field: InputField, closed: bool, product: u16) -> Offer {
    let limits = match item(field) {
        Some(Item::Stages) => {
            let count = stages(block).map_or(0, |s| s.stages.len());
            let count = u8::try_from(count).unwrap_or(0);
            Limits::Dpi {
                min: DPI_LOWEST,
                max: DPI_MOST,
                step: DPI_STEP,
                stages: count,
                fewest: count,
            }
        }
        Some(Item::Rate) => Limits::Choices(rates_of(product).to_vec()),
        Some(Item::Lift) => Limits::Choices(HEIGHTS.iter().map(|h| u16::from(*h)).collect()),
        Some(Item::Sleep) => Limits::Choices(SLEEPS.to_vec()),
        Some(Item::Debounce) => Limits::Choices(DEBOUNCES.iter().map(|d| u16::from(*d)).collect()),
        Some(Item::Motion | Item::Straight) | None => Limits::Fixed,
    };
    Offer {
        field,
        limits,
        read_only: closed.then(|| NOT_UNDERSTOOD.to_owned()),
        kept: true,
    }
}

/// What the conversation is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change(InputSetting),
    /// Write `kept`, if the mouse of the model `which` still holds what was written to it.
    PutBack {
        which: u8,
        firmware: [u8; 2],
        kept: Vec<u8>,
        written: Vec<u8>,
        from: Option<Vec<u8>>,
    },
}

/// One report, and what its answer is.
#[derive(Debug, Clone)]
enum Step {
    /// Whether the receiver reaches its mouse.
    Online,
    /// Base information, this many bytes of it: which model, or which firmware.
    Info(usize),
    Begin,
    End,
    Read(usize, usize),
    Write(usize, usize),
    /// All pieces of a reading are in: what is next?
    Judge(Pass),
}

/// Which reading of the block it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    First,
    /// The one just before a write, which must say what the first one said.
    Again,
    Back,
}

/// Reads the block, and writes it when that is its job.
struct Talk {
    model: &'static Model,
    job: Job,
    steps: VecDeque<Step>,
    now: Option<(Step, Frame)>,
    sends: u8,
    reads: u8,
    send: bool,
    rest: Option<Duration>,
    buffer: Vec<u8>,
    which: Option<u8>,
    firmware: Option<[u8; 2]>,
    before: Option<Vec<u8>>,
    planned: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
    /// Whether a piece of the block went out.
    wrote: bool,
    failed: Option<ReadError>,
}

impl Talk {
    fn new(model: &'static Model, job: Job) -> Self {
        let mut talk = Self {
            model,
            job,
            steps: VecDeque::new(),
            now: None,
            sends: 0,
            reads: 0,
            send: false,
            rest: None,
            buffer: Vec::new(),
            which: None,
            firmware: None,
            before: None,
            planned: None,
            after: None,
            wrote: false,
            failed: None,
        };
        if model.plug == Plug::Receiver {
            talk.steps.push_back(Step::Online);
        }
        for length in [INFO_MODEL, INFO_FIRMWARE] {
            let parts = [Step::Begin, Step::Info(length), Step::End];
            talk.steps.extend(parts);
        }
        talk.read_block(Pass::First);
        talk
    }

    fn by_cable(&self) -> bool {
        self.model.plug == Plug::Cable
    }

    fn read_block(&mut self, pass: Pass) {
        self.steps.push_back(Step::Begin);
        let by_cable = self.by_cable();
        let reads = pieces(by_cable).map(|(at, length)| Step::Read(at, length));
        self.steps.extend(reads);
        self.steps.extend([Step::End, Step::Judge(pass)]);
    }

    fn report_of(&self, step: &Step) -> Option<Vec<u8>> {
        let by_cable = self.by_cable();
        Some(match step {
            Step::Online => report(ONLINE, by_cable),
            Step::Info(length) => piece_report(INFO, 0, *length, &[]),
            Step::Begin => report(BEGIN, by_cable),
            Step::End => report(END, by_cable),
            Step::Read(at, length) => piece_report(READ_SETTINGS, *at, *length, &[]),
            Step::Write(at, length) => {
                let data = self.planned.as_ref()?.get(*at..at.checked_add(*length)?)?;
                piece_report(SET_SETTINGS, *at, *length, data)
            }
            Step::Judge(_) => return None,
        })
    }

    /// Takes the next report; `false` when the conversation is over.
    fn take_step(&mut self) -> bool {
        while let Some(step) = self.steps.pop_front() {
            if let Step::Judge(pass) = step {
                self.judge(pass);
                continue;
            }
            if matches!(step, Step::Begin) {
                self.buffer.clear();
            }
            let frame = self
                .report_of(&step)
                .and_then(|bytes| Frame::new(Family::Aula, bytes).ok());
            let Some(frame) = frame else {
                // The guard did not let it through.
                self.fail(ReadError::NotReported);
                continue;
            };
            (self.sends, self.send) = (0, true);
            self.now = Some((step, frame));
            return true;
        }
        false
    }

    /// A step that got no answer, or a wrong one. Once a piece went out, the block is read back whatever happened.
    fn fail(&mut self, why: ReadError) {
        let first = self.failed.is_none();
        self.failed.get_or_insert(why);
        self.now = None;
        self.steps.clear();
        // Only once: a reading back that fails too ends it.
        if self.wrote && first {
            self.steps.push_back(Step::End);
            self.read_block(Pass::Back);
        }
    }

    /// A reading is whole.
    fn judge(&mut self, pass: Pass) {
        let read = std::mem::take(&mut self.buffer);
        match pass {
            Pass::First => {
                self.before = Some(read);
                if self.job != Job::Read {
                    self.read_block(Pass::Again);
                }
            }
            Pass::Again => {
                if self.before.as_ref() != Some(&read) {
                    return self.fail(ReadError::NotReported);
                }
                self.plan();
            }
            Pass::Back => self.after = Some(read),
        }
    }

    /// The block is read: what is to be written?
    fn plan(&mut self) {
        let (Some(before), Some(which)) = (&self.before, self.which) else {
            return;
        };
        if !is_whole(before) || which >= MODELS {
            return;
        }
        let planned = match &self.job {
            Job::Read => None,
            Job::Change(wanted) => patched(before, self.by_cable(), wanted),
            Job::PutBack {
                which: of,
                firmware,
                kept,
                written,
                from,
            } => (*of == which
                && Some(*firmware) == self.firmware
                && is_ours(before, written, from.as_deref())
                && is_whole(kept))
            .then(|| kept.clone()),
        };
        let Some(planned) = planned.filter(|p| p != before) else {
            return;
        };
        self.planned = Some(planned);
        self.steps.push_back(Step::Begin);
        let by_cable = self.by_cable();
        let writes = pieces(by_cable).map(|(at, length)| Step::Write(at, length));
        self.steps.extend(writes);
        self.steps.push_back(Step::End);
        self.read_block(Pass::Back);
        self.rest = Some(REST);
    }

    /// Whether `said` answers this step, and takes what it says.
    fn take(&mut self, step: &Step, asked: &[u8], said: &[u8]) -> bool {
        let whole = said.len() == VISION_LENGTH;
        // The command, the length and the place come back.
        let header = whole && said.get(..7) == asked.get(..7);
        match step {
            Step::Online => {
                // "0" is the question itself, byte for byte.
                let there = said.get(8).copied().filter(|_| header);
                if there == Some(0) {
                    self.fail(ReadError::NotConnected);
                }
                there.is_some()
            }
            // The ends of a transfer say nothing but that.
            Step::Begin | Step::End => whole && said.get(..4) == asked.get(..4),
            Step::Info(length) | Step::Read(_, length) => {
                // Zeros are the question itself, byte for byte: our question goes out, so what comes in is the mouse's.
                let data = said.get(8..).and_then(|d| d.get(..*length));
                let Some(data) = data.filter(|_| header) else {
                    return false;
                };
                match (step, data) {
                    (Step::Info(INFO_MODEL), [.., which, _, _]) => self.which = Some(*which),
                    (Step::Info(_), [.., first, second]) => {
                        self.firmware = Some([*first, *second]);
                    }
                    _ => self.buffer.extend_from_slice(data),
                }
                true
            }
            // A write is echoed.
            Step::Write(..) => header,
            Step::Judge(_) => false,
        }
    }

    /// What the block says now: after a write what was read back.
    fn latest(&self) -> Option<&[u8]> {
        let latest = if self.wrote {
            &self.after
        } else {
            &self.before
        };
        latest.as_deref()
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.now.is_none() && !self.take_step() {
            return None;
        }
        let (step, frame) = self.now.as_ref()?;
        let frame = if std::mem::take(&mut self.send) {
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            self.wrote |= matches!(step, Step::Write(..));
            Some(frame.clone())
        } else {
            None
        };
        let wait = self.rest.take().unwrap_or(Duration::ZERO);
        Some(Exchange {
            frame,
            wait,
            read: true,
        })
    }

    fn answer(&mut self, said: &[u8]) {
        let Some((step, frame)) = self.now.clone() else {
            return;
        };
        if self.take(&step, frame.bytes(), said) {
            // `fail` may have ended the step already.
            self.now = None;
            return;
        }
        self.reads = self.reads.saturating_add(1);
        if said.is_empty() || self.reads >= READS {
            // What writes is never sent twice.
            if matches!(step, Step::Write(..)) || self.sends >= SENDS {
                self.fail(ReadError::NoReply);
            } else {
                self.send = true;
            }
        }
    }

    fn settings(&self) -> Settings {
        let field_asked = match &self.job {
            Job::Change(wanted) => Some(wanted.field()),
            Job::Read | Job::PutBack { .. } => None,
        };
        // Readings that broke off or differed say nothing of the mouse, unless something was written since.
        let usable = self.failed.is_none() || self.wrote;
        let Some(block) = self.latest().filter(|b| usable && b.len() == BLOCK) else {
            let field = field_asked.unwrap_or(InputField::DpiStages);
            let error = self.failed.clone().unwrap_or(ReadError::NotReported);
            return Settings {
                values: vec![(field, Err(error))],
                ..Settings::default()
            };
        };
        let closed = !is_whole(block) || self.which.is_none_or(|w| w >= MODELS);
        let fields = ITEMS
            .iter()
            .map(|i| i.0)
            .filter(|f| field_asked.is_none_or(|w| w == *f))
            .filter(|f| *f != InputField::DpiStages || stages(block).is_some());
        let offers: Vec<Offer> = fields
            .map(|f| offer(block, f, closed, self.model.product))
            .collect();
        let values = offers.iter().map(|o| {
            let value = value(block, self.by_cable(), o.field);
            (o.field, value.ok_or(ReadError::NotReported))
        });
        Settings {
            values: values.collect(),
            not_tried: offers
                .iter()
                .filter(|o| o.read_only.is_none())
                .map(|o| o.field)
                .collect(),
            offers,
            by_hand_only: true,
            ..Settings::default()
        }
    }

    fn whole_block(&self) -> Option<WholeBlock> {
        Some(WholeBlock {
            which: self.which?,
            firmware: self.firmware?,
            before: self.before.clone()?,
            planned: self.planned.clone(),
            after: self.after.clone(),
            wrote: self.wrote,
        })
    }
}

/// Reads the settings.
pub(in crate::input) fn read(model: &'static Model) -> Box<dyn Dialog> {
    Box::new(Talk::new(model, Job::Read))
}

/// Changes one setting. The block is read just before, and only its bytes change.
pub(in crate::input) fn change(model: &'static Model, wanted: &InputSetting) -> Box<dyn Dialog> {
    Box::new(Talk::new(model, Job::Change(wanted.clone())))
}

/// Writes `kept` back, if the mouse of the model `which` with the firmware `firmware` holds `written`, or a mix of it and `from` where writing was cut off.
#[must_use]
pub fn put_back(
    model: &'static Model,
    (which, firmware): (u8, [u8; 2]),
    kept: Vec<u8>,
    written: Vec<u8>,
    from: Option<Vec<u8>>,
) -> Box<dyn Dialog> {
    let job = Job::PutBack {
        which,
        firmware,
        kept,
        written,
        from,
    };
    Box::new(Talk::new(model, job))
}
