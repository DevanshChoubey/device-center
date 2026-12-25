//! Sending it: which device is next, and how each ended. It sends nothing itself: the app and `dcx` ask it what is due
//! and tell it the answers.
//!
//! - One device after the other, and one change at a time.
//! - A device is read right before its turn, and what it does is worked out again from that.
//! - What a light has is kept on disk right before its change is sent, so nothing counts as changed that was not. What is
//!   on disk is read again before each device: another program can have changed it.
//! - Nothing is sent twice. Only [`Run::again`] takes the failed ones up again, when the person asks.

use std::collections::{BTreeMap, VecDeque};

use dc_core::{DeviceId, Timestamp};

use super::back::plan_back;
use super::disk::KeptError;
use super::kept::{Edit, Kept, Whose};
use super::plan::{Change, Deed, Losses, Plan, Wish, away, current, plan};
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
    /// Make these changes on disk ([`Store::edit`](super::Store::edit)), then call [`Run::was_kept`]. An empty list has
    /// the lock taken and the file read again.
    Keep(Vec<Edit>),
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
    /// What the person agreed to lose on it.
    agreed: Losses,
    /// What something else set on it that the person saw, and agreed to undo.
    seen: Vec<InputSetting>,
    /// Changes still to send.
    left: VecDeque<Change>,
    /// The first of them is on disk; whether that made a new entry.
    noted: Option<bool>,
    /// The worst that came so far.
    worst: Option<End>,
    /// Which device it was when it was read, and in which of its stored profiles.
    whose: Option<Whose>,
    counted: bool,
    /// Nothing more is sent to it: the person chose something else.
    cut: bool,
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
    /// What is on disk, before the device is read.
    Disk,
    /// That was read, and the device is next.
    Fresh,
    Read,
    /// The settings were read; the next look at the device says what it does.
    Look,
    Keep(Vec<Edit>),
    Set(Change),
    /// What is kept has changed after the last change.
    Forget(Vec<Edit>),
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
    /// What the file does not have yet.
    owed: Vec<Edit>,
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
    /// Starts sending `wish` to `devices`. `agreed`: what the person agreed to lose on them, by [`Deed::loses`]. `kept`
    /// is what is on disk.
    #[must_use]
    pub fn new(
        wish: Wish,
        devices: &[(DeviceId, String)],
        agreed: &BTreeMap<DeviceId, Losses>,
        kept: Kept,
    ) -> Self {
        let mut run = Self::start(Goal::Set(wish), devices, kept);
        for line in &mut run.lines {
            line.agreed = agreed.get(&line.id).cloned().unwrap_or_default();
        }
        run
    }

    /// Starts putting back what is kept of `devices`. `seen`: what something else set on them since
    /// ([`changes_elsewhere`](super::changes_elsewhere)) and the person agreed to undo. One that shows anything else
    /// at its turn is left out.
    #[must_use]
    pub fn back(
        kept: Kept,
        devices: &[(DeviceId, String)],
        seen: &BTreeMap<DeviceId, Vec<InputSetting>>,
    ) -> Self {
        let mut run = Self::start(Goal::Back, devices, kept);
        for line in &mut run.lines {
            line.seen = seen.get(&line.id).cloned().unwrap_or_default();
        }
        run
    }

    fn start(goal: Goal, devices: &[(DeviceId, String)], kept: Kept) -> Self {
        let line = |(id, name): &(DeviceId, String)| Line {
            id: *id,
            name: name.clone(),
            line: None,
            state: State::Waiting,
            done: Vec::new(),
            targets: Vec::new(),
            agreed: Losses::default(),
            seen: Vec::new(),
            left: VecDeque::new(),
            noted: None,
            worst: None,
            whose: None,
            counted: false,
            cut: false,
        };
        Self {
            goal,
            kept,
            lines: devices.iter().map(line).collect(),
            turn: None,
            waits: Waits::Nothing,
            rests_from: None,
            kept_error: None,
            owed: Vec::new(),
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

    /// Why what is on disk could not be read or written: nothing was sent then, or the file still has what is back.
    #[must_use]
    pub const fn kept_error(&self) -> Option<KeptError> {
        self.kept_error
    }

    /// Whether nothing is left to do or to wait for. Then the disk is free for others ([`Store::end`](super::Store::end)).
    #[must_use]
    pub fn done(&self) -> bool {
        let over = |l: &Line| matches!(l.state, State::Ended(_));
        self.waits == Waits::Nothing && self.owed.is_empty() && self.lines.iter().all(over)
    }

    /// What was asked for and has no answer yet.
    #[must_use]
    pub fn asked(&self) -> Option<Do> {
        let id = self.turn();
        match &self.waits {
            Waits::Read => id.map(Do::Read),
            Waits::Set(change) => id.map(|id| Do::Set(id, change.sends.clone())),
            Waits::Disk => Some(Do::Keep(Vec::new())),
            Waits::Keep(edits) | Waits::Forget(edits) => Some(Do::Keep(edits.clone())),
            Waits::Nothing | Waits::Fresh | Waits::Look => None,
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

    /// Nothing more is sent: the person chose something else. What is on its way is still answered.
    pub fn cut(&mut self) {
        let all: Vec<DeviceId> = self.lines.iter().map(|l| l.id).collect();
        for id in all {
            self.leave_alone(id);
        }
        // Nobody needs that reading any more.
        if self.waits == Waits::Read {
            self.waits = Waits::Look;
        }
    }

    /// Whether [`Run::cut`] ended it: what is due then is only the end of it, and nothing for a device.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.lines.iter().all(|l| l.cut)
    }

    /// The same for one device, whose lights the person set themselves meanwhile.
    pub fn leave_alone(&mut self, id: DeviceId) {
        for line in self.lines.iter_mut().filter(|l| l.id == id) {
            line.cut = true;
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
            line.cut = false;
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
            line.noted = None;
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
            let idle = matches!(self.waits, Waits::Nothing | Waits::Fresh | Waits::Look);
            if idle && self.line().is_some_and(|l| l.cut) {
                self.end_cut();
            }
            if self.waits == Waits::Fresh {
                self.waits = Waits::Read;
                return self.turn().map(Do::Read);
            }
            if self.waits == Waits::Look {
                self.look(devices);
                continue;
            }
            if self.waits != Waits::Nothing {
                return None;
            }
            if !self.owed.is_empty() {
                let edits = std::mem::take(&mut self.owed);
                self.waits = Waits::Forget(edits.clone());
                return Some(Do::Keep(edits));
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
                    self.waits = Waits::Disk;
                    return Some(Do::Keep(Vec::new()));
                }
                Some(InputState::Unplugged) => self.end(End::Unplugged),
                Some(other) => {
                    let why = away(&other).unwrap_or_default();
                    self.end(End::LeftOut(why.to_owned()));
                }
            }
        }
    }

    /// Ends the device whose turn it is, without what was still to be sent.
    fn end_cut(&mut self) {
        let Some(line) = self.line() else { return };
        let new = line.noted.take() == Some(true);
        let unsent = line.left.front().filter(|_| new);
        if let (Some(change), Some(whose)) = (unsent, &line.whose) {
            let edit = Edit::not_sent(whose.clone(), change.becomes.field());
            self.owed.push(edit);
        }
        let Some(line) = self.line() else { return };
        let all = line.left.is_empty() && matches!(line.state, State::Sending(_));
        let end = line.worst.take();
        let end = end.unwrap_or(if all { End::Confirmed } else { End::Stopped });
        self.end(end);
    }

    /// Works out what the device does, now that it was read.
    fn look(&mut self, devices: &[InputSnapshot]) {
        let goal = self.goal;
        let Some(id) = self.turn() else { return };
        let Some(device) = devices.iter().find(|d| d.peripheral.id == id) else {
            self.end(End::Unplugged);
            return;
        };
        let plan = match goal {
            Goal::Set(wish) => plan(device, wish, &self.kept),
            Goal::Back => plan_back(device, &self.kept),
        };
        let settings = device.settings.as_ref();
        let counted = settings.is_some_and(|s| s.light_traits.most_a_day.is_some());
        let elsewhere = match goal {
            Goal::Set(_) => Vec::new(),
            Goal::Back => self.kept.elsewhere(device),
        };
        let Some(line) = self.line() else { return };
        line.whose = Some(Whose::of(device));
        line.counted = counted;
        // The person was not asked about this: it was asleep then, or it was changed after that.
        let unseen = elsewhere.iter().any(|e| !line.seen.contains(e));
        match plan {
            Plan::NotRead => {
                self.end(End::NoAnswer);
            }
            Plan::LeftOut(why) => {
                let end = if device.state == InputState::Unplugged {
                    End::Unplugged
                } else {
                    End::LeftOut(why)
                };
                self.end(end);
            }
            Plan::Nothing {
                line: words,
                targets,
                ..
            } => {
                line.line = Some(words);
                line.done = targets.iter().map(InputSetting::field).collect();
                line.targets = targets;
                self.already();
            }
            Plan::Does(_) if unseen => {
                self.end(End::LeftOut(words::left_elsewhere(&elsewhere)));
            }
            Plan::Does(deed) => {
                self.take_up(deed);
            }
        }
    }

    /// Nothing is to be sent. What a device has again is not kept any longer.
    fn already(&mut self) {
        if self.goal == Goal::Back {
            let again = self.line().map_or_else(Vec::new, |l| l.targets.clone());
            self.is_back(again);
        }
        self.end(End::Already);
    }

    /// The device whose turn it is says that it has these again, so they are not kept any longer.
    fn is_back(&mut self, again: Vec<InputSetting>) {
        if let Some(whose) = self.line().and_then(|l| l.whose.clone()) {
            self.owed.push(Edit::back(whose, again));
        }
    }

    /// What it is to do; [`Run::send`] does it.
    fn take_up(&mut self, deed: Deed) {
        let goal = self.goal;
        let Some(line) = self.line() else { return };
        let agreed = line.agreed.cover(&deed.loses);
        if let Some(why) = deed.no_way_back.filter(|_| !agreed) {
            self.end(End::LeftOut(why));
            return;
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
            let mut same = line.targets.clone();
            same.retain(|t| line.done.contains(&t.field()));
            if !same.is_empty() {
                self.is_back(same);
            }
        }
        self.waits = Waits::Nothing;
    }

    /// The next change of the device whose turn it is; ends its line when there is none.
    fn send(&mut self, now: Timestamp) -> Option<Do> {
        let rests = self.rests_from.is_some_and(|from| {
            let since = now.as_millis().saturating_sub(from.as_millis());
            (0..REST_MS).contains(&since)
        });
        let goal = self.goal;
        let whose = self.line()?.whose.clone();
        let kept = whose.map_or_else(Vec::new, |w| self.kept.fields(&w));
        let line = self.line()?;
        if line.left.is_empty() {
            let end = line.worst.take().unwrap_or(End::Confirmed);
            self.end(end);
            return None;
        }
        if rests && line.counted {
            return None;
        }
        if goal != Goal::Back && line.noted.is_none() {
            let (whose, change) = (line.whose.clone()?, line.left.front()?.clone());
            let new = !kept.contains(&change.becomes.field());
            line.noted = Some(new);
            let edits = vec![Edit::note(whose, now, change)];
            self.waits = Waits::Keep(edits.clone());
            return Some(Do::Keep(edits));
        }
        line.noted = None;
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

    /// [`Do::Keep`] ended, and this is on disk now. When it failed, nothing is sent to the device.
    pub fn was_kept(&mut self, result: Result<Kept, KeptError>) {
        let next = match self.waits {
            Waits::Disk => Waits::Fresh,
            Waits::Keep(_) | Waits::Forget(_) => Waits::Nothing,
            Waits::Nothing | Waits::Fresh | Waits::Read | Waits::Look | Waits::Set(_) => return,
        };
        let is_first = !matches!(self.waits, Waits::Forget(_));
        self.waits = next;
        match result {
            Ok(kept) => self.kept = kept,
            // The others would hear the same.
            Err(KeptError::Busy) if is_first => {
                self.end(End::Refused(words::BUSY.to_owned()));
                for line in &mut self.lines {
                    if line.state == State::Waiting {
                        line.state = State::Ended(End::Refused(words::BUSY.to_owned()));
                    }
                }
            }
            Err(error) => {
                self.kept_error = Some(error);
                if is_first {
                    self.end(End::Refused(words::NOT_KEPT.to_owned()));
                }
            }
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
        let (whose, counted) = (line.whose.clone(), line.counted);
        let well = end.is_none();
        if well {
            line.agreed.done(field);
        }
        if let (true, Some(whose), Goal::Set(_)) = (well, whose, self.goal) {
            // It may have rounded what it was told: that is still ours.
            let says = devices
                .iter()
                .find(|d| d.peripheral.id == id)
                .and_then(|d| current(d.settings.as_ref()?, field));
            if let Some(says) = says.filter(|s| **s != change.becomes) {
                self.owed.push(Edit::became(whose, says.clone()));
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
            self.is_back(vec![change.becomes]);
        }
    }
}
