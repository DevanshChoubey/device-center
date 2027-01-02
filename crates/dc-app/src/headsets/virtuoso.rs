//! Tickets and confirmation of the Corsair headsets that change settings in a short visit in software mode. Device values come from the headset service.

use std::collections::BTreeMap;

use dc_api::headsets::{HeadsetSnapshot, Headsets, VirtuosoSetting, VirtuosoState};
use dc_api::{ApiError, Ticket, WriteOutcome};
use dc_core::DeviceId;

/// A user action for such a headset's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtuosoIntent {
    /// Ask the user to take the headset off before applying the requested value.
    Ask(DeviceId, VirtuosoSetting, u8),
    /// The user confirmed the change in the dialog.
    Confirm,
    /// Restore normal operation after a settings change was interrupted.
    Restore(DeviceId),
}

enum Pending {
    Change(Ticket<WriteOutcome>),
    Restore(Ticket<()>),
}

#[derive(Default)]
pub(crate) struct VirtuosoHub {
    states: BTreeMap<DeviceId, VirtuosoState>,
    pending: BTreeMap<DeviceId, Pending>,
    finished: BTreeMap<DeviceId, Result<(), ApiError>>,
    dialog: Option<(DeviceId, VirtuosoSetting, u8)>,
}

impl VirtuosoHub {
    pub(crate) fn state(&self, id: DeviceId) -> Option<&VirtuosoState> {
        self.states.get(&id)
    }

    pub(crate) fn waiting(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(crate) fn pending(&self, id: DeviceId) -> bool {
        self.pending.contains_key(&id)
    }

    pub(crate) fn result(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        self.finished.get(&id)
    }

    pub(crate) fn dialog(&self) -> Option<(DeviceId, VirtuosoSetting, u8)> {
        self.dialog
    }

    pub(crate) fn cancel(&mut self) {
        self.dialog = None;
    }

    pub(crate) fn apply(&mut self, service: &Headsets, intent: VirtuosoIntent) {
        match intent {
            VirtuosoIntent::Ask(id, setting, value) if self.can_set(id, setting) => {
                self.dialog = Some((id, setting, value));
            }
            VirtuosoIntent::Confirm => {
                if let Some((id, setting, value)) = self
                    .dialog
                    .take()
                    .filter(|(id, setting, _)| self.can_set(*id, *setting))
                {
                    self.finished.remove(&id);
                    let ticket = service.set_virtuoso(&id, setting, value);
                    self.pending.insert(id, Pending::Change(ticket));
                }
            }
            VirtuosoIntent::Restore(id)
                if !self.pending(id) && self.state(id).is_some_and(|s| s.recovery_pending) =>
            {
                self.finished.remove(&id);
                let ticket = service.restore_virtuoso(&id);
                self.pending.insert(id, Pending::Restore(ticket));
            }
            VirtuosoIntent::Ask(..) | VirtuosoIntent::Restore(_) => {}
        }
    }

    fn can_set(&self, id: DeviceId, setting: VirtuosoSetting) -> bool {
        !self.pending(id)
            && self.state(id).is_some_and(|s| {
                !s.recovery_pending
                    && s.read_at.is_some()
                    && s.offers(setting)
                    && match setting {
                        VirtuosoSetting::Sidetone => s.sidetone.is_some(),
                        VirtuosoSetting::PowerOff => s.power_off.is_some(),
                        VirtuosoSetting::Brightness => s.brightness.is_some(),
                    }
            })
    }

    pub(crate) fn poll(&mut self, service: &Headsets, list: &[HeadsetSnapshot]) -> bool {
        let mut changed = false;
        let finished = &mut self.finished;
        self.pending.retain(|id, pending| {
            let result = match pending {
                Pending::Change(ticket) => ticket.poll().map(|answer| {
                    answer.and_then(|outcome| match outcome {
                        WriteOutcome::Confirmed => Ok(()),
                        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => {
                            Err(ApiError::Refused {
                                reason: "The headset did not confirm the requested value.",
                            })
                        }
                    })
                }),
                Pending::Restore(ticket) => ticket.poll(),
            };
            if let Some(result) = result {
                finished.insert(*id, result);
                changed = true;
                return false;
            }
            true
        });
        let states: BTreeMap<_, _> = list
            .iter()
            .filter_map(|s| {
                let id = s.peripheral.id;
                service.virtuoso(&id).map(|xt| (id, xt))
            })
            .collect();
        changed |= states != self.states;
        self.states = states;
        self.finished.retain(|id, _| self.states.contains_key(id));
        if self
            .dialog
            .is_some_and(|(id, setting, _)| !self.can_set(id, setting))
        {
            self.dialog = None;
            changed = true;
        }
        changed
    }
}
