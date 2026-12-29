//! "Try it": one change that the sources leave open, tried by a person on their own device (rule H2).
//!
//! The order never differs. The old value is read and is on the disk before anything is sent. One value is sent and read back.
//! The person then has [`ANSWER_WITHIN`] to say that it worked; without a yes the old value goes back, and it counts as back only
//! when the device says so. Until then the file keeps it, also when the program ends in the middle: the next one offers to
//! put it back. Nothing is put back a second time by itself.
//!
//! While a trial runs, every other change of the device is answered with [`ApiError::WritePending`].

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use dc_protocol::input::trial::{self, Heard, NotSent, Send};
pub use dc_protocol::input::trial::{
    Opened, Trial, Value as TrialValue, always_goes_back as trial_goes_back,
    version as trial_version,
};
use dc_transport::input::Interface;

use super::keys::refused;
use super::settings::Desk;
use super::{InputDevices, Known, Order, Shared, Worker, exchange, hear};
use crate::{ApiError, Ticket};

mod report;
mod store;
mod words;

use store::{Running, State, Store};
pub use words::{TrialWords, trial_old_value, trial_words};

/// How long the person has to say whether it worked.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(30);

const NO_PLACE: &str = "there is no place to keep the old value, so nothing was tried";
const NOT_KEPT: &str = "the old value could not be written to the disk, so nothing was tried";
const UNREADABLE: &str = "the file trials.json in Device Center's data folder cannot be read, so nothing is tried. It can hold an old \
                          value, so it was left as it is";
const UNFINISHED: &str = "another trial is not finished yet: put its old value back first";
const NO_OLD_VALUE: &str = "the device did not say what it has now, so there would be nothing to put back. Nothing was sent";
const NOT_THIS_ONE: &str = "there is nothing to try here on this device";
const CHANGED: &str = "the setting changed just before the trial, so nothing was sent. Try again";
const OTHER: &str =
    "another Device Center, the app or dcx, has a trial running now; try again when it is over";
const UNSEEN: &str = "the light is dark or switched off now, so nobody could see the result, and nothing was sent. Make it shine first";
const ONLY_ONE: &str =
    "it has only one stored profile, so there is no other one to change to. Nothing was sent";
const NOT_IN_THIS_PROFILE: &str = "it uses another stored profile than the first one, and only the settings of the first are changed on this \
                                   model. Choose the first profile on the device, then try again";
const ANOTHER_FORM: &str =
    "the keyboard did not answer in the known form about what is tried, so nothing was sent";
const KEY_IN_USE: &str = "one of the keys for this trial does something else than what is printed on it, or has a second job already. Put it back first. \
                          Nothing was sent";
const NOTHING_TO_NOTICE: &str = "nobody could notice a difference with the numbers that F has now, so nothing was sent. Let F count as pressed at 1.5 mm or \
                                 deeper, then try again";
const NOTHING_RUNS: &str = "no trial is running";

/// Why the old value is back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Because {
    /// The person said no, or left.
    No,
    /// Nobody answered in time.
    Late,
    /// The device did not have the new value when it was asked again.
    NotTaken,
    /// A trial that was cut off was put right.
    CutOff,
}

/// Why the old value is not back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckBy {
    /// The device is not here, or did not answer.
    Away,
    /// It uses another stored profile than this one, counted from 0.
    OtherProfile(u8),
    /// It is another device, or got another firmware.
    OtherDevice,
    /// It answered, and still has something else.
    NotTaken,
}

/// How far a trial is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialStage {
    /// The old value is saved, the new one sent and asked for.
    Sending,
    /// The device has the new value, and the person is asked until this moment.
    Asking {
        /// When the old value goes back.
        until: Instant,
    },
    /// The old value goes back.
    PuttingBack,
    /// The person said yes: the setting is open on this device.
    Kept,
    /// The device says that it has the old value again.
    Back(Because),
    /// It may still have the value that was tried.
    Stuck(StuckBy),
    /// The program ended in the middle. The device may still have the value that was tried.
    Unfinished,
}

/// A trial, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialView {
    /// The device, as it was plugged in when the trial began.
    pub device: DeviceId,
    /// What it calls itself.
    pub name: String,
    /// What is tried.
    pub trial: Trial,
    /// Which of the possible values, as in [`trial_ways`].
    pub way: u8,
    /// The old value, in words.
    pub old: String,
    /// How far it is.
    pub stage: TrialStage,
    /// What a person can send to somebody. Once something was sent, and the trial is over.
    pub report: Option<String>,
}

/// What can be tried on a device, and what is open on it since a trial.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trials {
    /// What can be tried.
    pub can: Vec<Trial>,
    /// What the person opened.
    pub opened: Vec<Opened>,
}

/// The values that `trial` can try, the likelier one first.
#[must_use]
pub fn trial_ways(trial: Trial) -> &'static [u8] {
    trial::ways(trial)
}

/// The name of the file a report is saved in. `day` is the date, written `2026-12-26`.
#[must_use]
pub fn trial_file_name(day: &str) -> String {
    format!("device-center-try-{day}.txt")
}

pub(super) enum Asked {
    Start { trial: Trial, way: u8 },
    Answer(bool),
    PutBack,
    Leave,
    Close(Opened),
}

/// What the service keeps about trials.
pub(super) struct Table {
    store: Option<Store>,
    can: BTreeMap<DeviceId, Trials>,
    opened: Vec<Opened>,
    view: Option<TrialView>,
    pub(super) limit: Duration,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            store: None,
            can: BTreeMap::new(),
            opened: Vec::new(),
            view: None,
            limit: ANSWER_WITHIN,
        }
    }
}

/// The trial that runs, on the service's thread.
pub(super) struct Going {
    running: Running,
    began: Instant,
    until: Option<Instant>,
    /// What was sent and answered, for the report.
    tried: Heard,
    /// No other Device Center touches a trial that runs here.
    _lock: File,
}

impl Shared {
    pub(super) fn trials(&self) -> MutexGuard<'_, Table> {
        self.trials.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads what an earlier run left.
    pub(super) fn keep_trials_in(&self, dir: &Path) {
        let store = Store::in_data_dir(dir);
        let state = store.load().unwrap_or_else(|failure| {
            tracing::warn!(?failure, "the trials were not read");
            State::default()
        });
        let mut table = self.trials();
        table.store = Some(store);
        table.opened = state.opened;
        table.view = state.running.map(|r| r.view(TrialStage::Unfinished));
    }

    fn show_trial(&self, view: Option<TrialView>) {
        self.trials().view = view;
        (self.repaint)();
    }

    /// The device said what can be tried on it.
    pub(super) fn can_try(&self, id: DeviceId, can: Vec<Trial>, opened: Vec<Opened>) {
        self.trials().can.insert(id, Trials { can, opened });
    }

    /// Where the files of what is not over are.
    pub(super) fn trials_dir(&self) -> Option<PathBuf> {
        self.trials()
            .store
            .as_ref()
            .map(|store| store.dir().to_owned())
    }

    pub(super) fn opened(&self) -> Vec<Opened> {
        self.trials().opened.clone()
    }

    /// Whether another Device Center tries something on this device now: then nothing else is written to it. In this one
    /// [`Shared::changing`] sees to that.
    pub(super) fn no_other_trial_on(&self, id: DeviceId) -> Result<(), ApiError> {
        let Ok(store) = self.store() else {
            return Ok(());
        };
        if !matches!(store.lock(), Ok(None)) {
            return Ok(());
        }
        let running = store.load().ok().and_then(|s| s.running);
        match running {
            Some(running) if running.device == id => Err(refused(OTHER)),
            Some(_) | None => Ok(()),
        }
    }

    fn store(&self) -> Result<Store, ApiError> {
        self.trials().store.clone().ok_or(refused(NO_PLACE))
    }
}

impl InputDevices {
    /// What can be tried on a device, and what is open on it since a trial. Known once its settings were read.
    #[must_use]
    pub fn trials(&self, id: DeviceId) -> Trials {
        self.shared
            .trials()
            .can
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    /// The trial that runs, how the last one ended, or one that was cut off.
    #[must_use]
    pub fn trial(&self) -> Option<TrialView> {
        self.shared.trials().view.clone()
    }

    /// Starts a trial: saves the old value, sends one of [`trial_ways`] and asks the device for it. Answered when
    /// [`Self::trial`] says how it went: [`TrialStage::Asking`], or that the old value is back.
    ///
    /// The answer is an error when nothing was sent.
    #[must_use]
    pub fn try_it(&self, id: DeviceId, trial: Trial, way: u8) -> Ticket<()> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        self.ask_trial(Some(id), Asked::Start { trial, way })
    }

    /// Whether it worked. A yes keeps the value and opens the setting on this device; a no puts the old one back.
    #[must_use]
    pub fn answer_trial(&self, worked: bool) -> Ticket<()> {
        self.ask_trial(None, Asked::Answer(worked))
    }

    /// Puts the old value of a trial back that was cut off, or that did not go back.
    #[must_use]
    pub fn put_trial_back(&self) -> Ticket<()> {
        self.ask_trial(None, Asked::PutBack)
    }

    /// Forgets such a trial, and leaves the device as it is.
    #[must_use]
    pub fn leave_trial(&self) -> Ticket<()> {
        self.ask_trial(None, Asked::Leave)
    }

    /// Closes a setting again that a trial opened. The device keeps the value it has.
    #[must_use]
    pub fn close_opened(&self, opened: Opened) -> Ticket<()> {
        self.ask_trial(None, Asked::Close(opened))
    }

    fn ask_trial(&self, id: Option<DeviceId>, asked: Asked) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Trial { id, asked, done });
        ticket
    }
}

/// What is said to a trial cannot be cut short: a value that was sent has to be put back also while the service stops. Every
/// conversation ends by itself.
pub(super) static GOES_ON: AtomicBool = AtomicBool::new(false);

impl Desk<'_> {
    fn try_talk(&self, interface: &Interface, mut talk: Box<dyn trial::Talk>) -> Heard {
        match self.bus.open(interface) {
            Err(error) => tracing::warn!(%error, "the device of a trial could not be opened"),
            Ok(mut link) => {
                while let Some(next) = talk.next() {
                    match exchange(&mut *link, &next, &GOES_ON) {
                        Ok(Some(report)) => hear(report, |r| talk.answer(r)),
                        Ok(None) => {}
                        Err(error) => {
                            tracing::warn!(%error, "a trial was cut off");
                            break;
                        }
                    }
                }
            }
        }
        talk.heard()
    }
}

impl Worker {
    pub(super) fn serve_trial(
        &mut self,
        id: Option<DeviceId>,
        asked: Asked,
    ) -> Result<(), ApiError> {
        let done = match asked {
            Asked::Start { trial, way } => id.map_or(Err(ApiError::DeviceUnknown), |id| {
                self.start_trial(id, trial, way)
            }),
            Asked::Answer(true) => self.keep_trial(),
            Asked::Answer(false) => match self.trial.as_ref() {
                Some(going) if going.until.is_some() => {
                    self.trial_goes_back(Because::No);
                    Ok(())
                }
                Some(_) | None => Err(refused(NOTHING_RUNS)),
            },
            Asked::PutBack => self.put_right(),
            Asked::Leave => self.leave_trial(),
            Asked::Close(opened) => self.close_opened(&opened),
        };
        // Other changes wait only as long as the person is asked.
        if self.trial.as_ref().is_none_or(|t| t.until.is_none())
            && let Some(id) = id
        {
            self.shared.changing().remove(&id);
        }
        done
    }

    /// How long until the person's time is over.
    pub(super) fn trial_left(&self) -> Option<Duration> {
        let until = self.trial.as_ref()?.until?;
        Some(until.saturating_duration_since(Instant::now()))
    }

    /// Puts the old value back when the person's time is over.
    pub(super) fn end_late_trial(&mut self) {
        if self.trial_left().is_some_and(|left| left.is_zero()) {
            self.trial_goes_back(Because::Late);
        }
    }

    /// The program ends: nobody can say yes any more.
    pub(super) fn end_trial(&mut self) {
        if self.trial_left().is_some() {
            self.trial_goes_back(Because::No);
        }
    }

    fn start_trial(&mut self, id: DeviceId, trial: Trial, way: u8) -> Result<(), ApiError> {
        let shared = Arc::clone(&self.shared);
        let store = shared.store()?;
        if self.trial.is_some() {
            return Err(refused(UNFINISHED));
        }
        let lock = lock(&store)?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        if state.running.is_some() {
            return Err(refused(UNFINISHED));
        }
        let _turn = shared.turn_if_there_is_one()?;
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        // Reading also tells whether it is open here at all.
        desk.read(known, slot)?;
        if !shared
            .trials()
            .can
            .get(&id)
            .is_some_and(|t| t.can.contains(&trial))
        {
            return Err(refused(NOT_THIS_ONE));
        }
        let (model, now) = (known.interface.model, desk.clock.now());
        let question = trial::look(model, slot, trial).ok_or(refused(NOT_THIS_ONE))?;
        let seen = desk.try_talk(&known.interface, question);
        if let Some(why) = seen.refused {
            return Err(refused(why_not(why)));
        }
        let before = seen.before.ok_or(refused(NO_OLD_VALUE))?;
        let snapshot = known.snapshots.get(&slot).ok_or(ApiError::DeviceUnknown)?;
        let running = Running {
            device: id,
            ids: known.interface.ids,
            name: (snapshot.peripheral.name.clone()).unwrap_or_else(|| model.name.to_owned()),
            way,
            old: trial_old_value(trial, snapshot)
                .or_else(|| words::old_value(&before))
                .unwrap_or_else(|| "as it was read".to_owned()),
            made: now,
            before,
        };
        let change = trial::send(model, slot, &running.before, Send::Try(way));
        let change = change.ok_or(refused(NOT_THIS_ONE))?;
        state.running = Some(running.clone());
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        shared.show_trial(Some(running.view(TrialStage::Sending)));
        let tried = desk.try_talk(&known.interface, change);
        if tried.sent.is_none() && !tried.has_it {
            // Nothing reached the device.
            forget_running(&store);
            shared.show_trial(None);
            return Err(refused(
                tried.refused.map_or(super::settings::NOT_SENT, why_not),
            ));
        }
        let taken = tried.has_it;
        let began = Instant::now();
        let until = taken
            .then(|| began.checked_add(shared.trials().limit))
            .flatten();
        self.trial = Some(Going {
            running,
            began,
            until,
            tried,
            _lock: lock,
        });
        match until {
            Some(until) => self.show_going(TrialStage::Asking { until }),
            None => self.trial_goes_back(Because::NotTaken),
        }
        Ok(())
    }

    fn show_going(&self, stage: TrialStage) {
        let view = self.trial.as_ref().map(|t| t.running.view(stage));
        self.shared.show_trial(view);
    }

    fn trial_goes_back(&mut self, because: Because) {
        self.show_going(TrialStage::PuttingBack);
        let Some(going) = self.trial.take() else {
            return;
        };
        let after = going.began.elapsed();
        let (stage, back) = self.send_back(&going.running, because);
        self.shared.changing().remove(&going.running.device);
        let mut view = going.running.view(stage);
        let said = (because == Because::No).then_some((false, after));
        view.report = Some(report::text(
            &going.running,
            &going.tried,
            said,
            Some((stage, &back)),
        ));
        self.shared.show_trial(Some(view));
        self.read_again(going.running.device);
    }

    /// Sends the old value once. It is forgotten only when the device says that it has it.
    fn send_back(&mut self, running: &Running, because: Because) -> (TrialStage, Heard) {
        let shared = Arc::clone(&self.shared);
        let away = (TrialStage::Stuck(StuckBy::Away), Heard::default());
        let Some(id) = self.device_of(running) else {
            return away;
        };
        let Ok((desk, known)) = self.at(id) else {
            return away;
        };
        let slot = known.find(id).map(|(slot, _)| slot);
        let talk =
            slot.and_then(|s| trial::send(known.interface.model, s, &running.before, Send::Back));
        let Some(talk) = talk else { return away };
        let heard = desk.try_talk(&known.interface, talk);
        let stage = match heard.refused {
            _ if heard.has_it => TrialStage::Back(because),
            Some(NotSent::AnotherProfile | NotSent::NotInThisProfile) => {
                TrialStage::Stuck(StuckBy::OtherProfile(running.before.profile))
            }
            Some(NotSent::AnotherDevice) => TrialStage::Stuck(StuckBy::OtherDevice),
            Some(
                NotSent::Changed
                | NotSent::Unseen
                | NotSent::OnlyOne
                | NotSent::AnotherForm
                | NotSent::KeyInUse
                | NotSent::NothingToNotice,
            )
            | None
                if heard.after.is_some() =>
            {
                TrialStage::Stuck(StuckBy::NotTaken)
            }
            Some(
                NotSent::Changed
                | NotSent::Unseen
                | NotSent::OnlyOne
                | NotSent::AnotherForm
                | NotSent::KeyInUse
                | NotSent::NothingToNotice,
            )
            | None => TrialStage::Stuck(StuckBy::Away),
        };
        if heard.has_it
            && let Ok(store) = shared.store()
        {
            forget_running(&store);
        }
        (stage, heard)
    }

    /// The device of a trial: the one it was begun on, or, at another port, the only one with its USB ids.
    fn device_of(&self, running: &Running) -> Option<DeviceId> {
        let here = |k: &&Known| k.plugged;
        let same = self
            .known
            .iter()
            .filter(here)
            .any(|k| k.find(running.device).is_some());
        if same {
            return Some(running.device);
        }
        let mut like = self.known.iter().filter(here);
        let mut like = like.by_ref().filter(|k| k.interface.ids == running.ids);
        let only = like.next().filter(|_| like.next().is_none())?;
        only.snapshots.values().next().map(|s| s.peripheral.id)
    }

    /// Puts right what was cut off or did not go back.
    fn put_right(&mut self) -> Result<(), ApiError> {
        if self.trial.is_some() {
            return Err(ApiError::WritePending);
        }
        let store = self.shared.store()?;
        let _lock = lock(&store)?;
        let state = store.load().map_err(|_| refused(UNREADABLE))?;
        let running = state.running.ok_or(refused(NOTHING_RUNS))?;
        self.shared
            .show_trial(Some(running.view(TrialStage::PuttingBack)));
        let (end, _) = self.send_back(&running, Because::CutOff);
        self.shared.show_trial(Some(running.view(end)));
        if let Some(id) = self.device_of(&running) {
            self.read_again(id);
        }
        Ok(())
    }

    fn leave_trial(&mut self) -> Result<(), ApiError> {
        if self.trial.is_some() {
            return Err(ApiError::WritePending);
        }
        let store = self.shared.store()?;
        let _lock = lock(&store)?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.running = None;
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        self.shared.show_trial(None);
        Ok(())
    }

    /// The person said yes.
    fn keep_trial(&mut self) -> Result<(), ApiError> {
        self.end_late_trial();
        let store = self.shared.store()?;
        let Some(going) = self.trial.take_if(|t| t.until.is_some()) else {
            return Err(refused(NOTHING_RUNS));
        };
        let after = going.began.elapsed();
        let goes_back = trial::always_goes_back(going.running.before.trial);
        let opened = going.running.before.opened(going.running.way);
        let saved = store.load().and_then(|mut state| {
            // The old value stays in the file until it is back.
            if !goes_back {
                state.running = None;
            }
            state.opened.retain(|o| !same_place(o, &opened));
            state.opened.push(opened);
            store.save(&state).map(|()| state.opened)
        });
        let Ok(all) = saved else {
            // Without the file nobody would know later that it is open, or what the old value was.
            self.trial = Some(going);
            self.trial_goes_back(Because::No);
            return Err(refused(NOT_KEPT));
        };
        self.shared.trials().opened = all;
        let back = goes_back.then(|| {
            let view = going.running.view(TrialStage::PuttingBack);
            self.shared.show_trial(Some(view));
            self.send_back(&going.running, Because::No)
        });
        self.shared.changing().remove(&going.running.device);
        let stage = match &back {
            Some((stage @ TrialStage::Stuck(_), _)) => *stage,
            Some(_) | None => TrialStage::Kept,
        };
        let mut view = going.running.view(stage);
        view.report = Some(report::text(
            &going.running,
            &going.tried,
            Some((true, after)),
            back.as_ref().map(|(stage, heard)| (*stage, heard)),
        ));
        self.shared.show_trial(Some(view));
        self.read_again(going.running.device);
        Ok(())
    }

    fn close_opened(&mut self, opened: &Opened) -> Result<(), ApiError> {
        let store = self.shared.store()?;
        // A trial that runs here has it.
        let _lock = self.trial.is_none().then(|| lock(&store)).transpose()?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.opened.retain(|o| !same_place(o, opened));
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        self.shared.trials().opened = state.opened;
        let open: Vec<DeviceId> = {
            let table = self.shared.trials();
            let has = table.can.iter().filter(|(_, t)| t.opened.contains(opened));
            has.map(|(id, _)| *id).collect()
        };
        for id in open {
            self.read_again(id);
        }
        Ok(())
    }

    /// What the page shows is of before.
    fn read_again(&mut self, id: DeviceId) {
        if let Err(error) = self.read_settings(id) {
            tracing::warn!(%error, "the settings were not read after a trial");
        }
        // A yes can open something on the page of the keys.
        let keys = |k: &Known| k.find(id).is_some_and(|(_, s)| s.keys.is_some());
        if self.known.iter().any(keys)
            && let Err(error) = self.read_keys(id)
        {
            tracing::warn!(%error, "the keys were not read after a trial");
        }
    }
}

/// Why nothing was sent, for the person who wanted to try it.
fn why_not(why: NotSent) -> &'static str {
    match why {
        NotSent::Changed | NotSent::AnotherProfile | NotSent::AnotherDevice => CHANGED,
        NotSent::Unseen => UNSEEN,
        NotSent::OnlyOne => ONLY_ONE,
        NotSent::NotInThisProfile => NOT_IN_THIS_PROFILE,
        NotSent::AnotherForm => ANOTHER_FORM,
        NotSent::KeyInUse => KEY_IN_USE,
        NotSent::NothingToNotice => NOTHING_TO_NOTICE,
    }
}

fn lock(store: &Store) -> Result<File, ApiError> {
    let lock = store.lock().map_err(|_| refused(NOT_KEPT))?;
    lock.ok_or(refused(OTHER))
}

/// Whether both are of the same setting, model and firmware.
fn same_place(one: &Opened, other: &Opened) -> bool {
    let of = |o: &Opened| (o.trial, o.model, o.firmware);
    of(one) == of(other)
}

fn forget_running(store: &Store) {
    let forgotten = store.load().and_then(|mut state| {
        state.running = None;
        store.save(&state)
    });
    if let Err(failure) = forgotten {
        tracing::warn!(?failure, "a trial that is over is still in its file");
    }
}
