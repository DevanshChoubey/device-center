//! Forgets in flight: one ticket per device, and the last forget a device refused.
//!
//! A forget is a request to the manager ([`DeviceManager::forget`]) with the [`Confirmation`] the
//! dialog made; the answer arrives later on a ticket, which [`Forgets::poll`] reads without
//! blocking. Success does not remove the device: it leaves the list only because the manager
//! stops reporting it (rule A5). Until then it is marked forgotten and counts as pending, so it
//! is not offered Forget again; the mark ends when the device leaves the list or a new connected
//! link appears (a drop does not end it: the OS drops the link before it removes the device). A
//! refusal is kept so the page can say so, and it belongs to the link it was made on, as a
//! write's does (see [`Writes`](crate::writes::Writes)).

use std::collections::{BTreeMap, BTreeSet};

use dc_api::{ApiError, Confirmation, DeviceManager, Ticket};
use dc_core::DeviceId;

/// The forgets of every device.
#[derive(Default)]
pub struct Forgets {
    outstanding: BTreeMap<DeviceId, Ticket<()>>,
    refusals: BTreeMap<DeviceId, ApiError>,
    /// Devices whose forget was answered Ok and that the manager still lists.
    forgotten: BTreeSet<DeviceId>,
}

impl Forgets {
    /// No forget outstanding and no refusal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the manager to forget `id` with `confirmation`. One ticket per device: refused here,
    /// with nothing sent, while the device has one outstanding or is marked forgotten (the
    /// answer is `false`).
    /// Otherwise the device's earlier refusal is dropped, the request is sent and the answer is
    /// `true`.
    pub fn request(
        &mut self,
        manager: &DeviceManager,
        id: DeviceId,
        confirmation: Confirmation,
    ) -> bool {
        if self.pending(id) {
            return false;
        }
        self.refusals.remove(&id);
        self.outstanding
            .insert(id, manager.forget(&id, confirmation));
        true
    }

    /// Records that a forget could not be asked for at all (there is no manager).
    pub fn refuse(&mut self, id: DeviceId, error: ApiError) {
        if !self.pending(id) {
            self.refusals.insert(id, error);
        }
    }

    /// The devices whose forget was answered since the last call. Never blocks. An error is kept
    /// as the device's refusal; a success marks the device forgotten until the manager stops
    /// listing it or a new connected link appears.
    pub fn poll(&mut self) -> Vec<DeviceId> {
        let answered: Vec<(DeviceId, Result<(), ApiError>)> = self
            .outstanding
            .iter()
            .filter_map(|(id, ticket)| ticket.poll().map(|answer| (*id, answer)))
            .collect();
        let mut ids = Vec::new();
        for (id, answer) in answered {
            self.outstanding.remove(&id);
            match answer {
                Ok(()) => {
                    self.forgotten.insert(id);
                }
                Err(error) => {
                    self.refusals.insert(id, error);
                }
            }
            ids.push(id);
        }
        ids
    }

    /// Drops the device's refusal (its link changed).
    pub fn forget_refusal(&mut self, id: DeviceId) {
        self.refusals.remove(&id);
    }

    /// Drops the device's forgotten mark (a new connected link).
    pub fn clear_forgotten(&mut self, id: DeviceId) {
        self.forgotten.remove(&id);
    }

    /// Keeps the forgotten marks of the listed devices only: a device the manager no longer
    /// lists is gone, which is what the mark was waiting for.
    pub fn retain_forgotten(&mut self, listed: &[DeviceId]) {
        self.forgotten.retain(|id| listed.contains(id));
    }

    /// Whether a forget of the device has not been answered, or was answered Ok and the device
    /// has not left the list.
    pub fn pending(&self, id: DeviceId) -> bool {
        self.outstanding.contains_key(&id) || self.forgotten.contains(&id)
    }

    /// Why the device's last forget was refused, if it was.
    pub fn refusal(&self, id: DeviceId) -> Option<&ApiError> {
        self.refusals.get(&id)
    }
}
