//! The macros that a Razer mouse stores: which there are, storing a new one, and removing one that this app made.
//!
//! Commands and limits, facts only: `docs/research/stored-macros.md`, "Razer". A new macro always gets a number that is
//! free, so that nothing that was there before is touched. The mouse drops commands while it stores, and can say yes and
//! store nothing: after each write it is asked until it is ready, and at the end every byte is read back.

use std::collections::BTreeSet;
use std::time::Duration;

use dc_core::ReadError;

use super::tables::{MICE, Mouse, Profile, Slots};
use super::{BOTH, Block, GET, LIVE, ONLY, decode, mouse};
use crate::input::keys::RawKey;
use crate::input::macros::{
    InMouse, MacroCopy, MacroDialog, MacroOutcome, MacroReading, NotStored, Ours, Place, Progress,
    There, Use, of_layout,
};
use crate::input::razer::{has, settings};
use crate::input::{Exchange, Model};
use dc_core::input_keys::KeyAction;

pub(in crate::input) use super::place;
use line::{Halt, Line, Need, No, PAUSE, Reply, Walk, is_done, stop};
pub(in crate::input::razer::buttons) use line::{Heard, Key, hear};
pub use proof::MacroUse;
use proof::{Before, LISTED, Numbers, Uses, room};
pub(in crate::input::razer) use proof::{
    COUNT, CREATE, DELETE, LIST, READ, SIZE, STORAGE, WRITE, asks,
};
pub(in crate::input::razer::buttons) use proof::{PART, length, part, parts};
pub(in crate::input::razer) use steps::block;
pub(in crate::input) use steps::{encode, is_whole, played};

/// The mice on which somebody was seen to store a macro.
const SEEN: [u16; 3] = [0x0099, 0x00A7, 0x00A8];
/// More numbers than any mouse has macros; a longer list is not read.
const MOST_LISTED: u16 = 1024;
/// The buttons of the side plates, which only the mice have that list them.
const SIDE_PLATES: std::ops::RangeInclusive<u8> = 0x40..=0x55;
/// Two mice that stay without macros: their answers name no layer, so a late one can pass for the other layer.
const NO_LAYER: [u16; 2] = [0x0059, 0x005A];
/// How many numbers that are not in the list are asked for, to find one that is free.
const TRIES: usize = 8;
/// How often the mouse is asked whether it is ready after a write.
const READY: u32 = 8;

/// The rounds of questions that are asked more than once: before anything was written, at the end, and after each write.
const BEFORE: u32 = 0;
const BACK: u32 = 1;
/// Asked again as the very last thing before a write.
const LAST: u32 = 2;
/// While the list and the count do not agree, which can be so for a while after a macro was deleted. One round for each try,
/// beside the round it is for.
const LAGS: u32 = 0x20;
/// How often they are asked for again, and the pause before.
const LAG_TRIES: u32 = 8;
const LAG: Duration = Duration::from_millis(250);
/// Buttons that were refused are asked for again later.
const LATER: u32 = 3;
const GONE: u32 = 0x10;
const WRITTEN: u32 = 0x100;

#[derive(Debug)]
enum Job {
    /// The copies that are of such a mouse, each with its number among those that were given.
    Read(Vec<(usize, MacroCopy)>),
    Store(MacroCopy),
    Remove(MacroCopy),
    /// Which of these, all of one number, is there.
    Confirm(Vec<MacroCopy>),
}

/// Talks with one mouse about its macros.
#[derive(Debug)]
pub(in crate::input) struct Macros {
    model: &'static Model,
    mouse: &'static Mouse,
    line: Line,
    job: Job,
    /// The places that the kept copy of the buttons has: the mouse told of each of them once.
    copied: Vec<(u8, u8)>,
}

/// The memory for macros, as the mouse describes it.
#[derive(Debug, Clone, Copy)]
struct Memory {
    most: u16,
    free: u32,
}

fn word(said: &[u8], at: usize) -> u16 {
    let bytes = said.get(at..).and_then(<[u8]>::first_chunk::<2>);
    bytes.map_or(0, |b| u16::from_be_bytes(*b))
}

fn long(said: &[u8], at: usize) -> u32 {
    let bytes = said.get(at..).and_then(<[u8]>::first_chunk::<4>);
    bytes.map_or(0, |b| u32::from_be_bytes(*b))
}

fn number(copy: &MacroCopy) -> Option<u16> {
    match copy.place() {
        Place::Number(number) => Some(number),
        Place::Sector(_) => None,
    }
}

impl Macros {
    /// Only a mouse whose buttons are changed here.
    fn new(model: &'static Model, job: Job) -> Option<Self> {
        // A keyboard is not asked at all: nobody showed a macro stored in one.
        let mouse = mouse(model).filter(|m| m.kind == super::Kind::Mouse && m.layout.is_some())?;
        if NO_LAYER.contains(&model.product) {
            return None;
        }
        Some(Self {
            model,
            mouse,
            line: Line::new(model, mouse.transaction(model)),
            job,
            copied: Vec::new(),
        })
    }

    pub(in crate::input) fn read(model: &'static Model, ours: &[MacroCopy]) -> Option<Self> {
        let layout = mouse(model)?.layout?;
        let ours = of_layout(ours, layout).map(|(of, c)| (of, c.clone()));
        let ours = ours.collect();
        Self::new(model, Job::Read(ours))
    }

    pub(in crate::input) fn store(
        model: &'static Model,
        copy: &MacroCopy,
        copied: Vec<(u8, u8)>,
    ) -> Option<Self> {
        let dialog = Self::new(model, Job::Store(copy.clone())).filter(|m| m.is_for(copy))?;
        Some(Self { copied, ..dialog })
    }

    pub(in crate::input) fn remove(
        model: &'static Model,
        copy: &MacroCopy,
        copied: Vec<(u8, u8)>,
    ) -> Option<Self> {
        let dialog = Self::new(model, Job::Remove(copy.clone())).filter(|m| m.is_for(copy))?;
        Some(Self { copied, ..dialog })
    }

    pub(in crate::input) fn confirm(model: &'static Model, copies: &[MacroCopy]) -> Option<Self> {
        let dialog = Self::new(model, Job::Confirm(copies.to_vec()))?;
        copies.iter().all(|c| dialog.is_for(c)).then_some(dialog)
    }

    fn is_for(&self, copy: &MacroCopy) -> bool {
        self.mouse.layout == Some(copy.layout()) && number(copy).is_some()
    }

    /// How it stands when nothing more is heard.
    fn unheard(&self, why: ReadError) -> MacroOutcome {
        if !self.line.wrote() {
            return MacroOutcome::NotRead(why);
        }
        let progress = match &self.job {
            Job::Read(_) | Job::Confirm(_) => Progress::Begun(0),
            Job::Store(copy) => self.confirmed(copy),
            Job::Remove(copy) => copy.progress(),
        };
        MacroOutcome::NotConfirmed(why, progress)
    }

    /// How many bytes from the start are ours, by the answers so far: the mouse said that it took them, and gave them back at
    /// the end.
    fn confirmed(&self, copy: &MacroCopy) -> Progress {
        let same = |from: &usize| {
            let write = Key {
                id: WRITE,
                arguments: proof::part(copy, *from, true)?,
                round: BEFORE,
            };
            self.line.heard(&write).filter(|reply| is_done(reply))?;
            let (key, bytes) = Self::part(copy, *from, BACK)?;
            let said = self.line.heard(&key)?.as_ref().ok()?;
            said.get(7..)?.starts_with(&bytes).then_some(bytes.len())
        };
        let seen: usize = parts(copy).map_while(|from| same(&from)).sum();
        Progress::Begun(u16::try_from(seen).unwrap_or(0))
    }

    /// The question for the part that begins at `from`, and what it should give.
    fn part(copy: &MacroCopy, from: usize, round: u32) -> Option<(Key, Vec<u8>)> {
        let arguments = proof::part(copy, from, false)?;
        let bytes = copy.bytes().get(from..)?.chunks(proof::PART).next()?;
        let key = Key {
            id: READ,
            arguments,
            round,
        };
        Some((key, bytes.to_vec()))
    }

    fn ask_key(&self, key: Key) -> Walk<Reply> {
        self.line.ask(Need {
            key,
            pause: Duration::ZERO,
            by: None,
        })
    }

    /// Asks something without which nothing goes on: `None` when it is refused.
    fn ask(&self, id: u16, arguments: Vec<u8>, round: u32) -> Walk<Option<Vec<u8>>> {
        self.must_hear(Key {
            id,
            arguments,
            round,
        })
    }

    fn must_hear(&self, key: Key) -> Walk<Option<Vec<u8>>> {
        self.told(self.ask_key(key)?)
    }

    fn told(&self, reply: Reply) -> Walk<Option<Vec<u8>>> {
        match reply {
            Ok(said) => Ok(Some(said)),
            Err(No::Refused) => Ok(None),
            Err(No::Silent) => stop(self.unheard(self.line.why())),
        }
    }

    fn write(&self, id: u16, arguments: Vec<u8>, by: &MacroUse) -> Walk<Reply> {
        self.line.ask(Need {
            key: Key {
                id,
                arguments,
                round: BEFORE,
            },
            pause: Duration::ZERO,
            by: Some(by.clone()),
        })
    }

    fn memory(&self) -> Walk<Memory> {
        let said = self.ask(STORAGE, Vec::new(), BEFORE)?.unwrap_or_default();
        let memory = Memory {
            most: word(&said, 0),
            free: long(&said, 6),
        };
        // One mouse without it said yes, with zeros everywhere.
        if memory.most == 0 || long(&said, 2) == 0 {
            return stop(MacroOutcome::Refused(NotStored::NoMemory));
        }
        Ok(memory)
    }

    /// List and count, asked again for a while when they do not agree.
    fn settled(&self, round: u32) -> Walk<Numbers> {
        let mut numbers = self.numbers(round, Duration::ZERO)?;
        let first = LAGS.saturating_add(round.saturating_mul(LAG_TRIES));
        for again in 0..LAG_TRIES {
            if numbers.agree() {
                break;
            }
            numbers = self.numbers(first.saturating_add(again), LAG)?;
        }
        Ok(numbers)
    }

    /// List and count, asked for after `pause`.
    fn numbers(&self, round: u32, pause: Duration) -> Walk<Numbers> {
        // A list that is not there never agrees with a count.
        let mut numbers = Numbers {
            total: u16::MAX,
            ..Numbers::default()
        };
        let count = self.line.ask(Need {
            key: Key {
                id: COUNT,
                arguments: Vec::new(),
                round,
            },
            pause,
            by: None,
        })?;
        let Some(count) = self.told(count)? else {
            return Ok(numbers);
        };
        numbers.count = word(&count, 0);
        let mut start = 0_u16;
        loop {
            let Some(said) = self.ask(LIST, start.to_be_bytes().to_vec(), round)? else {
                numbers.total = u16::MAX;
                return Ok(numbers);
            };
            numbers.total = word(&said, 2);
            let left = numbers.total.saturating_sub(start).min(LISTED);
            let listed = said.get(4..).unwrap_or_default().as_chunks::<2>().0;
            let listed = listed.iter().map(|n| u16::from_be_bytes(*n));
            let there = listed.take(left.into()).filter(|n| *n != 0);
            numbers.all.extend(there);
            start = start.saturating_add(LISTED);
            if start >= numbers.total || start >= MOST_LISTED {
                return Ok(numbers);
            }
        }
    }

    /// The profiles there are; `None` when the mouse does not say.
    fn profiles(&self) -> Walk<Option<Vec<u8>>> {
        let slots = match self.mouse.profile {
            Profile::Only => return Ok(Some(vec![ONLY])),
            Profile::Now => return Ok(None),
            Profile::Asked(_) => Slots::Several,
            Profile::Found(slots) => slots,
        };
        let length = has::of(self.model.product).and_then(|h| h.choose);
        let said = self.must_hear(proof::profiles(length.unwrap_or(6), BEFORE))?;
        Ok(match said {
            Some(said) => settings::profiles(&said).ok(),
            None => (slots == Slots::One).then(|| vec![ONLY]),
        })
    }

    /// Every button in both layers, and those that only other mice are known to have: the table of a mouse leaves out what
    /// is not changed on it, such as the steps of its wheel, and another program can have put a macro there.
    fn places(&self) -> Vec<(u8, u8)> {
        let id = self.mouse.transaction(self.model);
        let others = MICE.iter().filter(|m| m.answers(id));
        let others = others.flat_map(|m| m.buttons.iter().map(|b| b.0));
        let mut more: Vec<u8> = others
            .filter(|p| !self.mouse.has(*p) && !SIDE_PLATES.contains(p))
            .collect();
        more.sort_unstable();
        more.dedup();
        // All of one layer before the other: an answer does not say of which it is, so a late one must be of another button.
        let of_layer = |layer: &u8| {
            let listed = self.mouse.buttons.iter().map(|b| b.0);
            let all = listed.chain(more.iter().copied());
            all.map(|position| (*layer, position)).collect::<Vec<_>>()
        };
        BOTH.iter().flat_map(of_layer).collect()
    }

    /// What a button plays or does; `None` when the mouse refuses to tell.
    fn button(&self, profile: u8, place: (u8, u8)) -> Walk<Option<Block>> {
        self.button_in(BEFORE, profile, place)
    }

    fn button_in(
        &self,
        round: u32,
        profile: u8,
        (layer, position): (u8, u8),
    ) -> Walk<Option<Block>> {
        let asked = vec![profile, position, layer, 0, 0, 0, 0, 0, 0, 0];
        let said = self.ask(GET, asked, round)?;
        Ok(said.and_then(|s| s.get(3..)?.first_chunk().copied()))
    }

    /// What every button of every profile plays, in both layers, and what the mouse does now.
    fn uses(&self) -> Walk<Uses> {
        let mut uses = Uses::default();
        let Some(profiles) = self.profiles()? else {
            return Ok(uses);
        };
        let places = self.places();
        // To show what is there, a button that it refused to tell of in one profile is not asked for again in the others.
        // Before a write every one is asked for: a refusal can be of that profile.
        let only_shown = matches!(self.job, Job::Read(_));
        let mut lacks: Vec<(u8, u8)> = Vec::new();
        let mut told = Vec::new();
        let mut whole = !profiles.is_empty();
        for &profile in &profiles {
            // One that does not know the question can answer it with zeros.
            let mut clicks = false;
            for place in &places {
                if only_shown && lacks.contains(place) {
                    continue;
                }
                if let Some(does) = self.button(profile, *place)? {
                    clicks |= matches!(decode(does), KeyAction::Mouse(_));
                    self.note(&mut uses, profile, *place, does);
                    // It has this button, so the refusal in another profile is of that profile.
                    whole &= !lacks.contains(place);
                    told.push(*place);
                } else {
                    // Such a mouse can lack buttons of its table; one that is only known from others is asked in case it is
                    // there.
                    let may_lack = self.mouse.may_lack() || !self.mouse.has(place.1);
                    whole &= may_lack && !told.contains(place);
                    lacks.push(*place);
                }
            }
            whole &= clicks;
        }
        whole &= self.lives(&mut uses, &told)?;
        // What is not certain already needs no more questions.
        uses.whole = whole && (only_shown || self.lacks(&lacks, &profiles)?);
        Ok(uses)
    }

    /// Whether the buttons of its own table that the mouse refused to tell of are not on it: the copy that was made of its
    /// buttons does not have them either, and it refuses them once more now that all others were asked for.
    fn lacks(&self, refused: &[(u8, u8)], profiles: &[u8]) -> Walk<bool> {
        let mut own: Vec<(u8, u8)> = refused
            .iter()
            .filter(|p| self.mouse.has(p.1))
            .copied()
            .collect();
        own.sort_unstable();
        own.dedup();
        if own.iter().any(|p| self.copied.contains(p)) {
            return Ok(false);
        }
        for profile in [LIVE].iter().chain(profiles) {
            for place in &own {
                if self.button_in(LATER, *profile, *place)?.is_some() {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Adds what the mouse does now, which another program can have changed without storing it. Whether all of it was told: a
    /// mouse can have no answer for it apart from what it stored, and then for no button of the layer.
    fn lives(&self, uses: &mut Uses, told: &[(u8, u8)]) -> Walk<bool> {
        let mut whole = true;
        for layer in BOTH {
            let (mut answers, mut refusals) = (0_usize, 0_usize);
            let mut clicks = false;
            let mut seen = Vec::new();
            for place in told.iter().filter(|p| p.0 == *layer) {
                if seen.contains(place) {
                    continue;
                }
                seen.push(*place);
                match self.button(LIVE, *place)? {
                    Some(does) => {
                        answers = answers.saturating_add(1);
                        clicks |= matches!(decode(does), KeyAction::Mouse(_));
                        self.note(uses, LIVE, *place, does);
                    }
                    None => refusals = refusals.saturating_add(1),
                }
            }
            let not_apart = self.mouse.may_lack()
                || self.mouse.profile == Profile::Only
                || *layer != super::NORMAL;
            whole &= match (answers, refusals) {
                (0, _) => not_apart,
                (_, 0) => clicks || *layer != super::NORMAL,
                (_, _) => false,
            };
        }
        Ok(whole)
    }

    /// Notes that a button plays a macro. What the mouse does now is one more use only where it is not also stored.
    fn note(&self, uses: &mut Uses, profile: u8, (layer, position): (u8, u8), block: Block) {
        let Some(number) = steps::played(block) else {
            return;
        };
        let position = self.mouse.place(&RawKey {
            layer,
            position,
            block,
        });
        let stored = uses.of(number).any(|u| u.position == position);
        if profile != LIVE || !stored {
            uses.all.push((number, Use { profile, position }));
        }
    }

    /// The length the mouse gives a macro; `None` when it refuses, which it does for one that is not there.
    fn size(&self, number: u16, round: u32) -> Walk<Option<u32>> {
        let said = self.ask(SIZE, number.to_be_bytes().to_vec(), round)?;
        Ok(said.map(|s| long(&s, 2)))
    }

    /// The same after a write, when the mouse may not answer for a while: `Err` when nothing came.
    fn size_later(
        &self,
        number: u16,
        round: u32,
        pause: Duration,
    ) -> Walk<Result<Option<u32>, ()>> {
        let reply = self.line.ask(Need {
            key: Key {
                id: SIZE,
                arguments: number.to_be_bytes().to_vec(),
                round,
            },
            pause,
            by: None,
        })?;
        Ok(match reply {
            Ok(said) => Ok(Some(long(&said, 2))),
            Err(No::Refused) => Ok(None),
            Err(No::Silent) => Err(()),
        })
    }

    /// How many bytes from the start are those of the copy.
    fn same(&self, copy: &MacroCopy, round: u32) -> Walk<usize> {
        Ok(self.same_or_unread(copy, round)?.0)
    }

    /// The same, and whether it ended at a part that the mouse refused to give: that says nothing of its bytes.
    fn same_or_unread(&self, copy: &MacroCopy, round: u32) -> Walk<(usize, bool)> {
        let mut same = 0_usize;
        for from in parts(copy) {
            let Some((key, bytes)) = Self::part(copy, from, round) else {
                break;
            };
            let Some(said) = self.must_hear(key)? else {
                return Ok((same, true));
            };
            if !said.get(7..).is_some_and(|s| s.starts_with(&bytes)) {
                break;
            }
            same = same.saturating_add(bytes.len());
        }
        Ok((same, false))
    }

    fn there(&self, copy: &MacroCopy, number: u16, numbers: &Numbers) -> Walk<There> {
        let all = copy.bytes().len();
        let Some(size) = self.size(number, BEFORE)? else {
            // One refusal can be of the moment: list and count must say the same.
            let gone = numbers.agree() && !numbers.all.contains(&number);
            return Ok(if gone { There::Nothing } else { There::Unsure });
        };
        if usize::try_from(size) != Ok(all) {
            return Ok(There::Other);
        }
        let (same, unread) = self.same_or_unread(copy, BEFORE)?;
        Ok(match copy.progress() {
            _ if unread => There::Unsure,
            _ if same == all => There::Whole,
            // Of one of which nothing was seen only number and length say that it is ours: it is shown, and stays.
            Progress::Begun(seen) if same >= usize::from(seen) => There::Part,
            Progress::Begun(_) | Progress::Whole => There::Other,
        })
    }

    /// A number that nothing has: not in the list, refused when asked for, not of a button, and not of an older copy.
    fn free_number(
        &self,
        listed: &[u16],
        uses: &Uses,
        ours: &[(usize, MacroCopy)],
    ) -> Walk<Option<u16>> {
        let taken = |n: &u16| {
            listed.contains(n)
                || uses.of(*n).next().is_some()
                || ours.iter().any(|(_, c)| number(c) == Some(*n))
        };
        for candidate in (1..u16::MAX).filter(|n| !taken(n)).take(TRIES) {
            if self.size(candidate, BEFORE)?.is_none() {
                return Ok(Some(candidate));
            }
        }
        Ok(None)
    }

    fn reading(&self, copies: &[(usize, MacroCopy)]) -> Walk<MacroOutcome> {
        let memory = self.memory()?;
        let numbers = self.settled(BEFORE)?;
        let uses = self.uses()?;
        let mut ours = Vec::new();
        for (of, copy) in copies {
            let Some(number) = number(copy) else { continue };
            let there = self.there(copy, number, &numbers)?;
            ours.push(Ours {
                of: *of,
                place: copy.place(),
                there,
                on: uses.of(number).collect(),
            });
        }
        let known = |o: &&Ours| matches!(o.there, There::Whole | There::Part);
        // Two copies can say the same of one place.
        let known: BTreeSet<Place> = ours.iter().filter(known).map(|o| o.place).collect();
        let known = u16::try_from(known.len()).unwrap_or(u16::MAX);
        let left = memory.most.saturating_sub(numbers.count);
        let room = room(memory.free);
        let unsure = if !numbers.agree() {
            Some(proof::LISTS)
        } else if !uses.whole {
            Some(proof::BUTTONS)
        } else {
            None
        };
        let has_room = left > 0 && room > 0;
        let next = if unsure.is_none() && has_room {
            self.free_number(&numbers.all, &uses, copies)?
        } else {
            None
        };
        // It gives a length for numbers that its list does not have.
        let unlisted = (has_room && next.is_none()).then_some(proof::LISTS);
        let unsure = unsure.or(unlisted);
        let Some(layout) = self.mouse.layout else {
            return stop(MacroOutcome::Refused(NotStored::Model));
        };
        Ok(MacroOutcome::Read(MacroReading {
            layout,
            most: memory.most,
            free: next.map_or(0, |_| left),
            unread: unsure.is_some(),
            unsure,
            there: numbers.count,
            others: numbers.count.saturating_sub(known),
            ours,
            takes: steps::TAKES,
            not_tried: !SEEN.contains(&self.model.product),
            combos_not_tried: true,
            next: next.map(Place::Number),
            room,
        }))
    }

    /// Whether the mouse is ready for the next command after a write: it then gives the macro our length.
    fn is_ready(&self, copy: &MacroCopy, number: u16, write: u32) -> Walk<bool> {
        let round = WRITTEN.saturating_mul(write.saturating_add(1));
        for again in 0..READY {
            let size = self.size_later(number, round.saturating_add(again), PAUSE)?;
            let all = copy.bytes().len();
            if size.is_ok_and(|s| s.is_some_and(|s| usize::try_from(s) == Ok(all))) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Sends the macro. No part goes out unless the mouse said that it made the macro: when it was busy, what has the number
    /// now can be of another program. After that it stops at the first write that is refused, or after which the mouse is not
    /// ready.
    ///
    /// Whether the mouse said that it made the macro: without that nothing that is there is ours, also not the same bytes.
    fn send(&self, copy: &MacroCopy, number: u16, by: &MacroUse) -> Walk<bool> {
        let Some(create) = proof::create(copy) else {
            return Ok(false);
        };
        if !is_done(&self.write(CREATE, create, by)?) {
            return Ok(false);
        }
        if !self.is_ready(copy, number, 0)? {
            return Ok(true);
        }
        for (write, from) in (1_u32..).zip(parts(copy)) {
            let Some(part) = proof::part(copy, from, true) else {
                return Ok(true);
            };
            if self.write(WRITE, part, by)? == Err(No::Refused)
                || !self.is_ready(copy, number, write)?
            {
                return Ok(true);
            }
        }
        Ok(true)
    }

    /// Whether all of it is there.
    fn is_there(&self, copy: &MacroCopy, number: u16) -> Walk<bool> {
        let all = copy.bytes().len();
        let size = self.size(number, BEFORE)?;
        Ok(size.is_some_and(|s| usize::try_from(s) == Ok(all)) && self.same(copy, BEFORE)? == all)
    }

    /// Whether something of our length is there, and the mouse refused to give a part of it.
    fn is_unread(&self, copy: &MacroCopy, number: u16) -> Walk<bool> {
        let size = self.size(number, BEFORE)?;
        let long = size.is_some_and(|s| usize::try_from(s) == Ok(copy.bytes().len()));
        Ok(long && self.same_or_unread(copy, BEFORE)?.1)
    }

    fn storing(&self, copy: &MacroCopy, number: u16) -> Walk<MacroOutcome> {
        let all = copy.bytes().len();
        let memory = self.memory()?;
        if self.size(number, BEFORE)?.is_some() {
            // Only what was seen to be stored before is ours; the same bytes can be there from another program.
            let ours = copy.progress() == Progress::Whole && self.is_there(copy, number)?;
            return Ok(if ours {
                MacroOutcome::Stored(InMouse::seen(copy.clone()))
            } else {
                MacroOutcome::Refused(NotStored::PlaceTaken)
            });
        }
        let uses = self.uses()?;
        // The buttons take seconds. Whether the number is still free is asked last, right before the write.
        let numbers = self.settled(LAST)?;
        let now = Before {
            numbers: &numbers,
            most: memory.most,
            free: memory.free,
            size: self.size(number, LAST)?,
            uses: &uses,
        };
        let by = match MacroUse::store((self.mouse, self.model), copy, &now) {
            Ok(by) => by,
            Err(why) => return Ok(MacroOutcome::Refused(why)),
        };
        let made = self.send(copy, number, &by)?;
        let size = self.size(number, BACK)?;
        if !made || size.is_none_or(|s| usize::try_from(s) != Ok(all)) {
            return Ok(MacroOutcome::NotKept(Progress::Begun(0)));
        }
        Ok(if self.same(copy, BACK)? == all {
            MacroOutcome::Stored(InMouse::seen(copy.clone()))
        } else {
            MacroOutcome::NotKept(self.confirmed(copy))
        })
    }

    /// Whether the macro is not there: the list, the count and the macro itself must say so. `before` is what was there
    /// when it was: then there is one less.
    fn is_gone(&self, number: u16, before: Option<&Numbers>, round: u32) -> Walk<bool> {
        let now = match before {
            None => self.settled(round)?,
            Some(_) => self.numbers(round, Duration::ZERO)?,
        };
        Ok(match before {
            None => now.agree() && !now.all.contains(&number),
            // After a macro was deleted the list can leave out others, so it need not have as many as are counted.
            Some(before) => {
                now.count.checked_add(1) == Some(before.count)
                    && now.total == now.count
                    && !now.all.contains(&number)
            }
        })
    }

    fn removing(&self, copy: &MacroCopy, number: u16) -> Walk<MacroOutcome> {
        self.memory()?;
        if self.size(number, BEFORE)?.is_none() {
            // Nothing was sent, so nothing was removed. Another mouse of the model at the same place never had it.
            return Ok(MacroOutcome::Refused(
                if self.is_gone(number, None, BEFORE)? {
                    NotStored::NotThere
                } else {
                    NotStored::Mouse(proof::LISTS)
                },
            ));
        }
        let uses = self.uses()?;
        let before = self.numbers(LAST, Duration::ZERO)?;
        // Last, so that nothing is asked between this and the command, and its length once more after its bytes.
        let same = self.same(copy, BEFORE)?;
        let size = self.size(number, LAST)?.unwrap_or(0);
        let by = match MacroUse::remove((self.mouse, self.model), copy, (size, same), &uses) {
            Ok(by) => by,
            Err(why) => return Ok(MacroOutcome::Refused(why)),
        };
        // What it answers does not count: only whether the macro is there afterwards.
        let _ = self.write(DELETE, number.to_be_bytes().to_vec(), &by)?;
        let mut there = false;
        // At first in short steps, and then, while only the list still has it, in longer ones.
        for again in 0..READY.saturating_add(LAG_TRIES) {
            let round = GONE.saturating_add(again);
            let pause = if again < READY { PAUSE } else { LAG };
            match self.size_later(number, round, pause)? {
                Ok(None) if self.is_gone(number, Some(&before), round)? => {
                    return Ok(MacroOutcome::Removed);
                }
                Ok(Some(_)) => {
                    there = true;
                    if again >= READY {
                        break;
                    }
                }
                // What it said before is over.
                Ok(None) => there = false,
                Err(()) => {}
            }
        }
        Ok(if there {
            MacroOutcome::StillThere
        } else {
            self.unheard(self.line.why())
        })
    }

    fn confirming(&self, copies: &[MacroCopy]) -> Walk<MacroOutcome> {
        let mut unread = false;
        for copy in copies {
            let Some(number) = number(copy) else { continue };
            if self.is_there(copy, number)? {
                return Ok(MacroOutcome::Stored(InMouse::seen(copy.clone())));
            }
            unread |= self.is_unread(copy, number)?;
        }
        stop(MacroOutcome::Refused(if unread {
            NotStored::Mouse(proof::PART_UNREAD)
        } else {
            NotStored::NotOurs
        }))
    }

    fn walk(&self) -> Walk<MacroOutcome> {
        let of = |copy| number(copy).map(|n| (copy, n));
        match &self.job {
            Job::Read(ours) => self.reading(ours),
            Job::Store(copy) => match of(copy) {
                Some((copy, number)) => self.storing(copy, number),
                None => stop(MacroOutcome::Refused(NotStored::OtherDevice)),
            },
            Job::Confirm(copies) => self.confirming(copies),
            Job::Remove(copy) => match of(copy) {
                Some((copy, number)) => self.removing(copy, number),
                None => stop(MacroOutcome::Refused(NotStored::OtherDevice)),
            },
        }
    }
}

impl MacroDialog for Macros {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(next) = self.line.go_on() {
            return Some(next);
        }
        match self.walk() {
            Err(Halt::Need(need)) => self.line.begin(*need),
            Ok(_) | Err(Halt::Stop(_)) => None,
        }
    }

    fn answer(&mut self, report: &[u8]) {
        self.line.answer(report);
    }

    fn reads_back(&self) -> bool {
        self.line.wrote() && self.line.is_asking(READ)
    }

    fn outcome(&self) -> MacroOutcome {
        match self.walk() {
            Ok(outcome) => outcome,
            Err(Halt::Stop(outcome)) => *outcome,
            Err(Halt::Need(_)) => self.unheard(ReadError::NotReadYet),
        }
    }
}

mod line;
mod proof;
mod steps;
#[cfg(test)]
mod tests;
