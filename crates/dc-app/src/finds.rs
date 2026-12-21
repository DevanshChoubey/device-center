//! Find my earbuds in flight: the open confirmation, and what each device's earbuds were last asked
//! (gap G142). Brand neutral: a start is [`DeviceManager::find_earbuds`], a stop the [`Setting`]
//! the caller names.
//!
//! A start is a sensitive action (rule A4): it takes the [`Confirmation`] made when the dialog
//! opened, once. Earbuds report no ringing state, so this type keeps only what is known: whether
//! they acknowledged the last command, and when. Nothing is ever sent again by itself. Once a start
//! may have reached the earbuds the device keeps its [`Ring`], through a lost link too, until a
//! stop is confirmed, so a way to stop the sound is always on the page.

use std::collections::BTreeMap;

use dc_api::{ApiError, Confirmation, DeviceManager, Setting, Ticket, WriteOutcome};
use dc_core::{DeviceId, Timestamp};

/// What is known of the sound on one device.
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
    /// Whether a stop can be asked for: no command waits.
    pub fn can_stop(self) -> bool {
        match self {
            Self::Starting | Self::Stopping(_) => false,
            Self::Started(_)
            | Self::StartNotConfirmed
            | Self::StopNotConfirmed
            | Self::LinkLost => true,
        }
    }
}

struct Find {
    ring: Ring,
    ticket: Option<Ticket<WriteOutcome>>,
}

/// The find-my-earbuds dialog and the sound of every device.
#[derive(Default)]
pub struct Finds {
    dialog: Option<(DeviceId, Confirmation)>,
    /// The sound asked for on each device.
    by_device: BTreeMap<DeviceId, Find>,
    refusals: BTreeMap<DeviceId, ApiError>,
}

impl Finds {
    /// No dialog, and nothing asked for.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the dialog for `id` with the confirmation made for it. Refused (`false`) while one is
    /// open or the device's earbuds may be ringing.
    pub fn open(&mut self, id: DeviceId, confirmation: Confirmation) -> bool {
        if self.dialog.is_some() || self.by_device.contains_key(&id) {
            return false;
        }
        self.dialog = Some((id, confirmation));
        true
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
    /// no dialog is open.
    pub fn confirm(&mut self, manager: &DeviceManager) -> bool {
        let Some((id, confirmation)) = self.dialog.take() else {
            return false;
        };
        self.refusals.remove(&id);
        let find = Find {
            ring: Ring::Starting,
            ticket: Some(manager.find_earbuds(&id, confirmation)),
        };
        self.by_device.insert(id, find);
        true
    }

    /// Sends one stop, `stop`, to a device whose earbuds may be ringing. `false`, with nothing sent,
    /// for any other device and while a command waits.
    pub fn stop(&mut self, manager: &DeviceManager, id: DeviceId, stop: Setting) -> bool {
        let Some(find) = self.by_device.get_mut(&id).filter(|f| f.ring.can_stop()) else {
            return false;
        };
        let started = match find.ring {
            Ring::Started(at) => Some(at),
            Ring::Starting
            | Ring::StartNotConfirmed
            | Ring::Stopping(_)
            | Ring::StopNotConfirmed
            | Ring::LinkLost => None,
        };
        find.ring = Ring::Stopping(started);
        find.ticket = Some(manager.set(&id, stop));
        true
    }

    /// Takes in the answers that arrived, at `now`. Never blocks. `true` when something changed.
    pub fn poll(&mut self, now: Timestamp) -> bool {
        let answered: Vec<(DeviceId, Result<WriteOutcome, ApiError>)> = self
            .by_device
            .iter()
            .filter_map(|(id, f)| Some((*id, f.ticket.as_ref()?.poll()?)))
            .collect();
        let changed = !answered.is_empty();
        for (id, answer) in answered {
            let Some(find) = self.by_device.get_mut(&id) else {
                continue;
            };
            find.ticket = None;
            match after(find.ring, answer, now) {
                After::Ring(ring) => find.ring = ring,
                After::Quiet => {
                    self.by_device.remove(&id);
                }
                After::Refused(error) => {
                    self.by_device.remove(&id);
                    self.refusals.insert(id, error);
                }
            }
        }
        changed
    }

    /// The device's link is not the one it was: earbuds that may have been ringing still may be, and
    /// a refusal belonged to the old link. A command that waits is left to its answer.
    pub fn link_changed(&mut self, id: DeviceId) {
        self.refusals.remove(&id);
        if let Some(find) = self.by_device.get_mut(&id).filter(|f| f.ticket.is_none()) {
            find.ring = Ring::LinkLost;
        }
    }

    /// Keeps the listed devices only, and closes the dialog of one that is not among `connected`.
    pub fn retain(&mut self, listed: &[DeviceId], connected: &[DeviceId]) {
        self.by_device.retain(|id, _| listed.contains(id));
        self.refusals.retain(|id, _| listed.contains(id));
        if self.dialog().is_some_and(|id| !connected.contains(&id)) {
            self.cancel();
        }
    }

    /// What is known of the device's sound; `None` when nothing may be ringing.
    pub fn ring(&self, id: DeviceId) -> Option<Ring> {
        self.by_device.get(&id).map(|f| f.ring)
    }

    /// Why the device's last start was refused, with nothing played.
    pub fn refusal(&self, id: DeviceId) -> Option<&ApiError> {
        self.refusals.get(&id)
    }
}

/// What an answer leaves.
enum After {
    Ring(Ring),
    Quiet,
    Refused(ApiError),
}

fn after(ring: Ring, answer: Result<WriteOutcome, ApiError>, now: Timestamp) -> After {
    let starting = matches!(ring, Ring::Starting);
    match (starting, answer) {
        (true, Ok(WriteOutcome::Confirmed)) => After::Ring(Ring::Started(now)),
        (true, Ok(WriteOutcome::NotConfirmed)) => After::Ring(Ring::StartNotConfirmed),
        // The link or its session ended while the start waited, so it may have reached them.
        // (`NotConnected` is answered only before anything is sent.)
        (true, Err(ApiError::Shutdown | ApiError::Transport(_))) => {
            After::Ring(Ring::StartNotConfirmed)
        }
        // Refused by the earbuds, or before anything was sent.
        (true, Err(error)) => After::Refused(error),
        (false, Ok(WriteOutcome::Confirmed)) => After::Quiet,
        (false, Ok(WriteOutcome::NotConfirmed) | Err(_)) => After::Ring(Ring::StopNotConfirmed),
    }
}

#[cfg(test)]
mod tests;
