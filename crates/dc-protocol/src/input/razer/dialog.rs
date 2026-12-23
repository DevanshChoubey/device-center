//! The conversations that read and change settings.
//!
//! The mouse keeps several profiles. Writing to one it does not use is accepted, and changes nothing one can see.
//! So the profile is asked first, and nothing is written unless it is the first one. A change is sent once: what
//! counts is what the mouse says when it is asked again.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Offer};

use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Frame, Model};

use super::offers::{self, Has, Profiles, has_live_value, per_profile};
use super::settings::{self as wire, Command, LIVE, WRITTEN};
use super::{AGAIN, Answer, QUESTIONS, READS, read, report};

/// After this many settings in a row without any answer the others are not asked.
const SILENCES: u8 = 2;
/// How often a changed setting is asked for while the mouse still says another value.
const CHECKS: u8 = 2;

/// How one command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// The arguments of the answer.
    Said(Vec<u8>),
    /// The receiver could not reach the mouse.
    Asleep,
    /// The mouse does not do this now.
    Refused,
    /// The mouse does not have this.
    Unsupported,
    /// Nothing usable came.
    Silent,
}

impl Outcome {
    fn arguments(self) -> Result<Vec<u8>, ReadError> {
        match self {
            Self::Said(arguments) => Ok(arguments),
            Self::Asleep | Self::Silent => Err(ReadError::NoReply),
            Self::Refused => Err(ReadError::NotReported),
            Self::Unsupported => Err(ReadError::FeatureNotOnModel),
        }
    }
}

/// One command and the wait for its answer.
#[derive(Debug)]
struct Turn {
    command: Command,
    frame: Frame,
    /// How often it may still be sent. A change is sent once.
    sends: u8,
    /// Whether it went out and only its answer is missing.
    sent: bool,
    reads: u8,
}

impl Turn {
    fn new(model: &Model, command: Command, sends: u8) -> Option<Self> {
        let frame = Frame::new(Family::Razer, report(model.variant, &command)).ok()?;
        Some(Self {
            command,
            frame,
            sends,
            sent: false,
            reads: 0,
        })
    }

    fn next(&mut self, wait: Duration) -> Exchange {
        let frame = (!self.sent).then(|| self.frame.clone());
        let wait = if self.sent { AGAIN } else { wait };
        if !self.sent {
            self.sent = true;
            self.sends = self.sends.saturating_sub(1);
        }
        Exchange {
            frame,
            wait,
            read: true,
        }
    }

    /// Sends it again if it may be; if not, it ends with `outcome`.
    fn again_or(&mut self, outcome: Outcome) -> Option<Outcome> {
        self.sent = false;
        self.reads = 0;
        (self.sends == 0).then_some(outcome)
    }

    fn answer(&mut self, bytes: &[u8], transaction: u8) -> Option<Outcome> {
        match read(bytes, transaction, &self.command) {
            Answer::Said(arguments) => Some(Outcome::Said(arguments)),
            Answer::Refused => Some(Outcome::Refused),
            Answer::Unsupported => Some(Outcome::Unsupported),
            Answer::Asleep => self.again_or(Outcome::Asleep),
            Answer::NotYet => {
                self.reads = self.reads.saturating_add(1);
                if self.reads < READS {
                    return None;
                }
                self.again_or(Outcome::Silent)
            }
        }
    }
}

/// The profile the mouse uses, as far as it is known.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Used(Result<u8, ReadError>);

impl Used {
    fn before_asking(has: &Has) -> Self {
        Self(match has.profiles {
            Profiles::One => Ok(WRITTEN),
            Profiles::Several => Err(ReadError::NotReadYet),
        })
    }

    /// From the answer to the profile question.
    fn said(answer: Result<Vec<u8>, ReadError>) -> Self {
        Self(match answer.and_then(|a| wire::profile(&a)) {
            // Not having the question is not the same as not having the settings.
            Err(ReadError::FeatureNotOnModel) => Err(ReadError::NotReported),
            other => other,
        })
    }

    fn number(&self) -> Option<u8> {
        self.0.as_ref().ok().copied()
    }

    /// The question for `field`, or why it cannot be asked.
    fn ask(&self, has: &Has, field: InputField) -> Result<Command, ReadError> {
        let profile = if !per_profile(field) || (has.live && has_live_value(field)) {
            LIVE
        } else {
            self.0.clone()?
        };
        wire::ask(field, profile).ok_or(ReadError::FeatureNotOnModel)
    }
}

/// What a [`Read`] is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    Profile,
    Setting(InputField),
}

/// Asks for every setting.
#[derive(Debug)]
struct Read {
    model: &'static Model,
    has: &'static Has,
    used: Used,
    left: VecDeque<Question>,
    asking: Option<(Question, Turn)>,
    silent: u8,
    /// The settings the mouse says it does not have.
    gone: Vec<InputField>,
    values: Vec<(InputField, Result<InputSetting, ReadError>)>,
}

/// Starts asking `model` for its settings. `None` when none are known.
pub(in crate::input) fn read_all(model: &'static Model) -> Option<Box<dyn Dialog>> {
    let has = offers::of(model.product)?;
    let first = match has.profiles {
        Profiles::One => None,
        Profiles::Several => Some(Question::Profile),
    };
    Some(Box::new(Read {
        model,
        has,
        used: Used::before_asking(has),
        left: first
            .into_iter()
            .chain(has.fields().into_iter().map(Question::Setting))
            .collect(),
        asking: None,
        silent: 0,
        gone: Vec::new(),
        values: Vec::new(),
    }))
}

impl Read {
    fn say(&mut self, field: InputField, value: Result<InputSetting, ReadError>) {
        if value == Err(ReadError::FeatureNotOnModel) {
            self.gone.push(field);
        } else {
            self.values.push((field, value));
        }
    }

    /// Gives up the questions that are left.
    fn stop(&mut self) {
        while let Some(question) = self.left.pop_front() {
            if let Question::Setting(field) = question {
                self.say(field, Err(ReadError::NoReply));
            }
        }
    }

    /// Takes the next question that can be asked.
    fn go_on(&mut self) -> Option<()> {
        while self.asking.is_none() {
            let question = self.left.pop_front()?;
            let command = match question {
                Question::Profile => Ok(wire::ask_profile()),
                Question::Setting(field) => self.used.ask(self.has, field),
            };
            let turn = command.and_then(|c| {
                Turn::new(self.model, c, QUESTIONS).ok_or(ReadError::FeatureNotOnModel)
            });
            match (turn, question) {
                (Ok(turn), _) => self.asking = Some((question, turn)),
                (Err(error), Question::Setting(field)) => self.say(field, Err(error)),
                (Err(error), Question::Profile) => self.used = Used(Err(error)),
            }
        }
        Some(())
    }
}

impl Dialog for Read {
    fn next(&mut self) -> Option<Exchange> {
        self.go_on()?;
        let (_, turn) = self.asking.as_mut()?;
        Some(turn.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let Some((question, turn)) = self.asking.as_mut() else {
            return;
        };
        let Some(outcome) = turn.answer(report, self.model.variant) else {
            return;
        };
        let question = *question;
        self.asking = None;
        self.silent = if outcome == Outcome::Silent {
            self.silent.saturating_add(1)
        } else {
            0
        };
        // Asking on would only keep a sleeping mouse's receiver busy.
        let over = outcome == Outcome::Asleep || self.silent >= SILENCES;
        let said = outcome.arguments();
        match question {
            Question::Profile => {
                self.used = Used::said(said);
            }
            Question::Setting(field) => {
                let value = said.and_then(|a| wire::value(field, &a));
                self.say(field, value);
            }
        }
        if over {
            self.stop();
        }
    }

    fn settings(&self) -> Settings {
        let fields = self
            .has
            .fields()
            .into_iter()
            .filter(|f| !self.gone.contains(f));
        Settings {
            offers: fields
                .map(|f| self.has.offer(f, self.used.number()))
                .collect(),
            values: self.values.clone(),
        }
    }
}

/// What a [`Change`] does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Ask which profile the mouse uses.
    Profile,
    /// Ask for the stages it has, for the numbers it gives them.
    Table,
    /// Send the change; the first stage has this number.
    Write(u8),
    /// Ask for the setting.
    Check,
}

/// Changes one setting and asks for it again.
#[derive(Debug)]
struct Change {
    model: &'static Model,
    has: &'static Has,
    setting: InputSetting,
    used: Used,
    step: Option<Step>,
    turn: Option<Turn>,
    /// Whether the change went out.
    written: bool,
    checks: u8,
    value: Result<InputSetting, ReadError>,
}

/// Starts changing `setting` of `model`. `None` when the model has no such offer or does not take the value.
pub(in crate::input) fn change(
    model: &'static Model,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let has = offers::of(model.product)?;
    let field = setting.field();
    let offered = has.fields().contains(&field) && has.offer(field, Some(WRITTEN)).takes(setting);
    // Also what the limits cannot say, such as an effect without its colour.
    if !offered || wire::set(setting, WRITTEN).is_none() {
        return None;
    }
    let mut dialog = Change {
        model,
        has,
        setting: setting.clone(),
        used: Used::before_asking(has),
        step: None,
        turn: None,
        written: false,
        checks: 0,
        value: Err(ReadError::NotReadYet),
    };
    dialog.step = Some(if per_profile(field) && has.profiles == Profiles::Several {
        Step::Profile
    } else {
        dialog.first_after_profile()
    });
    Some(Box::new(dialog))
}

impl Change {
    fn field(&self) -> InputField {
        self.setting.field()
    }

    fn first_after_profile(&self) -> Step {
        if per_profile(self.field()) && self.used.number() != Some(WRITTEN) {
            Step::Check
        } else if self.field() == InputField::DpiStages {
            Step::Table
        } else {
            Step::Write(WRITTEN)
        }
    }

    fn command(&self, step: Step) -> Result<Command, ReadError> {
        match step {
            Step::Profile => Ok(wire::ask_profile()),
            Step::Table => wire::ask(self.field(), WRITTEN).ok_or(ReadError::FeatureNotOnModel),
            Step::Write(first) => {
                wire::set(&self.setting, first).ok_or(ReadError::FeatureNotOnModel)
            }
            Step::Check => self.used.ask(self.has, self.field()),
        }
    }

    fn end(&mut self, value: Result<InputSetting, ReadError>) {
        self.value = value;
        self.step = None;
    }

    fn checked(&mut self, said: Result<Vec<u8>, ReadError>) {
        self.checks = self.checks.saturating_add(1);
        let value = said.and_then(|a| wire::value(self.field(), &a));
        let other = value.as_ref().is_ok_and(|v| *v != self.setting);
        // A mouse can take a moment to use what it stored.
        if !(self.written && other && self.checks < CHECKS) {
            self.end(value);
        }
    }
}

impl Dialog for Change {
    fn next(&mut self) -> Option<Exchange> {
        while self.turn.is_none() {
            let step = self.step?;
            let sends = match step {
                Step::Write(_) => 1,
                Step::Profile | Step::Table | Step::Check => QUESTIONS,
            };
            let turn = self
                .command(step)
                .and_then(|c| Turn::new(self.model, c, sends).ok_or(ReadError::FeatureNotOnModel));
            match (turn, step) {
                (Ok(turn), _) => {
                    self.written |= matches!(step, Step::Write(_));
                    self.turn = Some(turn);
                }
                (Err(error), Step::Check) => self.end(Err(error)),
                (Err(_), Step::Profile | Step::Table | Step::Write(_)) => {
                    self.step = Some(Step::Check);
                }
            }
        }
        Some(self.turn.as_mut()?.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let (Some(step), Some(turn)) = (self.step, self.turn.as_mut()) else {
            return;
        };
        let Some(outcome) = turn.answer(report, self.model.variant) else {
            return;
        };
        self.turn = None;
        let asleep = outcome == Outcome::Asleep;
        let said = outcome.arguments();
        match step {
            Step::Profile if asleep => self.end(Err(ReadError::NoReply)),
            Step::Profile => {
                self.used = Used::said(said);
                self.step = Some(self.first_after_profile());
            }
            Step::Table => {
                let first = said.and_then(|a| wire::stages(&a)).map(|t| t.1);
                self.step = Some(first.map_or(Step::Check, Step::Write));
            }
            // Its own answer says only that it came; the next question says whether it counts.
            Step::Write(_) => self.step = Some(Step::Check),
            Step::Check => self.checked(said),
        }
    }

    fn settings(&self) -> Settings {
        let field = self.field();
        let offer: Offer = self.has.offer(field, self.used.number());
        Settings {
            offers: vec![offer],
            values: vec![(field, self.value.clone())],
        }
    }
}
