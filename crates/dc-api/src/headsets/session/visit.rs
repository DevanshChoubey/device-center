//! A headset that takes a change only in a short visit in its special mode ([`crate::corsair_visits`]): one Corsair model.
//!
//! Its settings are read in its own mode, once when it is switched on and after a change.

use std::time::Duration;

use dc_core::Freshness;
use dc_protocol::corsair_visit::{Change, Device, End, Frame, Property, Visit, device};
use dc_protocol::headsets::guard::Frame as Report;
use dc_protocol::headsets::models::{Extra, Model};
use dc_transport::hid::{HidError, serial_number};

use super::super::special::{self, SpecialMode};
use super::super::{HeadsetSetting, HeadsetSnapshot};
use super::{Fault, Session, Talk, fail, observe, out_of_range};
use crate::corsair_visits::{Ended, NotNow, Notes, Wire, With, is_in_its_own_mode, read, run};
use crate::{ApiError, WriteOutcome};

/// The device of the visit that `model` is, if it is one.
pub(in crate::headsets) fn visited(model: &Model) -> Option<Device> {
    match model.products {
        [product] => device(model.vendor, *product),
        _ => None,
    }
}

impl Wire for Talk<'_> {
    type Error = HidError;

    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.link.write(&Report::of_visit(frame))
    }

    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
        self.link.read(limit)
    }
}

/// `value` in steps of `step`, up to `most`; what is between two steps is one of `of` that it cannot have here.
fn steps(of: &'static str, value: u32, step: u32, most: u8) -> Result<u8, Fault> {
    let odd = || out_of_range(of, u8::MAX);
    if value.checked_rem(step) != Some(0) {
        return Err(odd());
    }
    let steps = value.checked_div(step).and_then(|v| u8::try_from(v).ok());
    steps.filter(|v| *v <= most).ok_or_else(odd)
}

impl Talk<'_> {
    fn number(&mut self, property: Property) -> Result<u32, Fault> {
        let device = visited(self.model).ok_or(Fault::Missing)?;
        read(self, device, property)?.ok_or(Fault::NoReply)
    }

    pub(super) fn visited_sidetone(&mut self) -> Result<u8, Fault> {
        if self.number(Property::SidetoneOn)? == 0 {
            return Ok(0);
        }
        let level = self.number(Property::SidetoneLevel)?;
        // Another program can set steps of a tenth.
        steps("sidetone level", level, 10, 100)
    }

    pub(super) fn visited_power_off(&mut self) -> Result<u8, Fault> {
        if self.number(Property::TimerOn)? == 0 {
            return Ok(0);
        }
        let time = self.number(Property::Timer)?;
        steps("power-off time", time, 60_000, u8::MAX)
    }

    pub(super) fn visited_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if what != Extra::LightLevel {
            return Err(Fault::Missing);
        }
        let level = self.number(Property::Brightness)?;
        steps("brightness", level, 10, 100)
    }
}

/// The change of the visit that `setting` is.
const fn change_of(setting: HeadsetSetting) -> Option<Change> {
    match setting {
        HeadsetSetting::Sidetone(level) => Some(Change::Sidetone(level)),
        HeadsetSetting::PowerOff(minutes) => Some(Change::PowerOff(minutes)),
        HeadsetSetting::Extra(Extra::LightLevel, value) => Some(Change::Brightness(value)),
        HeadsetSetting::Extra(..) | HeadsetSetting::Equalizer(_) => None,
    }
}

/// What the numbers after a change come to; `None` when they do not say it.
fn value_of(now: &[(Property, u32)]) -> Option<u8> {
    let whole = |value: u32, step, most| steps("setting", value, step, most).ok();
    match now {
        [(Property::SidetoneOn | Property::TimerOn, 0)] => Some(0),
        [(Property::Brightness, value)]
        | [(Property::SidetoneOn, _), (Property::SidetoneLevel, value)] => whole(*value, 10, 100),
        [(Property::TimerOn, _), (Property::Timer, value)] => whole(*value, 60_000, u8::MAX),
        _ => None,
    }
}

const fn not_now(why: NotNow) -> &'static str {
    match why {
        NotNow::NoPlace => special::NO_NOTE,
        NotNow::Busy => special::BUSY,
    }
}

impl Session<'_> {
    fn go(&self, visit: Visit, device: Device, notes: &Notes) -> Result<Ended<HidError>, ApiError> {
        let serial = serial_number(&self.dongle.identity);
        let with = With {
            device,
            serial: serial.as_deref(),
            notes,
            now: self.now(),
            stop: self.stop,
        };
        let mut talk = self.open().map_err(|_| ApiError::NotConnected)?;
        let ended = run(visit, &mut talk, with).map_err(|why| ApiError::Refused {
            reason: not_now(why),
        })?;
        if let Some(error) = &ended.error {
            tracing::debug!(%error, "a visit was cut off");
        }
        Ok(ended)
    }

    /// Whether the headset says that it is in its own mode.
    fn is_back(&self, device: Device) -> bool {
        let asked = self.open();
        asked.is_ok_and(|mut talk| is_in_its_own_mode(&mut talk, device) == Ok(Some(true)))
    }

    /// Sends the way back when it is owed. Afterwards the headset has its own mode, or [`SpecialMode::Owed`].
    pub(in crate::headsets) fn settle_visit(&self, s: &mut HeadsetSnapshot, notes: &Notes) {
        let Some(device) = visited(self.dongle.model) else {
            return;
        };
        let serial = serial_number(&self.dongle.identity);
        let before = s.special;
        s.special = match notes.owes(device, serial.as_deref(), self.now()) {
            _ if !notes.have_a_place() => SpecialMode::NoNote,
            Err(_) => SpecialMode::NoNote,
            Ok(false) => match before {
                SpecialMode::AnotherProgram if !self.is_back(device) => before,
                SpecialMode::Back => before,
                SpecialMode::Never
                | SpecialMode::Before
                | SpecialMode::AnotherProgram
                | SpecialMode::Owed
                | SpecialMode::NoNote
                | SpecialMode::JustWoke => SpecialMode::Before,
            },
            Ok(true) => match self
                .go(Visit::way_back(device), device, notes)
                .map(|ended| ended.end)
            {
                Ok(End::Back) => SpecialMode::Back,
                Ok(
                    End::Confirmed
                    | End::NotConfirmed
                    | End::NoAnswer
                    | End::AnotherProgram
                    | End::NoNote
                    | End::Owed,
                )
                | Err(_) => SpecialMode::Owed,
            },
        };
    }

    /// Makes a change in a visit. The value counts only when the headset says it in its own mode.
    pub(in crate::headsets) fn visit(
        &self,
        s: &mut HeadsetSnapshot,
        setting: HeadsetSetting,
        notes: &Notes,
    ) -> Result<WriteOutcome, ApiError> {
        let refused = |reason| Err(ApiError::Refused { reason });
        let device = visited(self.dongle.model).ok_or(ApiError::NotConnected)?;
        let change = change_of(setting).ok_or(ApiError::NotConnected)?;
        let visit = Visit::new(device, change).map_err(|_| ApiError::InvalidValue {
            what: "value for this headset",
        })?;
        let ended = self.go(visit, device, notes);
        let said = ended.as_ref().ok().and_then(|e| value_of(&e.now));
        let end = ended.map(|e| e.end);
        let requested = setting.value();
        let now = self.now();
        let Some(reading) = setting.reading_of(s) else {
            return refused(super::NOT_THERE);
        };
        // Also what it has in place of what was asked for, where it said it.
        if let Some(value) = said {
            observe(reading, value, Freshness::Snapshot { read_at: now });
        } else {
            fail(reading, requested);
        }
        s.special = match end {
            Ok(End::Owed) => SpecialMode::Owed,
            Ok(End::AnotherProgram) => SpecialMode::AnotherProgram,
            Ok(End::Confirmed | End::NotConfirmed | End::NoAnswer | End::NoNote | End::Back)
            | Err(_) => SpecialMode::Before,
        };
        match end? {
            End::Confirmed => Ok(WriteOutcome::Confirmed),
            End::NotConfirmed | End::Back | End::Owed => Ok(WriteOutcome::NotConfirmed),
            End::NoAnswer => refused(special::NO_ANSWER),
            End::AnotherProgram => refused(special::ANOTHER),
            End::NoNote => refused(special::NO_NOTE),
        }
    }
}
