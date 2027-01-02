//! The settings of these mice. They are in their memory, in blocks; a change writes one block, or one stage, with everything beside it as it was
//! read a moment ago. Everything is read twice, the second time backwards, because an answer does not say which question it belongs
//! to. The mouse stores a change by itself two or three seconds later. No change is sent twice.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model, Plug};
use super::battery::{first_question, who};
use super::models::{Line, Mouse, line_of, mouse};
use super::report::{HEIGHTS, LOWEST, MINUTES, MOST_PROFILES, PARTS, RATES, STAGES, stage_place};
use super::talk::{Heard, Pending, change as sends, resting};
use super::{DPI_X, DPI_Y, INFO, RATE, READ, READ_PROFILE, SENSOR, STAGE, TIMES, WRITE};

/// How often everything is read, when the two times differ or the mouse still says the old value.
const ROUNDS: u8 = 4;
/// The rest before each further time.
const REST: Duration = Duration::from_millis(300);
/// The first height with a number, in tenths of a millimetre less one.
const HEIGHT_BEFORE_FIRST: u8 = 6;

/// The parts of a profile, by their place.
type Parts = BTreeMap<u16, Vec<u8>>;

/// A value of the memory that is on its way to the mouse: the place, and what is written there.
type Write = (u16, Vec<u8>);

/// A setting of these mice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Stages,
    LiftOff,
    Motion,
    Rate,
    Sleep,
}

const ITEMS: [(InputField, Item); 5] = [
    (InputField::DpiStages, Item::Stages),
    (InputField::LiftOff, Item::LiftOff),
    (InputField::MotionSync, Item::Motion),
    (InputField::PollingRate, Item::Rate),
    (InputField::SleepAfter, Item::Sleep),
];

impl Item {
    /// `None` for a setting that these mice do not have.
    fn of(field: InputField) -> Option<Self> {
        let mut all = ITEMS.iter();
        all.find(|i| i.0 == field).map(|i| i.1)
    }
}

/// How it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// It goes on.
    Open,
    /// Everything that was to be read is.
    Read,
    /// The mouse is not one whose settings are known, or nothing was sent because it cannot be asked for this.
    Nothing,
    /// What it says fits none of these mice.
    Strange,
    /// It is not there.
    Away(ReadError),
}

#[derive(Debug)]
struct Talk {
    model: &'static Model,
    mouse: Option<&'static Mouse>,
    wanted: Option<InputSetting>,
    end: End,
    /// What is asked next.
    questions: VecDeque<u16>,
    pending: Option<Pending>,
    profile: Option<u8>,
    parts: Parts,
    writes: VecDeque<Write>,
    wrote: bool,
    rest: Option<Duration>,
    round: u8,
}

/// Asks for every setting; `None` for a mouse of which none is known.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    talk(model, None)
}

/// Whether only the first profile of `model` is read and changed, and the mouse does not tell which one is in use: those with
/// Realtek's chip. The one way a source gives to ask is a command that is never sent.
#[must_use]
pub fn first_profile_only(model: &Model) -> bool {
    line_of(model) == Line::Lossy
}

/// What the page and `dcx` say of such a mouse: the words of the mock, scene `in-mouse-first-profile`.
pub const FIRST_PROFILE: &str = "These are the settings of the first profile. This mouse does not tell which profile is in use, so if another one is, nothing changes until you switch back.";

/// Changes one setting. The dialog reads it again first, and writes only what the mouse then still takes.
#[must_use]
pub fn change(model: &'static Model, wanted: &InputSetting) -> Option<Box<dyn Dialog>> {
    talk(model, Some(wanted.clone()))
}

fn talk(model: &'static Model, wanted: Option<InputSetting>) -> Option<Box<dyn Dialog>> {
    let known = mouse(model.product).filter(|m| m.most_dpi > 0)?;
    let mut talk = Talk {
        model,
        mouse: Some(known),
        wanted,
        end: End::Open,
        questions: VecDeque::new(),
        pending: None,
        profile: None,
        parts: Parts::new(),
        writes: VecDeque::new(),
        wrote: false,
        rest: None,
        round: 1,
    };
    let first = first_question(model);
    if first.command == INFO {
        talk.pending = Some(first);
    } else {
        talk.begin();
    }
    Some(Box::new(talk))
}

impl Talk {
    /// Reads everything, forwards and backwards.
    fn begin(&mut self) {
        self.parts.clear();
        self.profile = None;
        let first = (line_of(self.model) == Line::Nordic).then_some(READ_PROFILE);
        let parts = PARTS.iter().map(|p| READ | p.0);
        let there: Vec<u16> = first.into_iter().chain(parts).collect();
        let back = there.iter().rev().copied();
        self.questions = there.iter().copied().chain(back).collect();
        self.ask();
    }

    fn ask(&mut self) {
        let profile = self.profile.unwrap_or(0);
        let next = self.questions.pop_front();
        self.pending = next.map(|command| Pending::question(self.model, command, profile));
        if self.pending.is_none() {
            self.read_everything();
        }
    }

    fn stop(&mut self, end: End) {
        self.pending = None;
        self.questions.clear();
        self.writes.clear();
        self.end = end;
    }

    /// Reads it all again after a rest, or ends with `end`.
    fn again(&mut self, end: End) {
        if self.round >= ROUNDS {
            return self.stop(end);
        }
        self.round = self.round.saturating_add(1);
        self.rest = Some(REST);
        self.begin();
    }

    fn read_everything(&mut self) {
        let Some(said) = self.said() else {
            return self.stop(End::Strange);
        };
        // On a mouse that does not tell which stage is in use, what was asked says nothing about it: it stays as it is.
        if first_profile_only(self.model)
            && let Some(InputSetting::DpiStages(now)) = said.value(InputField::DpiStages)
            && let Some(InputSetting::DpiStages(wanted)) = &mut self.wanted
        {
            wanted.active = now.active;
        }
        let Some(said) = self.said() else {
            return self.stop(End::Strange);
        };
        let Some(wanted) = &self.wanted else {
            return self.stop(End::Read);
        };
        let now = said.value(wanted.field());
        if now.as_ref() == Some(wanted) {
            return self.stop(End::Read);
        }
        if self.wrote {
            return self.again(End::Read);
        }
        // The mouse that is there now may take less than the one that was read before.
        let takes = said.offers().iter().any(|o| o.takes(wanted));
        match takes.then(|| said.writes(wanted)).flatten() {
            Some(writes) if !writes.is_empty() => {
                self.writes = writes.into();
                self.wrote = true;
                self.round = 1;
            }
            _ => self.stop(End::Nothing),
        }
    }

    fn take(&mut self, command: u16, said: &[u8]) {
        if command == INFO {
            self.mouse = who(said);
            return match self.mouse {
                Some(_) => self.begin(),
                None => self.stop(End::Nothing),
            };
        }
        let length = PARTS.iter().find(|p| READ | p.0 == command);
        let length = length.map_or(4, |p| usize::from(p.1));
        let end = length.saturating_add(4);
        // Three zeros behind the state: an answer for the battery or the version has something there.
        let whole = said.get(..4) == Some(&[1, 0, 0, 0]);
        let Some(data) = said.get(4..end).filter(|_| whole) else {
            return self.again(End::Strange);
        };
        if command == READ_PROFILE {
            let profile = data.first().copied().unwrap_or(u8::MAX);
            let same = self.profile.is_none_or(|p| p == profile);
            if !same || profile >= MOST_PROFILES {
                return self.again(End::Strange);
            }
            self.profile = Some(profile);
            return self.ask();
        }
        let before = self.parts.insert(command & 0xFFF, data.to_vec());
        if before.is_some_and(|b| b != data) {
            return self.again(End::Strange);
        }
        self.ask();
    }

    fn said(&self) -> Option<Said<'_>> {
        let said = Said {
            mouse: self.mouse?,
            plug: self.model.plug,
            parts: &self.parts,
        };
        said.fits().then_some(said)
    }
}

/// What a mouse said of itself.
#[derive(Debug, Clone, Copy)]
struct Said<'a> {
    mouse: &'static Mouse,
    plug: Plug,
    parts: &'a Parts,
}

impl Said<'_> {
    fn part(&self, place: u16) -> &[u8] {
        self.parts.get(&place).map_or(&[], Vec::as_slice)
    }

    fn byte(&self, place: u16, at: usize) -> Option<u8> {
        self.part(place).get(at).copied()
    }

    /// Whether everything looks as on these mice. If not, nothing of it is believed, and nothing is written.
    fn fits(&self) -> bool {
        let stages = self.stages();
        let fits = |v: u16| (LOWEST..=self.mouse.most_dpi).contains(&v);
        let good = |s: &DpiStages| s.stages.iter().all(|d| fits(d.x) && fits(d.y));
        stages.as_ref().is_some_and(good)
            && self.rate().is_some()
            && matches!(self.byte(SENSOR, 1), Some(0 | 1))
            && self.byte(SENSOR, 0).is_some_and(|h| h <= HEIGHTS)
    }

    fn rate(&self) -> Option<u16> {
        let code = self.byte(RATE, 0)?;
        RATES.iter().find(|r| r.1 == code).map(|r| r.0)
    }

    fn stages(&self) -> Option<DpiStages> {
        let count = usize::from(self.byte(DPI_X, 14)?).saturating_add(1);
        let active = self.byte(STAGE, 0)?;
        if count > STAGES || usize::from(active) >= count {
            return None;
        }
        let list = |place| self.part(place).as_chunks::<2>().0.iter();
        let both = list(DPI_X).zip(list(DPI_Y)).take(count);
        let stages = both.map(|(x, y)| Dpi {
            x: u16::from_le_bytes(*x),
            y: u16::from_le_bytes(*y),
        });
        Some(DpiStages {
            stages: stages.collect(),
            active,
        })
    }

    fn value(&self, field: InputField) -> Option<InputSetting> {
        match Item::of(field)? {
            Item::Stages => self.stages().map(InputSetting::DpiStages),
            Item::Rate => self.rate().map(InputSetting::PollingRate),
            Item::Motion => {
                let on = self.byte(SENSOR, 1)?;
                Some(InputSetting::MotionSync(on == 1))
            }
            Item::LiftOff => {
                let step = self.byte(SENSOR, 0).filter(|s| *s > 0)?;
                let height = LiftOff::Height(step.checked_add(HEIGHT_BEFORE_FIRST)?);
                Some(InputSetting::LiftOff(height))
            }
            Item::Sleep => {
                let minutes = self.byte(TIMES, 2).filter(|m| MINUTES.contains(m))?;
                let seconds = u16::from(minutes).checked_mul(60)?;
                Some(InputSetting::SleepAfter(seconds))
            }
        }
    }

    /// The settings of this mouse, in the order they are shown.
    fn fields(&self) -> Vec<InputField> {
        let nordic = self.mouse.line == Line::Nordic;
        let mut all = vec![InputField::DpiStages];
        // Two sources give the sensor of the older mice another scale than a VT2 showed.
        if nordic && self.mouse.has_known_heights() {
            all.push(InputField::LiftOff);
        }
        all.push(InputField::MotionSync);
        // By the cable the sources disagree on which byte the other mice take.
        if nordic || self.plug == Plug::Receiver {
            all.push(InputField::PollingRate);
        }
        all.push(InputField::SleepAfter);
        all
    }

    fn offers(&self) -> Vec<Offer> {
        self.fields().into_iter().map(|f| self.offer(f)).collect()
    }

    fn offer(&self, field: InputField) -> Offer {
        let limits = match Item::of(field) {
            Some(Item::Stages) => {
                let count = self.stages().map_or(1, |s| s.stages.len());
                let count = u8::try_from(count).unwrap_or(1);
                Limits::Dpi {
                    min: LOWEST,
                    max: self.mouse.most_dpi,
                    step: 50,
                    stages: count,
                    fewest: count,
                }
            }
            Some(Item::Rate) => {
                let fast = self.mouse.line == Line::Nordic;
                let most = if fast { 8000 } else { 4000 };
                let rates = RATES.iter().map(|r| r.0).filter(|r| *r <= most);
                Limits::Choices(rates.collect())
            }
            Some(Item::LiftOff) => {
                let steps = (1..=HEIGHTS).map(|s| s.saturating_add(HEIGHT_BEFORE_FIRST));
                Limits::Choices(steps.map(u16::from).collect())
            }
            Some(Item::Sleep) => {
                let minutes = [2, 3, 5, 10, 15, 20, 30, 60, 120];
                let known = minutes.map(|m: u16| m.saturating_mul(60));
                let mut choices = known.to_vec();
                // One that was set elsewhere stays a choice.
                if let Some(InputSetting::SleepAfter(now)) = self.value(field)
                    && !choices.contains(&now)
                {
                    choices.push(now);
                    choices.sort_unstable();
                }
                Limits::Choices(choices)
            }
            Some(Item::Motion) | None => Limits::Fixed,
        };
        Offer {
            field,
            limits,
            read_only: None,
            kept: true,
        }
    }

    /// The four bytes at `place`, with `byte` at `at`.
    fn block(&self, place: u16, at: usize, byte: u8) -> Option<Vec<Write>> {
        let mut data = self.part(place).to_vec();
        *data.get_mut(at)? = byte;
        Some(vec![(place, data)])
    }

    /// What is written for `wanted`. `None` for what is not written this way.
    fn writes(&self, wanted: &InputSetting) -> Option<Vec<Write>> {
        match (Item::of(wanted.field())?, wanted) {
            (Item::Rate, InputSetting::PollingRate(hz)) => {
                let code = RATES.iter().find(|r| r.0 == *hz)?.1;
                self.block(RATE, 0, code)
            }
            (Item::Motion, InputSetting::MotionSync(on)) => self.block(SENSOR, 1, u8::from(*on)),
            (Item::LiftOff, InputSetting::LiftOff(LiftOff::Height(tenths))) => {
                self.block(SENSOR, 0, tenths.checked_sub(HEIGHT_BEFORE_FIRST)?)
            }
            (Item::Sleep, InputSetting::SleepAfter(seconds)) => {
                self.block(TIMES, 2, u8::try_from(seconds / 60).ok()?)
            }
            (Item::Stages, InputSetting::DpiStages(wanted)) => self.stage_writes(wanted),
            _ => None,
        }
    }

    fn stage_writes(&self, wanted: &DpiStages) -> Option<Vec<Write>> {
        let now = self.stages()?;
        let lists = [(DPI_X, false), (DPI_Y, true)];
        let mut all = Vec::new();
        for (list, forward) in lists {
            let of = |d: &Dpi| if forward { d.y } else { d.x };
            let mut whole = self.part(list).to_vec();
            let pairs = wanted.stages.iter().zip(&now.stages).enumerate();
            let new = pairs.filter(|(_, (to, from))| of(to) != of(from));
            for (at, to) in new.map(|(at, (to, _))| (at, to)) {
                let bytes = of(to).to_le_bytes();
                if self.mouse.line == Line::Nordic {
                    all.push((stage_place(list, at), bytes.to_vec()));
                    continue;
                }
                let place = at.checked_mul(2)?;
                let place = whole.get_mut(place..place.checked_add(2)?)?;
                place.copy_from_slice(&bytes);
            }
            if whole != self.part(list) {
                all.push((list, whole));
            }
        }
        // Never on the mice with Realtek's chip: see `first_profile_only`.
        if wanted.active != now.active && self.mouse.line != Line::Lossy {
            all.extend(self.block(STAGE, 0, wanted.active)?);
        }
        Some(all)
    }
}

impl Dialog for Talk {
    fn taken_as(&self) -> Option<InputSetting> {
        let stages = matches!(self.wanted, Some(InputSetting::DpiStages(_)));
        self.wanted
            .clone()
            .filter(|_| stages && first_profile_only(self.model))
    }

    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        if let Some((place, data)) = self.writes.pop_front() {
            let profile = self.profile.unwrap_or(0);
            let next = sends(self.model, WRITE | place, profile, &data);
            match &next {
                // The guard did not let it through, and what follows belongs to it.
                None => self.stop(End::Nothing),
                Some(_) if self.writes.is_empty() => self.begin(),
                Some(_) => {}
            }
            return next;
        }
        let next = self.pending.as_mut()?.next(self.model.wait);
        if next.is_none() {
            self.stop(End::Nothing);
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        let command = pending.command;
        match pending.answer(report) {
            Heard::NotYet => {}
            Heard::Value(said) => self.take(command, &said),
            Heard::Refused => self.stop(End::Away(ReadError::NotConnected)),
            Heard::Silence => self.stop(End::Away(ReadError::NoReply)),
        }
    }

    fn settings(&self) -> Settings {
        let none = Settings::default();
        let wanted = self.wanted.as_ref().map(InputSetting::field);
        let why = match &self.end {
            End::Read => None,
            End::Open | End::Nothing => return none,
            End::Strange => Some(ReadError::NotReported),
            End::Away(error) => Some(error.clone()),
        };
        let said = self.said().filter(|_| why.is_none());
        let Some(said) = said else {
            let field = wanted.unwrap_or(InputField::DpiStages);
            let error = why.unwrap_or(ReadError::NotReported);
            return Settings {
                values: vec![(field, Err(error))],
                ..none
            };
        };
        let mut offers = said.offers();
        offers.retain(|o| wanted.is_none_or(|w| w == o.field));
        let value = |f: InputField| said.value(f).ok_or(ReadError::NotReported);
        let new = |o: &&Offer| !said.mouse.tried.contains(&o.field);
        Settings {
            values: offers.iter().map(|o| (o.field, value(o.field))).collect(),
            not_tried: offers.iter().filter(new).map(|o| o.field).collect(),
            offers,
            // Which stage is in use is not known of the first profile alone, and none is chosen from here.
            stage_by_button: first_profile_only(self.model),
            ..none
        }
    }
}
