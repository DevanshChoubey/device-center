//! "Send" and keeping, as the hub holds them: what is on its way, and what did not go well. What was sent last, the service knows.

use std::collections::BTreeMap;

use dc_api::ApiError;
use dc_api::input_devices::{Sending, SentNote};
use dc_core::DeviceId;

use super::{Answer, InputHub, Shown};
use crate::view::input::unread::{UnreadIntent, UnreadState};

#[derive(Default)]
pub(super) struct UnreadDesk {
    asked: BTreeMap<DeviceId, (Sending, Answer<SentNote>)>,
    failed: BTreeMap<DeviceId, (Sending, String)>,
    /// The device whose dialog "Keep what the mouse has now?" is open.
    pub(super) keeping: Option<DeviceId>,
}

impl InputHub {
    /// What its rows show.
    #[must_use]
    pub fn unread_state(&self, id: DeviceId) -> UnreadState<'_> {
        let service = self.service.as_ref();
        UnreadState {
            waits: self.unread.asked.get(&id).map(|a| a.0),
            failed: (self.unread.failed.get(&id)).map(|(what, why)| (*what, why.as_str())),
            last: service.and_then(|s| s.last_sent(id)),
            can_keep: service.is_some_and(|s| s.can_keep(id)),
        }
    }

    /// The device of the open dialog, while it can keep what it has.
    #[must_use]
    pub fn keep_dialog(&self) -> Option<&Shown> {
        let device = self.get(self.unread.keeping?)?;
        let can = self.unread_state(device.peripheral.id).can_keep;
        can.then_some(device)
    }

    pub(crate) fn apply_unread(&mut self, id: DeviceId, step: UnreadIntent) {
        match step {
            UnreadIntent::Send(what) => self.send_unread(id, what),
            UnreadIntent::AskKeep => self.unread.keeping = Some(id),
            UnreadIntent::Keep => {
                if self.keep_dialog().is_some() {
                    self.send_unread(id, Sending::Keep);
                }
                self.unread.keeping = None;
            }
        }
    }

    fn send_unread(&mut self, id: DeviceId, what: Sending) {
        if self.unread.asked.contains_key(&id) {
            return;
        }
        self.unread.failed.remove(&id);
        if let Some(service) = &self.service {
            let answer = service.send_unread(id, what);
            self.unread.asked.insert(id, (what, answer));
        } else {
            let why = ApiError::NotConnected.to_string();
            self.unread.failed.insert(id, (what, why));
        }
    }

    /// Takes the answers that came. Returns whether anything changed.
    pub(super) fn poll_unread(&mut self) -> bool {
        let mut changed = false;
        let failed = &mut self.unread.failed;
        self.unread.asked.retain(|id, (what, answer)| {
            let Some(end) = answer() else { return true };
            if let Err(error) = end {
                failed.insert(*id, (*what, error.to_string()));
            }
            changed = true;
            false
        });
        if self.unread.keeping.is_some() && self.keep_dialog().is_none() {
            self.unread.keeping = None;
            changed = true;
        }
        changed
    }
}
