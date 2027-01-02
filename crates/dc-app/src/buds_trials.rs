//! "Try it" on earbuds and headphones as the app holds it: the steps asked of the manager, and which trial the page shows.
//!
//! The manager keeps the trial, its time limit and the old value (`dc_api::buds_trials`). Here is only what belongs to the pages:
//! leaving the page of a trial is a no.

use std::collections::BTreeMap;

use dc_api::buds_trials::{BudsOpened, BudsTrialView, BudsTrials, BudsValue};
use dc_api::input_devices::TrialStage;
use dc_api::{ApiError, DeviceManager, WriteOutcome};
use dc_core::DeviceId;

use crate::input_devices::Answer;
use crate::view::input::trial::{Open, TrialIntent, Which};

/// What is asked of the trials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudsStep {
    /// Start the trial of this device.
    Start(DeviceId),
    /// Whether it worked.
    Answer(bool),
    /// Put the old value back that is not back yet.
    PutBack,
    /// Forget it, and leave the device as it is.
    Leave,
}

/// What does the trials: the manager, or a test's own.
pub trait BudsService: Send {
    /// What can be tried on a device, and what is open there.
    fn trials(&self, id: DeviceId) -> BudsTrials;
    /// The trial that runs, how the last one ended, or one that was cut off.
    fn trial(&self) -> Option<BudsTrialView>;
    /// Asks for a step of a trial.
    fn ask(&self, step: BudsStep) -> Answer<()>;
    /// Closes again what a trial opened.
    fn close(&self, opened: &BudsOpened) -> Answer<()>;
    /// Changes a setting that a trial opened.
    fn set(&self, id: DeviceId, value: BudsValue) -> Answer<WriteOutcome>;
}

fn at_once(result: Result<(), ApiError>) -> Answer<()> {
    Box::new(move || Some(result.clone()))
}

impl BudsService for DeviceManager {
    fn trials(&self, id: DeviceId) -> BudsTrials {
        self.buds_trials(&id)
    }

    fn trial(&self) -> Option<BudsTrialView> {
        self.buds_trial()
    }

    fn ask(&self, step: BudsStep) -> Answer<()> {
        let ticket = match step {
            BudsStep::Start(id) => self.try_on_buds(&id),
            BudsStep::Answer(worked) => return at_once(self.answer_buds_trial(worked)),
            BudsStep::PutBack => self.put_buds_trial_back(),
            BudsStep::Leave => return at_once(self.leave_buds_trial()),
        };
        Box::new(move || ticket.poll())
    }

    fn close(&self, opened: &BudsOpened) -> Answer<()> {
        at_once(self.close_on_buds(opened))
    }

    fn set(&self, id: DeviceId, value: BudsValue) -> Answer<WriteOutcome> {
        let ticket = self.set_opened(&id, value);
        Box::new(move || ticket.poll())
    }
}

/// How the last change of an opened setting stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The device was asked, and has not confirmed it yet.
    Waits(BudsValue),
    /// The device did not confirm it.
    NotConfirmed(BudsValue),
    /// Nothing was sent, and why.
    Refused(String),
}

/// What the app holds of the trials.
#[derive(Default)]
pub struct BudsHub {
    /// As the manager last said.
    view: Option<BudsTrialView>,
    trials: BTreeMap<DeviceId, BudsTrials>,
    asked: Option<(BudsStep, Answer<()>)>,
    closing: Option<Answer<()>>,
    /// Why the last start sent nothing.
    failed: Option<String>,
    /// One that is over and was looked at: the page starts anew.
    seen: Option<BudsTrialView>,
    /// The page was left before the device had answered: the question is a no once it comes.
    left: bool,
    /// Something was closed again on this device since its page was opened.
    closed: Option<DeviceId>,
    /// The changes of opened settings that are not answered yet.
    sets: BTreeMap<DeviceId, (BudsValue, Answer<WriteOutcome>)>,
    /// How the last one of a device ended, unless the device confirmed it.
    ended: BTreeMap<DeviceId, Change>,
    /// A test's own trials, in place of the manager's. Always `None` in the app.
    instead: Option<Box<dyn BudsService>>,
}

fn is_over(view: &BudsTrialView) -> bool {
    match view.stage {
        TrialStage::Kept | TrialStage::Back(_) => true,
        TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => false,
    }
}

impl BudsHub {
    /// With these trials in place of the manager's.
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn with(service: Box<dyn BudsService>) -> Self {
        Self {
            instead: Some(service),
            ..Self::default()
        }
    }

    fn service<'a>(&'a self, manager: Option<&'a DeviceManager>) -> Option<&'a dyn BudsService> {
        if let Some(instead) = &self.instead {
            return Some(instead.as_ref());
        }
        manager.map(|m| m as &dyn BudsService)
    }

    /// What can be tried on a device, and what a trial opened there.
    #[must_use]
    pub fn trials(&self, id: DeviceId) -> BudsTrials {
        self.trials.get(&id).cloned().unwrap_or_default()
    }

    /// The trial whose old value may not be back, for the banner.
    #[must_use]
    pub fn view(&self) -> Option<&BudsTrialView> {
        self.view.as_ref()
    }

    /// The trial of this device, while it runs or when it just ended.
    #[must_use]
    pub fn view_of(&self, id: DeviceId) -> Option<&BudsTrialView> {
        let view = self.view.as_ref();
        view.filter(|v| v.device == id && self.seen.as_ref() != Some(*v))
    }

    /// Something was asked and is not answered yet.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.asked.is_some()
    }

    /// Why the last start sent nothing.
    #[must_use]
    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// Whether something was closed again on this device a moment ago.
    #[must_use]
    pub fn closed_again(&self, id: DeviceId) -> bool {
        self.closed == Some(id)
    }

    /// How the last change of the opened setting of this device stands.
    #[must_use]
    pub fn change(&self, id: DeviceId) -> Option<Change> {
        let waits = self.sets.get(&id).map(|(value, _)| Change::Waits(*value));
        waits.or_else(|| self.ended.get(&id).cloned())
    }

    fn ask(&mut self, manager: Option<&DeviceManager>, step: BudsStep) {
        self.failed = None;
        match self.service(manager).map(|s| s.ask(step)) {
            Some(answer) => self.asked = Some((step, answer)),
            None => self.failed = Some(ApiError::NotConnected.to_string()),
        }
    }

    /// Does what the page, the row or the banner asks for.
    pub(crate) fn apply(&mut self, manager: Option<&DeviceManager>, intent: TrialIntent) {
        // One step at a time.
        if self.asked.is_some() || self.closing.is_some() {
            return;
        }
        let step = match intent {
            TrialIntent::Start(id, Which::Buds, _) => {
                self.left = false;
                self.closed = None;
                BudsStep::Start(id)
            }
            TrialIntent::Answer(worked) => BudsStep::Answer(worked),
            TrialIntent::PutBack => BudsStep::PutBack,
            TrialIntent::Leave => BudsStep::Leave,
            TrialIntent::Close(id, Open::Buds(opened)) => {
                self.closing = self.service(manager).map(|s| s.close(&opened));
                self.closed = Some(id);
                self.ended.remove(&id);
                return;
            }
            TrialIntent::Again(_) => {
                self.seen.clone_from(&self.view);
                self.failed = None;
                return;
            }
            // Those of mice and keyboards are `crate::input_devices`, those of headsets `crate::headsets`.
            TrialIntent::Start(_, Which::Input(_) | Which::Headset, _)
            | TrialIntent::Close(_, Open::Input(_) | Open::Headset(_))
            | TrialIntent::Device(_)
            | TrialIntent::Copy
            | TrialIntent::Save => return,
        };
        self.ask(manager, step);
    }

    /// Changes the setting that a trial opened on this device. One change at a time.
    pub(crate) fn set(&mut self, manager: Option<&DeviceManager>, id: DeviceId, value: BudsValue) {
        if self.sets.contains_key(&id) {
            return;
        }
        self.ended.remove(&id);
        if let Some(answer) = self.service(manager).map(|s| s.set(id, value)) {
            self.sets.insert(id, (value, answer));
        } else {
            let why = ApiError::NotConnected.to_string();
            self.ended.insert(id, Change::Refused(why));
        }
    }

    /// The page of a trial was left: nobody says yes any more.
    pub(crate) fn leave_page(&mut self) {
        self.failed = None;
        self.left = true;
        if self.view.as_ref().is_some_and(is_over) {
            self.seen.clone_from(&self.view);
        }
    }

    fn poll_answers(&mut self) -> bool {
        let mut changed = false;
        if let Some((step, answer)) = self.asked.as_ref().map(|(s, a)| (*s, a()))
            && let Some(answer) = answer
        {
            // One that sent something says how that went in its view.
            let start = matches!(step, BudsStep::Start(_));
            let failed = answer.err().filter(|_| start).map(|e| e.to_string());
            self.failed = failed.filter(|_| !self.left);
            self.asked = None;
            changed = true;
        }
        if let Some(answer) = self.closing.as_ref().and_then(|a| a()) {
            // Not closed: then the page does not say so.
            self.closed = self.closed.filter(|_| answer.is_ok());
            self.closing = None;
            changed = true;
        }
        let ended = &mut self.ended;
        self.sets.retain(|id, (value, answer)| {
            let Some(result) = answer() else {
                return true;
            };
            changed = true;
            match result {
                Ok(WriteOutcome::Confirmed) => {}
                Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
                    ended.insert(*id, Change::NotConfirmed(*value));
                }
                Err(error) => {
                    ended.insert(*id, Change::Refused(error.to_string()));
                }
            }
            false
        });
        changed
    }

    /// Takes in what the manager says of these devices. Whether there is anything new to draw.
    pub(crate) fn poll(
        &mut self,
        manager: Option<&DeviceManager>,
        listed: impl Iterator<Item = DeviceId>,
    ) -> bool {
        let mut changed = self.poll_answers();
        let Some(service) = self.service(manager) else {
            return changed;
        };
        let view = service.trial();
        let trials: BTreeMap<_, _> = listed.map(|id| (id, service.trials(id))).collect();
        self.ended.retain(|id, _| trials.contains_key(id));
        if view != self.view || trials != self.trials {
            self.view = view;
            self.trials = trials;
            changed = true;
        }
        let asks = |v: &BudsTrialView| matches!(v.stage, TrialStage::Asking { .. });
        if self.left && self.asked.is_none() && self.view.as_ref().is_some_and(asks) {
            self.ask(manager, BudsStep::Answer(false));
        }
        changed
    }
}
