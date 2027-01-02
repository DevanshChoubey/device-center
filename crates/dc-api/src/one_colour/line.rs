//! One device of a run: what it still gets, and how it ended.

use std::collections::VecDeque;

use dc_core::{DeviceId, Timestamp};

use super::kept::Whose;
use super::plan::{Change, Losses, away, current};
use super::run::Goal;
use super::words;
use crate::ApiError;
use crate::input_devices::{
    InputField, InputSetting, InputSnapshot, InputState, NO_ANSWER, NOT_SENT,
};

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
    /// It was told, at this time, and never says whether it did it.
    Sent(Timestamp),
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
            | Self::Sent(_)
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
            Self::Sent(_) => "Sent",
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
    pub(super) agreed: Losses,
    /// What something else set on it that the person saw, and agreed to undo.
    pub(super) seen: Vec<InputSetting>,
    /// Changes still to send.
    pub(super) left: VecDeque<Change>,
    /// The first of them is on disk; whether that made a new entry.
    pub(super) noted: Option<bool>,
    /// The worst that came so far.
    pub(super) worst: Option<End>,
    /// Which device it was when it was read, and in which of its stored profiles.
    pub(super) whose: Option<Whose>,
    pub(super) counted: bool,
    /// Nothing more is sent to it: the person chose something else.
    pub(super) cut: bool,
    /// It never says what its lights show: it is only told.
    pub(super) told: bool,
    /// What it said of each setting in `done` when that was so.
    pub(super) says: Vec<InputSetting>,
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

    /// The same, with when it was sent to a device that never confirms it; `time` says that as this front end does.
    #[must_use]
    pub fn outcome_at(&self, goal: Goal, time: impl Fn(Timestamp) -> String) -> Option<String> {
        let text = self.outcome(goal)?;
        Some(match (self.sent_at(), goal) {
            (None, _) => text,
            (Some(at), Goal::Set(_)) => format!("Sent {}. {text}", time(at)),
            (Some(at), Goal::Back) => format!("{text}. Sent {}", time(at)),
        })
    }

    /// When it was told, for a device that never says whether it did it.
    #[must_use]
    pub const fn sent_at(&self) -> Option<Timestamp> {
        if let State::Ended(End::Sent(at)) = self.state {
            Some(at)
        } else {
            None
        }
    }

    /// Whether it has what was asked for.
    #[must_use]
    pub fn is_well(&self) -> bool {
        matches!(&self.state, State::Ended(end) if end.is_well())
    }

    /// Whether trying again can do something: it failed, and it was not left out for a reason of its own.
    pub(super) fn can_again(&self) -> bool {
        match &self.state {
            State::Ended(end) => match end {
                End::Confirmed | End::Already | End::Sent(_) | End::LeftOut(_) => false,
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

/// What the newest snapshot says against a change that was worked out a moment ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Still {
    /// It is as it was read.
    So,
    /// The device is asleep or out of reach. It is not asked: it can have changed when it wakes.
    Away,
    /// This setting is another one now.
    Changed,
    /// It uses another stored profile, or was away in between: all that was read is old.
    Old,
}

impl Line {
    /// Whether what `change` was made from still holds.
    pub(super) fn still(&self, change: &Change, devices: &[InputSnapshot]) -> Still {
        let device = devices.iter().find(|d| d.peripheral.id == self.id);
        let Some(device) = device.filter(|d| away(&d.state).is_none()) else {
            return Still::Away;
        };
        let now = device.settings.as_ref();
        let now = now.and_then(|s| current(s, change.becomes.field()));
        if self.whose.as_ref() != Some(&Whose::of(device)) || now.is_none() && change.saw.is_some()
        {
            Still::Old
        } else if now == change.saw.as_ref() {
            Still::So
        } else {
            Still::Changed
        }
    }

    /// A light that does not take its colour is not made brighter either.
    pub(super) fn drop_brightness_of(&mut self, field: InputField) {
        if let InputField::Light(zone) = field {
            self.left
                .retain(|c| c.becomes.field() != InputField::Brightness(zone));
        }
    }

    /// Takes out of `done` what the device said otherwise by now: something else came after it. Whether there was such. Of
    /// one that sleeps the last that it said counts.
    pub(super) fn undone(&mut self, devices: &[InputSnapshot]) -> bool {
        let device = devices.iter().find(|d| d.peripheral.id == self.id);
        let Some(settings) = device.and_then(|d| Some((d, d.settings.as_ref()?))) else {
            return false;
        };
        let (device, settings) = settings;
        // Its lights are those of another stored profile now.
        if away(&device.state).is_none() && self.whose.as_ref() != Some(&Whose::of(device)) {
            self.done.clear();
            return !self.says.is_empty();
        }
        let last = |field| Some(settings.values.get(&field)?.value()?.shown());
        let other = |s: &&InputSetting| last(s.field()).is_some_and(|n| n != *s);
        let undone: Vec<InputField> = self
            .says
            .iter()
            .filter(other)
            .map(InputSetting::field)
            .collect();
        self.done.retain(|f| !undone.contains(f));
        !undone.is_empty()
    }
}

/// Whether the device is not plugged in any more.
pub(super) fn is_gone(id: DeviceId, devices: &[InputSnapshot]) -> bool {
    let device = devices.iter().find(|d| d.peripheral.id == id);
    device.is_none_or(|d| d.state == InputState::Unplugged)
}

/// How an error of a device ends its line.
pub(super) fn ended(error: &ApiError, gone: bool) -> End {
    if gone {
        return End::Unplugged;
    }
    let silent = match error {
        ApiError::NotConnected | ApiError::DeviceUnknown => true,
        ApiError::Refused { reason } => [NO_ANSWER, NOT_SENT].contains(reason),
        ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::TimerNotOurs { .. }
        | ApiError::ChangedMore { .. }
        | ApiError::SentInPart
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::BluetoothOff
        | ApiError::NoBluetoothAdapter
        | ApiError::BluetoothServiceGone
        | ApiError::PermissionDenied
        | ApiError::TooManyRequests
        | ApiError::NotSupported { .. }
        | ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::CorsairCoolingDown { .. }
        | ApiError::CorsairWakeUnavailable
        | ApiError::Shutdown => false,
    };
    if silent {
        End::NoAnswer
    } else {
        // It says itself what is the matter.
        End::Refused(error.to_string())
    }
}
