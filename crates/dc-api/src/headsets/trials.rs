//! "Try it" on a gaming headset (rule H2): the equalizer that an Arctis Nova 5 uses over Bluetooth. What it has can be read, but how it
//! is changed is not certain ([`dc_protocol::headsets::guard::nova::TRIED`]).
//!
//! The order is that of every trial: the old value is read and on the disk before anything is sent, one change is sent and read back, the
//! person has [`ANSWER_WITHIN`] to say that it worked, and without a yes the old value goes back and counts as back only when the headset
//! was asked again. A trial never makes anything louder. A yes opens it for this model with this firmware.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId};
use dc_protocol::headsets::guard::nova::{Bands, Versions, gains, is_five, lower};
use dc_protocol::headsets::models::Model;
use dc_transport::hid::HidBus;
use serde::{Deserialize, Serialize};

use super::service::{Known, Shared, Worker};
use super::session::Session;
use super::{Extra, HeadsetState};
use crate::ApiError;
use crate::input_devices::{ANSWER_WITHIN, Because, Failure, StuckBy, TrialStage, whole};
use crate::ticket::Completer;

mod report;

const FILE: &str = "headset-trials.json";
const LOCK: &str = "headset-trials.lock";

/// What it is called.
pub const HEADSET_TRIAL: &str = "Equalizer for Bluetooth";
/// What the sources leave open.
pub const HEADSET_TRIAL_UNSURE: &str = "What this equalizer has can be read. How to change it is not confirmed by a second source, and nobody is \
                                        known to have seen it work.";
/// What is sent.
pub const HEADSET_TRIAL_CHANGE: &str = "The lowest three bands go down by 6 dB, so there is less bass. Nothing gets louder. Play music from your \
                                        phone over Bluetooth first: this equalizer is not used for the sound of the computer.";
/// What the person is asked.
pub const HEADSET_TRIAL_QUESTION: &str = "Does the music from your phone have less bass now?";
/// What a yes opens.
pub const HEADSET_TRIAL_THEN: &str = "You can now set each band on the page of this headset.";

const NO_PLACE: &str = "there is no place to keep the old value, so nothing was tried";
const NOT_KEPT: &str = "the old value could not be written to the disk, so nothing was tried";
const UNREADABLE: &str = "the file headset-trials.json in Device Center's data folder cannot be read, so nothing is tried. It can hold an \
                          old value, so it was left as it is";
const UNFINISHED: &str = "another trial is not finished yet: put its old value back first";
const NOT_THIS_ONE: &str = "there is nothing to try here on this device";
const OTHER: &str =
    "another Device Center, the app or dcx, has a trial running now; try again when it is over";
const NOTHING_RUNS: &str = "no trial is running";
const NO_OLD_VALUE: &str =
    "the headset did not say what it has now, or which firmware. Nothing was sent";
const TOO_LOW: &str = "the lowest three bands are at -10 dB already, and a trial never makes anything louder. Nothing was sent";

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// What a person opened with a yes: for this model with this firmware.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadsetOpened {
    product: u16,
    /// The firmware of the headset, "1.7".
    pub headset: String,
    /// That of its dongle, "0.1.22.0".
    pub dongle: String,
}

impl HeadsetOpened {
    /// One of a Nova 5 (tests of the front ends).
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn made_up() -> Self {
        Self {
            product: 0x2232,
            headset: "1.7".to_owned(),
            dongle: "0.1.22.0".to_owned(),
        }
    }

    fn of(product: u16, versions: Versions) -> Self {
        Self {
            product,
            headset: versions.headset,
            dongle: versions.dongle,
        }
    }
}

/// Whether the equalizer of a headset can be tried, or was opened.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum HeadsetTrial {
    /// There is nothing to try, or no place to keep the old value.
    #[default]
    No,
    /// It can be tried.
    Can,
    /// The person said that it works.
    Opened(HeadsetOpened),
}

/// A trial, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadsetTrialView {
    /// The headset.
    pub device: DeviceId,
    /// Its model.
    pub model: String,
    /// What it had, in words.
    pub old: String,
    /// What is sent, in words.
    pub value: String,
    /// How far it is.
    pub stage: TrialStage,
    /// What a person can send to somebody. Once something was sent, and the trial is over.
    pub report: Option<String>,
}

/// A step of a trial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadsetTry {
    /// Save the old value, send the change and ask the headset for it. Answered once the person is asked, or it is over before that; an
    /// error when nothing was sent.
    Start(DeviceId),
    /// Whether it worked.
    Answer(bool),
    /// Put an old value back that is not back yet.
    PutBack,
    /// Forget such a trial, and leave the headset as it is.
    Leave,
    /// Close again what a trial opened. The headset keeps what it has.
    Close(HeadsetOpened),
}

/// A trial that is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Running {
    device: DeviceId,
    model: String,
    is: HeadsetOpened,
    /// The whole equalizer, as the headset said it: it goes back byte for byte.
    old: Vec<u8>,
    new: Vec<u8>,
}

/// The ten gains in words.
fn words(bands: &[u8]) -> String {
    let Some(gains) = Bands::try_from(bands).ok().map(|b| gains(&b)) else {
        return "not known".to_owned();
    };
    let halves = gains.map(|g| i16::from(g).saturating_sub(20));
    let one = |half: &i16| {
        let sign = match half.signum() {
            1 => "+",
            -1 => "-",
            _ => "",
        };
        let size = half.unsigned_abs();
        let rest = if size & 1 == 1 { ".5" } else { "" };
        format!("{sign}{}{rest}", size >> 1)
    };
    match halves {
        [first, rest @ ..] if rest.iter().all(|g| *g == first) => {
            format!("all ten bands at {} dB", one(&first))
        }
        _ => format!(
            "{} dB",
            halves.iter().map(one).collect::<Vec<_>>().join(", ")
        ),
    }
}

impl Running {
    fn view(&self, stage: TrialStage) -> HeadsetTrialView {
        HeadsetTrialView {
            device: self.device,
            model: self.model.clone(),
            old: words(&self.old),
            value: words(&self.new),
            stage,
            report: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    running: Option<Running>,
    #[serde(default)]
    opened: Vec<HeadsetOpened>,
}

/// The file.
#[derive(Debug, Clone)]
struct Store(PathBuf);

impl Store {
    fn lock(&self) -> Result<File, ApiError> {
        let lock = whole::lock(&self.0, LOCK).map_err(|_| refused(NOT_KEPT))?;
        lock.ok_or(refused(OTHER))
    }

    fn load(&self) -> Result<State, Failure> {
        let bytes = whole::read(&self.0, FILE)?;
        bytes.map_or_else(
            || Ok(State::default()),
            |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable),
        )
    }

    /// Writes it, and returns only when it is on the disk.
    fn save(&self, state: &State) -> Result<(), Failure> {
        let failed = |_| Failure::Io(ErrorKind::InvalidData);
        let bytes = serde_json::to_vec(state).map_err(failed)?;
        whole::write(&self.0, FILE, &bytes)
    }
}

/// The person is being asked.
struct Asking {
    running: Running,
    began: Instant,
    until: Instant,
    /// No other Device Center touches a trial that runs here.
    _lock: File,
}

/// What the worker keeps about trials.
#[derive(Default)]
pub(super) struct Desk {
    store: Option<Store>,
    opened: Vec<HeadsetOpened>,
    asking: Option<Asking>,
}

/// What was seen of a trial, for its report.
#[derive(Debug, Clone, Default)]
struct Seen {
    /// What the headset said after the change.
    after: Option<Vec<u8>>,
    /// What the person said, and after how long.
    said: Option<(bool, Duration)>,
}

impl Shared {
    fn show_trial(&self, view: Option<HeadsetTrialView>) {
        *self.trial.lock().unwrap_or_else(PoisonError::into_inner) = view;
        (self.repaint)();
    }
}

impl Desk {
    /// Whether a trial has this headset: then nobody else changes it.
    pub(super) fn holds(&self, id: DeviceId) -> bool {
        self.asking.as_ref().is_some_and(|a| a.running.device == id)
    }

    /// Until when the person can answer.
    pub(super) fn until(&self) -> Option<Instant> {
        self.asking.as_ref().map(|a| a.until)
    }

    fn can(&self, model: &Model) -> bool {
        self.store.is_some() && is_five(model)
    }

    /// Whether something is open on a model like this, so that its firmware has to be known.
    fn may_be_open(&self, product: u16) -> bool {
        self.opened.iter().any(|o| o.product == product)
    }

    /// After a headset was read: asks for its firmware, once while it is on, where something may be open on it.
    pub(super) fn look(&self, shared: &Shared, bus: &dyn HidBus, clock: &Clock, known: &mut Known) {
        let on = known.snapshot.state == HeadsetState::On;
        if on && known.features.five.versions.is_none() && self.may_be_open(known.dongle.product) {
            Session {
                bus,
                dongle: &known.dongle,
                clock,
                stop: &shared.stop,
            }
            .versions(&mut known.features);
        }
        self.note(known);
    }

    /// Notes on the headset whether its equalizer is open or can be tried.
    pub(super) fn note(&self, known: &mut Known) {
        let model = known.dongle.model;
        if !is_five(model) {
            return;
        }
        let on = known.snapshot.state == HeadsetState::On;
        if !on {
            // It can come back with another firmware.
            known.features.five.versions = None;
        }
        let versions = known.features.five.versions.clone();
        let is = versions.map(|v| HeadsetOpened::of(known.dongle.product, v));
        let opened = is.filter(|is| self.opened.contains(is));
        known.features.five.opened = opened.is_some();
        known.snapshot.is_opened(model, opened.is_some());
        known.snapshot.trial = match opened {
            Some(opened) => HeadsetTrial::Opened(opened),
            None if self.can(model) => HeadsetTrial::Can,
            None => HeadsetTrial::No,
        };
    }
}

impl Worker {
    /// Keeps trials in this folder, and reads what an earlier run left.
    pub(super) fn keep_trials_in(&mut self, dir: &Path) {
        let store = Store(dir.to_owned());
        let state = store.load().unwrap_or_else(|failure| {
            tracing::warn!(?failure, "the trials of headsets were not read");
            State::default()
        });
        self.trials.store = Some(store);
        self.trials.opened = state.opened;
        let view = state.running.map(|r| r.view(TrialStage::Unfinished));
        self.shared.show_trial(view);
        self.note_trials();
    }

    /// Has every headset looked at again for what is open.
    fn note_trials(&mut self) {
        for known in self.known.values_mut() {
            if self.trials.may_be_open(known.dongle.product)
                && known.features.five.versions.is_none()
            {
                known.next = None;
            }
            self.trials.note(known);
            self.shared.publish(&known.snapshot);
        }
    }

    pub(super) fn try_it(&mut self, step: HeadsetTry, done: Completer<()>) {
        done.complete(match step {
            HeadsetTry::Start(id) => self.start_trial(id),
            HeadsetTry::Answer(worked) => self.answer_trial(worked),
            HeadsetTry::PutBack => self.put_right(),
            HeadsetTry::Leave => self.leave_trial(),
            HeadsetTry::Close(opened) => self.close_opened(&opened),
        });
    }

    fn store(&self) -> Result<Store, ApiError> {
        self.trials.store.clone().ok_or(refused(NO_PLACE))
    }

    fn start_trial(&mut self, id: DeviceId) -> Result<(), ApiError> {
        if self.trials.asking.is_some() {
            return Err(refused(UNFINISHED));
        }
        let store = self.store()?;
        let known = self.known.get(&id).ok_or(ApiError::DeviceUnknown)?;
        if known.snapshot.trial != HeadsetTrial::Can {
            return Err(refused(NOT_THIS_ONE));
        }
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        let product = known.dongle.product;
        let model = known.dongle.model;
        let lock = store.lock()?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        if state.running.is_some() {
            return Err(refused(UNFINISHED));
        }
        let (versions, old) = self.bands_now(id)?.ok_or(refused(NO_OLD_VALUE))?;
        let new = lower(model, &old).ok_or(refused(TOO_LOW))?;
        let running = Running {
            device: id,
            model: super::name_of(model),
            is: HeadsetOpened::of(product, versions),
            old: old.to_vec(),
            new: new.to_vec(),
        };
        if state.opened.contains(&running.is) {
            // `dcx` opened it meanwhile.
            self.trials.opened = state.opened;
            self.note_trials();
            return Err(refused(NOT_THIS_ONE));
        }
        state.running = Some(running.clone());
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        self.shared
            .show_trial(Some(running.view(TrialStage::Sending)));
        let began = Instant::now();
        let after = self.send_bands(id, &new);
        let seen = Seen {
            after: after.map(|b| b.to_vec()),
            said: None,
        };
        let until = Instant::now().checked_add(self.trial_limit());
        let Some(until) = until.filter(|_| after == Some(new)) else {
            self.goes_back(&store, &running, Because::NotTaken, &seen);
            return Ok(());
        };
        self.shared
            .show_trial(Some(running.view(TrialStage::Asking { until })));
        self.trials.asking = Some(Asking {
            running,
            began,
            until,
            _lock: lock,
        });
        Ok(())
    }

    #[cfg(not(any(test, feature = "testing")))]
    const fn trial_limit(&self) -> Duration {
        ANSWER_WITHIN
    }

    #[cfg(any(test, feature = "testing"))]
    fn trial_limit(&self) -> Duration {
        let limit = self.shared.limit.lock();
        limit
            .unwrap_or_else(PoisonError::into_inner)
            .unwrap_or(ANSWER_WITHIN)
    }

    fn answer_trial(&mut self, worked: bool) -> Result<(), ApiError> {
        let asking = self.trials.asking.take().ok_or(refused(NOTHING_RUNS))?;
        let store = self.store()?;
        let running = &asking.running;
        let seen = Seen {
            after: Some(running.new.clone()),
            said: Some((worked, asking.began.elapsed())),
        };
        if !(worked && self.keep_open(&store, running, &seen)) {
            self.goes_back(&store, running, Because::No, &seen);
        }
        Ok(())
    }

    /// Nobody said yes: the time is over, or (`all`) Device Center ends.
    pub(super) fn trial_due(&mut self, all: bool) {
        let late = |a: &mut Asking| all || a.until <= Instant::now();
        let Some(asking) = self.trials.asking.take_if(late) else {
            return;
        };
        let Ok(store) = self.store() else { return };
        let seen = Seen {
            after: Some(asking.running.new.clone()),
            said: None,
        };
        self.goes_back(&store, &asking.running, Because::Late, &seen);
    }

    /// The person said yes. `false` when that could not be written down: then the old value goes back, because without the file nobody
    /// would know later that it is open.
    fn keep_open(&mut self, store: &Store, running: &Running, seen: &Seen) -> bool {
        let saved = store.load().and_then(|mut state| {
            state.running = None;
            state.opened.retain(|o| *o != running.is);
            state.opened.push(running.is.clone());
            store.save(&state).map(|()| state.opened)
        });
        let Ok(opened) = saved else {
            return false;
        };
        self.trials.opened = opened;
        self.note_trials();
        let mut view = running.view(TrialStage::Kept);
        view.report = Some(report::text(running, seen, None));
        self.shared.show_trial(Some(view));
        true
    }

    fn goes_back(&mut self, store: &Store, running: &Running, because: Because, seen: &Seen) {
        self.shared
            .show_trial(Some(running.view(TrialStage::PuttingBack)));
        let (stage, now) = self.send_back(store, running, because);
        let mut view = running.view(stage);
        view.report = Some(report::text(running, seen, Some((stage, now))));
        self.shared.show_trial(Some(view));
    }

    /// Sends the old value once, unless the headset has it. It is forgotten only when the headset says so.
    fn send_back(
        &mut self,
        store: &Store,
        running: &Running,
        because: Because,
    ) -> (TrialStage, Option<Vec<u8>>) {
        let stuck = |by| (TrialStage::Stuck(by), None);
        let product = self.known.get(&running.device).map(|k| k.dongle.product);
        let Ok(old) = Bands::try_from(running.old.as_slice()) else {
            return stuck(StuckBy::OtherDevice);
        };
        if product.is_some_and(|p| p != running.is.product) {
            return stuck(StuckBy::OtherDevice);
        }
        let now = self.bands_now(running.device);
        let Ok(Some((versions, mut has))) = now else {
            return stuck(StuckBy::Away);
        };
        if HeadsetOpened::of(running.is.product, versions) != running.is {
            return stuck(StuckBy::OtherDevice);
        }
        if has != old {
            let Some(after) = self.send_bands(running.device, &old) else {
                return stuck(StuckBy::Away);
            };
            has = after;
        }
        if has != old {
            return (TrialStage::Stuck(StuckBy::NotTaken), Some(has.to_vec()));
        }
        let forgotten = store.load().and_then(|mut state| {
            state.running = None;
            store.save(&state)
        });
        if let Err(failure) = forgotten {
            tracing::warn!(?failure, "a trial that is over is still in its file");
        }
        (TrialStage::Back(because), Some(has.to_vec()))
    }

    /// The firmware and the ten bands, as the headset says them now.
    fn bands_now(&mut self, id: DeviceId) -> Result<Option<(Versions, Bands)>, ApiError> {
        self.on_headset(id, |session, s, features| {
            session.bluetooth_now(s, features)
        })
    }

    /// Sends ten bands once; what the headset says then.
    fn send_bands(&mut self, id: DeviceId, bands: &Bands) -> Option<Bands> {
        let sent = self.on_headset(id, |session, s, features| {
            session.try_bluetooth(s, features, bands)
        });
        sent.ok().flatten()
    }

    /// Has a conversation with a headset, and shows what came of it.
    fn on_headset<T>(
        &mut self,
        id: DeviceId,
        talk: impl FnOnce(
            &Session<'_>,
            &mut super::HeadsetSnapshot,
            &mut super::session::Features,
        ) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let known = self.known.get_mut(&id).ok_or(ApiError::NotConnected)?;
        if !known.plugged || !self.open {
            return Err(ApiError::NotConnected);
        }
        // An old value goes back also while Device Center ends.
        let stop = std::sync::atomic::AtomicBool::new(false);
        let session = Session {
            bus: &*self.bus,
            dongle: &known.dongle,
            clock: &self.clock,
            stop: &stop,
        };
        let end = talk(&session, &mut known.snapshot, &mut known.features);
        self.shared.publish(&known.snapshot);
        end
    }

    /// Puts right what was cut off or did not go back.
    fn put_right(&mut self) -> Result<(), ApiError> {
        if self.trials.asking.is_some() {
            return Err(ApiError::WritePending);
        }
        let store = self.store()?;
        let _lock = store.lock()?;
        let kept = store.load().map_err(|_| refused(UNREADABLE))?;
        let running = kept.running.ok_or(refused(NOTHING_RUNS))?;
        self.shared
            .show_trial(Some(running.view(TrialStage::PuttingBack)));
        let (stage, _) = self.send_back(&store, &running, Because::CutOff);
        self.shared.show_trial(Some(running.view(stage)));
        Ok(())
    }

    fn leave_trial(&mut self) -> Result<(), ApiError> {
        if self.trials.asking.is_some() {
            return Err(ApiError::WritePending);
        }
        let store = self.store()?;
        let _lock = store.lock()?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.running = None;
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        self.shared.show_trial(None);
        Ok(())
    }

    fn close_opened(&mut self, opened: &HeadsetOpened) -> Result<(), ApiError> {
        let store = self.store()?;
        // A trial that runs here has it.
        let runs = self.trials.asking.is_some();
        let _lock = (!runs).then(|| store.lock()).transpose()?;
        let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
        state.opened.retain(|o| o != opened);
        store.save(&state).map_err(|_| refused(NOT_KEPT))?;
        self.trials.opened = state.opened;
        self.note_trials();
        Ok(())
    }
}

/// Whether `what` is a band that only a trial opens.
pub(super) const fn is_tried(what: Extra) -> bool {
    matches!(what, Extra::BluetoothBand(_))
}

#[cfg(test)]
mod tests;
