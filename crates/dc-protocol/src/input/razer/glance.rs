//! What a mouse uses now: its profile and its resolution, which its own buttons change.
//!
//! Two questions of those the settings are read with. The stages are asked too when the resolution is another one:
//! which of them is on goes with it. Then the profile is asked once more: its button can have been pressed between the
//! two, and the resolution is of the new one. A change of the profile changes everything, so nothing more is asked then.

use dc_core::input::InputField;

use crate::input::settings::{Glance, InUse};
use crate::input::{Exchange, Model};

use super::QUESTIONS;
use super::dialog::{Outcome, Turn, Used};
use super::has;
use super::offers::{Has, Profiles};
use super::settings as wire;

/// What is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Profile,
    Setting(InputField),
    /// The profile once more, after another resolution.
    ProfileAgain,
}

#[derive(Debug)]
struct Look {
    model: &'static Model,
    has: &'static Has,
    before: InUse,
    used: Used,
    step: Option<Step>,
    turn: Option<Turn>,
    now: InUse,
    /// Whether every question was answered so far.
    heard: bool,
}

/// `None` for a model that has neither.
pub(in crate::input) fn look(model: &'static Model, before: &InUse) -> Option<Box<dyn Glance>> {
    let has = has::of(model.product)?;
    let dpi = has.fields().contains(&InputField::Dpi);
    let first = match has.profiles {
        Profiles::Single | Profiles::Several | Profiles::Perhaps => Step::Profile,
        Profiles::One if dpi => Step::Setting(InputField::Dpi),
        Profiles::One => return None,
    };
    Some(Box::new(Look {
        model,
        has,
        before: before.clone(),
        used: Used::before_asking(has),
        step: Some(first),
        turn: None,
        now: InUse::default(),
        heard: true,
    }))
}

impl Look {
    fn again(&self) -> Option<Step> {
        match self.has.profiles {
            Profiles::Single | Profiles::Several | Profiles::Perhaps => Some(Step::ProfileAgain),
            Profiles::One => None,
        }
    }

    /// The next question after `step`, whose answer is in.
    fn after(&self, step: Step) -> Option<Step> {
        let next = match step {
            Step::Profile => {
                let (before, now) = (self.before.profile, self.now.profile);
                if before.is_some() && now.is_some() && before != now {
                    return None;
                }
                InputField::Dpi
            }
            Step::Setting(InputField::Dpi) => {
                let (before, now) = (
                    self.before.value(InputField::Dpi),
                    self.now.value(InputField::Dpi),
                );
                if before.is_none() || now.is_none() || before == now {
                    return None;
                }
                if !self.has.fields().contains(&InputField::DpiStages) {
                    return self.again();
                }
                InputField::DpiStages
            }
            Step::Setting(_) => return self.again(),
            Step::ProfileAgain => return None,
        };
        self.has
            .fields()
            .contains(&next)
            .then_some(Step::Setting(next))
    }
}

impl Glance for Look {
    fn next(&mut self) -> Option<Exchange> {
        while self.turn.is_none() {
            let step = self.step?;
            let command = match step {
                Step::Profile | Step::ProfileAgain => Some(wire::ask_profile()),
                Step::Setting(field) => self.used.ask(self.has, field).ok(),
            };
            self.turn = command.and_then(|c| Turn::new(self.has, c, QUESTIONS));
            if self.turn.is_none() {
                self.step = self.after(step);
            }
        }
        Some(self.turn.as_mut()?.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let (Some(step), Some(turn)) = (self.step, self.turn.as_mut()) else {
            return;
        };
        let Some(outcome) = turn.answer(report) else {
            return;
        };
        self.turn = None;
        if matches!(outcome, Outcome::Asleep | Outcome::Silent) {
            self.heard = false;
            self.step = None;
            return;
        }
        match step {
            Step::Profile | Step::ProfileAgain => {
                self.used = Used::said(self.has, outcome);
                // The mouse counts from 1.
                let number = self.used.number();
                self.now.profile = number.and_then(|n| n.checked_sub(wire::FIRST));
            }
            Step::Setting(field) => {
                let value = outcome.arguments();
                let value = value.and_then(|a| wire::value(self.has.polling, field, &a));
                self.now.values.extend(value.ok());
            }
        }
        self.step = self.after(step);
    }

    fn in_use(&self) -> Option<InUse> {
        // One that was broken off says nothing.
        (self.heard && self.step.is_none()).then(|| self.now.clone())
    }
}
