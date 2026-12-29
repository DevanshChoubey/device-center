//! The settings of these mice, each read by itself, for the profile in use. A change is one report, or one for each stage that differs. No change is
//! sent twice.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model, Plug};
use super::battery::who;
use super::models::{Mouse, Rests, that_is};
use super::report::{HEIGHTS, MINUTES, RATES, STAGES, profile};
use super::talk::{Heard, Pending, resting};
use super::{COUNT, DPI, LIFT, ONLINE, PAIRED, PROFILE, RATE, SLEEP, STAGE, SYNC, change_of};

/// How often everything is read after a change, until the mouse says the new value, and the rest before each. A TEN is away for a moment when its
/// rate changes (`ninjutso-rs` `3865bc40`, `src/device.rs` 24-31).
const ROUNDS: u8 = 4;
const REST: Duration = Duration::from_millis(250);
/// The lowest resolution that is offered: that of the maker's app (`ninjutso-battery-tray` `4c11f581`, `docs/hid-protocol.md`, "DPI").
const LOWEST: u16 = 100;

/// Why a setting is only shown.
const ONE_SOURCE: &str =
    "only one source says how it is changed on this model, and nobody is known to have tried it";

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

const LEVELS: [LiftOff; HEIGHTS as usize] = [LiftOff::Low, LiftOff::Medium, LiftOff::High];

/// A change: its command, and what goes with it.
type Write = (u16, Vec<u8>);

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
    questions: VecDeque<(u16, u8)>,
    pending: Option<Pending>,
    profile: u8,
    /// What the mouse said, by the command and the stage.
    got: BTreeMap<(u16, u8), Vec<u8>>,
    writes: VecDeque<Write>,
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
            mouse: that_is(model.product),
            wanted,
            end: End::Open,
            questions: VecDeque::new(),
            pending: None,
            profile: 0,
            got: BTreeMap::new(),
            writes: VecDeque::new(),
            round: 0,
            rest: None,
        };
        talk.begin();
        talk
    }

    /// From the start: behind a receiver another mouse can be there than before.
    fn begin(&mut self) {
        self.got.clear();
        self.questions.clear();
        let first = match self.model.plug {
            Plug::Receiver => ONLINE,
            Plug::Cable | Plug::Bluetooth => PROFILE,
        };
        self.ask_for(first, 0);
    }

    fn ask_for(&mut self, command: u16, stage: u8) {
        let data: &[u8] = if command == DPI { &[stage] } else { &[] };
        self.pending = Some(Pending::question(command, self.profile, data));
    }

    fn ask(&mut self) {
        match self.questions.pop_front() {
            Some((command, stage)) => self.ask_for(command, stage),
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

    fn away(&mut self, why: ReadError) {
        if self.round > 0 {
            return self.again(End::Away(why));
        }
        self.stop(End::Away(why));
    }

    fn take(&mut self, command: u16, stage: u8, value: Vec<u8>) {
        let first = value.first().copied();
        match command {
            ONLINE => match first {
                Some(1) => self.ask_for(PAIRED, 0),
                Some(0) => self.away(ReadError::NotConnected),
                _ => self.away(ReadError::NoReply),
            },
            PAIRED => {
                self.mouse = who(&value);
                match self.mouse {
                    Some(_) => self.ask_for(PROFILE, 0),
                    None => self.stop(End::Nothing),
                }
            }
            PROFILE => match profile(&value) {
                Some(number) => {
                    self.profile = number;
                    let has = |field| self.mouse.is_some_and(|m| m.rests(field).is_some());
                    let all = [COUNT, STAGE, RATE, SLEEP].into_iter();
                    let all = all.chain(has(InputField::LiftOff).then_some(LIFT));
                    let all = all.chain(has(InputField::MotionSync).then_some(SYNC));
                    self.questions = all.map(|c| (c, 0)).collect();
                    self.ask();
                }
                None => self.away(ReadError::NoReply),
            },
            _ => {
                self.got.insert((command, stage), value);
                if command == COUNT {
                    self.ask_for_stages(first.unwrap_or(0));
                }
                self.ask();
            }
        }
    }

    /// An answer does not say which stage it is of. So another question comes between two of them: once that is answered, the answer of the one before
    /// it is gone.
    fn ask_for_stages(&mut self, count: u8) {
        if count > STAGES {
            return;
        }
        for stage in 0..count {
            self.questions.extend([(DPI, stage), (STAGE, 0)]);
        }
    }

    fn read_everything(&mut self) {
        self.pending = None;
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

    fn write(&mut self) {
        if let Some((command, data)) = self.writes.pop_front() {
            self.pending = Some(Pending::change(command, self.profile, &data));
            return;
        }
        self.round = 1;
        self.rest = Some(REST);
        self.begin();
    }

    fn byte(&self, command: u16) -> Option<u8> {
        self.got.get(&(command, 0))?.first().copied()
    }

    fn stages(&self) -> Option<DpiStages> {
        let mouse = self.mouse?;
        let count = self.byte(COUNT).filter(|c| (1..=STAGES).contains(c))?;
        let active = self.byte(STAGE).filter(|a| *a < count)?;
        let one = |stage: u8| {
            let [low, high, tenth, ..] = self.got.get(&(DPI, stage))?.as_slice() else {
                return None;
            };
            let number = u16::from_le_bytes([*low, *high]);
            let dpi = if mouse.plain_dpi {
                // One with a tenth cannot be shown as what it is.
                (*tenth == 0).then_some(number)?
            } else {
                number.checked_add(1)?.checked_mul(50)?
            };
            (1..=mouse.most_dpi)
                .contains(&dpi)
                .then_some(Dpi { x: dpi, y: dpi })
        };
        let stages = (0..count).map(one).collect::<Option<Vec<_>>>()?;
        Some(DpiStages { stages, active })
    }

    fn value(&self, item: Item) -> Option<InputSetting> {
        match item {
            Item::Stages => self.stages().map(InputSetting::DpiStages),
            Item::Rate => {
                let code = self.byte(RATE)?;
                let rate = RATES.iter().find(|r| r.1 == code)?.0;
                Some(InputSetting::PollingRate(rate))
            }
            Item::LiftOff => {
                let level = LEVELS.get(usize::from(self.byte(LIFT)?))?;
                Some(InputSetting::LiftOff(*level))
            }
            Item::Motion => {
                let on = self.byte(SYNC).filter(|on| *on <= 1)?;
                Some(InputSetting::MotionSync(on == 1))
            }
            Item::Sleep => {
                let minutes = self.byte(SLEEP).filter(|m| (1..=MINUTES).contains(m))?;
                Some(InputSetting::SleepAfter(
                    u16::from(minutes).saturating_mul(60),
                ))
            }
        }
    }

    /// `None` for one that the mouse gave no value of.
    fn offer(&self, item: Item) -> Option<Offer> {
        let now = self.value(item)?;
        let limits = match item {
            Item::Stages => {
                let mouse = self.mouse?;
                let count = u8::try_from(self.stages()?.stages.len()).ok()?;
                Limits::Dpi {
                    min: LOWEST,
                    max: mouse.most_dpi,
                    step: if mouse.plain_dpi { 1 } else { 50 },
                    stages: count,
                    fewest: count,
                }
            }
            Item::Rate => Limits::Choices(RATES.iter().map(|r| r.0).collect()),
            Item::LiftOff => Limits::Choices(LEVELS.iter().map(|l| l.number()).collect()),
            Item::Motion => Limits::Fixed,
            Item::Sleep => {
                let minutes = 1..=u16::from(MINUTES);
                Limits::Choices(minutes.map(|m| m.saturating_mul(60)).collect())
            }
        };
        let rests = self.mouse?.rests(now.field())?;
        Some(Offer {
            field: now.field(),
            limits,
            read_only: (!rests.may_change()).then(|| ONE_SOURCE.to_owned()),
            kept: true,
        })
    }

    /// What is sent for `wanted`, which is not what the mouse has.
    fn changes(&self, item: Item, wanted: &InputSetting) -> Option<Vec<Write>> {
        let one = |question: u16, value: u8| Some(vec![(change_of(question), vec![value])]);
        match (item, wanted) {
            (Item::Stages, InputSetting::DpiStages(wanted)) => self.stage_changes(wanted),
            (Item::Rate, InputSetting::PollingRate(hz)) => {
                one(RATE, RATES.iter().find(|r| r.0 == *hz)?.1)
            }
            (Item::LiftOff, InputSetting::LiftOff(level)) => {
                let at = LEVELS.iter().position(|l| l == level)?;
                one(LIFT, u8::try_from(at).ok()?)
            }
            (Item::Motion, InputSetting::MotionSync(on)) => one(SYNC, u8::from(*on)),
            (Item::Sleep, InputSetting::SleepAfter(seconds)) => {
                one(SLEEP, u8::try_from(seconds / 60).ok()?)
            }
            _ => None,
        }
    }

    fn stage_changes(&self, wanted: &DpiStages) -> Option<Vec<Write>> {
        let now = self.stages()?;
        let plain = self.mouse?.plain_dpi;
        let mut all = Vec::new();
        for ((n, new), old) in (0_u8..).zip(&wanted.stages).zip(&now.stages) {
            if new.x != new.y {
                return None;
            }
            if new != old {
                let number = if plain {
                    new.x
                } else {
                    (new.x / 50).checked_sub(1)?
                };
                let [low, high] = number.to_le_bytes();
                all.push((change_of(DPI), vec![n, low, high, 0]));
            }
        }
        if wanted.active != now.active {
            all.push((change_of(STAGE), vec![wanted.active]));
        }
        (wanted.stages.len() == now.stages.len()).then_some(all)
    }
}

impl Item {
    fn of(field: InputField) -> Option<Self> {
        let mut all = ITEMS.iter();
        all.find(|i| i.0 == field).map(|i| i.1)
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
        let (command, stage) = (pending.command, pending.stage);
        match pending.answer(report) {
            Heard::NotYet => {}
            Heard::Value(value) => self.take(command, stage, value),
            // Without these nothing can be asked.
            Heard::Silence if matches!(command, ONLINE | PAIRED | PROFILE) => {
                self.away(ReadError::NoReply);
            }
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
        let tried = |field| matches!(self.mouse?.rests(field)?, Rests::Tried(_)).then_some(());
        let new =
            |o: &Offer| (o.read_only.is_none() && tried(o.field).is_none()).then_some(o.field);
        Settings {
            values: values.into_iter().map(|v| (v.field(), Ok(v))).collect(),
            not_tried: offers.iter().filter_map(new).collect(),
            offers,
            ..none
        }
    }
}
