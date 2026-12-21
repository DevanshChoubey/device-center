//! Find my earbuds in flight, for every brand this app rings: the open confirmation, one ticket per
//! device for a start and one for a stop, and the last of them that was refused.
//!
//! A start is a sensitive action (rule A4): it takes the [`Confirmation`] made when the dialog
//! opened, once. What the earbuds may be doing is in the device's snapshot
//! ([`DeviceSnapshot::find_sound`](dc_api::DeviceSnapshot::find_sound)), through a lost link too, so
//! a way to stop the sound is always on the page; this type only keeps what the snapshot has no
//! place for. It is apart from [`Writes`](crate::writes::Writes) so a stop is never refused because
//! a change of a setting still waits. Nothing is ever sent again but by the user's own click.

use std::collections::BTreeMap;

use dc_api::oppo::FindAction;
use dc_api::{ApiError, Confirmation, DeviceManager, FindSound, Setting, Ticket, WriteOutcome};
use dc_core::{DeviceId, Timestamp};

/// The find-my-earbuds dialog, and the starts and stops of every device.
#[derive(Default)]
pub struct Finds {
    dialog: Option<(DeviceId, Confirmation)>,
    starts: BTreeMap<DeviceId, Ticket<WriteOutcome>>,
    stops: BTreeMap<DeviceId, Ticket<WriteOutcome>>,
    refusals: BTreeMap<DeviceId, (FindAction, ApiError)>,
}

/// What of one device's sound was asked for and not answered, and what was refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindAsk {
    /// A start has not been answered.
    pub starting: bool,
    /// A stop has not been answered.
    pub stopping: bool,
    /// The last start or stop that was refused or not sent, and why.
    pub refused: Option<(FindAction, ApiError)>,
}

/// What is known of the sound on earbuds that answer a start (the OPPO family).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    /// A start waits for the earbuds.
    Starting,
    /// They acknowledged the start at this time: they should be ringing.
    Started(Timestamp),
    /// They did not acknowledge the start: they may or may not be ringing.
    StartNotConfirmed,
    /// A stop waits for them. The time they acknowledged the start, if they did.
    Stopping(Option<Timestamp>),
    /// They did not acknowledge the stop: they may still be ringing.
    StopNotConfirmed,
    /// The link dropped while they may have been ringing.
    LinkLost,
}

impl Ring {
    /// What the snapshot and what was asked for here say; `None` when nothing may be ringing.
    pub fn of(sound: FindSound, ask: &FindAsk) -> Option<Self> {
        let accepted = match sound {
            FindSound::Quiet => return ask.starting.then_some(Self::Starting),
            FindSound::Accepted { at } => Some(at),
            FindSound::Stopping {
                sent_at,
                accepted: true,
            } => Some(sent_at),
            FindSound::Starting { .. }
            | FindSound::Sent { .. }
            | FindSound::Stopping { .. }
            | FindSound::StopNotConfirmed { .. }
            | FindSound::LinkEnded { .. } => None,
        };
        if ask.stopping {
            return Some(Self::Stopping(accepted));
        }
        if matches!(ask.refused, Some((FindAction::Stop, _))) {
            return Some(Self::StopNotConfirmed);
        }
        match sound {
            FindSound::Quiet => None,
            FindSound::Starting { .. } => Some(Self::Starting),
            FindSound::Accepted { at } => Some(Self::Started(at)),
            FindSound::Sent { .. } => Some(Self::StartNotConfirmed),
            FindSound::Stopping { .. } => Some(Self::Stopping(accepted)),
            FindSound::StopNotConfirmed { .. } => Some(Self::StopNotConfirmed),
            FindSound::LinkEnded { .. } => Some(Self::LinkLost),
        }
    }
}

impl Finds {
    /// No dialog, and nothing asked for.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the dialog for `id` with the confirmation made for it. Refused (`false`) while one is
    /// open or a start or a stop of the device has not been answered. The caller opens none over a
    /// sound that may go on.
    pub fn open(&mut self, id: DeviceId, confirmation: Confirmation) -> bool {
        if self.dialog.is_some() || self.waits(id) {
            return false;
        }
        self.dialog = Some((id, confirmation));
        true
    }

    fn waits(&self, id: DeviceId) -> bool {
        self.starts.contains_key(&id) || self.stops.contains_key(&id)
    }

    /// The device the open dialog is for.
    pub fn dialog(&self) -> Option<DeviceId> {
        self.dialog.as_ref().map(|(id, _)| *id)
    }

    /// Closes the dialog and sends nothing.
    pub fn cancel(&mut self) {
        self.dialog = None;
    }

    /// Confirms the open dialog: one start, with its confirmation. `false`, with nothing sent, when
    /// no dialog is open, and while a start or a stop of its device has not been answered. Without
    /// a manager the start is refused.
    pub fn confirm(&mut self, manager: Option<&DeviceManager>) -> bool {
        let Some((id, confirmation)) = self.dialog.take() else {
            return false;
        };
        let Some(manager) = manager else {
            self.refusals
                .insert(id, (FindAction::Start, ApiError::NotConnected));
            return false;
        };
        if self.waits(id) {
            return false;
        }
        self.refusals.remove(&id);
        self.starts
            .insert(id, manager.find_earbuds(&id, confirmation));
        true
    }

    /// Sends one stop, `stop`, at any time: also while an earlier one has not been answered, whose
    /// answer is then only in the snapshot. Without a manager it is refused (`false`).
    pub fn stop(&mut self, manager: Option<&DeviceManager>, id: DeviceId, stop: Setting) -> bool {
        let Some(manager) = manager else {
            self.refusals
                .insert(id, (FindAction::Stop, ApiError::NotConnected));
            return false;
        };
        self.refusals.remove(&id);
        self.stops.insert(id, manager.set(&id, stop));
        true
    }

    /// Takes in the answers since the last call; whether there was one. Never blocks. Only an error
    /// is kept: what was sent, and whether the earbuds stopped, is in the snapshot.
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        for (action, tickets) in [
            (FindAction::Start, &mut self.starts),
            (FindAction::Stop, &mut self.stops),
        ] {
            let refusals = &mut self.refusals;
            tickets.retain(|id, ticket| {
                let Some(answer) = ticket.poll() else {
                    return true;
                };
                any = true;
                if let Err(error) = answer {
                    refusals.insert(*id, (action, error));
                }
                false
            });
        }
        any
    }

    /// The device's link is not the one it was: a refusal belonged to the old link. A command that
    /// waits is left to its answer.
    pub fn link_changed(&mut self, id: DeviceId) {
        self.refusals.remove(&id);
    }

    /// Keeps the listed devices only, and closes the dialog of one that is not among `connected`.
    pub fn retain(&mut self, listed: &[DeviceId], connected: &[DeviceId]) {
        self.starts.retain(|id, _| listed.contains(id));
        self.stops.retain(|id, _| listed.contains(id));
        self.refusals.retain(|id, _| listed.contains(id));
        if self.dialog().is_some_and(|id| !connected.contains(&id)) {
            self.cancel();
        }
    }

    /// How the device's start and stop stand.
    pub fn of(&self, id: DeviceId) -> FindAsk {
        FindAsk {
            starting: self.starts.contains_key(&id),
            stopping: self.stops.contains_key(&id),
            refused: self.refusals.get(&id).cloned(),
        }
    }
}

#[cfg(test)]
mod tests;
