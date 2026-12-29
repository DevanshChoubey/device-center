//! A mouse that takes a change only in a short visit in its special mode ([`crate::corsair_visits`]): one Corsair model, on its cable.
//!
//! Its settings are read in its own mode, as those of any other. The way back that is owed goes out before anything else is asked of it: at the
//! start, when it is plugged in again, before a change, every quarter of a minute until it is back, and once more when Device Center ends.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use dc_core::input::{InputField, InputSetting, LightZone};
use dc_core::more::More;
use dc_core::{Clock, DeviceId};
use dc_protocol::corsair_visit::{Change, Device, End, Frame, Property, Visit, device};
use dc_protocol::input::Model;
use dc_protocol::input::guard::Frame as Report;
use dc_transport::hid::serial_number;
use dc_transport::input::{HidError, InputBus, InputLink};

use super::check::ChangeNote;
use super::known::request;
use super::settings::{Desk, Lasts, NOT_NOW, STORES, allowed};
use super::{InputSnapshot, Known, POLL_OFF, RESCAN, Worker};
use crate::corsair_visits::{Ended, NotNow, Notes, Wire, With, run, settle};
use crate::headsets::special::{BUSY, JUST_WOKE, NO_NOTE, SpecialMode};
use crate::{ApiError, WriteOutcome};

/// How long until the way back is sent again.
const AGAIN: Duration = Duration::from_secs(15);

const NO_ANSWER: &str = "nothing was sent, because the mouse did not say what it has now";
const ANOTHER: &str = "nothing was sent, because another program has this mouse in Corsair's special mode. Close iCUE, OpenLinkHub or ckb-next, \
                       then try again";
const OWED: &str = "it may still be in Corsair's special mode. Unplug it and plug it in again if its buttons or lights behave oddly";

/// The device of the visit that `model` is, if it is one.
pub(super) fn visited(model: &Model) -> Option<Device> {
    device(model.vendor, model.product)
}

/// The open interface of the mouse.
struct Hand(Box<dyn InputLink>);

impl Wire for Hand {
    type Error = HidError;

    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let report =
            Report::of_corsair_visit(frame).map_err(|_| HidError::NotTheListedInterface)?;
        self.0.send(&report)
    }

    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
        // What waits is thrown away with the next report that is sent ([`InputLink::send`]).
        if limit.is_zero() {
            return Ok(None);
        }
        Ok(Some(self.0.fetch()?).filter(|report| !report.is_empty()))
    }
}

/// The change of the visit that `setting` is.
fn change_of(setting: &InputSetting) -> Option<Change> {
    if let InputSetting::Brightness(LightZone::Whole, percent) = setting {
        return Some(Change::Brightness(*percent));
    }
    if let InputSetting::More(More::StageInUse, stage) = setting {
        return u8::try_from(*stage).ok().map(Change::Stage);
    }
    None
}

/// What the number after a change says; `None` when the mouse did not say it, or another program set what cannot be chosen here.
fn value_of(now: &[(Property, u32)]) -> Option<InputSetting> {
    match now {
        [(Property::Brightness, tenths)] if tenths.checked_rem(10) == Some(0) => {
            let percent = u8::try_from(tenths.checked_div(10)?).ok()?;
            (percent <= 100).then_some(InputSetting::Brightness(LightZone::Whole, percent))
        }
        [(Property::Stage, stage)] => {
            let stage = u16::try_from(*stage).ok()?;
            Some(InputSetting::More(More::StageInUse, stage))
        }
        _ => None,
    }
}

/// Why a visit that ended so is no change at all; `None` when it was made, whatever came of it.
const fn refused(end: End) -> Option<&'static str> {
    match end {
        End::Confirmed | End::NotConfirmed | End::Back | End::Owed => None,
        End::NoAnswer => Some(NO_ANSWER),
        End::AnotherProgram => Some(ANOTHER),
        End::NoNote => Some(NO_NOTE),
    }
}

impl Known {
    /// Where it stands before anything was asked.
    pub(super) fn first_mode(model: &Model) -> SpecialMode {
        if visited(model).is_some() {
            SpecialMode::Before
        } else {
            SpecialMode::Never
        }
    }

    /// It was plugged in again: whether it is back is not known, and it is asked at once.
    pub(super) fn is_plugged_in_again(&mut self) {
        if self.special == SpecialMode::Owed {
            self.special = SpecialMode::StillOwed;
        }
    }

    /// How soon it is looked at again, when `next` is what its battery says.
    pub(super) fn look_again_in(&self, next: Option<Instant>) -> Option<Instant> {
        let soon = match self.special {
            SpecialMode::Owed | SpecialMode::StillOwed => AGAIN,
            SpecialMode::AnotherProgram => POLL_OFF,
            SpecialMode::Never
            | SpecialMode::Before
            | SpecialMode::Back
            | SpecialMode::JustWoke
            | SpecialMode::NoNote => return next,
        };
        let soon = Instant::now().checked_add(soon);
        next.map_or(soon, |next| soon.map(|soon| soon.min(next)))
    }

    /// Sends the way back when it is owed. Nothing is sent to a mouse that needs no visit.
    pub(super) fn settle_visit(
        &mut self,
        bus: &dyn InputBus,
        clock: &Clock,
        stop: &AtomicBool,
        notes: &Notes,
    ) {
        let Some(device) = visited(self.interface.model) else {
            return;
        };
        let serial = serial_number(&self.interface.identity);
        let with = With {
            device,
            serial: serial.as_deref(),
            notes,
            now: clock.now(),
            stop,
        };
        let interface = &self.interface;
        self.special = settle(self.special, with, || bus.open(interface).ok().map(Hand));
    }
}

impl Desk<'_> {
    fn settle_visit(&self, known: &mut Known, notes: &Notes) {
        known.settle_visit(self.bus, self.clock, self.stop(), notes);
    }

    fn go(
        &self,
        known: &Known,
        device: Device,
        change: Change,
        notes: &Notes,
    ) -> Result<Ended<HidError>, ApiError> {
        let visit = Visit::new(device, change).map_err(|_| ApiError::InvalidValue {
            what: "value for this mouse",
        })?;
        let serial = serial_number(&known.interface.identity);
        let with = With {
            device,
            serial: serial.as_deref(),
            notes,
            now: self.clock.now(),
            stop: self.stop(),
        };
        let link = self.bus.open(&known.interface);
        let mut hand = Hand(link.map_err(|_| ApiError::NotConnected)?);
        let ended = run(visit, &mut hand, with).map_err(|why| ApiError::Refused {
            reason: match why {
                NotNow::NoPlace => NO_NOTE,
                NotNow::Busy => BUSY,
            },
        })?;
        if let Some(error) = &ended.error {
            tracing::debug!(%error, "a visit was cut off");
        }
        Ok(ended)
    }

    /// Makes one change in a visit. The value counts only when the mouse says it in its own mode.
    fn visit(
        &self,
        known: &mut Known,
        slot: u8,
        setting: &InputSetting,
        notes: &Notes,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let device = visited(known.interface.model).ok_or(ApiError::NotConnected)?;
        let change = change_of(setting).ok_or(ApiError::Refused { reason: NOT_NOW })?;
        let field = setting.field();
        if let Some(reading) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.reading(field))
        {
            request(reading, setting, self.clock.now());
        }
        self.shared.publish(known);
        let ended = self.go(known, device, change, notes);
        let end = ended.as_ref().map(|e| e.end);
        known.special = match end {
            Ok(End::Owed) => SpecialMode::Owed,
            Ok(End::AnotherProgram) => SpecialMode::AnotherProgram,
            Ok(End::NoNote) => SpecialMode::NoNote,
            Ok(End::Confirmed | End::NotConfirmed | End::NoAnswer | End::Back) | Err(_) => {
                SpecialMode::Before
            }
        };
        known.next = known.look_again_in(known.next);
        let value = ended.as_ref().ok().and_then(|e| value_of(&e.now));
        let why = match end {
            Ok(end) => refused(end),
            Err(ApiError::Refused { reason }) => Some(*reason),
            Err(_) => Some(NO_ANSWER),
        };
        note.sent = Some(usize::from(why.is_none()));
        note.said(value.as_ref());
        self.settle(known, slot, setting, value.as_ref(), why);
        // Another stage is another DPI, and what it did not say is asked again.
        if why.is_none() && (value.is_none() || field != InputField::Brightness(LightZone::Whole)) {
            // The outcome of the change is known already; what is not read now is read with the page.
            let _ = self.read(known, slot);
        }
        self.shared.publish(known);
        let end = ended?.end;
        if let Some(reason) = refused(end) {
            return Err(ApiError::Refused { reason });
        }
        Ok(if end == End::Confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        })
    }
}

impl Worker {
    pub(super) fn needs_a_visit(&self, id: DeviceId) -> bool {
        let mut all = self.known.iter();
        all.any(|k| k.special != SpecialMode::Never && k.find(id).is_some())
    }

    /// Notices that the computer slept.
    pub(super) fn look_at_the_clocks(&mut self) {
        let rest = if self.open { RESCAN } else { POLL_OFF };
        #[cfg(any(test, feature = "testing"))]
        let rest = if super::talk::QUICK.get() {
            Duration::from_mins(60)
        } else {
            rest
        };
        let at = Instant::now();
        self.wakes.look(at, self.clock.now(), rest);
        let woke = self.wakes.just_now(at);
        for known in &mut self.known {
            known.special = known.special.after_waking(woke);
        }
        if self.known.iter().any(|k| k.special != SpecialMode::Never) {
            self.wakes.remember(at);
        }
    }

    /// Once more while Device Center ends.
    pub(super) fn last_way_back(&mut self) {
        let notes = self.visits.clone();
        let owed = |k: &&Known| {
            let owes = matches!(k.special, SpecialMode::Owed | SpecialMode::StillOwed);
            k.plugged && owes
        };
        let first = |k: &Known| k.snapshots.values().next().map(|s| s.peripheral.id);
        let all: Vec<DeviceId> = self.known.iter().filter(owed).filter_map(first).collect();
        for id in all {
            if let Ok((desk, known)) = self.at(id) {
                desk.settle_visit(known, &notes);
            }
        }
    }

    /// A change of a mouse that needs a visit for it.
    pub(super) fn set_in_visit(
        &mut self,
        id: DeviceId,
        setting: &InputSetting,
        lasts: Lasts,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let reason = |reason| Err(ApiError::Refused { reason });
        // Nothing but a person's own hand starts a visit: no game and no program in front.
        if lasts == Lasts::UntilNoPower {
            return reason(STORES);
        }
        self.look_at_the_clocks();
        let woke = self.wakes.just_now(Instant::now());
        let notes = self.visits.clone();
        let (desk, known) = self.at(id)?;
        desk.settle_visit(known, &notes);
        desk.shared.publish(known);
        match known.special {
            _ if woke => return reason(JUST_WOKE),
            SpecialMode::Owed | SpecialMode::StillOwed => return reason(OWED),
            SpecialMode::NoNote => return reason(NO_NOTE),
            SpecialMode::Never
            | SpecialMode::Before
            | SpecialMode::Back
            | SpecialMode::AnotherProgram
            | SpecialMode::JustWoke => {}
        }
        let slot = desk.awake(known, id)?;
        if !known.read.get(&slot).is_some_and(|r| r.is_fresh(&desk)) {
            desk.read(known, slot)?;
        }
        if let Some(read) = known.read.get(&slot) {
            allowed(read.offers(), setting, known.interface.model)?;
        }
        desk.visit(known, slot, setting, &notes, note)
    }
}

impl InputSnapshot {
    /// What is to be said of Corsair's special mode, of the one mouse that takes a change only there.
    #[must_use]
    pub const fn about_its_special_mode(&self) -> Option<&'static str> {
        match self.special {
            SpecialMode::Never => None,
            SpecialMode::Before | SpecialMode::NoNote => Some(
                "This mouse takes a change only in a special mode of Corsair's, for a moment. Its lights and stored buttons may pause. Others have \
                 changed these settings on this model, but nobody has yet with Device Center.",
            ),
            SpecialMode::Owed => Some(
                "It may still be in Corsair's special mode. Unplug it and plug it in again if its buttons or lights behave oddly.",
            ),
            SpecialMode::StillOwed => Some(
                "It is plugged in again and still in Corsair's special mode. Its battery can keep it running without the cable.",
            ),
            SpecialMode::Back => {
                Some("It was left in Corsair's special mode, and is back in its own mode.")
            }
            SpecialMode::AnotherProgram => Some(
                "Another program has it in Corsair's special mode. Close iCUE, OpenLinkHub or ckb-next to change it here.",
            ),
            SpecialMode::JustWoke => {
                Some("This computer may have just woken up. Changes are on again in half a minute.")
            }
        }
    }
}
