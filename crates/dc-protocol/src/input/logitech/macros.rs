//! Macros in the memory of a mouse: one macro fills one sector, from its start.
//!
//! Layout, facts only (`docs/research/stored-macros.md`, "Logitech"): steps of one to five bytes, whose length follows from
//! the first one, up to an `FF`; the checksum in the last two bytes, as in a profile. A button points to one with
//! `00 sector offset(2)`, and a macro can go on in another place with `60 00 sector offset(2)`.
//!
//! What is written is an empty sector, or, to empty it, one that is byte for byte a macro of ours (allowed by the owner on
//! 2026-12-25). [`MacroUse`] is the proof of either, and the guard takes no such write without it. Whether a sector is in
//! use is known only when every profile could be read and every macro that a button plays could be followed to its end.

use std::collections::{BTreeMap, BTreeSet};

use dc_core::ReadError;
use dc_core::input_keys::MouseButton;
use dc_core::macros::{HOLD_MS, Macro, MacroPlay, MacroPress};

use super::buttons::held;
use super::line::{Line, Question, Reply, Walk};
use super::sector::{self, HELD, NORMAL, PLACES, Shape};
use super::stored::{DAMAGED, Held, Part, was_seen};
use super::wire::{MACRO_FORMATS, MacroUse, ONBOARD_PROFILES, PROFILES};
use crate::input::keys::{KeyOutcome, Layout, NotChanged, RawKey};
use crate::input::macros::{
    InMouse, MacroCopy, MacroDialog, MacroOutcome, MacroReading, NotStored, Ours, Place, Progress,
    Takes, There, Use, of_layout,
};
use crate::input::{Exchange, Model};
use dc_core::input_keys::KeyPosition;

const NOT_ALL: &str = "not everything in the memory of the mouse could be read, so nobody can tell which places are free";
const UNREAD: NotStored = NotStored::Mouse(NOT_ALL);
const GOES_ON: NotStored = NotStored::Mouse("another macro of the mouse goes on in this one");

/// The first byte of each step that is written.
const AGAIN_WHILE_HELD: u8 = 0x02;
const WHEEL: u8 = 0x20;
const WAIT: u8 = 0x40;
const CLICK_DOWN: u8 = 0x41;
const CLICK_UP: u8 = 0x42;
const KEY_DOWN: u8 = 0x43;
const KEY_UP: u8 = 0x44;
const MEDIA_DOWN: u8 = 0x45;
const MEDIA_UP: u8 = 0x46;
/// Read and never written: play it for ever, and go on elsewhere.
const FOR_EVER: u8 = 0x03;
const GO_ON: u8 = 0x60;
const END: u8 = 0xFF;

/// The most steps that are followed: more than a memory holds.
const FOLLOWED: usize = 8192;

fn wait(out: &mut Vec<u8>, ms: u16) {
    if ms > 0 {
        let [high, low] = ms.to_be_bytes();
        out.extend([WAIT, high, low]);
    }
}

fn press(out: &mut Vec<u8>, press: MacroPress, hold: u16) {
    let click = |bits: u8| ([CLICK_DOWN, 0, bits], [CLICK_UP, 0, bits]);
    let (down, up) = match press {
        MacroPress::Key(key) => {
            let (modifiers, usage) = (key.modifiers(), key.usage());
            ([KEY_DOWN, modifiers, usage], [KEY_UP, modifiers, usage])
        }
        MacroPress::Media(key) => {
            let [high, low] = key.usage().to_be_bytes();
            ([MEDIA_DOWN, high, low], [MEDIA_UP, high, low])
        }
        MacroPress::Mouse(button) => match button {
            MouseButton::Left => click(0x01),
            MouseButton::Right => click(0x02),
            MouseButton::Middle => click(0x04),
            MouseButton::Back => click(0x08),
            MouseButton::Forward => click(0x10),
            // One step has no up; the time of a press keeps two of them apart.
            MouseButton::WheelUp => return turn(out, 1, hold),
            MouseButton::WheelDown => return turn(out, 0xFF, hold),
        },
    };
    out.extend(down);
    wait(out, hold);
    out.extend(up);
}

fn turn(out: &mut Vec<u8>, by: u8, hold: u16) {
    out.extend([WHEEL, by]);
    wait(out, hold);
}

/// The bytes of a macro whose keys are down for `hold` milliseconds, with its end.
fn encode_with(new: &Macro, hold: u16) -> Vec<u8> {
    let mut round = Vec::new();
    for step in new.steps() {
        press(&mut round, step.press, hold);
        wait(&mut round, step.wait_ms);
    }
    let mut all = match new.play() {
        MacroPlay::Times(times) => round.repeat(times.into()),
        MacroPlay::WhileHeld => {
            round.push(AGAIN_WHILE_HELD);
            round
        }
    };
    all.push(END);
    all
}

/// The bytes of a macro, with its end.
pub(in crate::input) fn encode(new: &Macro) -> Vec<u8> {
    encode_with(new, HOLD_MS)
}

/// A whole sector with these bytes at its start; `None` when they do not fit.
pub(in crate::input) fn sealed(layout: Layout, bytes: &[u8]) -> Option<Vec<u8>> {
    let size = usize::from(known(layout)?.size);
    if bytes.len() > size.checked_sub(2)? {
        return None;
    }
    let mut all = bytes.to_vec();
    all.resize(size, END);
    sector::seal(&mut all);
    Some(all)
}

/// The shape of a copy, when macros are stored in such a memory.
fn known(layout: Layout) -> Option<Shape> {
    Shape::of_copy(layout).filter(|s| MACRO_FORMATS.contains(&s.format))
}

/// Whether these bytes are a whole sector with a macro, for a place beyond the first profile.
pub(in crate::input) fn is_whole(layout: Layout, number: u8, bytes: &[u8]) -> bool {
    let shape = known(layout);
    shape.is_some_and(|s| bytes.len() == usize::from(s.size))
        && number > 1
        && sector::is_whole(bytes)
        && !is_empty(bytes)
        && follow(bytes, 0).is_ok_and(|next| next.is_none())
}

/// Whether nothing is in a sector: it was never written, or it was emptied.
pub(super) fn is_empty(bytes: &[u8]) -> bool {
    let all = |bytes: &[u8], value| bytes.iter().all(|b| *b == value);
    let body = bytes.split_last_chunk::<2>().map(|(body, _)| body);
    !bytes.is_empty()
        && (all(bytes, 0xFF)
            || all(bytes, 0)
            || (sector::is_whole(bytes) && body.is_some_and(|b| all(b, 0xFF))))
}

/// The end of a macro could not be found.
struct Lost;

/// Goes through the macro at `offset` of a sector to its end. Where it goes on, when it does that elsewhere.
fn follow(bytes: &[u8], offset: u16) -> Result<Option<(u8, u16)>, Lost> {
    let (body, _) = bytes.split_last_chunk::<2>().ok_or(Lost)?;
    let mut at = usize::from(offset);
    while let Some(step) = body.get(at..).filter(|s| !s.is_empty()) {
        let length = match step {
            // After these the mouse begins again.
            [END | AGAIN_WHILE_HELD | FOR_EVER, ..] => return Ok(None),
            [GO_ON, 0, sector, high, low, ..] => {
                return Ok(Some((*sector, u16::from_be_bytes([*high, *low]))));
            }
            [GO_ON, ..] => return Err(Lost),
            [0x00..=0x1F, ..] => 1,
            [0x20..=0x3F, ..] => 2,
            [0x40..=0x5F, ..] => 3,
            [0x61..=0x7F, ..] => 5,
            _ => return Err(Lost),
        };
        at = at.checked_add(length).ok_or(Lost)?;
    }
    // It goes on into whatever follows.
    Err(Lost)
}

/// What is known of the memory, once every profile was read.
struct Survey {
    held: Box<Held>,
    /// Each button that plays a macro, by its sector.
    uses: Vec<(u8, Use)>,
    /// The sectors where a macro of another one goes on.
    goes_on: BTreeSet<u8>,
    /// Whether every macro was followed to its end.
    clear: bool,
}

impl Survey {
    fn is_used(&self, number: u8) -> bool {
        self.goes_on.contains(&number) || self.uses.iter().any(|(s, _)| *s == number)
    }

    fn on(&self, number: u8) -> Vec<Use> {
        let here = self.uses.iter().filter(|(s, _)| *s == number);
        here.map(|(_, u)| *u).collect()
    }

    /// The sectors that are neither the list nor a profile.
    fn places(&self) -> std::ops::Range<u8> {
        let shape = self.held.shape;
        shape.profiles.saturating_add(1)..shape.sectors
    }
}

#[derive(Debug)]
enum Job {
    /// The copies that are kept.
    Read(Vec<MacroCopy>),
    Store(MacroCopy),
    Remove(MacroCopy),
    /// Whether it is there.
    Confirm(Vec<MacroCopy>),
}

/// Talks with one mouse about its macros.
#[derive(Debug)]
pub(in crate::input) struct Macros {
    line: Line,
    job: Job,
}

/// How a walk ended before it was through.
enum Stop {
    Asks(Question),
    Ends(MacroOutcome),
}

impl From<Question> for Stop {
    fn from(question: Question) -> Self {
        Self::Asks(question)
    }
}

type Go<T> = Result<T, Stop>;

fn refused<T>(why: NotStored) -> Go<T> {
    Err(Stop::Ends(MacroOutcome::Refused(why)))
}

impl Macros {
    fn new(model: &'static Model, slot: u8, job: Job) -> Option<Self> {
        let line = Line::new(model, slot)?;
        Some(Self { line, job })
    }

    pub(in crate::input) fn read(
        model: &'static Model,
        slot: u8,
        ours: &[MacroCopy],
    ) -> Option<Self> {
        Self::new(model, slot, Job::Read(ours.to_vec()))
    }

    pub(in crate::input) fn store(
        model: &'static Model,
        slot: u8,
        copy: &MacroCopy,
    ) -> Option<Self> {
        Self::new(model, slot, Job::Store(copy.clone()))
    }

    pub(in crate::input) fn remove(
        model: &'static Model,
        slot: u8,
        copy: &MacroCopy,
    ) -> Option<Self> {
        Self::new(model, slot, Job::Remove(copy.clone()))
    }

    pub(in crate::input) fn confirm(
        model: &'static Model,
        slot: u8,
        copies: Vec<MacroCopy>,
    ) -> Option<Self> {
        Self::new(model, slot, Job::Confirm(copies))
    }

    fn sector(&self, round: u8, number: u8, shape: Shape) -> Walk<Reply> {
        self.line.sector(round, (0, number), shape.size)
    }

    /// Nothing more can be asked, and nothing was written yet.
    fn still_there(&self) -> Go<()> {
        match self.line.gone().filter(|_| !self.line.changed()) {
            Some(gone) => Err(Stop::Ends(MacroOutcome::NotRead(gone.clone()))),
            None => Ok(()),
        }
    }

    /// The profile in use, of a mouse whose macros are known.
    fn held(&self) -> Go<Box<Held>> {
        let held = match held(&self.line)? {
            Ok(held) => held,
            Err(KeyOutcome::Refused(NotChanged::ReadOnly(why))) => {
                return refused(NotStored::Mouse(why));
            }
            Err(KeyOutcome::NotRead(ReadError::ModelNotRecognised)) => {
                return refused(NotStored::Model);
            }
            Err(KeyOutcome::NotRead(error)) => {
                return Err(Stop::Ends(MacroOutcome::NotRead(error)));
            }
            Err(_) => return refused(NotStored::Model),
        };
        if !MACRO_FORMATS.contains(&held.shape.format) {
            return refused(NotStored::OtherMemory);
        }
        if !held.whole {
            return refused(NotStored::Mouse(DAMAGED));
        }
        Ok(held)
    }

    /// Reads every profile, and follows every macro that a button plays.
    fn survey(&self) -> Go<Survey> {
        let mut survey = Survey {
            held: self.held()?,
            uses: Vec::new(),
            goes_on: BTreeSet::new(),
            clear: true,
        };
        let shape = survey.held.shape;
        let mut starts = Vec::new();
        for profile in 1..=shape.profiles {
            let bytes = match self.certain(profile, shape)? {
                Some(bytes) if is_known(&bytes) => bytes,
                Some(_) => return refused(NotStored::Damaged(profile)),
                None => return refused(UNREAD),
            };
            for (layer, position) in places() {
                let binding = shape.binding(&bytes, layer, position);
                let Some([_, number, high, low]) = binding.filter(|b| sector::is_macro(*b)) else {
                    continue;
                };
                let position = KeyPosition::in_layer(layer, position);
                survey.uses.push((number, Use { profile, position }));
                starts.push((number, u16::from_be_bytes([high, low])));
            }
        }
        self.follow_all(starts, &mut survey)?;
        Ok(survey)
    }

    /// A sector that is damaged comes alike both times; one that was read wrong does not.
    fn is_damaged(&self, number: u8, shape: Shape) -> Go<bool> {
        let first = self.sector(0, number, shape)?;
        let again = self.certain(number, shape)?;
        Ok(again.is_some_and(|b| !is_known(&b) && first == Ok(b)))
    }

    /// A sector, read once more when it could not be read or is neither whole by its checksum nor empty. `None` when it could
    /// not be read either time.
    fn certain(&self, number: u8, shape: Shape) -> Go<Option<Vec<u8>>> {
        // The round of the second reading, which no write has.
        const ONCE_MORE: u8 = 3;
        let first = self.sector(0, number, shape)?;
        self.still_there()?;
        match first {
            Ok(bytes) if is_known(&bytes) => Ok(Some(bytes)),
            Ok(_) | Err(_) => {
                let again = self.sector(ONCE_MORE, number, shape)?;
                self.still_there()?;
                Ok(again.ok())
            }
        }
    }

    fn follow_all(&self, starts: Vec<(u8, u16)>, survey: &mut Survey) -> Go<()> {
        let shape = survey.held.shape;
        let mut waiting = starts;
        let mut seen = BTreeSet::new();
        while let Some((number, offset)) = waiting.pop() {
            if !seen.insert((number, offset)) {
                continue;
            }
            let next = if number < shape.sectors && seen.len() < FOLLOWED {
                self.sector(0, number, shape)?.ok()
            } else {
                None
            };
            self.still_there()?;
            match next.map(|bytes| follow(&bytes, offset)) {
                Some(Ok(None)) => {}
                Some(Ok(Some((number, offset)))) => {
                    survey.goes_on.insert(number);
                    waiting.push((number, offset));
                }
                // Where it goes on is not known, so any place could be meant.
                Some(Err(Lost)) | None => survey.clear = false,
            }
        }
        Ok(())
    }

    /// The whole memory, beside what we keep of it.
    fn reading(&self, ours: &[MacroCopy]) -> Go<MacroReading> {
        let survey = self.survey()?;
        let shape = survey.held.shape;
        let mut there = BTreeMap::new();
        let mut damaged = BTreeSet::new();
        for number in survey.places() {
            there.insert(number, self.certain(number, shape)?);
            if self.is_damaged(number, shape)? {
                damaged.insert(number);
            }
        }
        let layout = survey.held.layout();
        let ours: Vec<Ours> = of_layout(ours, layout)
            .filter_map(|(of, copy)| {
                let Place::Sector(number) = copy.place() else {
                    return None;
                };
                let now = there.get(&number)?.as_ref();
                let there = compare(copy, now.map(Vec::as_slice));
                let is_damaged = there == There::Unsure && damaged.contains(&number);
                Some(Ours {
                    of,
                    place: copy.place(),
                    there: if is_damaged { There::Damaged } else { there },
                    on: survey.on(number),
                })
            })
            .collect();
        let known = |number: &u8| {
            ours.iter()
                .any(|o| o.place == Place::Sector(*number) && o.there != There::Other)
        };
        let full = |bytes: &Option<Vec<u8>>| bytes.as_ref().is_some_and(|b| !is_empty(b));
        let others = there.iter().filter(|(n, b)| full(b) && !known(n)).count();
        let empty = |bytes: &Option<Vec<u8>>| bytes.as_ref().is_some_and(|b| is_empty(b));
        let mut free = there
            .iter()
            .filter(|(n, b)| survey.clear && empty(b) && !survey.is_used(**n));
        let next = free.next().map(|(n, _)| Place::Sector(*n));
        let count = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let name = &survey.held.name;
        let unread = !survey.clear || there.values().any(Option::is_none);
        Ok(MacroReading {
            layout,
            most: count(there.len()),
            free: count(free.count().saturating_add(usize::from(next.is_some()))),
            unread,
            unsure: (unread && next.is_none()).then_some(NOT_ALL),
            there: count(there.values().filter(|b| full(b)).count()),
            others: count(others),
            ours,
            takes: Takes {
                middle: true,
                wheel: true,
                media: true,
            },
            not_tried: !was_seen(name, Part::Macros),
            combos_not_tried: false,
            next,
            room: usize::from(shape.size).saturating_sub(2),
        })
    }

    /// The place of `copy`, whether a button plays what is there, and what that is.
    fn target(&self, copy: &MacroCopy) -> Go<(Survey, u8, Vec<u8>)> {
        let survey = self.survey()?;
        if survey.held.layout() != copy.layout() {
            return refused(NotStored::OtherDevice);
        }
        let number = match copy.place() {
            Place::Sector(number) if survey.places().contains(&number) => number,
            Place::Sector(_) | Place::Number(_) => return refused(NotStored::OtherDevice),
        };
        match self.certain(number, survey.held.shape)? {
            Some(now) if survey.clear => Ok((survey, number, now)),
            Some(_) | None => refused(UNREAD),
        }
    }

    /// What allows the write of this job, as far as the answers reach.
    fn may_write(&self) -> Option<MacroUse> {
        let (copy, clears) = match &self.job {
            Job::Read(_) | Job::Confirm(_) => return None,
            Job::Store(copy) => (copy, false),
            Job::Remove(copy) => (copy, true),
        };
        let (survey, number, now) = self.target(copy).ok()?;
        let used = survey.is_used(number);
        let shape = survey.held.shape;
        if clears {
            MacroUse::to_empty(shape, number, &now, copy.bytes(), used)
        } else {
            MacroUse::to_fill(shape, number, &now, used)
        }
    }

    /// Writes a whole sector, and reads it back.
    fn write(&self, number: u8, bytes: &[u8], shape: Shape) -> Go<Vec<u8>> {
        // The rounds of the first and only write, and of the reading after it.
        const NEW: u8 = 1;
        self.line.write(NEW, number, bytes)?;
        match self.sector(NEW, number, shape)? {
            Ok(now) => Ok(now),
            Err(error) => Err(Stop::Ends(MacroOutcome::NotConfirmed(
                error,
                Progress::Begun(0),
            ))),
        }
    }

    fn stored(&self, copy: &MacroCopy) -> Go<MacroOutcome> {
        let (survey, number, now) = self.target(copy)?;
        if now == copy.bytes() {
            // Only what was seen to be stored before is ours; the same bytes can be there from another program.
            if copy.progress() != Progress::Whole {
                return refused(NotStored::PlaceTaken);
            }
        } else {
            if survey.is_used(number) || !is_empty(&now) {
                return refused(NotStored::PlaceTaken);
            }
            let after = self.write(number, copy.bytes(), survey.held.shape)?;
            if after != copy.bytes() {
                return Ok(MacroOutcome::NotKept(Progress::Begun(0)));
            }
        }
        Ok(MacroOutcome::Stored(InMouse::seen(copy.clone())))
    }

    fn removed(&self, copy: &MacroCopy) -> Go<MacroOutcome> {
        let (survey, number, now) = self.target(copy)?;
        if is_empty(&now) {
            // Nothing was sent, so nothing was removed. Another mouse of the model at the same place never had it.
            return refused(NotStored::NotThere);
        }
        if now != copy.bytes() {
            return refused(NotStored::NotOurs);
        }
        if let Some(button) = survey.on(number).first() {
            return refused(NotStored::InUse(*button));
        }
        if survey.is_used(number) {
            return refused(GOES_ON);
        }
        let Some(blank) = sealed(copy.layout(), &[]) else {
            return refused(NotStored::Model);
        };
        let after = self.write(number, &blank, survey.held.shape)?;
        Ok(if is_empty(&after) {
            MacroOutcome::Removed
        } else if after == copy.bytes() {
            MacroOutcome::StillThere
        } else {
            MacroOutcome::NotKept(Progress::Begun(0))
        })
    }

    /// Which of these, all of one place, is there.
    fn confirmed(&self, copies: &[MacroCopy]) -> Go<MacroOutcome> {
        let held = self.held()?;
        let first = copies.iter().find(|c| c.layout() == held.layout());
        let Some(Place::Sector(number)) = first.map(MacroCopy::place) else {
            return refused(NotStored::OtherDevice);
        };
        let now = self.certain(number, held.shape)?;
        let mut copies = copies.iter();
        if let Some(copy) = copies.find(|c| now.as_deref() == Some(c.bytes())) {
            return Ok(MacroOutcome::Stored(InMouse::seen(copy.clone())));
        }
        match now {
            Some(now) if is_known(&now) => refused(NotStored::NotOurs),
            Some(_) | None => refused(UNREAD),
        }
    }

    fn walk(&self) -> Go<MacroOutcome> {
        match &self.job {
            Job::Read(ours) => self.reading(ours).map(MacroOutcome::Read),
            Job::Store(copy) => self.stored(copy),
            Job::Remove(copy) => self.removed(copy),
            Job::Confirm(copies) => self.confirmed(copies),
        }
    }
}

/// How the place of a button is called outside.
pub(in crate::input) fn position(key: &RawKey) -> KeyPosition {
    sector::position(key)
}

/// The sector with the macro that a button with these bytes plays.
pub(in crate::input) fn sector_played(block: [u8; 7]) -> Option<u8> {
    let [a, b, c, d, ..] = block;
    sector::is_macro([a, b, c, d]).then_some(b)
}

/// Every place that can have a binding, also those the mouse has no button for.
fn places() -> impl Iterator<Item = (u8, u8)> {
    [NORMAL, HELD]
        .into_iter()
        .flat_map(|layer| (1..=PLACES).map(move |position| (layer, position)))
}

/// Whether a sector was left half written with these bytes.
fn begins_as(ours: &[u8], now: &[u8]) -> bool {
    // A write goes in parts of 16 bytes.
    let first = |b: &[u8]| b.get(..16).map(<[u8]>::to_vec);
    !sector::is_whole(now) && first(now).is_some() && first(now) == first(ours)
}

/// Whether nothing of a sector was lost: its checksum agrees, or it was never written.
pub(super) fn is_known(bytes: &[u8]) -> bool {
    sector::is_whole(bytes) || is_empty(bytes)
}

/// What is at the place of `copy`; one that could not be read is not known to be ours.
fn compare(copy: &MacroCopy, now: Option<&[u8]>) -> There {
    match now {
        Some(now) if now == copy.bytes() => There::Whole,
        Some(now) if is_empty(now) => There::Nothing,
        // One that was cut off begins as ours, and the checksum at its end is not there yet.
        Some(now) if copy.progress() != Progress::Whole && begins_as(copy.bytes(), now) => {
            There::Part
        }
        Some(now) if sector::is_whole(now) => There::Other,
        // Neither ours nor whole: nobody can tell what it is, or whether it was read right.
        Some(_) | None => There::Unsure,
    }
}

impl MacroDialog for Macros {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(waiting) = self.line.waiting() {
            return Some(waiting);
        }
        let Err(Stop::Asks(question)) = self.walk() else {
            return None;
        };
        let may = match (question.feature, question.function, &*question.params) {
            (ONBOARD_PROFILES, 5, [0, number, ..]) if *number > PROFILES => {
                Some(MacroUse::to_read())
            }
            // Never by what allows a profile to be written, also where a sector could be one on another mouse.
            (ONBOARD_PROFILES, 6, _) => Some(self.may_write()?),
            _ => None,
        };
        self.line.send_as(question, may.as_ref())
    }

    fn answer(&mut self, report: &[u8]) {
        self.line.answer(report);
    }

    fn reads_back(&self) -> bool {
        // The last part of a write is its end.
        self.line.has_ended(ONBOARD_PROFILES, 8)
    }

    fn outcome(&self) -> MacroOutcome {
        match self.walk() {
            Ok(end) | Err(Stop::Ends(end)) => end,
            Err(Stop::Asks(_)) if self.line.changed() => {
                MacroOutcome::NotConfirmed(ReadError::NotReadYet, Progress::Begun(0))
            }
            Err(Stop::Asks(_)) => MacroOutcome::NotRead(ReadError::NotReadYet),
        }
    }
}

#[cfg(test)]
mod tests;
