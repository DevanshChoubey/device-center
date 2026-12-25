//! Sending it: which device is next, and how each ended. It sends nothing itself: the app and `dcx` ask it what is due
//! and tell it the answers.
//!
//! - One device after the other, and one change at a time.
//! - A device is read right before its turn, and what it does is worked out again from that.
//! - What it has is kept on disk before the first change is sent.
//! - Nothing is sent twice. Only [`Run::again`] takes the failed ones up again, when the person asks.

use std::collections::{BTreeSet, VecDeque};

use dc_core::{DeviceId, Timestamp};

use super::kept::{Kept, KeptError};
use super::plan::{Change, Deed, Plan, Wish, away, current, plan, plan_back, profile};
use super::words;
use crate::input_devices::{
    InputField, InputSetting, InputSnapshot, InputState, NO_ANSWER, NOT_SENT,
};
use crate::{ApiError, WriteOutcome};

/// How long a device that counts its changes rests between two: a little more than its memory needs.
const REST_MS: i64 = 1_100;

/// What a run is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// The colour, or Off.
    Set(Wish),
    /// What was kept.
    Back,
}

/// What to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Read the settings of this device, then call [`Run::was_read`].
    Read(DeviceId),
    /// Write this to disk ([`Kept::save`]), then call [`Run::was_kept`].
    Keep(Kept),
    /// Ask this device for this change, then call [`Run::answered`].
    Set(DeviceId, InputSetting),
}

/// How a device ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It confirmed every change.
    Confirmed,
    /// It was so already, and nothing was sent.
    Already,
    /// It refused a change, or cannot take it now, for this reason.
    Refused(String),
    /// It did not answer, so nothing was sent to it, or no more.
    NoAnswer,
    /// It was sent, and the device did not say that it has it.
    NotConfirmed,
    /// It was unplugged.
    Unplugged,
    /// Nothing was sent, for this reason.
    LeftOut(String),
    /// The person stopped before its turn.
    Stopped,
}

impl End {
    /// Whether the device has what was asked for.
    #[must_use]
    pub const fn is_well(&self) -> bool {
        match self {
            Self::Confirmed | Self::Already => true,
            Self::Refused(_)
            | Self::NoAnswer
            | Self::NotConfirmed
            | Self::Unplugged
            | Self::LeftOut(_)
            | Self::Stopped => false,
        }
    }

    /// One word or two for it.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Confirmed => "Confirmed",
            Self::Already => "Nothing to do",
            Self::Refused(_) => "Refused",
            Self::NoAnswer => "No answer",
            Self::NotConfirmed => "Not confirmed",
            Self::Unplugged => "Unplugged",
            Self::LeftOut(_) => "Left out",
            Self::Stopped => "Stopped",
        }
    }
}

/// How a device stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Its turn has not come.
    Waiting,
    /// It is being read, or what it has is being kept.
    Preparing,
    /// This was sent, or is next.
    Sending(InputField),
    /// It is over.
    Ended(End),
}

/// One device of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its id.
    pub id: DeviceId,
    /// What it is called.
    pub name: String,
    /// What it does, once that is worked out from its reading.
    pub line: Option<String>,
    /// How it stands.
    pub state: State,
    /// The settings that it has now as asked.
    pub done: Vec<InputField>,
    /// Every setting the wish stands for on it.
    pub targets: Vec<InputSetting>,
    /// It is changed even when what it has could not be put back.
    anyway: bool,
    /// Changes still to send.
    left: VecDeque<Change>,
    /// The worst that came so far.
    worst: Option<End>,
    /// The stored profile its values are of.
    profile: Option<u8>,
    counted: bool,
}

impl Line {
    /// How it ended, as a sentence without its full stop; `None` before that. Every setting that did and did not get
    /// there is in it. `goal`: the run's.
    #[must_use]
    pub fn outcome(&self, goal: Goal) -> Option<String> {
        let State::Ended(end) = &self.state else {
            return None;
        };
        let targets: Vec<InputField> = self.targets.iter().map(InputSetting::field).collect();
        let back = goal == Goal::Back;
        Some(words::outcome(
            end,
            back,
            self.line.as_deref(),
            &self.done,
            &targets,
        ))
    }

    /// Whether it has what was asked for.
    #[must_use]
    pub fn is_well(&self) -> bool {
        matches!(&self.state, State::Ended(end) if end.is_well())
    }

    /// Whether trying again can do something: it failed, and it was not left out for a reason of its own.
    fn can_again(&self) -> bool {
        match &self.state {
            State::Ended(end) => match end {
                End::Confirmed | End::Already | End::LeftOut(_) => false,
                End::Refused(_)
                | End::NoAnswer
                | End::NotConfirmed
                | End::Unplugged
                | End::Stopped => true,
            },
            State::Waiting | State::Preparing | State::Sending(_) => false,
        }
    }
}

/// What was asked of the front end and has no answer yet.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Waits {
    Nothing,
    Read,
    /// The settings were read; the next look at the device says what it does.
    Look,
    Keep,
    Set(Change),
    /// What is kept has changed after the last change.
    Forget,
}

/// One time a colour is sent, or what was before is put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    goal: Goal,
    kept: Kept,
    lines: Vec<Line>,
    /// Whose turn it is.
    turn: Option<usize>,
    waits: Waits,
    /// When the last change of a device that counts them was answered, or when the run began.
    rests_from: Option<Timestamp>,
    kept_error: Option<KeptError>,
    /// Something was put back, and the file still has it.
    owed: bool,
}

/// Whether the device is not plugged in any more.
fn is_gone(id: DeviceId, devices: &[InputSnapshot]) -> bool {
    let device = devices.iter().find(|d| d.peripheral.id == id);
    device.is_none_or(|d| d.state == InputState::Unplugged)
}

/// How an error of a device ends its line.
fn ended(error: &ApiError, gone: bool) -> End {
    if gone {
        return End::Unplugged;
    }
    let silent = match error {
        ApiError::NotConnected | ApiError::DeviceUnknown => true,
        ApiError::Refused { reason } => [NO_ANSWER, NOT_SENT].contains(reason),
        ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::BluetoothOff
        | ApiError::NoBluetoothAdapter
        | ApiError::PermissionDenied
        | ApiError::TooManyRequests
        | ApiError::NotSupported { .. }
        | ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::Shutdown => false,
    };
    if silent {
        End::NoAnswer
    } else {
        // It says itself what is the matter.
        End::Refused(error.to_string())
    }
}

impl Run {
    /// Starts sending `wish` to `devices`. For the ids in `anyway` the person agreed that what they have now cannot
    /// be put back. `kept` is what is on disk.
    #[must_use]
    pub fn new(
        wish: Wish,
        devices: &[(DeviceId, String)],
        anyway: &BTreeSet<DeviceId>,
        kept: Kept,
    ) -> Self {
        Self::start(Goal::Set(wish), devices, anyway, kept)
    }

    /// Starts putting back all of `kept`. `name` says what a device is called; without it, it has its model's name.
    #[must_use]
    pub fn back(kept: Kept, name: &dyn Fn(DeviceId) -> Option<String>) -> Self {
        let named = |(id, model): (DeviceId, &str)| {
            let name = name(id).unwrap_or_else(|| model.to_owned());
            (id, name)
        };
        let devices: Vec<_> = kept.devices().into_iter().map(named).collect();
        Self::start(Goal::Back, &devices, &BTreeSet::new(), kept)
    }

    fn start(
        goal: Goal,
        devices: &[(DeviceId, String)],
        anyway: &BTreeSet<DeviceId>,
        kept: Kept,
    ) -> Self {
        let line = |(id, name): &(DeviceId, String)| Line {
            id: *id,
            name: name.clone(),
            line: None,
            state: State::Waiting,
            done: Vec::new(),
            targets: Vec::new(),
            anyway: anyway.contains(id),
            left: VecDeque::new(),
            worst: None,
            profile: None,
            counted: false,
        };
        Self {
            goal,
            kept,
            lines: devices.iter().map(line).collect(),
            turn: None,
            waits: Waits::Nothing,
            rests_from: None,
            kept_error: None,
            owed: false,
        }
    }

    /// What it is for.
    #[must_use]
    pub const fn goal(&self) -> Goal {
        self.goal
    }

    /// Every device and how it stands.
    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// What there is to put back now.
    #[must_use]
    pub const fn kept(&self) -> &Kept {
        &self.kept
    }

    /// Why what the lights showed before could not be kept.
    #[must_use]
    pub const fn kept_error(&self) -> Option<KeptError> {
        self.kept_error
    }

    /// Whether nothing is left to do or to wait for.
    #[must_use]
    pub fn done(&self) -> bool {
        let over = |l: &Line| matches!(l.state, State::Ended(_));
        self.waits == Waits::Nothing && !self.owed && self.lines.iter().all(over)
    }

    /// What was asked for and has no answer yet.
    #[must_use]
    pub fn asked(&self) -> Option<Do> {
        let id = self.turn();
        match &self.waits {
            Waits::Read => id.map(Do::Read),
            Waits::Set(change) => id.map(|id| Do::Set(id, change.sends.clone())),
            Waits::Keep | Waits::Forget => Some(Do::Keep(self.kept.clone())),
            Waits::Nothing | Waits::Look => None,
        }
    }

    /// The device whose turn it is.
    #[must_use]
    pub fn turn(&self) -> Option<DeviceId> {
        self.turn.and_then(|at| self.lines.get(at)).map(|l| l.id)
    }

    /// How many devices have what was asked for, and of how many.
    #[must_use]
    pub fn count(&self) -> (usize, usize) {
        let well = |l: &&Line| matches!(&l.state, State::Ended(end) if end.is_well());
        (self.lines.iter().filter(well).count(), self.lines.len())
    }

    /// The devices after the one whose turn it is get nothing.
    pub fn stop(&mut self) {
        for line in &mut self.lines {
            if line.state == State::Waiting {
                line.state = State::Ended(End::Stopped);
            }
        }
    }

    /// The devices that can be tried again: those that are here now, and those that are not plugged in.
    #[must_use]
    pub fn failed(&self, devices: &[InputSnapshot]) -> (Vec<DeviceId>, Vec<DeviceId>) {
        let failed = self.lines.iter().filter(|l| l.can_again()).map(|l| l.id);
        failed.partition(|id| !is_gone(*id, devices))
    }

    /// Takes up those of [`Run::failed`] again that are here now. What a device confirmed is not sent again.
    pub fn again(&mut self, devices: &[InputSnapshot]) {
        if !self.done() {
            return;
        }
        let (here, _) = self.failed(devices);
        self.kept_error = None;
        for line in self.lines.iter_mut().filter(|l| here.contains(&l.id)) {
            line.state = State::Waiting;
            line.left.clear();
            line.done.clear();
            line.worst = None;
        }
    }

    fn line(&mut self) -> Option<&mut Line> {
        self.lines.get_mut(self.turn?)
    }

    /// Ends the line whose turn it is.
    fn end(&mut self, end: End) {
        if let Some(line) = self.line() {
            line.left.clear();
            line.state = State::Ended(end);
        }
        self.turn = None;
        self.waits = Waits::Nothing;
    }

    /// What to do now, given the devices as they are. It is to be done once; `None` while something is waited for,
    /// while a device rests, and at the end.
    pub fn due(&mut self, devices: &[InputSnapshot], now: Timestamp) -> Option<Do> {
        // What was changed right before this run is not known here, so it counts as now.
        self.rests_from.get_or_insert(now);
        loop {
            if self.waits == Waits::Look {
                if let Some(next) = self.look(devices, now) {
                    return Some(next);
                }
                continue;
            }
            if self.waits != Waits::Nothing {
                return None;
            }
            if std::mem::take(&mut self.owed) {
                self.waits = Waits::Forget;
                return Some(Do::Keep(self.kept.clone()));
            }
            if self.turn.is_some() {
                if let Some(next) = self.send(now) {
                    return Some(next);
                }
                if self.turn.is_some() {
                    return None;
                }
                continue;
            }
            let waiting = |l: &Line| l.state == State::Waiting;
            self.turn = Some(self.lines.iter().position(waiting)?);
            let line = self.line()?;
            let id = line.id;
            let state = devices.iter().find(|d| d.peripheral.id == id);
            match state.map_or(Some(InputState::Unplugged), |d| {
                away(&d.state).map(|_| d.state.clone())
            }) {
                None | Some(InputState::NotReadYet | InputState::NoAnswer | InputState::Off) => {
                    line.state = State::Preparing;
                    self.waits = Waits::Read;
                    return Some(Do::Read(id));
                }
                Some(InputState::Unplugged) => self.end(End::Unplugged),
                Some(other) => {
                    let why = away(&other).unwrap_or_default();
                    self.end(End::LeftOut(why.to_owned()));
                }
            }
        }
    }

    /// Works out what the device does, now that it was read, and has what it shows kept first.
    fn look(&mut self, devices: &[InputSnapshot], now: Timestamp) -> Option<Do> {
        let goal = self.goal;
        let id = self.line()?.id;
        let Some(device) = devices.iter().find(|d| d.peripheral.id == id) else {
            self.end(End::Unplugged);
            return None;
        };
        let plan = match goal {
            Goal::Set(wish) => plan(device, wish, &self.kept),
            Goal::Back => plan_back(device, &self.kept),
        };
        let settings = device.settings.as_ref();
        let of = settings.and_then(profile);
        let counted = settings.is_some_and(|s| s.light_traits.most_a_day.is_some());
        let line = self.line()?;
        line.profile = of;
        line.counted = counted;
        match plan {
            Plan::NotRead => {
                self.end(End::NoAnswer);
                None
            }
            Plan::LeftOut(why) => {
                let end = if device.state == InputState::Unplugged {
                    End::Unplugged
                } else {
                    End::LeftOut(why)
                };
                self.end(end);
                None
            }
            Plan::Nothing {
                line: words,
                targets,
                ..
            } => {
                line.line = Some(words);
                line.done = targets.iter().map(InputSetting::field).collect();
                line.targets = targets;
                self.already(id, of);
                None
            }
            Plan::Does(deed) => self.keep(device, of, deed, now),
        }
    }

    /// Nothing is to be sent. What a device has again is not kept any longer.
    fn already(&mut self, id: DeviceId, of: Option<u8>) {
        if self.goal == Goal::Back {
            let fields = self.line().map_or_else(Vec::new, |l| l.done.clone());
            self.is_back(id, of, &fields);
        }
        self.end(End::Already);
    }

    fn is_back(&mut self, id: DeviceId, of: Option<u8>, fields: &[InputField]) {
        for field in fields {
            self.kept.is_back(id, of, *field);
        }
        self.owed = true;
    }

    fn keep(
        &mut self,
        device: &InputSnapshot,
        of: Option<u8>,
        deed: Deed,
        now: Timestamp,
    ) -> Option<Do> {
        let goal = self.goal;
        let line = self.line()?;
        if let Some(why) = deed.no_way_back.filter(|_| !line.anyway) {
            self.end(End::LeftOut(why));
            return None;
        }
        let changes = deed.changes.iter().map(|c| c.becomes.field());
        let changes: Vec<InputField> = changes.collect();
        let same = deed.targets.iter().map(InputSetting::field);
        line.done = same.filter(|f| !changes.contains(f)).collect();
        line.line = Some(deed.line);
        line.targets = deed.targets;
        line.left = deed.changes.into();
        if goal == Goal::Back {
            // What is the same already is not kept any longer.
            let (id, same) = (line.id, line.done.clone());
            self.waits = Waits::Nothing;
            if !same.is_empty() {
                self.is_back(id, of, &same);
            }
            return None;
        }
        let with_now = |change: &Change| {
            let values = device.settings.as_ref().map(|s| &s.values);
            let now = values
                .and_then(|v| v.get(&change.becomes.field()))
                .and_then(dc_core::Reading::value)
                .map(|v| v.shown().clone());
            (change.clone(), now)
        };
        let changes: Vec<_> = line.left.iter().map(with_now).collect();
        let (id, model) = (line.id, device.peripheral.name.clone().unwrap_or_default());
        self.kept.note((id, of, &model), now, &changes);
        self.waits = Waits::Keep;
        Some(Do::Keep(self.kept.clone()))
    }

    /// The next change of the device whose turn it is; ends its line when there is none.
    fn send(&mut self, now: Timestamp) -> Option<Do> {
        let rests = self.rests_from.is_some_and(|from| {
            let since = now.as_millis().saturating_sub(from.as_millis());
            (0..REST_MS).contains(&since)
        });
        let line = self.line()?;
        if line.left.is_empty() {
            let end = line.worst.take().unwrap_or(End::Confirmed);
            self.end(end);
            return None;
        }
        if rests && line.counted {
            return None;
        }
        let change = line.left.pop_front()?;
        let id = line.id;
        line.state = State::Sending(change.becomes.field());
        let sends = change.sends.clone();
        self.waits = Waits::Set(change);
        Some(Do::Set(id, sends))
    }

    /// The reading of [`Do::Read`] ended.
    pub fn was_read(
        &mut self,
        id: DeviceId,
        result: &Result<(), ApiError>,
        devices: &[InputSnapshot],
    ) {
        if self.waits != Waits::Read || self.line().is_none_or(|l| l.id != id) {
            return;
        }
        match result {
            Ok(()) => self.waits = Waits::Look,
            Err(error) => self.end(ended(error, is_gone(id, devices))),
        }
    }

    /// The writing of [`Do::Keep`] ended. When it failed, nothing is sent to the device.
    pub fn was_kept(&mut self, result: &Result<(), KeptError>) {
        match (&self.waits, result) {
            (Waits::Keep, Ok(())) => self.waits = Waits::Nothing,
            (Waits::Keep, Err(error)) => {
                self.kept_error = Some(*error);
                self.end(End::Refused(words::NOT_KEPT.to_owned()));
            }
            (Waits::Forget, _) => {
                self.kept_error = result.err();
                self.waits = Waits::Nothing;
            }
            (Waits::Nothing | Waits::Read | Waits::Look | Waits::Set(_), _) => {}
        }
    }

    /// The device answered the change that was sent to it.
    pub fn answered(
        &mut self,
        id: DeviceId,
        result: &Result<WriteOutcome, ApiError>,
        devices: &[InputSnapshot],
        now: Timestamp,
    ) {
        let Waits::Set(change) = self.waits.clone() else {
            return;
        };
        let Some(line) = self.line().filter(|l| l.id == id) else {
            return;
        };
        let field = change.becomes.field();
        let gone = is_gone(id, devices);
        let end = match result {
            Ok(WriteOutcome::Confirmed) => {
                line.done.push(field);
                None
            }
            Ok(WriteOutcome::NotConfirmed) if gone => Some(End::Unplugged),
            Ok(WriteOutcome::NotConfirmed) => Some(End::NotConfirmed),
            Err(error) => Some(ended(error, gone)),
        };
        let (of, counted) = (line.profile, line.counted);
        let well = end.is_none();
        if well && self.goal != Goal::Back {
            // It may have rounded what it was told: that is still ours.
            let says = devices
                .iter()
                .find(|d| d.peripheral.id == id)
                .and_then(|d| current(d.settings.as_ref()?, field));
            if let Some(says) = says {
                self.owed |= self.kept.became(id, of, says);
            }
        }
        let Some(line) = self.line() else { return };
        if let Some(end) = end {
            let over = matches!(end, End::Unplugged | End::NoAnswer);
            line.worst.get_or_insert(end.clone());
            if over {
                line.worst = Some(end);
                line.left.clear();
            }
            // A light that did not take the colour is not made brighter.
            if let InputField::Light(zone) = field {
                line.left
                    .retain(|c| c.becomes.field() != InputField::Brightness(zone));
            }
        }
        if counted {
            self.rests_from = Some(now);
        }
        self.waits = Waits::Nothing;
        if well && self.goal == Goal::Back {
            self.is_back(id, of, &[field]);
        }
    }
}
