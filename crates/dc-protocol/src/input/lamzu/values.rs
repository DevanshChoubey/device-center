//! What a mouse says of its settings, and what is sent to change one.

use std::collections::BTreeMap;

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::Model;
use super::models::{Mouse, rates};
use super::report::{HEIGHTS, LONGEST_DELAY, LOWEST, PROFILES, RATES, STAGES};
use super::{
    ASKS, DEBOUNCE, DPI, LIFT, PROFILE, RATE, RIPPLE, SLEEP, SPLIT, STAGE, STRAIGHT, SYNC,
};

/// The answers so far, from what the command has with it on. Empty for one that the mouse refused.
pub(super) type Got = BTreeMap<u16, Vec<u8>>;
/// A change: its command, and what goes with it.
pub(super) type Write = (u16, Vec<u8>);

/// What never to sleep is in the memory of the mouse.
const NEVER: u16 = 0xFFFF;

/// The settings, in the order they are shown, each with the questions for it.
const FIELDS: [(InputField, &[u16], Item); 9] = [
    (InputField::Profile, &[], Item::Profile),
    (InputField::DpiStages, &[DPI, STAGE, SPLIT], Item::Stages),
    (InputField::LiftOff, &[LIFT], Item::LiftOff),
    (InputField::StraightLines, &[STRAIGHT], Item::Straight),
    (InputField::MotionSync, &[SYNC], Item::Motion),
    (InputField::RippleControl, &[RIPPLE], Item::Ripple),
    (InputField::PollingRate, &[RATE], Item::Rate),
    (InputField::SleepAfter, &[SLEEP], Item::Sleep),
    (InputField::Debounce, &[DEBOUNCE], Item::Debounce),
];

/// A setting of these mice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Profile,
    Stages,
    LiftOff,
    Straight,
    Motion,
    Ripple,
    Rate,
    Sleep,
    Debounce,
}

impl Item {
    /// `None` for a setting that these mice do not have.
    fn of(field: InputField) -> Option<Self> {
        let mut all = FIELDS.iter();
        all.find(|f| f.0 == field).map(|f| f.2)
    }
}

/// What is asked after the profile, for everything or for one setting.
pub(super) fn questions(field: Option<InputField>) -> impl Iterator<Item = u16> {
    let wanted = FIELDS
        .iter()
        .filter(move |f| field.is_none_or(|w| w == f.0));
    wanted.flat_map(|f| f.1.iter().copied())
}

/// What goes with a question.
pub(super) fn with(question: u16, profile: u8) -> Vec<u8> {
    match question {
        PROFILE => Vec::new(),
        DPI => vec![profile, STAGES],
        _ => vec![profile],
    }
}

/// What a mouse said of itself.
#[derive(Debug, Clone, Copy)]
pub(super) struct Said<'a> {
    pub(super) model: &'static Model,
    pub(super) mouse: &'static Mouse,
    /// The profile in use, from 1.
    pub(super) profile: u8,
    pub(super) got: &'a Got,
}

impl Said<'_> {
    /// Byte `at` behind the profile in the answer to `question`.
    fn byte(&self, question: u16, at: usize) -> Option<u8> {
        let answer = self.got.get(&question)?;
        // The answer repeats the profile.
        let (_, rest) = answer.split_first().filter(|(p, _)| **p == self.profile)?;
        rest.get(at).copied()
    }

    fn switch(&self, question: u16) -> Option<bool> {
        match self.byte(question, 0)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn number(&self, question: u16, at: usize) -> Option<u16> {
        let high = self.byte(question, at)?;
        let low = self.byte(question, at.checked_add(1)?)?;
        Some(u16::from_be_bytes([high, low]))
    }

    fn most_stages(&self) -> u8 {
        if self.mouse.is_wl() {
            STAGES
        } else {
            STAGES.saturating_sub(1)
        }
    }

    fn stages(&self) -> Option<DpiStages> {
        let count = self.byte(DPI, 0)?;
        let active = self.byte(STAGE, 0)?.checked_sub(1)?;
        if !(1..=self.most_stages()).contains(&count) || active >= count {
            return None;
        }
        let one = |i: u8| {
            let at = usize::from(i).saturating_mul(4).saturating_add(1);
            let x = self.number(DPI, at)?;
            let y = self.number(DPI, at.saturating_add(2))?;
            let fits = |v| (LOWEST..=self.mouse.most_dpi).contains(&v);
            (fits(x) && fits(y)).then_some(Dpi { x, y })
        };
        let stages = (0..count).map(one).collect::<Option<Vec<_>>>()?;
        Some(DpiStages { stages, active })
    }

    /// In tenths of a millimetre. Below 1 mm bit 7 is set; between two whole numbers each has four bits.
    fn height(&self) -> Option<u8> {
        let code = self.byte(LIFT, 0)?;
        let tenths = match code {
            0 => return None,
            0x80.. => code & 0x7F,
            1..=0x0F => code.checked_mul(10)?,
            _ => (code >> 4).checked_mul(10)?.checked_add(code & 0x0F)?,
        };
        (5..=30).contains(&tenths).then_some(tenths)
    }

    fn sleep(&self) -> Option<u16> {
        match self.number(SLEEP, 0)? {
            NEVER if self.mouse.is_wl() => Some(0),
            // On the others these stand for "off" or "not known".
            0 | 0xFF00.. => None,
            seconds => Some(seconds),
        }
    }

    pub(super) fn value(&self, field: InputField) -> Option<InputSetting> {
        match Item::of(field)? {
            Item::Profile => self.profile.checked_sub(1).map(InputSetting::Profile),
            Item::Stages => self.stages().map(InputSetting::DpiStages),
            Item::LiftOff => {
                let height = LiftOff::Height(self.height()?);
                Some(InputSetting::LiftOff(height))
            }
            Item::Straight => self.switch(STRAIGHT).map(InputSetting::StraightLines),
            Item::Motion => self.switch(SYNC).map(InputSetting::MotionSync),
            Item::Ripple => self.switch(RIPPLE).map(InputSetting::RippleControl),
            Item::Rate => {
                // An older number for 1000.
                let code = self.byte(RATE, 0).map(|c| if c == 0x10 { 1 } else { c })?;
                let rate = RATES.iter().find(|r| r.1 == code)?;
                Some(InputSetting::PollingRate(rate.0))
            }
            Item::Sleep => self.sleep().map(InputSetting::SleepAfter),
            Item::Debounce => {
                let delay = self.byte(DEBOUNCE, 0).filter(|d| *d <= LONGEST_DELAY)?;
                Some(InputSetting::Debounce(delay))
            }
        }
    }

    /// The settings that the mouse answered for.
    pub(super) fn fields(&self) -> Vec<InputField> {
        let answered = |q: &u16| self.got.get(q).is_some_and(|a| !a.is_empty());
        let all = FIELDS.iter().filter(|f| f.1.iter().all(answered));
        all.map(|f| f.0).collect()
    }

    pub(super) fn offer(&self, field: InputField) -> Offer {
        let mut limits = match Item::of(field) {
            Some(Item::Profile) => Limits::Choices((0..u16::from(PROFILES)).collect()),
            Some(Item::Stages) => Limits::Dpi {
                min: LOWEST,
                max: self.mouse.most_dpi,
                step: 50,
                stages: self.most_stages(),
                fewest: 1,
            },
            Some(Item::LiftOff) => {
                let all = HEIGHTS.iter().map(|h| h.0);
                let has = all.filter(|h| *h >= 10 || self.mouse.low_height);
                Limits::Choices(has.map(u16::from).collect())
            }
            Some(Item::Rate) => {
                let has = rates(self.model);
                let all = RATES.iter().map(|r| r.0);
                Limits::Choices(all.filter(|r| has.contains(r)).collect())
            }
            Some(Item::Sleep) => Limits::Choices(self.mouse.times.to_vec()),
            Some(Item::Debounce) => Limits::Range {
                min: 0,
                max: u16::from(LONGEST_DELAY),
                step: 1,
            },
            Some(Item::Straight | Item::Motion | Item::Ripple) | None => Limits::Fixed,
        };
        // One that was set elsewhere is shown among the others.
        let now = match self.value(field) {
            Some(InputSetting::PollingRate(v) | InputSetting::SleepAfter(v)) => Some(v),
            Some(InputSetting::LiftOff(h)) => Some(h.number()),
            _ => None,
        };
        if let (Limits::Choices(all), Some(now)) = (&mut limits, now)
            && !all.contains(&now)
        {
            all.push(now);
            all.sort_unstable();
        }
        Offer {
            field,
            limits,
            read_only: None,
            kept: true,
        }
    }

    /// What is sent for `wanted`, which is not what the mouse has. `None` for what is not sent this way.
    pub(super) fn writes(&self, wanted: &InputSetting) -> Option<Vec<Write>> {
        let one = |question: u16, value: &[u8]| {
            let data = [&[self.profile][..], value].concat();
            Some(vec![(question ^ ASKS, data)])
        };
        match (Item::of(wanted.field())?, wanted) {
            (Item::Profile, InputSetting::Profile(p)) => {
                Some(vec![(PROFILE ^ ASKS, vec![p.checked_add(1)?])])
            }
            (Item::Stages, InputSetting::DpiStages(wanted)) => self.stage_writes(wanted),
            (Item::LiftOff, InputSetting::LiftOff(LiftOff::Height(tenths))) => {
                let code = HEIGHTS.iter().find(|h| h.0 == *tenths)?.1;
                if self.mouse.is_wl() {
                    return one(LIFT, &[code, self.byte(LIFT, 1)?]);
                }
                one(LIFT, &[code])
            }
            (Item::Straight, InputSetting::StraightLines(on)) => one(STRAIGHT, &[u8::from(*on)]),
            (Item::Motion, InputSetting::MotionSync(on)) => one(SYNC, &[u8::from(*on)]),
            (Item::Ripple, InputSetting::RippleControl(on)) => one(RIPPLE, &[u8::from(*on)]),
            (Item::Rate, InputSetting::PollingRate(hz)) => {
                one(RATE, &[RATES.iter().find(|r| r.0 == *hz)?.1])
            }
            (Item::Sleep, InputSetting::SleepAfter(0)) => one(SLEEP, &NEVER.to_be_bytes()),
            (Item::Sleep, InputSetting::SleepAfter(seconds)) => one(SLEEP, &seconds.to_be_bytes()),
            (Item::Debounce, InputSetting::Debounce(ms)) => one(DEBOUNCE, &[*ms]),
            _ => None,
        }
    }

    /// The stages go out all together. The one in use must exist at every moment, so it goes first when there are fewer afterwards.
    fn stage_writes(&self, wanted: &DpiStages) -> Option<Vec<Write>> {
        let now = self.stages()?;
        // Two resolutions of their own only on a mouse that is told so.
        let split = wanted.stages.iter().any(|d| d.x != d.y);
        if split && self.switch(SPLIT) != Some(true) {
            return None;
        }
        let mut all = Vec::new();
        if wanted.stages != now.stages {
            let mut data = vec![self.profile, u8::try_from(wanted.stages.len()).ok()?];
            for d in &wanted.stages {
                data.extend(d.x.to_be_bytes());
                data.extend(d.y.to_be_bytes());
            }
            all.push((DPI ^ ASKS, data));
        }
        if wanted.active != now.active {
            let stage = (
                STAGE ^ ASKS,
                vec![self.profile, wanted.active.checked_add(1)?],
            );
            let fewer = wanted.stages.len() < now.stages.len();
            all.insert(if fewer { 0 } else { all.len() }, stage);
        }
        Some(all)
    }
}
