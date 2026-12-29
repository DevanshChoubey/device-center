//! The knobs, the layout options and the times for tapping and holding of a Vial keyboard ([`crate::input::extras`]).
//!
//! | Message | What |
//! |---|---|
//! | `FE 03 l k` | what knob `k` does in layer `l`: two keys, turned left and turned right |
//! | `FE 04 l k w c c` | sets one of the two |
//! | `02 02`, `03 02 o o o o` | the layout options, and a change of them |
//! | `FE 09 n n` | which settings above number `n` it has, two bytes each, low byte first; then `FF` |
//! | `FE 0A n n` | one of them: 0, then the value, low byte first |
//! | `FE 0B n n v v` | sets it; 0 is the answer when it took it |
//!
//! What has no echo is asked only of a keyboard that said before that it runs Vial, and whose definition, with a checksum, was whole.
//! Number 21 (it can switch keys off) and the command that resets them all are never sent.

use dc_core::ReadError;
use dc_core::input_keys::{KeyAction, KeyChange};
use dc_core::layers::{self, asked};

use super::keycode::{can_write, decode, encode};
use super::vial::{self, Choice, More, Part};
use super::{Ask, MOST, Outcome, Question, version};
use crate::input::Exchange;
use crate::input::extras::{End, Extra, Item, Takes, Talk, Tap};

/// The version of VIA that every Vial keyboard says it has.
const VIAL: u8 = 9;
/// The numbers of its keys are those of this version.
const CODES: u8 = 12;
const NO_WAY_BACK: &str = "what this knob does could not be put back later";
const CHANGED: &str =
    "it is not what it was when it was read, so nothing was changed. Read it again";
const NOT_THERE: &str = "this keyboard does not have it any more";

/// The number of a setting, how many bytes its value has, the highest value, and the range that is offered.
struct Kind {
    tap: Tap,
    id: u16,
    bytes: u8,
    most: u16,
    /// Lowest, highest, step; `None` for a switch.
    offered: Option<(u16, u16, u16)>,
}

const fn time(tap: Tap, id: u16, most: u16, min: u16, max: u16, step: u16) -> Kind {
    Kind {
        tap,
        id,
        bytes: 2,
        most,
        offered: Some((min, max, step)),
    }
}

const fn count(tap: Tap, id: u16, most: u16, min: u16, max: u16) -> Kind {
    Kind {
        tap,
        id,
        bytes: 1,
        most,
        offered: Some((min, max, 1)),
    }
}

const fn switch(tap: Tap, id: u16) -> Kind {
    Kind {
        tap,
        id,
        bytes: 1,
        most: 1,
        offered: None,
    }
}

/// vial-gui aef8222a, `src/main/resources/base/qmk_settings.json`: number, size and highest value. The offered ranges are narrower: with
/// 0 ms every tap of such a key would count as held, and the person could not type any more.
static KINDS: [Kind; 14] = [
    time(Tap::Term, 7, 10_000, 100, 500, 5),
    switch(Tap::PermissiveHold, 22),
    switch(Tap::HoldOnOther, 23),
    switch(Tap::Retro, 24),
    time(Tap::QuickTerm, 25, 10_000, 0, 500, 5),
    switch(Tap::Chordal, 26),
    time(Tap::Flow, 27, 10_000, 0, 500, 5),
    count(Tap::Toggle, 20, 100, 1, 10),
    time(Tap::CodeDelay, 18, 1000, 0, 200, 5),
    time(Tap::CapsDelay, 19, 1000, 0, 200, 5),
    time(Tap::Combo, 2, 10_000, 10, 500, 5),
    count(Tap::OneShotTaps, 5, 50, 0, 10),
    time(Tap::OneShotTime, 6, 60_000, 0, 10_000, 500),
    time(Tap::AutoShift, 4, 1000, 100, 500, 5),
];

fn kind(tap: Tap) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.tap == tap)
}

fn kind_of(id: u16) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// Whether the setting `id` is one that is asked for.
pub(super) fn is_known(id: u16) -> bool {
    kind_of(id).is_some()
}

/// Whether the setting `id` may be given `value`.
pub(super) fn may_set(id: u16, value: u16) -> bool {
    kind_of(id).is_some_and(|k| value <= k.most)
}

/// What the value of a knob does.
pub(in crate::input) fn action(value: u32) -> KeyAction {
    decode(u16::try_from(value).unwrap_or(0), CODES)
}

pub(in crate::input) fn code_of(change: KeyChange) -> Option<u32> {
    // A knob is not held, and one that switches a layer on is not found again from there.
    let plain = asked(change).is_none_or(|action| layers::of(action).is_none());
    encode(change).filter(|_| plain).map(u32::from)
}

/// Whether a knob can be given this value.
pub(in crate::input) fn is_action(value: u32) -> bool {
    u16::try_from(value).is_ok_and(can_write)
}

/// What is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Read,
    Set { which: Extra, old: u32, new: u32 },
}

/// How far a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Before,
    Sent,
    Done,
}

/// The conversation.
#[derive(Debug)]
pub(in crate::input) struct Extras {
    job: Job,
    stage: Stage,
    question: Option<Question>,
    /// What is asked for after the definition, the last one first.
    left: Vec<Ask>,
    packed: (Vec<u8>, u16),
    more: More,
    items: Vec<Item>,
    /// The four bytes of the layout options as last read.
    layout: u32,
    end: Option<End>,
}

impl Extras {
    fn new(job: Job) -> Self {
        Self {
            job,
            stage: Stage::Before,
            question: Some(Question::new(Ask::Version)),
            left: Vec::new(),
            packed: (Vec::new(), 0),
            more: More::default(),
            items: Vec::new(),
            layout: 0,
            end: None,
        }
    }

    pub(in crate::input) fn read() -> Self {
        Self::new(Job::Read)
    }

    pub(in crate::input) fn set(which: Extra, old: u32, new: u32) -> Self {
        Self::new(Job::Set { which, old, new })
    }

    fn fail(&mut self, error: ReadError) -> Option<Ask> {
        self.end = Some(match self.stage {
            Stage::Before => End::NotRead(error),
            Stage::Sent | Stage::Done => End::NotConfirmed(error),
        });
        None
    }

    fn refuse(&mut self, why: &'static str) -> Option<Ask> {
        self.end = Some(End::Refused(why));
        None
    }

    /// Takes in what came of `ask`, and says what is next.
    fn after(&mut self, ask: Ask, outcome: Outcome) -> Option<Ask> {
        match ask {
            Ask::Version if version(&outcome) == Some(VIAL) => Some(Ask::Vial(Part::Id)),
            // A keyboard with VIA alone does not say what its knobs and options are.
            Ask::Version => {
                if outcome == Outcome::Silent {
                    return self.fail(ReadError::NoReply);
                }
                self.finish_reading()
            }
            Ask::Vial(part) => match outcome {
                Outcome::Values(values) => self.take_vial(part, &values),
                Outcome::Refused => self.finish_reading(),
                Outcome::Silent => self.fail(ReadError::NoReply),
            },
            Ask::Layers => {
                if let Outcome::Values(values) = &outcome {
                    let layers = values.first().copied().unwrap_or(0);
                    if (1..=MOST).contains(&layers) {
                        self.ask_knobs(layers);
                    }
                }
                self.go_on()
            }
            Ask::Settings(_) => {
                if let Outcome::Values(values) = &outcome {
                    self.take_list(ask, values);
                }
                self.go_on()
            }
            Ask::LayoutOptions | Ask::Setting(_) | Ask::Knob(..) => self.take(ask, &outcome),
            // Whatever it says to a change, only what it says when it is asked again counts.
            Ask::SetLayout(_) | Ask::SetSetting(..) | Ask::SetKnob(..) => {
                self.stage = Stage::Done;
                self.asks_for(self.wanted()?)
            }
            // Not asked here.
            Ask::Keys(..)
            | Ask::Key(_)
            | Ask::SetKey(..)
            | Ask::Light(..)
            | Ask::SetLight(..)
            | Ask::SaveLight(_)
            | Ask::Hall(_)
            | Ask::More(_)
            | Ask::Colours(_) => None,
        }
    }

    fn finish_reading(&mut self) -> Option<Ask> {
        self.end = Some(match self.job {
            Job::Read => End::Read(std::mem::take(&mut self.items)),
            Job::Set { .. } => End::Refused(NOT_THERE),
        });
        None
    }

    fn take_vial(&mut self, part: Part, answer: &[u8]) -> Option<Ask> {
        match part {
            Part::Id if vial::is_known(answer) => return Some(Ask::Vial(Part::Size)),
            Part::Id => {}
            Part::Size => {
                if let Some(size) = vial::size(answer) {
                    self.packed.1 = size;
                    return Some(Ask::Vial(Part::Definition(0)));
                }
            }
            Part::Definition(part) => {
                let (packed, size) = &mut self.packed;
                packed.extend(answer);
                let next = part.saturating_add(1);
                if next < vial::parts(*size) {
                    return Some(Ask::Vial(Part::Definition(next)));
                }
                packed.truncate(usize::from(*size));
                if let Some(more) = vial::more(packed) {
                    self.more = more;
                    return self.begin();
                }
            }
        }
        self.finish_reading()
    }

    /// The keyboard is known: what is asked now.
    fn begin(&mut self) -> Option<Ask> {
        if let Some(which) = self.wanted() {
            return self.asks_for(which).or_else(|| self.refuse(NOT_THERE));
        }
        self.left.push(Ask::Settings(0));
        if !self.more.choices.is_empty() {
            self.left.push(Ask::LayoutOptions);
        }
        if self.more.knobs > 0 {
            self.left.push(Ask::Layers);
        }
        self.go_on()
    }

    fn wanted(&self) -> Option<Extra> {
        match self.job {
            Job::Read => None,
            Job::Set { which, .. } => Some(which),
        }
    }

    /// The question for one of them, when the keyboard has it.
    fn asks_for(&self, which: Extra) -> Option<Ask> {
        match which {
            Extra::Knob { layer, knob, .. } => {
                (layer < MOST && knob < self.more.knobs).then_some(Ask::Knob(layer, knob))
            }
            Extra::Layout(at) => {
                let choice = self.more.choices.get(usize::from(at));
                choice.map(|_| Ask::LayoutOptions)
            }
            Extra::Tap(tap) => kind(tap).map(|k| Ask::Setting(k.id)),
            // Not of a Vial keyboard.
            Extra::Key(_) | Extra::Place(_) => None,
        }
    }

    fn ask_knobs(&mut self, layers: u8) {
        for layer in (0..layers).rev() {
            for knob in (0..self.more.knobs).rev() {
                self.left.push(Ask::Knob(layer, knob));
            }
        }
    }

    /// The settings it has: those that are known here are asked for, in the order they are shown.
    fn take_list(&mut self, ask: Ask, values: &[u8]) {
        let (ids, _) = values.as_chunks::<2>();
        let ids = ids.iter().map(|id| u16::from_le_bytes(*id));
        let ids: Vec<u16> = ids.take_while(|id| *id != u16::MAX).collect();
        let Ask::Settings(after) = ask else { return };
        // Its own numbers go up, and there are few of them.
        let sound = ids.is_sorted() && ids.iter().all(|id| *id > after && *id < 0x100);
        if !sound {
            return;
        }
        let mut wanted: Vec<_> = KINDS.iter().filter(|k| ids.contains(&k.id)).collect();
        // The next part of the list comes first, so that its answers go behind these.
        wanted.reverse();
        if let Some(last) = ids
            .last()
            .filter(|_| ids.len().saturating_mul(2) == values.len())
        {
            self.left.push(Ask::Settings(*last));
        }
        self.left.extend(wanted.iter().map(|k| Ask::Setting(k.id)));
    }

    fn go_on(&mut self) -> Option<Ask> {
        let next = self.left.pop();
        if next.is_none() {
            let place = |i: &Item| match i.which {
                Extra::Tap(tap) => KINDS.iter().position(|k| k.tap == tap),
                Extra::Knob { .. } | Extra::Layout(_) | Extra::Key(_) | Extra::Place(_) => None,
            };
            self.items.sort_by_key(place);
            return self.finish_reading();
        }
        next
    }

    /// What an answer says of the settings it is about.
    fn items_of(&mut self, ask: Ask, outcome: &Outcome) -> Vec<Item> {
        let values = match outcome {
            Outcome::Values(values) => Ok(values.as_slice()),
            Outcome::Refused => Err(ReadError::NotReported),
            Outcome::Silent => Err(ReadError::NoReply),
        };
        match ask {
            Ask::Knob(layer, knob) => knob_items(layer, knob, values),
            Ask::LayoutOptions => {
                let raw = values.and_then(|v| v.first_chunk().ok_or(ReadError::NoReply));
                let all = raw.map(|raw| u32::from_be_bytes(*raw));
                if let Ok(all) = all {
                    self.layout = all;
                }
                let choices = self.more.choices.iter();
                (0..)
                    .zip(choices)
                    .map(|(at, c)| layout_item(at, c, &all))
                    .collect()
            }
            Ask::Setting(id) => {
                let item = kind_of(id).map(|k| setting_item(k, values));
                item.into_iter().collect()
            }
            Ask::Version
            | Ask::Layers
            | Ask::Light(..)
            | Ask::Keys(..)
            | Ask::Key(_)
            | Ask::Vial(_)
            | Ask::SetKey(..)
            | Ask::SetLight(..)
            | Ask::SaveLight(_)
            | Ask::Settings(_)
            | Ask::SetKnob(..)
            | Ask::SetLayout(_)
            | Ask::SetSetting(..)
            | Ask::Hall(_)
            | Ask::More(_)
            | Ask::Colours(_) => Vec::new(),
        }
    }

    fn take(&mut self, ask: Ask, outcome: &Outcome) -> Option<Ask> {
        let before = self.layout;
        let items = self.items_of(ask, outcome);
        let Job::Set { which, old, new } = self.job else {
            // One that it does not have is left out.
            let is_there = |i: &Item| i.value != Err(ReadError::NotReported);
            self.items.extend(items.into_iter().filter(is_there));
            return self.go_on();
        };
        let Some(item) = items.into_iter().find(|i| i.which == which) else {
            return self.refuse(NOT_THERE);
        };
        let now = match &item.value {
            Ok(now) => *now,
            Err(error) => return self.fail(error.clone()),
        };
        if self.stage == Stage::Before {
            return if now == new {
                self.end = Some(End::Confirmed(item));
                None
            } else if now != old {
                self.refuse(CHANGED)
            } else if let Some(why) = item.read_only {
                self.refuse(why)
            } else if let Some(change) = self.change(which, new) {
                self.stage = Stage::Sent;
                Some(change)
            } else {
                self.refuse(NOT_THERE)
            };
        }
        // The other options share these four bytes.
        let others = match which {
            Extra::Layout(at) => {
                let choice = self.more.choices.get(usize::from(at));
                choice.and_then(|c| c.with(before, new)) == Some(self.layout)
            }
            Extra::Knob { .. } | Extra::Tap(_) | Extra::Key(_) | Extra::Place(_) => true,
        };
        self.end = Some(if now == new && others {
            End::Confirmed(item)
        } else {
            End::Differs(item)
        });
        None
    }

    fn change(&self, which: Extra, new: u32) -> Option<Ask> {
        match which {
            Extra::Knob { layer, knob, right } => {
                let code = u16::try_from(new).ok().filter(|c| can_write(*c))?;
                Some(Ask::SetKnob(layer, knob, right, code))
            }
            Extra::Layout(at) => {
                let choice = self.more.choices.get(usize::from(at))?;
                choice.with(self.layout, new).map(Ask::SetLayout)
            }
            Extra::Tap(tap) => {
                let (kind, value) = (kind(tap)?, u16::try_from(new).ok()?);
                may_set(kind.id, value).then_some(Ask::SetSetting(kind.id, value))
            }
            Extra::Key(_) | Extra::Place(_) => None,
        }
    }
}

fn knob_items(layer: u8, knob: u8, values: Result<&[u8], ReadError>) -> Vec<Item> {
    let both = values.and_then(|v| match v {
        // Nothing follows the two keys but what the question had there, which is 0.
        [a, b, c, d, rest @ ..] if rest.iter().all(|b| *b == 0) => {
            Ok([u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d])])
        }
        _ => Err(ReadError::NotReported),
    });
    let item = |right: bool| {
        let code = both.clone().map(|[l, r]| if right { r } else { l });
        let writable = code.as_ref().is_ok_and(|c| can_write(*c));
        Item {
            which: Extra::Knob { layer, knob, right },
            label: String::new(),
            takes: Takes::Keys,
            value: code.map(u32::from),
            read_only: (!writable).then_some(NO_WAY_BACK),
        }
    };
    vec![item(false), item(true)]
}

fn layout_item(at: u8, choice: &Choice, all: &Result<u32, ReadError>) -> Item {
    let names = (0..)
        .zip(&choice.options)
        .map(|(n, name)| (n, name.clone()));
    Item {
        which: Extra::Layout(at),
        label: choice.label.clone(),
        takes: if choice.options.is_empty() {
            Takes::Switch
        } else {
            Takes::Choices(names.collect())
        },
        value: (all.clone()).and_then(|all| choice.of(all).ok_or(ReadError::NotReported)),
        read_only: None,
    }
}

fn setting_item(kind: &Kind, values: Result<&[u8], ReadError>) -> Item {
    let value = values.and_then(|v| match (v, kind.bytes) {
        ([0, low, ..], 1) => Ok(u16::from(*low)),
        ([0, low, high, ..], 2) => Ok(u16::from_le_bytes([*low, *high])),
        _ => Err(ReadError::NotReported),
    });
    let value = value.and_then(|v| {
        let raw = u32::from(v);
        let what = "setting of a Vial keyboard";
        let odd = ReadError::InvalidValue { what, raw };
        if v <= kind.most { Ok(raw) } else { Err(odd) }
    });
    Item {
        which: Extra::Tap(kind.tap),
        label: String::new(),
        takes: match kind.offered {
            None => Takes::Switch,
            Some((min, max, step)) => Takes::Range {
                min: min.into(),
                max: max.into(),
                step: step.into(),
                unit: if kind.bytes == 2 { "ms" } else { "" },
            },
        },
        value,
        read_only: None,
    }
}

impl Talk for Extras {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            let question = self.question.as_mut()?;
            let ask = question.ask;
            if let Some(exchange) = question.next() {
                return Some(exchange);
            }
            self.question = self.after(ask, Outcome::Silent).map(Question::new);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(question) = self.question.as_mut() else {
            return;
        };
        let ask = question.ask;
        if let Some(outcome) = question.answer(report) {
            self.question = self.after(ask, outcome).map(Question::new);
        }
    }

    fn end(&self) -> End {
        let unfinished = || match self.stage {
            Stage::Before => End::NotRead(ReadError::NotReadYet),
            Stage::Sent | Stage::Done => End::NotConfirmed(ReadError::NotReadYet),
        };
        self.end.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
