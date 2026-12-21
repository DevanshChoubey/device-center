//! Find my earbuds in flight: one ticket per device for a start and one for a stop, and the last of
//! them that was not sent.
//!
//! What the earbuds may be doing is in the device's snapshot ([`dc_api::FindSound`]): this type only
//! keeps what the snapshot has no place for. It is apart from [`Writes`](crate::writes::Writes) so a
//! stop is never refused because a change of a setting still waits. Nothing is ever sent again but
//! by the user's own click.

use std::collections::BTreeMap;

use dc_api::oppo::FindAction;
use dc_api::{ApiError, Confirmation, DeviceManager, GalaxySetting, Setting, Ticket, WriteOutcome};
use dc_core::DeviceId;

/// The starts and stops of every device.
#[derive(Default)]
pub struct Finds {
    starts: BTreeMap<DeviceId, Ticket<WriteOutcome>>,
    stops: BTreeMap<DeviceId, Ticket<WriteOutcome>>,
    refusals: BTreeMap<DeviceId, (FindAction, ApiError)>,
}

/// What of one device's sound was asked for and not answered, and what was not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindAsk {
    /// A start has not been answered.
    pub starting: bool,
    /// A stop has not been answered.
    pub stopping: bool,
    /// The last start or stop that was not sent, and why.
    pub refused: Option<(FindAction, ApiError)>,
}

impl Finds {
    /// Starts the sound with `confirmation`. Refused here, with nothing sent and `false`, while a
    /// start or a stop of the device has not been answered.
    pub fn start(
        &mut self,
        manager: &DeviceManager,
        id: DeviceId,
        confirmation: Confirmation,
    ) -> bool {
        if self.starts.contains_key(&id) || self.stops.contains_key(&id) {
            return false;
        }
        self.refusals.remove(&id);
        self.starts
            .insert(id, manager.find_earbuds(&id, confirmation));
        true
    }

    /// Stops the sound. Refused here, with nothing sent and `false`, only while an earlier stop of
    /// the device has not been answered.
    pub fn stop(&mut self, manager: &DeviceManager, id: DeviceId) -> bool {
        if self.stops.contains_key(&id) {
            return false;
        }
        self.refusals.remove(&id);
        let stop = Setting::Galaxy(GalaxySetting::Find(FindAction::Stop));
        self.stops.insert(id, manager.set(&id, stop));
        true
    }

    /// Records that `action` could not be asked for at all (there is no manager).
    pub fn refuse(&mut self, id: DeviceId, action: FindAction, error: ApiError) {
        self.refusals.insert(id, (action, error));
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

    /// Drops what was not sent on the device's earlier link.
    pub fn forget_refusal(&mut self, id: DeviceId) {
        self.refusals.remove(&id);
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
