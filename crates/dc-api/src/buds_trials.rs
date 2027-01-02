//! "Try it" on earbuds and headphones: a change that one ordinary source shows, tried by a person on their own device (rule H2).
//!
//! The order is that of the trials of mice and keyboards (`crate::input_devices`): the old value is read and on the disk before
//! anything is sent, one value is sent and read back, the person has [`ANSWER_WITHIN`] to say that it worked, and without a yes the
//! old value goes back and counts as back only when the device was asked again. What is different: the device's own session sends and
//! confirms, with a second row of the model that only a trial, or a yes, switches on ([`dc_protocol::buds_trial`]).
//!
//! While a trial runs, every other change of the device is answered with [`ApiError::WritePending`].

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_core::DeviceId;
pub use dc_protocol::buds_trial::BudsTrial;
use dc_protocol::buds_trial::{Tried, tried};
use tokio::sync::{mpsc, oneshot};

use crate::input_devices::{ANSWER_WITHIN, TrialStage};
use crate::session::SessionCommand;
use crate::{ApiError, DeviceManager, DeviceSnapshot, Ticket, WriteOutcome};

mod report;
mod run;
mod store;
mod values;

pub use store::BudsOpened;
use store::Store;
pub use values::{BudsTrialWords, BudsValue, buds_trial_words};

const NO_PLACE: &str = "there is no place to keep the old value, so nothing was tried";
const NOT_KEPT: &str = "the old value could not be written to the disk, so nothing was tried";
const UNREADABLE: &str = "the file buds-trials.json in Device Center's data folder cannot be read, so nothing is tried. It can hold an \
                          old value, so it was left as it is";
const UNFINISHED: &str = "another trial is not finished yet: put its old value back first";
const NOT_THIS_ONE: &str = "there is nothing to try here on this device";
const OTHER: &str =
    "another Device Center, the app or dcx, has a trial running now; try again when it is over";
/// How long the end of Device Center waits for the old value.
const OVER_WITHIN: Duration = Duration::from_secs(30);
const NOT_OPEN: &str = "this is not open on this device: try it first";
const NOTHING_RUNS: &str = "no trial is running";

/// A trial on earbuds or headphones, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudsTrialView {
    /// The device.
    pub device: DeviceId,
    /// Its model.
    pub model: String,
    /// What is tried.
    pub trial: BudsTrial,
    /// The value that is sent.
    pub value: BudsValue,
    /// The old value.
    pub old: BudsValue,
    /// How far it is.
    pub stage: TrialStage,
    /// What a person can send to somebody. Once something was sent, and the trial is over.
    pub report: Option<String>,
}

/// What can be tried on a device, and what is open on it since a trial.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BudsTrials {
    /// What can be tried.
    pub can: Option<BudsTrial>,
    /// What the person opened.
    pub opened: Option<BudsOpened>,
    /// The values of what is open, and whether the device last said that it has this one.
    pub values: Vec<(BudsValue, bool)>,
    /// What it has now; `None` while it is not known.
    pub now: Option<BudsValue>,
}

/// What the manager keeps about trials.
#[derive(Default)]
pub(crate) struct Desk(Mutex<Table>);

struct Table {
    store: Option<Store>,
    opened: Vec<BudsOpened>,
    view: Option<BudsTrialView>,
    /// The device of the trial that runs here.
    busy: Option<DeviceId>,
    /// Takes the person's answer while they are asked.
    answer: Option<oneshot::Sender<bool>>,
    /// The sessions that were told to use the row of a trial.
    told: BTreeMap<DeviceId, mpsc::Sender<SessionCommand>>,
    limit: Duration,
    /// Device Center ends: a question that comes now is a no.
    leaving: bool,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            store: None,
            opened: Vec::new(),
            view: None,
            busy: None,
            answer: None,
            told: BTreeMap::new(),
            limit: ANSWER_WITHIN,
            leaving: false,
        }
    }
}

impl Desk {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a trial runs on this device: then nobody else changes it.
    pub(crate) fn holds(&self, id: &DeviceId) -> bool {
        self.table().busy.as_ref() == Some(id)
    }

    /// Nobody can say yes any more. Whether a trial runs.
    pub(crate) fn say_no(&self) -> bool {
        let mut table = self.table();
        if let Some(answer) = table.answer.take() {
            let _ = answer.send(false);
        }
        table.leaving = true;
        table.busy.is_some()
    }

    /// Waits until no trial runs, as long as it takes a device to answer at most.
    pub(crate) async fn over(&self) {
        let end = tokio::time::Instant::now().checked_add(OVER_WITHIN);
        while self.table().busy.is_some()
            && end.is_some_and(|end| tokio::time::Instant::now() < end)
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    fn store(&self) -> Result<Store, ApiError> {
        self.table().store.clone().ok_or(refused(NO_PLACE))
    }

    fn opened_on(&self, s: &DeviceSnapshot) -> Option<BudsOpened> {
        let (tried, firmware) = known(s)?;
        let table = self.table();
        let mut all = table.opened.iter();
        all.find(|o| o.is(tried.model, tried.trial, firmware))
            .cloned()
    }
}

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// What may be tried on the model of `s`, and the firmware it has. Without the firmware nobody could tell later whether a yes
/// still counts.
fn known(s: &DeviceSnapshot) -> Option<(&'static Tried, &str)> {
    // A Nothing or CMF name can stand for two product ids, so the id that the device reported decides.
    let id = s.nothing.as_ref().map(|n| n.model_id.value());
    if id.is_some_and(|id| id.is_none_or(|id| id != "B168")) {
        return None;
    }
    let firmware = s.firmware.value().filter(|f| !f.trim().is_empty())?;
    Some((tried(s.model?)?, firmware))
}

/// What the setting that can be tried or was opened on the model of `s` has now, as `s` says it; `None` while it is not known.
#[must_use]
pub fn buds_value_now(s: &DeviceSnapshot) -> Option<BudsValue> {
    let (tried, _) = known(s)?;
    values::now(tried, s).map(|(value, _)| value)
}

fn lock(store: &Store) -> Result<File, ApiError> {
    let lock = store.lock().map_err(|_| refused(NOT_KEPT))?;
    lock.ok_or(refused(OTHER))
}

impl DeviceManager {
    /// Keeps the curves of the earbuds in this folder as they were before a change. Without it none
    /// is changed. [`Self::keep_trials_in`] does this too.
    pub fn keep_curves_in(&self, dir: &Path) {
        self.shared().curves.keep_in(dir);
    }

    /// Keeps trials in this folder, reads what an earlier run left, and opens on every device that connects what a person opened
    /// there. Without it nothing can be tried. The curves kept before a change go there too.
    pub fn keep_trials_in(&self, dir: &Path) {
        let shared = self.shared();
        shared.curves.keep_in(dir);
        let store = Store::in_data_dir(dir);
        let state = store.load().unwrap_or_else(|failure| {
            tracing::warn!(?failure, "the trials were not read");
            store::State::default()
        });
        {
            let mut table = shared.buds.table();
            table.store = Some(store);
            table.opened = state.opened;
            table.view = state.running.map(|r| r.view(TrialStage::Unfinished));
        }
        shared
            .runtime()
            .spawn(run::tell_sessions(Arc::clone(shared)));
    }

    /// What can be tried on a device, and what is open on it since a trial. Known once its firmware was read.
    #[must_use]
    pub fn buds_trials(&self, id: &DeviceId) -> BudsTrials {
        let shared = self.shared();
        let Some(s) = shared.snapshot_of(*id) else {
            return BudsTrials::default();
        };
        let Some((tried, _)) = known(&s) else {
            return BudsTrials::default();
        };
        let now = values::now(tried, &s).map(|(value, _)| value);
        let Some(opened) = shared.buds.opened_on(&s) else {
            let can = shared.buds.table().store.is_some().then_some(tried.trial);
            return BudsTrials {
                can,
                now,
                ..BudsTrials::default()
            };
        };
        let every = values::every(tried).into_iter();
        BudsTrials {
            can: None,
            opened: Some(opened),
            values: every.map(|v| (v, now == Some(v))).collect(),
            now,
        }
    }

    /// The trial that runs, how the last one ended, or one that was cut off.
    #[must_use]
    pub fn buds_trial(&self) -> Option<BudsTrialView> {
        self.shared().buds.table().view.clone()
    }

    /// Starts a trial: saves the old value, sends one other and asks the device for it. Answered when [`Self::buds_trial`] says how
    /// it went: [`TrialStage::Asking`], or that the old value is back. The answer is an error when nothing was sent.
    #[must_use]
    pub fn try_on_buds(&self, id: &DeviceId) -> Ticket<()> {
        let shared = Arc::clone(self.shared());
        let (ticket, done) = Ticket::pending(Arc::clone(shared.repaint()));
        let runtime = shared.runtime().clone();
        runtime.spawn(run::start(shared, *id, done));
        ticket
    }

    /// Whether it worked. A yes keeps the value and opens the setting on this device; a no puts the old one back.
    ///
    /// # Errors
    /// [`ApiError::Refused`] when nobody is asked now.
    pub fn answer_buds_trial(&self, worked: bool) -> Result<(), ApiError> {
        let answer = self.shared().buds.table().answer.take();
        let sent = answer.map(|a| a.send(worked));
        sent.and_then(Result::ok).ok_or(refused(NOTHING_RUNS))
    }

    /// Puts the old value of a trial back that was cut off, or that did not go back.
    #[must_use]
    pub fn put_buds_trial_back(&self) -> Ticket<()> {
        let shared = Arc::clone(self.shared());
        let (ticket, done) = Ticket::pending(Arc::clone(shared.repaint()));
        let runtime = shared.runtime().clone();
        runtime.spawn(async move { done.complete(run::put_right(&shared).await) });
        ticket
    }

    /// Forgets such a trial, and leaves the device as it is.
    ///
    /// # Errors
    /// [`ApiError::WritePending`] while the trial runs, [`ApiError::Refused`] when the file cannot be changed.
    pub fn leave_buds_trial(&self) -> Result<(), ApiError> {
        let desk = &self.shared().buds;
        if desk.table().busy.is_some() {
            return Err(ApiError::WritePending);
        }
        let store = desk.store()?;
        let _lock = lock(&store)?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.running = None;
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        desk.table().view = None;
        Ok(())
    }

    /// Changes a setting that a trial opened on this device, to one of [`BudsTrials::values`]. Answered as [`Self::set`]; refused
    /// when it is not open.
    #[must_use]
    pub fn set_opened(&self, id: &DeviceId, value: BudsValue) -> Ticket<WriteOutcome> {
        if self.buds_trials(id).values.iter().all(|(v, _)| *v != value) {
            return Ticket::ready(Err(refused(NOT_OPEN)));
        }
        // On a link that has only just come up, the session is told first.
        run::tell_all(self.shared());
        self.set(id, value.setting())
    }

    /// Closes a setting again that a trial opened. The device keeps the value it has.
    ///
    /// # Errors
    /// [`ApiError::Refused`] when the file cannot be changed.
    pub fn close_on_buds(&self, opened: &BudsOpened) -> Result<(), ApiError> {
        let desk = &self.shared().buds;
        let store = desk.store()?;
        // A trial that runs here has it.
        let runs = desk.table().busy.is_some();
        let _lock = (!runs).then(|| lock(&store)).transpose()?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.opened.retain(|o| o != opened);
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        desk.table().opened = state.opened;
        run::tell_all(self.shared());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nothing::NothingNoise;
    use crate::soundcore::AmbientMode;
    use dc_core::{Freshness, Reading, Timestamp};

    #[test]
    fn a_firmware_without_a_name_is_no_firmware() {
        let mut s = DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), None, None, None);
        s.model = Some("W200BT Plus");
        for (firmware, may) in [("3.0.2", true), ("", false), (" ", false)] {
            s.firmware = Reading::Value {
                value: firmware.to_owned(),
                freshness: Freshness::Live {
                    received_at: Timestamp::from_millis(1),
                },
            };
            assert_eq!(known(&s).is_some(), may, "{firmware:?}");
        }
    }

    /// Where this app can turn noise cancelling off itself, it does not send the person to the earbuds.
    #[test]
    fn only_a_model_that_this_app_cannot_change_is_turned_off_on_the_earbuds() {
        let why = |old| values::not_from(old).unwrap_or_default();
        let cmf = why(BudsValue::Nothing(NothingNoise::NoiseCancelling));
        assert!(cmf.contains("Turn it off first,"), "{cmf}");
        let p31i = why(BudsValue::Soundcore(AmbientMode::NoiseCancelling));
        assert!(p31i.contains("Turn it off on the earbuds first"), "{p31i}");
        assert_eq!(
            values::not_from(BudsValue::Nothing(NothingNoise::Off)),
            None
        );
    }
}
