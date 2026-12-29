//! What a person can try on their own Razer mouse. The rules are in [`crate::input::trial`], the sources in its list.
//!
//! The light of the logo of a Basilisk V3 Pro 35K Phantom Green Edition: one program saw it change on real ones, the lists of the others
//! do not have it. Its brightness and its effect are two settings, each of its own command that holds nothing else.
//!
//! The profile of a Naga V2 Pro: one program chose another one on a real mouse, saw its light follow, and read the number back.

use std::collections::VecDeque;

use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone};

use super::QUESTIONS;
use super::dialog::{Outcome, Turn, Used};
use super::has;
use super::lighting::{self, Glow};
use super::offers::{Banks, Has, Profiles};
use super::settings::{self as wire, Command, FIRST};
use crate::input::trial::{Before, Heard, NotSent, Opened, Send, Talk, Trial};
use crate::input::{Exchange, Model};

use InputField::{
    Brightness, Dpi, DpiStages, Light as LightOf, PollingRate, SleepAfter, SmartReel, Wheel,
    WheelAcceleration, WheelStage,
};
use LightZone::{Keys, Logo, Strip, Wheel as WheelLight};

pub(in crate::input) mod values;

pub(super) const NOT_OPEN: &str =
    "This was opened for another firmware than the one it has now. Try it again.";

/// The brightness from which the logo counts as bright: it is then made dark, and else bright.
const BRIGHT: u8 = 50;
const FULL: u8 = 100;
const BLUE: Colour = Colour {
    r: 0,
    g: 0,
    b: 0xFF,
};
const RED: Colour = Colour {
    r: 0xFF,
    g: 0,
    b: 0,
};
/// How often the new value is asked for while the mouse still says another one.
const CHECKS: u8 = 2;
/// The length of the question for the profiles that was sent to a Naga V2 Pro.
const LIST: u8 = 6;

const PHANTOM: &[u16] = &[0x00D6, 0x00D7];
const LOGO: &[Trial] = &[Trial::LogoBrightness, Trial::LogoLight];

const fn phantom(change: &'static [InputField]) -> Has {
    Has::new(PHANTOM, 0x1F, 35_000)
        .profiles(Profiles::Several)
        .change(change)
        .untried(&[DpiStages, SleepAfter, Wheel, WheelAcceleration, SmartReel])
        .lights(&[WheelLight, Strip])
        .effects(&[LightEffect::Off, LightEffect::Static, LightEffect::Spectrum])
}

/// What each model has once these trials worked: as in [`has`], and what was tried. The widest one of a model comes first.
static WITH: &[(&[Trial], Has)] = &[
    (
        LOGO,
        phantom(&[Dpi, PollingRate, LightOf(Logo), Brightness(Logo)]),
    ),
    (
        &[Trial::LogoBrightness],
        phantom(&[Dpi, PollingRate, Brightness(Logo)]),
    ),
    (
        &[Trial::LogoLight],
        phantom(&[Dpi, PollingRate, LightOf(Logo)]),
    ),
    (
        &[Trial::Profile],
        Has::new(&[0x00A7], 0x1F, 30_000)
            .choose(LIST, Banks::First)
            .change(&[Dpi, PollingRate, WheelStage])
            .untried(&[DpiStages, SleepAfter])
            .lights(&[Logo, Keys]),
    ),
    (
        &[Trial::Profile],
        Has::new(&[0x00A8], 0x1F, 30_000)
            .choose(LIST, Banks::First)
            .change(&[Dpi, PollingRate, SleepAfter])
            .untried(&[DpiStages, WheelStage])
            .lights(&[Logo, Keys]),
    ),
];

fn of_product(product: u16) -> impl Iterator<Item = &'static (&'static [Trial], Has)> {
    WITH.iter()
        .filter(move |(_, has)| has.products.contains(&product))
}

/// Everything that can be tried on this model.
fn all(product: u16) -> &'static [Trial] {
    let ours = of_product(product).next().map(|(trials, _)| *trials);
    ours.unwrap_or_else(|| values::of_product(product))
}

/// What can be tried on this model and is not open yet.
pub(super) fn of(product: u16, opened: &[Opened]) -> Vec<Trial> {
    let open = |t: &Trial| opened.iter().any(|o| o.trial == *t);
    all(product).iter().filter(|t| !open(t)).copied().collect()
}

/// What the person opened on this model, whatever its firmware was.
pub(super) fn of_model(product: u16, opened: &[Opened]) -> Vec<Opened> {
    let ours = |o: &&Opened| o.model == u32::from(product) && all(product).contains(&o.trial);
    opened.iter().filter(ours).cloned().collect()
}

/// Of these, what counts for this firmware. For one that the mouse does not say, nothing.
pub(super) fn of_firmware(opened: &[Opened], firmware: Option<u16>) -> Vec<Opened> {
    let same = |o: &&Opened| Some(o.firmware) == firmware;
    opened.iter().filter(same).cloned().collect()
}

/// What this model has with everything in `opened`; `None` when that is nothing more than usual.
pub(super) fn with_opened(product: u16, opened: &[Opened]) -> Option<&'static Has> {
    let open = |t: &Trial| opened.iter().any(|o| o.trial == *t);
    let ours = of_product(product).find(|(trials, _)| trials.iter().all(open));
    ours.map(|(_, has)| has)
        .or_else(|| values::with(product, open))
}

/// What it has once every trial worked.
pub(super) fn with_all(product: u16) -> Option<&'static Has> {
    let ours = of_product(product).next().map(|(_, has)| has);
    ours.or_else(|| values::with(product, |_| true))
}

/// What an old value is: the arguments of the command that puts it back.
pub(in crate::input) fn setting(trial: Trial, old: &[u8]) -> Option<InputSetting> {
    match trial {
        Trial::LogoBrightness => {
            let percent = lighting::percent(*old.get(2)?);
            Some(InputSetting::Brightness(Logo, percent))
        }
        Trial::LogoLight => {
            // An answer has as many bytes whatever the effect is.
            let mut whole = old.to_vec();
            whole.resize(9, 0);
            let light = lighting::light(Glow::PLAIN, &whole).ok()?;
            Some(InputSetting::Light(Logo, light))
        }
        Trial::Value(value) => values::setting(value, old),
        Trial::Profile | Trial::KeyboardProfile => {
            let profile = wire::profile(old).ok()?;
            Some(InputSetting::Profile(profile.saturating_sub(FIRST)))
        }
        Trial::LightColour
        | Trial::SideLight
        | Trial::LastWins
        | Trial::TapHold
        | Trial::LetGo
        | Trial::Top => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    Firmware,
    Profile,
    Profiles,
    Brightness,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Ask(VecDeque<Question>),
    Write,
    Check(u8),
    /// Whether it still uses the profile the value was sent to.
    Still,
    Over,
}

struct Tryout {
    model: &'static Model,
    has: &'static Has,
    trial: Trial,
    /// What is sent, and for which old value. `None` only looks.
    wanted: Option<(Before, Send)>,
    stage: Stage,
    turn: Option<Turn>,
    firmware: Option<u16>,
    profile: Option<u8>,
    profiles: Option<Vec<u8>>,
    brightness: Option<u8>,
    light: Option<Light>,
    /// What is to be sent, and the value the mouse then has to say.
    change: Option<(Command, Vec<u8>)>,
    heard: Heard,
}

/// The questions before a change; what is changed comes last.
fn questions(trial: Trial) -> VecDeque<Question> {
    use Question::{Brightness, Firmware, Light, Profile, Profiles};
    let all: &[Question] = match trial {
        Trial::LogoBrightness => &[Firmware, Profile, Light, Brightness],
        Trial::LogoLight => &[Firmware, Profile, Brightness, Light],
        Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_)
        | Trial::LightColour
        | Trial::SideLight
        | Trial::LastWins
        | Trial::TapHold
        | Trial::LetGo
        | Trial::Top => &[Firmware, Profiles, Profile],
    };
    all.iter().copied().collect()
}

fn start(
    model: &'static Model,
    trial: Trial,
    wanted: Option<(Before, Send)>,
) -> Option<Box<dyn Talk>> {
    if !all(model.product).contains(&trial) {
        return None;
    }
    if let Trial::Value(value) = trial {
        return values::start(model, value, wanted);
    }
    Some(Box::new(Tryout {
        model,
        has: has::of(model.product)?,
        trial,
        wanted,
        stage: Stage::Ask(questions(trial)),
        turn: None,
        firmware: None,
        profile: None,
        profiles: None,
        brightness: None,
        light: None,
        change: None,
        heard: Heard::default(),
    }))
}

/// See [`crate::input::trial::look`].
pub(in crate::input) fn look(model: &'static Model, trial: Trial) -> Option<Box<dyn Talk>> {
    start(model, trial, None)
}

/// See [`crate::input::trial::send`].
pub(in crate::input) fn send(
    model: &'static Model,
    before: &Before,
    what: Send,
) -> Option<Box<dyn Talk>> {
    start(model, before.trial, Some((before.clone(), what)))
}

impl Tryout {
    /// The value as it is kept: what the command that sets it holds behind the profile.
    fn now(&self) -> Option<Vec<u8>> {
        let profile = self.profile?;
        let setting = match self.trial {
            Trial::LogoBrightness => InputSetting::Brightness(Logo, self.brightness?),
            Trial::LogoLight => InputSetting::Light(Logo, self.light?),
            Trial::Profile
            | Trial::KeyboardProfile
            | Trial::Value(_)
            | Trial::LightColour
            | Trial::SideLight
            | Trial::LastWins
            | Trial::TapHold
            | Trial::LetGo
            | Trial::Top => return Some(vec![profile]),
        };
        Some(self.set(&setting)?.arguments)
    }

    /// The command that sets a value of the logo in the profile in use.
    fn set(&self, setting: &InputSetting) -> Option<Command> {
        let commands = self.has.set(setting, self.profile?, FIRST)?;
        commands.into_iter().next()
    }

    /// The value to try.
    fn new_value(&self) -> Result<Command, Option<NotSent>> {
        let is_dark = self.brightness == Some(0);
        let is_off = self.light.is_some_and(|l| l.effect == LightEffect::Off);
        match self.trial {
            Trial::LogoBrightness if is_off => Err(Some(NotSent::Unseen)),
            Trial::LogoBrightness => {
                let bright = self.brightness.is_some_and(|b| b >= BRIGHT);
                let percent = if bright { 0 } else { FULL };
                let set = self.set(&InputSetting::Brightness(Logo, percent));
                set.ok_or(None)
            }
            Trial::LogoLight if is_dark => Err(Some(NotSent::Unseen)),
            Trial::LogoLight => {
                let is_blue = self
                    .light
                    .is_some_and(|l| l.effect == LightEffect::Static && l.colour == Some(BLUE));
                let light = Light {
                    effect: LightEffect::Static,
                    colour: Some(if is_blue { RED } else { BLUE }),
                    second: None,
                    speed: None,
                };
                self.set(&InputSetting::Light(Logo, light)).ok_or(None)
            }
            Trial::Profile
            | Trial::KeyboardProfile
            | Trial::Value(_)
            | Trial::LightColour
            | Trial::SideLight
            | Trial::LastWins
            | Trial::TapHold
            | Trial::LetGo
            | Trial::Top => {
                let (all, used) = (self.profiles.as_ref(), self.profile);
                let (Some(all), Some(used)) = (all, used) else {
                    return Err(None);
                };
                let others = || all.iter().filter(|p| **p != used);
                let next = others().find(|p| **p > used).or_else(|| others().next());
                next.map(|p| wire::use_profile(*p))
                    .ok_or(Some(NotSent::OnlyOne))
            }
        }
    }

    /// The command that puts `old` back.
    fn old_value(&self, old: &[u8]) -> Option<Command> {
        let id = match self.trial {
            Trial::LogoBrightness => wire::SET_BRIGHTNESS,
            Trial::LogoLight => wire::SET_LIGHT,
            Trial::Profile
            | Trial::KeyboardProfile
            | Trial::Value(_)
            | Trial::LightColour
            | Trial::SideLight
            | Trial::LastWins
            | Trial::TapHold
            | Trial::LetGo
            | Trial::Top => wire::SET_PROFILE,
        };
        let command = Command::new(id, u8::try_from(old.len()).ok()?, old.to_vec());
        wire::within(&command).then_some(command)
    }

    /// Everything was asked: what is sent, if anything.
    fn decide(&mut self) -> Option<()> {
        let is_profile = matches!(self.trial, Trial::Profile | Trial::KeyboardProfile);
        let known = |p: &u8| self.profiles.as_ref().is_some_and(|all| all.contains(p));
        // A profile that is not on its list is not understood.
        let profile = self.profile.filter(|p| !is_profile || known(p))?;
        let now = Before {
            trial: self.trial,
            model: u32::from(self.model.product),
            firmware: self.firmware?,
            profile: profile.saturating_sub(FIRST),
            old: self.now()?,
        };
        let can_go_back = self.old_value(&now.old).is_some();
        self.heard.before = can_go_back.then(|| now.clone());
        // The settings of another stored profile are not changed on these mice.
        if !is_profile && profile != FIRST {
            self.heard.refused = Some(NotSent::NotInThisProfile);
            self.heard.before = None;
            return None;
        }
        let Some((before, what)) = self.wanted.clone() else {
            // Whether there is anything to try is said before anything is kept.
            self.heard.refused = self.new_value().err().flatten();
            return None;
        };
        self.heard.refused = if (before.model, before.firmware) != (now.model, now.firmware) {
            Some(NotSent::AnotherDevice)
        } else if !is_profile && before.profile != now.profile {
            Some(NotSent::AnotherProfile)
        } else if what != Send::Back && (before.old != now.old || !can_go_back) {
            Some(NotSent::Changed)
        } else {
            None
        };
        if self.heard.refused.is_some() {
            return None;
        }
        let command = match what {
            Send::Back => self.old_value(&before.old),
            Send::Try(_) => match self.new_value() {
                Ok(command) => Some(command),
                Err(why) => {
                    self.heard.refused = why;
                    None
                }
            },
        }?;
        let value = command.arguments.clone();
        if value == now.old {
            self.heard.has_it = true;
            return None;
        }
        self.change = Some((command, value));
        Some(())
    }

    fn command(&self) -> Option<Command> {
        let question = match &self.stage {
            Stage::Ask(left) => *left.front()?,
            Stage::Write => return self.change.as_ref().map(|c| c.0.clone()),
            Stage::Check(_) => match self.trial {
                Trial::LogoBrightness => Question::Brightness,
                Trial::LogoLight => Question::Light,
                Trial::Profile
                | Trial::KeyboardProfile
                | Trial::Value(_)
                | Trial::LightColour
                | Trial::SideLight
                | Trial::LastWins
                | Trial::TapHold
                | Trial::LetGo
                | Trial::Top => Question::Profile,
            },
            Stage::Still => Question::Profile,
            Stage::Over => return None,
        };
        let of = |field| wire::ask(self.has.ways(), field, self.profile?);
        match question {
            Question::Firmware => Some(wire::ask_firmware()),
            Question::Profile => Some(wire::ask_profile()),
            Question::Profiles => {
                let length = with_all(self.model.product).and_then(|h| h.choose);
                Some(wire::ask_profiles(length.unwrap_or(LIST)))
            }
            Question::Brightness => of(Brightness(Logo)),
            Question::Light => of(LightOf(Logo)),
        }
    }

    /// Takes the answer to one question. Without a usable one the old value is not known.
    fn learn(&mut self, question: Question, outcome: Outcome) -> bool {
        if question == Question::Profile {
            self.profile = Used::said(self.has, outcome).number();
            return self.profile.is_some();
        }
        let Ok(said) = outcome.arguments() else {
            return false;
        };
        match question {
            Question::Firmware => self.firmware = wire::firmware(&said).ok(),
            Question::Profiles => self.profiles = wire::profiles(&said).ok(),
            Question::Brightness => {
                let raw = said.get(2).copied().filter(|raw| lighting::is_level(*raw));
                self.brightness = raw.map(lighting::percent);
                return raw.is_some();
            }
            Question::Light => {
                self.light = lighting::light(Glow::PLAIN, &said).ok();
                return self.light.is_some();
            }
            Question::Profile => {}
        }
        match question {
            Question::Firmware => self.firmware.is_some(),
            Question::Profiles => self.profiles.is_some(),
            Question::Profile | Question::Brightness | Question::Light => true,
        }
    }

    /// Asks for the new value, and once more when the mouse still says another one.
    fn check(&mut self, checks: u8, outcome: Outcome) -> Stage {
        let question = match self.trial {
            Trial::LogoBrightness => Question::Brightness,
            Trial::LogoLight => Question::Light,
            Trial::Profile
            | Trial::KeyboardProfile
            | Trial::Value(_)
            | Trial::LightColour
            | Trial::SideLight
            | Trial::LastWins
            | Trial::TapHold
            | Trial::LetGo
            | Trial::Top => Question::Profile,
        };
        let used = self.profile;
        let answered = self.learn(question, outcome);
        self.heard.after = answered.then(|| self.now()).flatten();
        let wanted = self.change.as_ref().map(|c| &c.1);
        self.heard.has_it = wanted.is_some() && self.heard.after.as_ref() == wanted;
        let checks = checks.saturating_add(1);
        if !self.heard.has_it && answered && checks < CHECKS {
            self.profile = used;
            Stage::Check(checks)
        } else if question == Question::Profile {
            Stage::Over
        } else {
            Stage::Still
        }
    }
}

impl Talk for Tryout {
    fn next(&mut self) -> Option<Exchange> {
        if self.turn.is_none() {
            let command = self.command()?;
            self.turn = if self.stage == Stage::Write {
                let turn = Turn::tried(self.has, command, self.trial)?;
                self.heard.sent = Some(turn.bytes().to_vec());
                Some(turn)
            } else {
                Turn::new(self.has, command, QUESTIONS)
            };
        }
        Some(self.turn.as_mut()?.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(outcome) = self.turn.as_mut().and_then(|t| t.answer(report)) else {
            return;
        };
        self.turn = None;
        let stage = std::mem::replace(&mut self.stage, Stage::Over);
        self.stage = match stage {
            Stage::Ask(mut left) => {
                let known = left.pop_front().is_some_and(|q| self.learn(q, outcome));
                if !known {
                    Stage::Over
                } else if !left.is_empty() {
                    Stage::Ask(left)
                } else if self.decide().is_some() {
                    Stage::Write
                } else {
                    Stage::Over
                }
            }
            // Its own answer says only that it came.
            Stage::Write => Stage::Check(0),
            Stage::Check(checks) => self.check(checks, outcome),
            Stage::Still => {
                // The value counts only for the profile it was sent to.
                let now = Used::said(self.has, outcome).number();
                if now != self.profile {
                    self.heard.has_it = false;
                    self.heard.after = None;
                }
                Stage::Over
            }
            Stage::Over => Stage::Over,
        };
    }

    fn heard(&self) -> Heard {
        self.heard.clone()
    }
}

#[cfg(test)]
mod tests;
