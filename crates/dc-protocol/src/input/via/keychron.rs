//! What Keychron keyboards have beside VIA, whatever their switches: how often they report, the debounce, and the time until they sleep.
//!
//! derived-upstream, facts only: the firmware the maker published, `Keychron/qmk_firmware` 57e682ca (GPL-2.0-or-later),
//! `keyboards/keychron/common/`: `keychron_raw_hid.h` and `.c`, `usb_report_rate.c`, `debounce/keychron_debounce.c`, `wireless/wireless.c`.
//! No keyboard was read.
//!
//! All of it is behind one command, `A7`, whose second byte says what is meant. The first question is which of them the keyboard has. A
//! change is stored at once by the keyboard, so there is nothing to keep afterwards; it is sent once and read again. What a change does not
//! mean goes back as it was read: the kind of debounce, and the time until the light goes out.
//!
//! Not every keyboard is built with all of it. Which one is, the build files of that firmware say (`more.txt`), and only those are asked:
//! elsewhere `A7` can mean anything.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Limits, Offer};

use super::{Ask, Outcome, Question, letters, version};
use crate::input::Exchange;
use crate::input::settings::{Dialog, Settings};

/// Which keyboard is built with what: `scripts/keychron-more.py`.
static BUILT: &str = include_str!("more.txt");
/// The version of these commands that is spoken: `MISC_PROTOCOL_VERSION`.
const VERSION: [u8; 2] = [2, 0];
/// The rates, by the number the keyboard has for them.
const RATES: [u16; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
/// The kinds of debounce there are; the last is none at all, which takes no time.
const KINDS: u8 = 7;
const NO_DEBOUNCE: u8 = 6;
/// The longest debounce that is offered. The keyboard takes up to 255 ms, with which it misses keys.
const LONGEST: u8 = 50;
/// The shortest times it takes, in seconds: until the light goes out, and until it sleeps.
const LIGHT: u16 = 5;
const SLEEP: u16 = 60;
/// What is offered for the second.
const SLEEPS: [u16; 9] = [60, 120, 300, 600, 900, 1800, 3600, 7200, 14_400];

/// Whether the keyboard with these ids is built with what this letter stands for in the list.
pub(super) fn has_letter((vendor, product): (u16, u16), letter: char) -> bool {
    let ids = format!("{vendor:04x} {product:04x} ");
    let line = BUILT.lines().find_map(|line| line.strip_prefix(&ids));
    let letters = line.and_then(|l| l.split(' ').next());
    letters.is_some_and(|l| l.contains(letter))
}

/// What the keyboard with these ids is built with, in the order it is asked for.
fn built_with(ids: (u16, u16)) -> Vec<Item> {
    let has = |i: &Item| has_letter(ids, i.letter());
    Item::ALL.into_iter().filter(has).collect()
}

/// Whether the keyboard with these ids has any of them.
pub(super) fn is(ids: (u16, u16)) -> bool {
    !built_with(ids).is_empty()
}

/// Whether the keyboard with these ids is built with magnetic keys, by the same list.
pub(super) fn is_magnetic(ids: (u16, u16)) -> bool {
    has_letter(ids, 'h')
}

/// What is sent after `A7`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum More {
    /// Which of these it has.
    Which,
    Debounce,
    /// Its kind and its time.
    SetDebounce(u8, u8),
    /// When the light goes out and when it sleeps, on its battery.
    Sleep,
    SetSleep(u16, u16),
    Rate,
    SetRate(u8),
    /// How many pairs of keys it has room for (`letters.rs`).
    Room,
    /// So many pairs, from this one on.
    Pairs(u8, u8),
    /// The pair at this place.
    SetPair(u8, letters::Pair),
    /// Stores all pairs.
    StorePairs,
}

impl More {
    /// The bytes that name it, with `A7`. The answer starts with the same ones, and then says whether it was taken.
    pub(super) fn head(self) -> Vec<u8> {
        let command = match self {
            Self::Which => 0x01,
            Self::Debounce => 0x05,
            Self::SetDebounce(..) => 0x06,
            Self::Sleep => 0x0B,
            Self::SetSleep(..) => 0x0C,
            Self::Rate => 0x0D,
            Self::SetRate(_) => 0x0E,
            Self::Room => 0x07,
            Self::Pairs(..) => 0x08,
            Self::SetPair(..) => 0x09,
            Self::StorePairs => 0x0A,
        };
        vec![0xA7, command]
    }

    /// What follows them.
    pub(super) fn rest(self) -> Vec<u8> {
        match self {
            Self::Which
            | Self::Debounce
            | Self::Sleep
            | Self::Rate
            | Self::Room
            | Self::StorePairs => Vec::new(),
            Self::Pairs(from, count) => vec![from, count],
            Self::SetPair(place, [kind, one, other]) => vec![place, 1, kind, one, other],
            Self::SetDebounce(kind, time) => vec![kind, time],
            Self::SetSleep(light, sleep) => [light.to_le_bytes(), sleep.to_le_bytes()].concat(),
            Self::SetRate(number) => vec![number],
        }
    }

    pub(super) fn changes(self) -> bool {
        match self {
            Self::Which
            | Self::Debounce
            | Self::Sleep
            | Self::Rate
            | Self::Room
            | Self::Pairs(..) => false,
            Self::SetDebounce(..)
            | Self::SetSleep(..)
            | Self::SetRate(_)
            | Self::SetPair(..)
            | Self::StorePairs => true,
        }
    }

    /// What has these bytes after `A7`, when it is one that may be sent.
    pub(super) fn of(after: &[u8]) -> Option<Self> {
        let [command, first, second, third, fourth, fifth] = *after.first_chunk()?;
        match command {
            0x01 => Some(Self::Which),
            0x05 => Some(Self::Debounce),
            0x06 => {
                let fits = first < NO_DEBOUNCE && second <= LONGEST;
                fits.then_some(Self::SetDebounce(first, second))
            }
            0x07 => Some(Self::Room),
            0x08 => (1..=letters::PIECE)
                .contains(&second)
                .then_some(Self::Pairs(first, second)),
            // One at a time.
            0x09 => {
                let pair = [third, fourth, fifth];
                let fits = second == 1 && letters::is_sound(pair);
                fits.then_some(Self::SetPair(first, pair))
            }
            0x0A => Some(Self::StorePairs),
            0x0B => Some(Self::Sleep),
            0x0C => {
                let light = u16::from_le_bytes([first, second]);
                let sleep = u16::from_le_bytes([third, fourth]);
                let fits = light >= LIGHT && SLEEPS.contains(&sleep);
                fits.then_some(Self::SetSleep(light, sleep))
            }
            0x0D => Some(Self::Rate),
            0x0E => (usize::from(first) < RATES.len()).then_some(Self::SetRate(first)),
            _ => None,
        }
    }
}

/// One of the settings, in the order they are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    Rate,
    Debounce,
    Sleep,
}

impl Item {
    const ALL: [Self; 3] = [Self::Rate, Self::Debounce, Self::Sleep];

    fn of(field: InputField) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.field() == field)
    }

    fn field(self) -> InputField {
        match self {
            Self::Rate => InputField::PollingRate,
            Self::Debounce => InputField::Debounce,
            Self::Sleep => InputField::SleepAfter,
        }
    }

    /// Its letter in the list.
    fn letter(self) -> char {
        match self {
            Self::Rate => 'r',
            Self::Debounce => 'd',
            Self::Sleep => 's',
        }
    }

    /// The bit that says that the keyboard has it.
    fn bit(self) -> u8 {
        match self {
            Self::Rate => 1 << 5,
            Self::Debounce => 1 << 2,
            Self::Sleep => 1 << 4,
        }
    }

    fn question(self) -> More {
        match self {
            Self::Rate => More::Rate,
            Self::Debounce => More::Debounce,
            Self::Sleep => More::Sleep,
        }
    }
}

/// What the keyboard said of one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Said {
    /// The number of the rate, and a bit for each one there is.
    Rate(u8, u8),
    /// The kind and the time.
    Debounce(u8, u8),
    /// When the light goes out, and when it sleeps.
    Sleep(u16, u16),
}

impl Said {
    /// `None` for an answer that says that it was not taken, or something that no such keyboard says.
    fn of(item: Item, values: &[u8]) -> Option<Self> {
        let [0, a, b, c, d, ..] = *values else {
            return None;
        };
        match item {
            Item::Rate => {
                let there = usize::from(a) < RATES.len() && b & bit(a) != 0;
                there.then_some(Self::Rate(a, b))
            }
            // The first is whose kinds they are; 0 is QMK's.
            Item::Debounce => (a == 0 && b < KINDS).then_some(Self::Debounce(b, c)),
            Item::Sleep => {
                let (light, sleep) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
                (light >= LIGHT && sleep >= SLEEP).then_some(Self::Sleep(light, sleep))
            }
        }
    }

    fn setting(self) -> Option<InputSetting> {
        Some(match self {
            Self::Rate(number, _) => InputSetting::PollingRate(rate(number)?),
            Self::Debounce(NO_DEBOUNCE, _) => InputSetting::Debounce(0),
            Self::Debounce(_, time) => InputSetting::Debounce(time),
            Self::Sleep(_, sleep) => InputSetting::SleepAfter(sleep),
        })
    }

    fn offer(self) -> Offer {
        let limits = match self {
            Self::Rate(_, there) => {
                let rates = (0_u8..=6).rev().filter(|n| there & bit(*n) != 0);
                // The slowest first, as for every device.
                Limits::Choices(rates.filter_map(rate).collect())
            }
            Self::Debounce(..) => Limits::Range {
                min: 0,
                max: LONGEST.into(),
                step: 1,
            },
            Self::Sleep(..) => Limits::Choices(SLEEPS.to_vec()),
        };
        // Its kind is none, and which one it had before nobody knows.
        let none = matches!(self, Self::Debounce(NO_DEBOUNCE, _));
        Offer {
            field: match self {
                Self::Rate(..) => InputField::PollingRate,
                Self::Debounce(..) => InputField::Debounce,
                Self::Sleep(..) => InputField::SleepAfter,
            },
            limits,
            read_only: none.then(|| SWITCHED_OFF.to_owned()),
            kept: true,
        }
    }

    /// What is sent so that it is `wanted`, with everything beside it as it is.
    fn change(self, wanted: &InputSetting) -> Option<More> {
        if let (Self::Rate(..), InputSetting::PollingRate(hz)) = (self, wanted) {
            let number = RATES.iter().position(|r| r == hz)?;
            return Some(More::SetRate(u8::try_from(number).ok()?));
        }
        if let (Self::Debounce(kind, _), InputSetting::Debounce(time)) = (self, wanted) {
            return Some(More::SetDebounce(kind, *time));
        }
        if let (Self::Sleep(light, _), InputSetting::SleepAfter(sleep)) = (self, wanted) {
            return Some(More::SetSleep(light, *sleep));
        }
        None
    }
}

/// Why the debounce is only shown.
const SWITCHED_OFF: &str = "it is switched off in the maker's program";

fn rate(number: u8) -> Option<u16> {
    RATES.get(usize::from(number)).copied()
}

fn bit(number: u8) -> u8 {
    1_u8.checked_shl(number.into()).unwrap_or(0)
}

/// Whether the keyboard says that it has pairs that count by letter (`MISC_SNAP_CLICK`).
pub(super) fn has_pairs(outcome: &Outcome) -> bool {
    bits(outcome) & 1 << 3 != 0
}

/// The bits for what it has. None when it is of another version, or the question came back as it was sent.
fn bits(outcome: &Outcome) -> u8 {
    match outcome {
        Outcome::Values(values) => match values.as_slice() {
            [0, low, high, bits, ..] if [*low, *high] == VERSION => *bits,
            _ => 0,
        },
        Outcome::Refused | Outcome::Silent => 0,
    }
}

/// Which of them the keyboard has, by its answer. None when it is of another version, or the question came back as it was sent.
fn there(outcome: &Outcome) -> Vec<Item> {
    let bits = bits(outcome);
    let has = |i: &Item| bits & i.bit() != 0;
    Item::ALL.into_iter().filter(has).collect()
}

/// Reads all of them, as a part of [`super::Read`].
#[derive(Debug)]
pub(super) struct Reading {
    built_with: Vec<Item>,
    left: Vec<Item>,
    said: Vec<(Item, Option<Said>)>,
}

impl Reading {
    /// For the keyboard with these ids; `None` when it has none of them.
    pub(super) fn of(ids: (u16, u16)) -> Option<Self> {
        let built_with = built_with(ids);
        (!built_with.is_empty()).then(|| Self {
            built_with,
            left: Vec::new(),
            said: Vec::new(),
        })
    }

    /// Keeps what came of `ask`, and says what to ask next.
    pub(super) fn after(&mut self, ask: More, outcome: &Outcome) -> Option<More> {
        if ask == More::Which {
            self.left = there(outcome);
            self.left.retain(|i| self.built_with.contains(i));
            self.left.reverse();
        } else if let Some(item) = Item::ALL.into_iter().find(|i| i.question() == ask) {
            let said = if let Outcome::Values(values) = outcome {
                Said::of(item, values)
            } else {
                None
            };
            self.said.push((item, said));
        }
        Some(self.left.pop()?.question())
    }

    /// Adds what was read. Nobody is known to have changed any of them.
    pub(super) fn add_to(&self, settings: &mut Settings) {
        for (_, said) in &self.said {
            let Some((said, value)) = said.and_then(|s| Some((s, s.setting()?))) else {
                continue;
            };
            let offer = said.offer();
            if offer.read_only.is_none() {
                settings.not_tried.push(offer.field);
            }
            settings.values.push((offer.field, Ok(value)));
            settings.offers.push(offer);
        }
    }
}

/// Where a change stands. Each names the question that is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    Which,
    Before,
    Set,
    After,
}

/// Changes one of them.
#[derive(Debug)]
pub(in crate::input) struct Change {
    item: Item,
    wanted: InputSetting,
    /// Whether the keyboard is built with it; nothing is asked before that is known.
    ours: bool,
    step: Step,
    question: Option<Question>,
    said: Option<Said>,
}

impl Change {
    /// `None` for another setting.
    pub(in crate::input) fn new(setting: &InputSetting) -> Option<Self> {
        Some(Self {
            item: Item::of(setting.field())?,
            wanted: setting.clone(),
            ours: false,
            step: Step::Version,
            question: Some(Question::new(Ask::Version)),
            said: None,
        })
    }

    fn ask(&mut self, step: Step, more: More) -> Ask {
        self.step = step;
        Ask::More(more)
    }

    /// Takes in what came of the last question, and says what is next.
    fn after(&mut self, outcome: &Outcome) -> Option<Ask> {
        match self.step {
            Step::Version => {
                version(outcome)?;
                Some(self.ask(Step::Which, More::Which))
            }
            Step::Which => {
                let has = there(outcome).contains(&self.item);
                let question = self.item.question();
                has.then(|| self.ask(Step::Before, question))
            }
            Step::Before | Step::After => {
                self.said = if let Outcome::Values(values) = outcome {
                    Said::of(self.item, values)
                } else {
                    None
                };
                let said = self.said?;
                if self.step == Step::After || said.setting().as_ref() == Some(&self.wanted) {
                    return None;
                }
                // What it has now may take less than what was read before.
                let takes = said.offer().takes(&self.wanted);
                let change = takes.then(|| said.change(&self.wanted)).flatten()?;
                Some(self.ask(Step::Set, change))
            }
            // What it says to a change shows nothing.
            Step::Set => Some(self.ask(Step::After, self.item.question())),
        }
    }

    fn done(&mut self, outcome: &Outcome) {
        self.question = self.after(outcome).map(Question::new);
    }
}

impl Dialog for Change {
    fn is_of(&mut self, ids: (u16, u16)) {
        self.ours = built_with(ids).contains(&self.item);
    }

    fn next(&mut self) -> Option<Exchange> {
        if !self.ours {
            return None;
        }
        loop {
            if let Some(exchange) = self.question.as_mut()?.next() {
                if self.step == Step::Set {
                    // From here on it is not what was read before.
                    self.said = None;
                }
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

    fn settings(&self) -> Settings {
        let value = self.said.and_then(Said::setting);
        Settings {
            offers: self.said.map(Said::offer).into_iter().collect(),
            values: vec![(self.item.field(), value.ok_or(ReadError::NoReply))],
            ..Settings::default()
        }
    }
}

#[cfg(test)]
mod tests;
