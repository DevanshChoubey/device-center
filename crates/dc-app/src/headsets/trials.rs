//! "Try it" on a gaming headset as the app holds it: the steps asked of the service, and which trial the page shows. The service keeps
//! the trial, its time limit and the old value (`dc_api::headsets`). Leaving the page of a trial is a no.

use dc_api::headsets::{HeadsetTrialView, HeadsetTry, Headsets};
use dc_api::input_devices::TrialStage;
use dc_api::{ApiError, Ticket};
use dc_core::DeviceId;

use crate::view::input::trial::{Open, TrialIntent, Which};

/// What the app holds of the trials.
#[derive(Default)]
pub struct HeadsetTrials {
    /// As the service last said.
    view: Option<HeadsetTrialView>,
    asked: Option<(HeadsetTry, Ticket<()>)>,
    /// Why the last start sent nothing.
    failed: Option<String>,
    /// One that is over and was looked at: the page starts anew.
    seen: Option<HeadsetTrialView>,
    /// The page was left before the headset had answered: the question is a no once it comes.
    left: bool,
    /// Something was closed again on this headset since its page was opened.
    closed: Option<DeviceId>,
}

fn is_over(view: &HeadsetTrialView) -> bool {
    match view.stage {
        TrialStage::Kept | TrialStage::Back(_) => true,
        TrialStage::Sending
        | TrialStage::Asking { .. }
        | TrialStage::PuttingBack
        | TrialStage::Stuck(_)
        | TrialStage::Unfinished => false,
    }
}

impl HeadsetTrials {
    /// The trial with this view, and why the last start sent nothing (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn showing(view: Option<HeadsetTrialView>, failed: Option<String>) -> Self {
        Self {
            view,
            failed,
            ..Self::default()
        }
    }

    /// The trial whose old value may not be back, for the banner.
    #[must_use]
    pub fn view(&self) -> Option<&HeadsetTrialView> {
        self.view.as_ref()
    }

    /// The trial of this headset, while it runs or when it just ended.
    #[must_use]
    pub fn view_of(&self, id: DeviceId) -> Option<&HeadsetTrialView> {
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

    /// Whether something was closed again on this headset a moment ago.
    #[must_use]
    pub fn closed_again(&self, id: DeviceId) -> bool {
        self.closed == Some(id)
    }

    fn ask(&mut self, service: Option<&Headsets>, step: HeadsetTry) {
        self.failed = None;
        match service {
            Some(service) => {
                let answer = service.try_it(step.clone());
                self.asked = Some((step, answer));
            }
            None => self.failed = Some(ApiError::NotConnected.to_string()),
        }
    }

    /// Does what the page, the row or the banner asks for. One step at a time.
    pub(super) fn apply(&mut self, service: Option<&Headsets>, intent: TrialIntent) {
        if self.asked.is_some() {
            return;
        }
        let step = match intent {
            TrialIntent::Start(id, Which::Headset, _) => {
                self.left = false;
                self.closed = None;
                HeadsetTry::Start(id)
            }
            TrialIntent::Answer(worked) => HeadsetTry::Answer(worked),
            TrialIntent::PutBack => HeadsetTry::PutBack,
            TrialIntent::Leave => HeadsetTry::Leave,
            TrialIntent::Close(id, Open::Headset(opened)) => {
                self.closed = Some(id);
                HeadsetTry::Close(opened)
            }
            TrialIntent::Again(_) => {
                self.seen.clone_from(&self.view);
                self.failed = None;
                return;
            }
            // Those of the other devices are `crate::input_devices` and `crate::buds_trials`.
            TrialIntent::Start(_, Which::Input(_) | Which::Buds, _)
            | TrialIntent::Close(_, Open::Input(_) | Open::Buds(_))
            | TrialIntent::Device(_)
            | TrialIntent::Copy
            | TrialIntent::Save => return,
        };
        self.ask(service, step);
    }

    /// The page of a trial was left: nobody says yes any more.
    pub(crate) fn leave_page(&mut self) {
        self.failed = None;
        self.left = true;
        if self.view.as_ref().is_some_and(is_over) {
            self.seen.clone_from(&self.view);
        }
    }

    /// Takes in what the service says. Whether there is anything new to draw.
    pub(super) fn poll(&mut self, service: Option<&Headsets>) -> bool {
        let mut changed = false;
        if let Some((step, answer)) = &self.asked
            && let Some(end) = answer.poll()
        {
            // One that sent something says how that went in its view.
            let start = matches!(step, HeadsetTry::Start(_));
            if matches!(step, HeadsetTry::Close(_)) && end.is_err() {
                // Not closed: then the page does not say so.
                self.closed = None;
            }
            let failed = end.err().filter(|_| start).map(|e| e.to_string());
            self.failed = failed.filter(|_| !self.left);
            self.asked = None;
            changed = true;
        }
        let Some(service) = service else {
            return changed;
        };
        let view = service.trial();
        if view != self.view {
            self.view = view;
            changed = true;
        }
        let asks = |v: &HeadsetTrialView| matches!(v.stage, TrialStage::Asking { .. });
        if self.left && self.asked.is_none() && self.view.as_ref().is_some_and(asks) {
            self.ask(Some(service), HeadsetTry::Answer(false));
        }
        changed
    }
}
