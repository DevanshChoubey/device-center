//! A change of a Razer mouse that lasts until it loses power: the commands of `settings.rs` with the profile 0, which is what the
//! mouse does now (`super::super::unstored`, with the sources).
//!
//! The mouse is asked which profile it uses and what that has stored, before the change and after it. Where the stored value moved,
//! the mouse is not one that keeps the two apart: the old value goes back, and [`MOVED`] says why.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting};

use crate::input::settings::{Dialog, Settings};
use crate::input::unstored::{MOVED, Part};
use crate::input::{Exchange, Frame, Model};

use super::dialog::{Outcome, Turn};
use super::has;
use super::offers::{Has, Profiles};
use super::settings::{self as wire, Command, FIRST, LAST_PROFILE, LIVE};
use super::{ARGUMENTS, CLASS, ID, QUESTIONS};

/// How often the new value is asked for while the mouse still says the old one.
const CHECKS: u8 = 2;

/// Whether these bytes are a change of what the mouse does now, and of nothing stored.
pub(in crate::input) fn is_live(bytes: &[u8]) -> bool {
    live_command(bytes).is_some()
}

/// Which such change it is, and of what: a report that would be on the list with the profile 1 in place of 0.
pub(in crate::input) fn live_command(bytes: &[u8]) -> Option<(u16, Part)> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let part = match id {
        wire::SET_DPI => Part::Dpi,
        wire::SET_LIGHT => Part::Light,
        wire::SET_BRIGHTNESS => Part::Brightness,
        // An open list: the other commands of the wire.
        _ => return None,
    };
    (*bytes.get(ARGUMENTS.start)? == LIVE).then_some(())?;
    wire::live_command_of(bytes).then_some((id, part))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which profile it uses.
    Profile,
    /// What that has stored, and what the mouse does now.
    Stored,
    Now,
    Write,
    Check,
    /// What is stored after the change.
    StoredAfter,
    /// The old value goes back, and is asked for.
    Back,
    CheckBack,
}

/// The command that sets `setting` in the first stored profile, with [`LIVE`] in place of that.
fn live(has: &Has, setting: &InputSetting) -> Option<Command> {
    let mut commands = has.set(setting, FIRST, FIRST)?.into_iter();
    let mut command = commands.next().filter(|_| commands.len() == 0)?;
    *command.arguments.first_mut()? = LIVE;
    Some(command)
}

/// The conversation.
struct ForNow {
    model: &'static Model,
    has: &'static Has,
    setting: InputSetting,
    profile: u8,
    stored: Option<InputSetting>,
    now: Option<InputSetting>,
    step: Option<Step>,
    turn: Option<Turn>,
    checks: u8,
    refused: Option<&'static str>,
    value: Result<InputSetting, ReadError>,
}

/// Starts it. `None` when the model has no such setting.
pub(in crate::input) fn change(
    model: &'static Model,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let has = has::of(model.product)?;
    let field = setting.field();
    let offered = has.fields().contains(&field) && has.offer(field, Some(FIRST)).takes(setting);
    if !offered || !has.reads_live(field) || live(has, setting).is_none() {
        return None;
    }
    Some(Box::new(ForNow {
        model,
        has,
        setting: setting.clone(),
        profile: FIRST,
        stored: None,
        now: None,
        step: Some(match has.profiles {
            Profiles::One => Step::Stored,
            Profiles::Single | Profiles::Several | Profiles::Perhaps => Step::Profile,
        }),
        turn: None,
        checks: 0,
        refused: None,
        value: Err(ReadError::NotReadYet),
    }))
}

impl ForNow {
    fn field(&self) -> InputField {
        self.setting.field()
    }

    fn turn_for(&self, step: Step) -> Option<Turn> {
        let ask = |profile| wire::ask(self.has.polling, self.field(), profile);
        let asked = match step {
            Step::Profile => wire::ask_profile(),
            Step::Stored | Step::StoredAfter => ask(self.profile)?,
            Step::Now | Step::Check | Step::CheckBack => ask(LIVE)?,
            Step::Write => {
                return {
                    Turn::for_now(self.has, self.model.product, live(self.has, &self.setting)?)
                };
            }
            Step::Back => {
                return Turn::for_now(
                    self.has,
                    self.model.product,
                    live(self.has, self.now.as_ref()?)?,
                );
            }
        };
        Turn::new(self.has, asked, QUESTIONS)
    }

    fn end(&mut self, value: Result<InputSetting, ReadError>) {
        self.value = value;
        self.step = None;
    }

    fn heard(&mut self, step: Step, outcome: Outcome) {
        let said = outcome.arguments();
        let value = |said: Result<Vec<u8>, ReadError>| {
            said.and_then(|a| wire::value(self.has.polling, self.field(), &a))
        };
        match step {
            Step::Profile => match said.and_then(|a| wire::profile(&a)) {
                Ok(used) if (FIRST..=LAST_PROFILE).contains(&used) => {
                    self.profile = used;
                    self.step = Some(Step::Stored);
                }
                Ok(_) => self.end(Err(ReadError::NotReported)),
                Err(error) => self.end(Err(error)),
            },
            Step::Stored => match value(said) {
                Ok(stored) => {
                    self.stored = Some(stored);
                    self.step = Some(Step::Now);
                }
                Err(error) => self.end(Err(error)),
            },
            Step::Now => match value(said) {
                Ok(now) if now == self.setting => self.end(Ok(now)),
                Ok(now) => {
                    self.now = Some(now);
                    self.step = Some(Step::Write);
                }
                Err(error) => self.end(Err(error)),
            },
            // What it says to a change is only that it came.
            Step::Write => self.step = Some(Step::Check),
            Step::Back => self.step = Some(Step::CheckBack),
            Step::Check => {
                let now = value(said);
                self.checks = self.checks.saturating_add(1);
                let other = now.as_ref().is_ok_and(|v| *v != self.setting);
                if !other || self.checks >= CHECKS {
                    self.value = now;
                    self.step = Some(Step::StoredAfter);
                }
            }
            Step::StoredAfter => match value(said) {
                Ok(stored) if Some(&stored) != self.stored.as_ref() => {
                    self.refused = Some(MOVED);
                    self.step = Some(Step::Back);
                }
                // It says the same, or nothing: the change itself was confirmed, or not.
                Ok(_) => self.step = None,
                Err(error) => self.end(Err(error)),
            },
            Step::CheckBack => {
                let now = value(said);
                self.end(now);
            }
        }
    }
}

impl Dialog for ForNow {
    fn next(&mut self) -> Option<Exchange> {
        while self.turn.is_none() {
            let step = self.step?;
            match self.turn_for(step) {
                Some(turn) => self.turn = Some(turn),
                None => self.end(Err(ReadError::FeatureNotOnModel)),
            }
        }
        Some(self.turn.as_mut()?.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let (Some(step), Some(turn)) = (self.step, self.turn.as_mut()) else {
            return;
        };
        if let Some(outcome) = turn.answer(report) {
            self.turn = None;
            self.heard(step, outcome);
        }
    }

    fn settings(&self) -> Settings {
        let field = self.field();
        let mut offer = self.has.offer(field, Some(self.profile));
        if let Some(why) = self.refused {
            offer.read_only = Some(why.to_owned());
        }
        Settings {
            offers: vec![offer],
            values: vec![(field, self.value.clone())],
            ..Settings::default()
        }
    }
}

impl Turn {
    /// A change of what the mouse does now. It is sent once.
    fn for_now(has: &Has, product: u16, command: Command) -> Option<Self> {
        let transaction = has.id_for(&command);
        let bytes = super::report(transaction, &command);
        let frame = Frame::razer_for_now(product, bytes).ok()?;
        Some(Self::with(command, transaction, frame, 1))
    }
}
