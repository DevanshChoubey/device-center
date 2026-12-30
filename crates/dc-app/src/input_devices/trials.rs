//! "Try it" as the hub holds it: the steps asked of the service, and which trial the page shows.
//!
//! The service keeps the trial, its time limit and the old value. Here is only what belongs to the page: leaving it is a no.

use std::collections::BTreeMap;

use dc_api::ApiError;
use dc_api::input_devices::{Trial, TrialStage, TrialView, Trials};
use dc_core::DeviceId;

use super::{Answer, InputHub, TrialAsk};
use crate::checks::Note;
use crate::view::input::trial::{Open, TrialIntent, TrialState, Which};

#[derive(Default)]
pub(super) struct TrialDesk {
    /// As the service last said.
    view: Option<TrialView>,
    trials: BTreeMap<DeviceId, Trials>,
    asked: Option<(TrialAsk, Answer<()>)>,
    /// Why the last start sent nothing.
    failed: Option<String>,
    /// One that is over and was looked at: the page starts anew.
    seen: Option<TrialView>,
    /// The value that is tried next.
    way: Option<u8>,
    /// The page was left before the device had answered: the question is a no once it comes.
    left: bool,
    /// Something was closed again on this device since its page was opened.
    closed: Option<DeviceId>,
}

/// Whether nothing of it is left to do.
pub(super) fn is_over(view: &TrialView) -> bool {
    match view.stage {
        TrialStage::Kept | TrialStage::Back(_) => true,
        TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => false,
    }
}

impl InputHub {
    /// What can be tried on a device, and what a trial opened there.
    #[must_use]
    pub fn trials(&self, id: DeviceId) -> Trials {
        self.trial.trials.get(&id).cloned().unwrap_or_default()
    }

    /// Whether something was closed again on this device a moment ago.
    #[must_use]
    pub fn closed_again(&self, id: DeviceId) -> bool {
        self.trial.closed == Some(id)
    }

    /// The trial whose old value may not be back, for the banner.
    #[must_use]
    pub fn trial_view(&self) -> Option<&TrialView> {
        self.trial.view.as_ref()
    }

    /// What the page of this trial shows.
    #[must_use]
    pub fn trial_state<'a>(
        &'a self,
        id: DeviceId,
        trial: Trial,
        note: Option<&'a Note>,
    ) -> TrialState<'a> {
        let desk = &self.trial;
        let ours =
            |v: &&TrialView| (v.device, v.trial) == (id, trial) && desk.seen.as_ref() != Some(*v);
        TrialState {
            view: desk.view.as_ref().filter(ours),
            way: desk.way,
            waits: desk.asked.is_some(),
            failed: desk.failed.as_deref(),
            note,
        }
    }

    pub(crate) fn trial_report(&self) -> Option<String> {
        self.trial.view.as_ref()?.report.clone()
    }

    fn ask_trial(&mut self, asked: TrialAsk) {
        self.trial.failed = None;
        match &self.service {
            Some(service) => {
                let answer = service.ask_trial(asked.clone());
                self.trial.asked = Some((asked, answer));
            }
            None => self.trial.failed = Some(ApiError::NotConnected.to_string()),
        }
    }

    /// Does what the page, a row or the banner asks for.
    pub(crate) fn apply_trial(&mut self, intent: TrialIntent) {
        let asked = match intent {
            // One step at a time.
            _ if self.trial.asked.is_some() => return,
            TrialIntent::Start(id, Which::Input(trial), way) => {
                self.trial.left = false;
                self.trial.closed = None;
                TrialAsk::Start(id, trial, way)
            }
            TrialIntent::Answer(worked) => TrialAsk::Answer(worked),
            TrialIntent::PutBack => TrialAsk::PutBack,
            TrialIntent::Leave => TrialAsk::Leave,
            TrialIntent::Close(id, Open::Input(opened)) => {
                self.trial.closed = Some(id);
                TrialAsk::Close(opened)
            }
            TrialIntent::Again(way) => {
                self.trial.way = Some(way);
                self.trial.seen.clone_from(&self.trial.view);
                self.trial.failed = None;
                return;
            }
            // Those of earbuds are `crate::buds_trials`.
            TrialIntent::Start(_, Which::Buds | Which::Headset, _)
            | TrialIntent::Close(_, Open::Buds(_) | Open::Headset(_))
            | TrialIntent::Device(_)
            | TrialIntent::Copy
            | TrialIntent::Save => return,
        };
        self.ask_trial(asked);
    }

    /// The page of a trial was left: nobody says yes any more.
    pub(crate) fn leave_trial_page(&mut self) {
        let desk = &mut self.trial;
        desk.way = None;
        desk.failed = None;
        desk.left = true;
        if desk.view.as_ref().is_some_and(is_over) {
            desk.seen.clone_from(&desk.view);
        }
    }

    /// Takes in what the service says. Whether there is anything new to draw.
    pub(super) fn poll_trial(&mut self) -> bool {
        let mut changed = false;
        if let Some((asked, answer)) = self.trial.asked.as_ref().map(|(a, f)| (a, f()))
            && let Some(answer) = answer
        {
            // One that sent something says how that went in its view.
            let start = matches!(asked, TrialAsk::Start(..));
            let failed = answer.err().filter(|_| start).map(|e| e.to_string());
            self.trial.failed = failed.filter(|_| !self.trial.left);
            self.trial.asked = None;
            changed = true;
        }
        let Some(service) = &self.service else {
            return changed;
        };
        let view = service.trial();
        let trials: BTreeMap<_, _> = self
            .list
            .iter()
            .map(|s| (s.peripheral.id, service.trials(s.peripheral.id)))
            .collect();
        if view != self.trial.view || trials != self.trial.trials {
            self.trial.view = view;
            self.trial.trials = trials;
            changed = true;
        }
        let asks = |v: &TrialView| matches!(v.stage, TrialStage::Asking { .. });
        if self.trial.left
            && self.trial.asked.is_none()
            && self.trial.view.as_ref().is_some_and(asks)
        {
            self.ask_trial(TrialAsk::Answer(false));
        }
        changed
    }
}
