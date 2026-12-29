//! The settings of these mice, each read by itself. A change is one report, or one for each stage that differs, with everything beside the value as it
//! was read. No change is sent twice. Which stage is used can only be changed with the button on the mouse: what can be sent is the one it begins with.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model, Plug};
use super::models::{Mouse, by_cable, that_says};
use super::report::{HEIGHTS, MINUTE, MOST_BY_CABLE, RATES, RESOLUTIONS, STAGES};
use super::talk::{Heard, Pending, resting};
use super::{ASKS, DPI, LIFT, NAME, RATE_BY_CABLE, RATE_THROUGH_AIR, SLEEP, STAGE, SYNC};

/// How often everything is read after a change, until the mouse says the new value, and the rest before each.
const ROUNDS: u8 = 3;
const REST: Duration = Duration::from_millis(250);
/// The times until it sleeps that are offered, in minutes; 0 is never.
const MINUTES: [u16; 9] = [0, 1, 2, 5, 10, 15, 20, 30, 60];

/// A setting of these mice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Stages,
    Rate,
    LiftOff,
    Motion,
    Sleep,
}

const ITEMS: [(InputField, Item); 5] = [
    (InputField::DpiStages, Item::Stages),
    (InputField::PollingRate, Item::Rate),
    (InputField::LiftOff, Item::LiftOff),
    (InputField::MotionSync, Item::Motion),
    (InputField::SleepAfter, Item::Sleep),
];

impl Item {
    /// `None` for a setting that these mice do not have.
    fn of(field: InputField) -> Option<Self> {
        let mut all = ITEMS.iter();
        all.find(|i| i.0 == field).map(|i| i.1)
    }
}

/// A question or a change: its command, and what goes with it.
type Ask = (u16, Vec<u8>);

/// How it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// It goes on.
    Open,
    /// Everything that was to be read is.
    Read,
    /// The mouse is not one whose settings are known, or nothing was sent because it cannot be asked for this.
    Nothing,
    /// It is not there.
    Away(ReadError),
}

#[derive(Debug)]
struct Talk {
    model: &'static Model,
    mouse: Option<&'static Mouse>,
    wanted: Option<InputSetting>,
    end: End,
    questions: VecDeque<Ask>,
    pending: Option<Pending>,
    /// What the mouse said to each question, and to the one for a stage by its place.
    got: BTreeMap<u16, Vec<u8>>,
    stages: BTreeMap<u8, Vec<u8>>,
    writes: VecDeque<Ask>,
    /// How often it was read after the change; 0 before it.
    round: u8,
    rest: Option<Duration>,
}

/// Asks for every setting.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    Some(Box::new(Talk::new(model, None)))
}

/// Changes one setting. The dialog reads everything again first, and writes only what the mouse then still takes.
#[must_use]
pub fn change(model: &'static Model, wanted: &InputSetting) -> Option<Box<dyn Dialog>> {
    Some(Box::new(Talk::new(model, Some(wanted.clone()))))
}

impl Talk {
    fn new(model: &'static Model, wanted: Option<InputSetting>) -> Self {
        let mut talk = Self {
            model,
            mouse: None,
            wanted,
            end: End::Open,
            questions: VecDeque::new(),
            pending: None,
            got: BTreeMap::new(),
            stages: BTreeMap::new(),
            writes: VecDeque::new(),
            round: 0,
            rest: None,
        };
        talk.begin();
        talk
    }

    /// The question for the rate of the link that is used.
    fn rate(&self) -> u16 {
        match self.model.plug {
            Plug::Receiver => RATE_THROUGH_AIR,
            Plug::Cable | Plug::Bluetooth => RATE_BY_CABLE,
        }
    }

    /// From the start: behind a receiver another mouse can be there than before.
    fn begin(&mut self) {
        self.got.clear();
        self.stages.clear();
        self.mouse = by_cable(self.model);
        let stages = (0..STAGES).map(|stage| (DPI, vec![stage]));
        let rest = [STAGE, self.rate(), LIFT, SYNC, SLEEP].map(|c| (c, Vec::new()));
        self.questions = stages.chain(rest).collect();
        if self.mouse.is_none() {
            self.questions.push_front((NAME, vec![1]));
        }
        self.ask();
    }

    fn ask(&mut self) {
        match self.questions.pop_front() {
            Some((command, data)) => self.pending = Some(Pending::question(command, &data)),
            None => self.read_everything(),
        }
    }

    fn stop(&mut self, end: End) {
        self.pending = None;
        self.questions.clear();
        self.writes.clear();
        self.end = end;
    }

    /// Reads once more after a rest, or ends with `end`.
    fn again(&mut self, end: End) {
        if self.round >= ROUNDS {
            return self.stop(end);
        }
        self.round = self.round.saturating_add(1);
        self.rest = Some(REST);
        self.begin();
    }

    fn take(&mut self, command: u16, value: Vec<u8>) {
        match command {
            NAME => {
                self.mouse = that_says(&value);
                if self.mouse.is_none() {
                    return self.stop(End::Nothing);
                }
            }
            // It says which stage it is of.
            DPI => {
                if let Some(stage) = value.first() {
                    self.stages.insert(*stage, value);
                }
            }
            _ => {
                self.got.insert(command, value);
            }
        }
        self.ask();
    }

    fn read_everything(&mut self) {
        self.pending = None;
        if self.got.is_empty() && self.stages.is_empty() {
            // By its cable nothing else shows that it is not there.
            return self.away();
        }
        let Some(wanted) = &self.wanted else {
            return self.stop(End::Read);
        };
        let Some(item) = Item::of(wanted.field()) else {
            return self.stop(End::Nothing);
        };
        if self.value(item).as_ref() == Some(wanted) {
            return self.stop(End::Read);
        }
        if self.round > 0 {
            return self.again(End::Read);
        }
        // The mouse that is there now may take less than the one that was read before.
        let takes = self.offer(item).is_some_and(|o| o.takes(wanted));
        match takes.then(|| self.changes(item, wanted)).flatten() {
            Some(writes) if !writes.is_empty() => {
                self.writes = writes.into();
                self.write();
            }
            _ => self.stop(End::Nothing),
        }
    }

    fn away(&mut self) {
        let end = End::Away(ReadError::NoReply);
        if self.round > 0 {
            return self.again(end);
        }
        self.stop(end);
    }

    fn write(&mut self) {
        if let Some((command, data)) = self.writes.pop_front() {
            self.pending = Some(Pending::change(command, &data));
            return;
        }
        self.round = 1;
        self.rest = Some(REST);
        self.begin();
    }

    fn byte(&self, question: u16) -> Option<u8> {
        self.got.get(&question)?.first().copied()
    }

    /// The stages that are switched on, each with its place. `None` when not every place was read.
    fn places(&self) -> Option<Vec<(u8, u16)>> {
        let one = |stage: u8| {
            let [_, high, low, _, _, _, _, _, _] = self.stages.get(&stage)?.as_slice() else {
                return None;
            };
            Some((stage, u16::from_be_bytes([*high, *low])))
        };
        let all = (0..STAGES).map(one).collect::<Option<Vec<_>>>()?;
        Some(all.into_iter().filter(|s| s.1 != 0).collect())
    }

    fn dpi_stages(&self) -> Option<DpiStages> {
        let places = self.places()?;
        let used = self.byte(STAGE)?;
        let active = places.iter().position(|p| p.0 == used)?;
        let (_, most, _) = RESOLUTIONS;
        let fits = places.iter().all(|p| p.1 <= most);
        let stages = places.iter().map(|p| Dpi { x: p.1, y: p.1 });
        fits.then_some(DpiStages {
            stages: stages.collect(),
            active: u8::try_from(active).ok()?,
        })
    }

    fn value(&self, item: Item) -> Option<InputSetting> {
        match item {
            Item::Stages => self.dpi_stages().map(InputSetting::DpiStages),
            Item::Rate => {
                let [high, low] = self.got.get(&self.rate())?.as_slice() else {
                    return None;
                };
                let rate = u16::from_be_bytes([*high, *low]);
                RATES
                    .contains(&rate)
                    .then_some(InputSetting::PollingRate(rate))
            }
            Item::LiftOff => {
                let height = HEIGHTS.get(usize::from(self.byte(LIFT)?))?;
                Some(InputSetting::LiftOff(LiftOff::Height(*height)))
            }
            Item::Motion => {
                let on = self.byte(SYNC).filter(|on| *on <= 1)?;
                Some(InputSetting::MotionSync(on == 1))
            }
            Item::Sleep => {
                let (time, _) = self.got.get(&SLEEP)?.split_first_chunk::<4>()?;
                let time = u32::from_be_bytes(*time);
                let seconds = u16::try_from(time / 1000).ok()?;
                time.is_multiple_of(MINUTE)
                    .then_some(InputSetting::SleepAfter(seconds))
            }
        }
    }

    /// `None` for one that the mouse gave no value of.
    fn offer(&self, item: Item) -> Option<Offer> {
        let now = self.value(item)?;
        let limits = match item {
            Item::Stages => {
                let count = u8::try_from(self.places()?.len()).ok()?;
                let (min, max, step) = RESOLUTIONS;
                Limits::Dpi {
                    min,
                    max,
                    step,
                    stages: count,
                    fewest: count,
                }
            }
            Item::Rate => {
                let cable = self.rate() == RATE_BY_CABLE;
                let all = RATES.iter().filter(|r| !cable || **r <= MOST_BY_CABLE);
                Limits::Choices(all.copied().collect())
            }
            Item::LiftOff => Limits::Choices(HEIGHTS.map(u16::from).to_vec()),
            Item::Motion => Limits::Fixed,
            Item::Sleep => Limits::Choices(MINUTES.map(|m| m.saturating_mul(60)).to_vec()),
        };
        Some(Offer {
            field: now.field(),
            limits,
            read_only: None,
            kept: true,
        })
    }

    /// What is sent for `wanted`, which is not what the mouse has.
    fn changes(&self, item: Item, wanted: &InputSetting) -> Option<Vec<Ask>> {
        let one = |question: u16, data: Vec<u8>| Some(vec![(question ^ ASKS, data)]);
        match (item, wanted) {
            (Item::Stages, InputSetting::DpiStages(wanted)) => self.stage_changes(wanted),
            (Item::Rate, InputSetting::PollingRate(hz)) => {
                one(self.rate(), hz.to_be_bytes().to_vec())
            }
            (Item::LiftOff, InputSetting::LiftOff(LiftOff::Height(tenths))) => {
                let at = HEIGHTS.iter().position(|h| h == tenths)?;
                one(LIFT, vec![u8::try_from(at).ok()?])
            }
            (Item::Motion, InputSetting::MotionSync(on)) => one(SYNC, vec![u8::from(*on)]),
            (Item::Sleep, InputSetting::SleepAfter(seconds)) => {
                let time = u32::from(*seconds).checked_mul(1000)?;
                let mut data = self.got.get(&SLEEP)?.clone();
                *data.first_chunk_mut::<4>()? = time.to_be_bytes();
                one(SLEEP, data)
            }
            _ => None,
        }
    }

    fn stage_changes(&self, wanted: &DpiStages) -> Option<Vec<Ask>> {
        let places = self.places()?;
        if wanted.stages.len() != places.len() || wanted.active != self.dpi_stages()?.active {
            return None;
        }
        let mut all = Vec::new();
        for (new, (place, old)) in wanted.stages.iter().zip(places) {
            if new.x != new.y {
                return None;
            }
            if new.x != old {
                // The two colours stay.
                let mut data = self.stages.get(&place)?.clone();
                data.get_mut(1..3)?.copy_from_slice(&new.x.to_be_bytes());
                all.push((DPI ^ ASKS, data));
            }
        }
        Some(all)
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        let pending = self.pending.as_mut()?;
        let changes = pending.is_change();
        let next = pending.next();
        if next.is_none() {
            // The guard did not let it through.
            self.stop(End::Nothing);
        } else if changes {
            self.write();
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
            Heard::Value(value) => self.take(command, value),
            // The first question of all: the mouse sleeps, is off or gone.
            Heard::Silence if self.got.is_empty() && self.stages.is_empty() => self.away(),
            // It does not have this one: then it is not offered.
            Heard::Silence => self.ask(),
        }
    }

    fn settings(&self) -> Settings {
        let none = Settings::default();
        let wanted = self.wanted.as_ref().map(InputSetting::field);
        match &self.end {
            End::Read => {}
            End::Open | End::Nothing => return none,
            End::Away(error) => {
                let field = wanted.unwrap_or(InputField::PollingRate);
                return Settings {
                    values: vec![(field, Err(error.clone()))],
                    ..none
                };
            }
        }
        let items = ITEMS.iter().filter(|i| wanted.is_none_or(|w| w == i.0));
        let both = items.filter_map(|i| Some((self.offer(i.1)?, self.value(i.1)?)));
        let (offers, values): (Vec<_>, Vec<_>) = both.unzip();
        let tried = self.mouse.map_or(&[][..], |m| m.tried);
        let new = |o: &Offer| (!tried.contains(&o.field)).then_some(o.field);
        Settings {
            values: values.into_iter().map(|v| (v.field(), Ok(v))).collect(),
            not_tried: offers.iter().filter_map(new).collect(),
            offers,
            stage_by_button: true,
            ..none
        }
    }
}
