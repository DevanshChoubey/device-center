//! The conversations that read and change settings.
//!
//! The mouse keeps several profiles. Writing to one it does not use is accepted, and changes nothing one can see.
//! So the profile is asked first, and written is only to that one, only where that was seen to work
//! ([`Has::writes`]), and only when it is still the one whose settings were read before. Afterwards it is asked again.
//! A change is sent once: what counts is what the mouse says when it is asked again.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, LightEffect, Offer};

use crate::input::settings::{Dialog, Settings};
use crate::input::trial::{Opened, Permit, Trial};
use crate::input::{Exchange, Family, Frame, Model};

use super::has;
use super::offers::{Has, Profiles, offer_of_profiles};
use super::settings::{self as wire, Command, FIRST, LIVE};
use super::trial;
use super::{AGAIN, Answer, QUESTIONS, READS, read, report};

/// After this many settings in a row without any answer the others are not asked.
const SILENCES: u8 = 2;
/// How often a changed setting is asked for while the mouse still says another value.
const CHECKS: u8 = 2;

/// How one command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Outcome {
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
    pub(super) fn arguments(self) -> Result<Vec<u8>, ReadError> {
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
pub(super) struct Turn {
    command: Command,
    transaction: u8,
    frame: Frame,
    /// How often it may still be sent. A change is sent once.
    sends: u8,
    /// Whether it went out and only its answer is missing.
    sent: bool,
    reads: u8,
}

impl Turn {
    pub(super) fn new(has: &Has, command: Command, sends: u8) -> Option<Self> {
        let transaction = has.id_for(&command);
        let bytes = report(transaction, &command);
        let by_zero = has.by_zero && command.id & 0x80 == 0 && command.arguments.get(1) == Some(&0);
        let frame = if by_zero {
            Frame::razer_light(*has.products.first()?, bytes)
        } else if has.sleep_switch && command.id == wire::SET_SLEEP {
            Frame::razer_sleep(*has.products.first()?, bytes)
        } else if let Some(trial) = trial::values::opened(has, command.id) {
            Permit::new(trial, bytes).frame(Family::Razer)
        } else {
            Frame::new(Family::Razer, bytes)
        };
        Some(Self::with(command, transaction, frame.ok()?, sends))
    }

    /// A change that a person tries. It is sent once.
    pub(super) fn tried(has: &Has, command: Command, trial: Trial) -> Option<Self> {
        let transaction = has.id_for(&command);
        let permit = Permit::new(trial, report(transaction, &command));
        let frame = permit.frame(Family::Razer).ok()?;
        Some(Self::with(command, transaction, frame, 1))
    }

    pub(super) fn with(command: Command, transaction: u8, frame: Frame, sends: u8) -> Self {
        Self {
            command,
            transaction,
            frame,
            sends,
            sent: false,
            reads: 0,
        }
    }

    /// The report it sends.
    pub(super) fn bytes(&self) -> &[u8] {
        self.frame.bytes()
    }

    pub(super) fn next(&mut self, wait: Duration) -> Exchange {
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

    pub(super) fn answer(&mut self, bytes: &[u8]) -> Option<Outcome> {
        match read(bytes, self.transaction, &self.command) {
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
pub(super) struct Used(Result<u8, ReadError>);

impl Used {
    pub(super) fn before_asking(has: &Has) -> Self {
        Self(match has.profiles {
            Profiles::One => Ok(FIRST),
            Profiles::Single | Profiles::Several | Profiles::Perhaps => Err(ReadError::NotReadYet),
        })
    }

    /// From the answer to the profile question.
    pub(super) fn said(has: &Has, outcome: Outcome) -> Self {
        Self(match (outcome, has.profiles) {
            // It has no profiles to choose from.
            (Outcome::Unsupported, Profiles::Perhaps)
            | (Outcome::Unsupported | Outcome::Refused, Profiles::Single) => Ok(FIRST),
            // Not having the question is not the same as not having the settings.
            (Outcome::Unsupported, Profiles::One | Profiles::Several) => {
                Err(ReadError::NotReported)
            }
            (outcome, _) => outcome.arguments().and_then(|a| wire::profile(&a)),
        })
    }

    pub(super) fn number(&self) -> Option<u8> {
        self.0.as_ref().ok().copied()
    }

    /// The question for `field`, or why it cannot be asked.
    pub(super) fn ask(&self, has: &Has, field: InputField) -> Result<Command, ReadError> {
        let profile = if !has.per_profile(field) || has.reads_live(field) {
            LIVE
        } else {
            self.0.clone()?
        };
        wire::ask(has.ways(), field, profile).ok_or(ReadError::FeatureNotOnModel)
    }
}

/// What a [`Read`] is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    /// Which firmware it has: what a person opened on it counts for one only.
    Firmware,
    Profile,
    /// Which profiles it has.
    Profiles,
    /// Whether it sleeps at all, before its sleep time.
    Sleeps,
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
    /// The profiles it has.
    profiles: Result<Vec<u8>, ReadError>,
    /// The settings the mouse says it does not have.
    gone: Vec<InputField>,
    /// The settings it does not tell: a change of one could not be confirmed.
    untold: Vec<InputField>,
    /// Whether it is told not to sleep: its sleep time then means nothing.
    awake: bool,
    values: Vec<(InputField, Result<InputSetting, ReadError>)>,
    /// What the person opened on this model, until its firmware is known; then what is open.
    opened: Vec<Opened>,
}

/// Starts asking `model` for its settings. `None` when none are known.
pub(in crate::input) fn read_all(model: &'static Model) -> Option<Box<dyn Dialog>> {
    let has = has::of(model.product)?;
    let first = match has.profiles {
        Profiles::One => None,
        Profiles::Single | Profiles::Several | Profiles::Perhaps => Some(Question::Profile),
    };
    let list = has.choose.map(|_| Question::Profiles);
    // Its answer is also the value of that setting.
    let others = has.fields().into_iter().filter(|f| !is_profile(*f));
    Some(Box::new(Read {
        model,
        has,
        used: Used::before_asking(has),
        left: first
            .into_iter()
            .chain(list)
            .chain(others.flat_map(|f| {
                let switch = has.sleep_switch && f == InputField::SleepAfter;
                let before = switch.then_some(Question::Sleeps);
                before.into_iter().chain([Question::Setting(f)])
            }))
            .collect(),
        asking: None,
        silent: 0,
        profiles: Err(ReadError::NotReadYet),
        gone: Vec::new(),
        untold: Vec::new(),
        awake: false,
        values: Vec::new(),
        opened: Vec::new(),
    }))
}

/// The settings of `offers` that can be changed and that nobody was seen to change on this model.
fn untried(has: &Has, offers: &[Offer]) -> Vec<InputField> {
    let free = offers.iter().filter(|o| o.read_only.is_none());
    free.map(|o| o.field)
        .filter(|f| has.is_untried(*f))
        .collect()
}

/// The effects that nobody was seen to choose, when a light of these offers can be changed.
fn new_effects(has: &Has, offers: &[Offer]) -> Vec<LightEffect> {
    let light = |o: &Offer| matches!(o.field, InputField::Light(_)) && o.read_only.is_none();
    if offers.iter().any(light) {
        has.new_effects()
    } else {
        Vec::new()
    }
}

const NEVER_SLEEPS: &str =
    "It is set not to sleep, in the maker's app. Turn sleeping on there to choose a time here.";

fn is_profile(field: InputField) -> bool {
    field == InputField::Profile
}

impl Read {
    /// Takes the answer about the firmware: what was opened for this one is asked for too.
    fn use_firmware(&mut self, said: Result<u16, ReadError>) {
        self.opened = trial::of_firmware(&self.opened, said.ok());
        let Some(has) = trial::with_opened(self.model.product, &self.opened) else {
            return;
        };
        let before = self.has.fields();
        let more = has.fields().into_iter();
        let more = more.filter(|f| !before.contains(f) && !is_profile(*f));
        if has.choose.is_some() {
            self.left.push_back(Question::Profiles);
        }
        self.left.extend(more.map(Question::Setting));
        self.has = has;
    }

    /// Takes the answer about the profile in use.
    fn use_profile(&mut self, used: Used) {
        if self.has.choose.is_some() {
            let number = used.0.clone().map(|p| p.saturating_sub(FIRST));
            self.say(InputField::Profile, number.map(InputSetting::Profile));
        }
        self.used = used;
    }

    fn offer(&self, field: InputField) -> Offer {
        if is_profile(field) {
            // A list without the profile it uses is not understood.
            let whole = |all: &Vec<u8>| self.used.number().is_some_and(|p| all.contains(&p));
            let all = self.profiles.clone().and_then(|all| {
                if whole(&all) {
                    Ok(all)
                } else {
                    Err(ReadError::NotReported)
                }
            });
            return offer_of_profiles(&all);
        }
        let mut offer = self.has.offer(field, self.used.number());
        if self.untold.contains(&field) && offer.read_only.is_none() {
            offer.read_only = Some("It does not say what is set here.".to_owned());
        }
        if self.awake && field == InputField::SleepAfter {
            offer.read_only = Some(NEVER_SLEEPS.to_owned());
        }
        offer
    }

    fn say(&mut self, field: InputField, value: Result<InputSetting, ReadError>) {
        if value == Err(ReadError::FeatureNotOnModel) {
            self.gone.push(field);
        } else {
            self.values.push((field, value));
        }
    }

    /// Takes the answer whether it sleeps at all. Unless it does, its sleep time is not asked for.
    fn sleeps(&mut self, said: Result<bool, ReadError>) {
        let field = InputField::SleepAfter;
        let value = match said {
            Ok(true) => return,
            Ok(false) => {
                self.awake = true;
                Ok(InputSetting::SleepAfter(0))
            }
            Err(error) => Err(error),
        };
        self.left.retain(|q| *q != Question::Setting(field));
        self.say(field, value);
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
                Question::Firmware => Ok(wire::ask_firmware()),
                Question::Profile => Ok(wire::ask_profile()),
                Question::Profiles => self
                    .has
                    .choose
                    .map(wire::ask_profiles)
                    .ok_or(ReadError::FeatureNotOnModel),
                Question::Sleeps => Ok(wire::ask_whether_it_sleeps()),
                Question::Setting(field) => self.used.ask(self.has, field),
            };
            let turn = command.and_then(|c| {
                Turn::new(self.has, c, QUESTIONS).ok_or(ReadError::FeatureNotOnModel)
            });
            match (turn, question) {
                (Ok(turn), _) => self.asking = Some((question, turn)),
                (Err(error), Question::Setting(field)) => self.say(field, Err(error)),
                (Err(error), Question::Sleeps) => self.sleeps(Err(error)),
                (Err(error), Question::Firmware) => self.use_firmware(Err(error)),
                (Err(error), Question::Profile) => self.use_profile(Used(Err(error))),
                (Err(error), Question::Profiles) => self.profiles = Err(error),
            }
        }
        Some(())
    }
}

impl Dialog for Read {
    fn open(&mut self, opened: &[Opened]) {
        self.opened = trial::of_model(self.model.product, opened);
        if !self.opened.is_empty() {
            self.left.push_front(Question::Firmware);
        }
    }

    fn trials(&self) -> Vec<Trial> {
        trial::of(self.model.product, &self.opened_here())
    }

    fn opened_here(&self) -> Vec<Opened> {
        if self.left.contains(&Question::Firmware) {
            Vec::new()
        } else {
            self.opened.clone()
        }
    }

    fn next(&mut self) -> Option<Exchange> {
        self.go_on()?;
        let (_, turn) = self.asking.as_mut()?;
        Some(turn.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let Some((question, turn)) = self.asking.as_mut() else {
            return;
        };
        let Some(outcome) = turn.answer(report) else {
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
        match question {
            Question::Firmware => {
                let said = outcome.arguments().and_then(|a| wire::firmware(&a));
                self.use_firmware(said);
            }
            Question::Profile => self.use_profile(Used::said(self.has, outcome)),
            Question::Profiles => {
                self.profiles = outcome.arguments().and_then(|a| wire::profiles(&a));
            }
            Question::Sleeps => {
                if outcome == Outcome::Refused {
                    self.untold.push(InputField::SleepAfter);
                }
                let said = outcome.arguments();
                self.sleeps(said.and_then(|a| wire::sleeps(&a)));
            }
            Question::Setting(field) => {
                if outcome == Outcome::Refused {
                    self.untold.push(field);
                }
                let said = outcome.arguments();
                let value = said.and_then(|a| wire::value(self.has.ways(), field, &a));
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
        let offers: Vec<_> = fields.map(|f| self.offer(f)).collect();
        let mut values = self.values.clone();
        values.sort_by_key(|v| v.0);
        Settings {
            not_tried: untried(self.has, &offers),
            new_effects: new_effects(self.has, &offers),
            offers,
            values,
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}

/// What a [`Change`] does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Ask which firmware it has: what a person opened on it counts for one only.
    Firmware,
    /// Ask which profile the mouse uses.
    Profile,
    /// Ask which profiles it has.
    Profiles,
    /// Ask whether it sleeps at all.
    Sleeps,
    /// Ask for the stages it has, for the numbers it gives them.
    Table,
    /// Send the change, whose first stage has this number. Some changes are several commands: this is how many
    /// went out before.
    Write(u8, usize),
    /// Ask for the setting as it is stored in this profile.
    Stored(u8),
    /// Ask whether it still uses this profile.
    Still(u8),
    /// Ask for the setting.
    Check,
}

/// Changes one setting and asks for it again.
#[derive(Debug)]
struct Change {
    model: &'static Model,
    has: &'static Has,
    /// What the person opened on this model.
    opened: Vec<Opened>,
    setting: InputSetting,
    used: Used,
    /// The profile whose settings were read before; `None` for a model whose profile is not chosen here.
    expected: Option<u8>,
    /// The profiles it has.
    profiles: Result<Vec<u8>, ReadError>,
    /// Why nothing was written, or why the mouse did not take it.
    refused: Option<String>,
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
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let plain = has::of(model.product)?;
    let field = setting.field();
    // Whether the person opened it, the mouse's firmware decides.
    let is_plain = plain.fields().contains(&field);
    let has = if is_plain {
        plain
    } else {
        trial::with_all(model.product)?
    };
    let offers = |known: &Settings| known.offers.iter().any(|o| o.takes(setting));
    // Which profiles there are only the mouse knows.
    let offered = has.fields().contains(&field)
        && (is_profile(field) && offers(known) || has.offer(field, Some(FIRST)).takes(setting));
    // Also what the limits cannot say, such as an effect without its colour.
    if !offered || has.set(setting, FIRST, FIRST).is_none() {
        return None;
    }
    let mut dialog = Change {
        model,
        has,
        opened: Vec::new(),
        setting: setting.clone(),
        used: Used::before_asking(has),
        expected: known.values.iter().find_map(|v| {
            if let Ok(InputSetting::Profile(number)) = v.1 {
                number.checked_add(FIRST)
            } else {
                None
            }
        }),
        profiles: Err(ReadError::NotReadYet),
        refused: None,
        step: None,
        turn: None,
        written: false,
        checks: 0,
        value: Err(ReadError::NotReadYet),
    };
    dialog.step = Some(if is_plain {
        dialog.first()
    } else {
        Step::Firmware
    });
    Some(Box::new(dialog))
}

impl Change {
    /// The first step, once it is known that the setting is open.
    fn first(&mut self) -> Step {
        let field = self.field();
        if is_profile(field) {
            Step::Profiles
        } else if self.has.per_profile(field) && self.has.profiles != Profiles::One {
            Step::Profile
        } else if self.has.sleep_switch && field == InputField::SleepAfter {
            Step::Sleeps
        } else {
            self.first_after_profile()
        }
    }

    /// Takes the answer about the firmware. Only what the person opened for this one is changed.
    fn use_firmware(&mut self, said: Result<u16, ReadError>) {
        let opened = trial::of_firmware(&self.opened, said.ok());
        let has = trial::with_opened(self.model.product, &opened);
        if let Some(has) = has.filter(|h| h.fields().contains(&self.field())) {
            self.has = has;
            self.step = Some(self.first());
        } else {
            self.refused = Some(trial::NOT_OPEN.to_owned());
            self.end(Err(ReadError::NotReadYet));
        }
    }

    fn field(&self) -> InputField {
        self.setting.field()
    }

    /// Ends without a change, for this reason. What is set is still asked for.
    fn refuse(&mut self, why: impl Into<String>) -> Step {
        self.refused = Some(why.into());
        Step::Check
    }

    fn first_after_profile(&mut self) -> Step {
        let field = self.field();
        if self.has.per_profile(field) {
            let Some(used) = self.used.number() else {
                return Step::Check;
            };
            if self.expected.is_some_and(|p| p != used) {
                return self.refuse(format!(
                    "It uses its stored profile {used} now. Read its settings again before you change this."
                ));
            }
            if !self.has.writes(field, used) {
                return Step::Check;
            }
            if let InputSetting::DpiStages(stages) = &self.setting
                && !wire::takes_stages(used, stages.stages.len())
            {
                return self.refuse(format!(
                    "Profile {used} always has {} DPI steps. Only profile 1 can have fewer.",
                    wire::STAGES_MAX
                ));
            }
        }
        if field == InputField::DpiStages {
            Step::Table
        } else {
            Step::Write(FIRST, 0)
        }
    }

    /// What comes after the mouse told its profiles.
    fn first_after_profiles(&mut self) -> Step {
        let InputSetting::Profile(number) = self.setting else {
            return Step::Check;
        };
        match &self.profiles {
            Ok(all) if all.contains(&number.saturating_add(FIRST)) => Step::Write(FIRST, 0),
            Ok(_) => self.refuse("It does not have this profile any more."),
            Err(_) => self.refuse("It did not say which profiles it has."),
        }
    }

    /// The profile a change of a setting goes to, and whose value counts.
    fn target(&self) -> u8 {
        self.used.number().unwrap_or(FIRST)
    }

    /// What comes after the last command of the change.
    fn after_writing(&self) -> Step {
        let (field, target) = (self.field(), self.target());
        if !self.has.per_profile(field) {
            Step::Check
        } else if target != FIRST && self.has.reads_live(field) {
            // What the mouse does now is asked at the end; this is whether it will be so tomorrow.
            Step::Stored(target)
        } else {
            self.after_stored()
        }
    }

    fn after_stored(&self) -> Step {
        match self.has.profiles {
            Profiles::One => Step::Check,
            Profiles::Single | Profiles::Several | Profiles::Perhaps => Step::Still(self.target()),
        }
    }

    fn command(&self, step: Step) -> Result<Command, ReadError> {
        let ask = |profile| {
            wire::ask(self.has.ways(), self.field(), profile).ok_or(ReadError::FeatureNotOnModel)
        };
        match step {
            Step::Firmware => Ok(wire::ask_firmware()),
            Step::Profile | Step::Still(_) => Ok(wire::ask_profile()),
            Step::Profiles => self
                .has
                .choose
                .map(wire::ask_profiles)
                .ok_or(ReadError::FeatureNotOnModel),
            Step::Sleeps => Ok(wire::ask_whether_it_sleeps()),
            Step::Table => ask(self.target()),
            Step::Stored(profile) => ask(profile),
            Step::Write(first, sent) => self
                .has
                .set(&self.setting, self.target(), first)
                .and_then(|all| all.into_iter().nth(sent))
                .map(|command| self.has.addressed(command))
                .ok_or(ReadError::FeatureNotOnModel),
            Step::Check => self.used.ask(self.has, self.field()),
        }
    }

    fn end(&mut self, value: Result<InputSetting, ReadError>) {
        self.value = value;
        self.step = None;
    }

    /// What the mouse says of the setting, when it need not be asked once more. It can take a moment to use what it
    /// stored.
    fn heard(
        &mut self,
        said: Result<Vec<u8>, ReadError>,
    ) -> Option<Result<InputSetting, ReadError>> {
        self.checks = self.checks.saturating_add(1);
        let value = said.and_then(|a| wire::value(self.has.ways(), self.field(), &a));
        let other = value.as_ref().is_ok_and(|v| *v != self.setting);
        (!(self.written && other && self.checks < CHECKS)).then_some(value)
    }

    fn checked(&mut self, said: Result<Vec<u8>, ReadError>) {
        if let Some(value) = self.heard(said) {
            self.end(value);
        }
    }

    fn stored(&mut self, said: Result<Vec<u8>, ReadError>) {
        match self.heard(said) {
            None => {}
            Some(Ok(value)) if value == self.setting => {
                self.checks = 0;
                self.step = Some(self.after_stored());
            }
            Some(other) => self.end(other),
        }
    }

    /// Whether the mouse still uses the profile that was changed. If not, nobody can say what the change did.
    fn still(&mut self, profile: u8, outcome: Outcome) {
        match Used::said(self.has, outcome).0 {
            Ok(now) if now == profile => self.step = Some(Step::Check),
            Ok(_) => self.end(Err(ReadError::NotReadYet)),
            Err(error) => self.end(Err(error)),
        }
    }
}

impl Dialog for Change {
    fn open(&mut self, opened: &[Opened]) {
        self.opened = trial::of_model(self.model.product, opened);
    }

    fn next(&mut self) -> Option<Exchange> {
        while self.turn.is_none() {
            let step = self.step?;
            let sends = match step {
                Step::Write(..) => 1,
                Step::Firmware
                | Step::Profile
                | Step::Profiles
                | Step::Sleeps
                | Step::Table
                | Step::Stored(_)
                | Step::Still(_)
                | Step::Check => QUESTIONS,
            };
            let turn = self
                .command(step)
                .and_then(|c| Turn::new(self.has, c, sends).ok_or(ReadError::FeatureNotOnModel));
            match (turn, step) {
                (Ok(turn), _) => {
                    self.written |= matches!(step, Step::Write(..));
                    self.turn = Some(turn);
                }
                (Err(error), Step::Check | Step::Stored(_) | Step::Still(_)) => {
                    self.end(Err(error));
                }
                // Also how a change ends: there is no command after its last.
                (Err(_), Step::Write(..)) if self.written => {
                    self.step = Some(self.after_writing());
                }
                (Err(error), Step::Firmware) => self.use_firmware(Err(error)),
                (
                    Err(_),
                    Step::Profile | Step::Profiles | Step::Sleeps | Step::Table | Step::Write(..),
                ) => {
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
        let Some(outcome) = turn.answer(report) else {
            return;
        };
        self.turn = None;
        match step {
            Step::Firmware | Step::Profile | Step::Profiles if outcome == Outcome::Asleep => {
                self.end(Err(ReadError::NoReply));
            }
            Step::Firmware => {
                let said = outcome.arguments().and_then(|a| wire::firmware(&a));
                self.use_firmware(said);
            }
            Step::Profile => {
                self.used = Used::said(self.has, outcome);
                self.step = Some(self.first_after_profile());
            }
            Step::Profiles => {
                self.profiles = outcome.arguments().and_then(|a| wire::profiles(&a));
                self.step = Some(self.first_after_profiles());
            }
            Step::Sleeps => match outcome.arguments().and_then(|a| wire::sleeps(&a)) {
                Ok(true) => self.step = Some(Step::Write(FIRST, 0)),
                Ok(false) => {
                    self.refused = Some(NEVER_SLEEPS.to_owned());
                    self.end(Ok(InputSetting::SleepAfter(0)));
                }
                Err(error) => self.end(Err(error)),
            },
            Step::Stored(_) => self.stored(outcome.arguments()),
            Step::Still(profile) => self.still(profile, outcome),
            Step::Table => {
                let first = outcome
                    .arguments()
                    .and_then(|a| wire::stages(&a))
                    .map(|t| t.1);
                self.step = Some(first.map_or(Step::Check, |f| Step::Write(f, 0)));
            }
            // Its own answer says only that it came; the next question says whether it counts.
            Step::Write(first, sent) => {
                if outcome == Outcome::Refused && is_profile(self.setting.field()) {
                    let why = "It refused: this profile is not set up on it.";
                    self.refused = Some(why.to_owned());
                }
                self.step = Some(match outcome {
                    // No more of the change is sent to a mouse that is not there.
                    Outcome::Asleep | Outcome::Silent => self.after_writing(),
                    Outcome::Said(_) | Outcome::Refused | Outcome::Unsupported => {
                        Step::Write(first, sent.saturating_add(1))
                    }
                });
            }
            Step::Check => self.checked(outcome.arguments()),
        }
    }

    fn settings(&self) -> Settings {
        let field = self.field();
        let mut offer: Offer = if is_profile(field) {
            offer_of_profiles(&self.profiles)
        } else {
            self.has.offer(field, self.used.number())
        };
        if self.refused.is_some() {
            offer.read_only.clone_from(&self.refused);
        }
        let offers = vec![offer];
        Settings {
            not_tried: untried(self.has, &offers),
            new_effects: new_effects(self.has, &offers),
            offers,
            values: vec![(field, self.value.clone())],
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}
