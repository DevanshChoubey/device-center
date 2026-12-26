//! The settings of a kind of their own, as the hub holds them: they are read once when the page of a device opens, and changed one at a
//! time.

use std::collections::BTreeMap;

use dc_api::input_devices::{Extras, InputState};
use dc_api::{ApiError, WriteOutcome};
use dc_core::DeviceId;

use super::{Answer, InputHub};
use crate::view::input::extras::{ExtraAsk, ExtraState};

type Ended = (ExtraAsk, Result<WriteOutcome, ApiError>);

#[derive(Default)]
pub(super) struct ExtraDesk {
    /// The device whose page is open and which was asked.
    read: Option<(DeviceId, Option<Answer<()>>)>,
    asked: Option<(DeviceId, ExtraAsk, Answer<WriteOutcome>)>,
    ended: BTreeMap<DeviceId, Ended>,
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
            free: on && !self.busy(id),
        }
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
