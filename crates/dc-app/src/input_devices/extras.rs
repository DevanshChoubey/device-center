//! The settings of a kind of their own, as the hub holds them: they are read once when the page of a device opens, and changed one at a
//! time.

use std::collections::BTreeMap;

use dc_api::input_devices::{Extras, InputState};
use dc_api::{ApiError, WriteOutcome};
use dc_core::DeviceId;

use super::Shown;
use super::{Answer, InputHub};
use crate::view::input::extras::{ExtraAsk, ExtraState, LeaveStep, place_here};

type Ended = (ExtraAsk, Result<WriteOutcome, ApiError>);

#[derive(Default)]
pub(super) struct ExtraDesk {
    /// The device whose page is open and which was asked.
    read: Option<(DeviceId, Option<Answer<()>>)>,
    asked: Option<(DeviceId, ExtraAsk, Answer<WriteOutcome>)>,
    ended: BTreeMap<DeviceId, Ended>,
    /// The dialog "Switch to computer …?" that is open: which device, and to which place.
    pub(super) leaving: Option<(DeviceId, u8)>,
    left: Option<(DeviceId, u8, Answer<()>)>,
    /// Why one is still here.
    stayed: BTreeMap<DeviceId, (u8, String)>,
}

impl InputHub {
    /// What a device has of them.
    #[must_use]
    pub fn extras(&self, id: DeviceId) -> Option<Extras> {
        self.service.as_ref()?.extras(id)
    }

    /// How a change of them stands.
    #[must_use]
    pub fn extra_state(&self, id: DeviceId) -> ExtraState<'_> {
        let asked = self.extra.asked.as_ref();
        let on = self.get(id).is_some_and(|s| s.state == InputState::On);
        ExtraState {
            waits: asked.filter(|a| a.0 == id).map(|a| a.1),
            ended: self.extra.ended.get(&id).map(|(ask, end)| (*ask, end)),
            leaving: (self.extra.left.as_ref())
                .filter(|l| l.0 == id)
                .map(|l| l.1),
            stayed: (self.extra.stayed.get(&id)).map(|(to, why)| (*to, why.as_str())),
            free: on && !self.busy(id) && self.extra.left.is_none(),
        }
    }

    /// The device of the open dialog, and the place it would go to.
    #[must_use]
    pub fn leave_dialog(&self) -> Option<(&Shown, u8)> {
        let (id, to) = self.extra.leaving?;
        let free = self.extra_state(id).free;
        Some((self.get(id).filter(|_| free)?, to))
    }

    /// The place of this computer, as the device said it.
    #[must_use]
    pub fn place_here(&self, id: DeviceId) -> Option<u8> {
        place_here(&self.extras(id)?)
    }

    pub(crate) fn apply_leave(&mut self, id: DeviceId, step: LeaveStep) {
        match step {
            LeaveStep::Ask(to) => self.extra.leaving = Some((id, to)),
            LeaveStep::Go(to) => {
                let open = self.leave_dialog().is_some_and(|(_, at)| at == to);
                self.extra.stayed.remove(&id);
                if let Some(service) = self.service.as_ref().filter(|_| open) {
                    self.extra.left = Some((id, to, service.send_to_computer(id, to)));
                }
                self.extra.leaving = None;
            }
        }
    }

    /// Takes the answer of one that was sent away. Returns whether anything changed.
    pub(super) fn poll_leaving(&mut self) -> bool {
        let closes = self.extra.leaving.is_some() && self.leave_dialog().is_none();
        if closes {
            self.extra.leaving = None;
        }
        let end =
            (self.extra.left.as_ref()).and_then(|(id, to, answer)| Some((*id, *to, answer()?)));
        let Some((id, to, end)) = end else {
            return closes;
        };
        self.extra.left = None;
        if let Err(error) = end {
            self.extra.stayed.insert(id, (to, error.to_string()));
        }
        true
    }

    pub(crate) fn ask_extra(&mut self, id: DeviceId, ask: ExtraAsk) {
        if self.extra.asked.is_some() {
            return;
        }
        self.extra.ended.remove(&id);
        if let Some(service) = &self.service {
            let answer = service.ask_extra(id, ask);
            self.extra.asked = Some((id, ask, answer));
        }
    }

    /// Asks the device whose page is open, once, and takes the answers that came. Returns whether anything changed.
    pub(super) fn poll_extras(&mut self) -> bool {
        let mut changed = false;
        if let Some((id, ask, end)) =
            (self.extra.asked.as_ref()).and_then(|(id, ask, answer)| Some((*id, *ask, answer()?)))
        {
            self.extra.asked = None;
            self.extra.ended.insert(id, (ask, end));
            // What it has now nobody knows: ask again.
            if self.extras(id).is_none() {
                self.extra.read = None;
            }
            changed = true;
        }
        let answered = |read: &Option<Answer<()>>| read.as_ref().is_some_and(|a| a().is_some());
        if let Some((_, read)) = self.extra.read.as_mut().filter(|(_, r)| answered(r)) {
            *read = None;
            changed = true;
        }
        // After its settings, so that the page is there first.
        let open = self.open.as_ref().filter(|o| o.on);
        let open = open.filter(|o| o.settings.waits.is_none() && o.settings.asked.is_some());
        let is_read = |id| self.extra.read.as_ref().is_some_and(|(of, _)| *of == id);
        if let Some(id) = open.map(|o| o.id).filter(|id| !is_read(*id)) {
            self.extra.ended.remove(&id);
            let read = self.service.as_ref().map(|s| s.read_extras(id));
            self.extra.read = Some((id, read));
        } else if self.open.is_none() {
            // The next time the page opens it is asked again.
            self.extra.read = None;
        }
        changed
    }
}
