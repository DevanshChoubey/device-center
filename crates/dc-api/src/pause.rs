//! When to pause and resume music as earbuds come out and go back in (feature 3). Pure logic: the
//! players are paused and resumed by `dc-desktop` (`desktop::player`), driven by the app.
//!
//! Only a current wear reading counts, and only a change between two of them on the same link:
//! - an earbud that goes from in the ear to out of it (in the hand or in the case) pauses;
//! - a lost link is not "taken out", and the first reading after connecting pauses nothing;
//! - a wear value that is unknown, or says the earbud is not connected, pauses nothing;
//! - once every earbud that came out is back in, only the players this paused, and that nobody
//!   touched since, are resumed.
//!
//! Only Galaxy Buds report wear today; every other device leads to nothing.

use std::collections::{BTreeMap, BTreeSet};

use dc_core::{DeviceId, Freshness, LinkState, Part, PartReading, Reading, Timestamp};

use crate::{DeviceSnapshot, Silence, WearState};

/// A media player, as the player backend names it. Never logged: it can name what is playing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerId(pub String);

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseAction {
    /// Pause what plays, then report what was paused with [`EarPause::paused`].
    Pause {
        /// The earbuds that came out.
        device: DeviceId,
    },
    /// Play these again.
    Resume {
        /// The earbuds that went back in.
        device: DeviceId,
        /// The players to resume.
        players: Vec<PlayerId>,
    },
}

/// What the earbuds did. Keep one for the life of the app and give it every list of devices.
#[derive(Debug, Default)]
pub struct EarPause {
    devices: BTreeMap<DeviceId, Ears>,
}

#[derive(Debug, Default)]
struct Ears {
    /// When the link these readings came on opened.
    link: Option<Timestamp>,
    /// Each earbud's last known wear, out of the ear or not, on this link.
    out: BTreeMap<Part, bool>,
    paused: Option<Paused>,
}

#[derive(Debug, Default)]
struct Paused {
    /// The earbuds that came out since the pause.
    out: BTreeSet<Part>,
    /// The players paused, less those touched since.
    players: Vec<PlayerId>,
}

impl EarPause {
    /// What the devices call for now. A device no longer in the list is forgotten.
    pub fn check(&mut self, devices: &[DeviceSnapshot]) -> Vec<PauseAction> {
        self.devices
            .retain(|id, _| devices.iter().any(|d| d.id == *id));
        let mut actions = Vec::new();
        for device in devices {
            let Some(galaxy) = &device.galaxy else {
                continue;
            };
            let ears = self.devices.entry(device.id).or_default();
            if let Some(action) = ears.read(device, &galaxy.wear) {
                actions.push(action);
            }
        }
        actions
    }

    /// The players that were playing and are now paused, after [`PauseAction::Pause`].
    pub fn paused(&mut self, device: DeviceId, players: Vec<PlayerId>) {
        let paused = self
            .devices
            .get_mut(&device)
            .and_then(|e| e.paused.as_mut());
        if let Some(paused) = paused {
            paused.players = players;
        }
    }

    /// The earbuds of `device` that came out since its pause, in part order; empty when it has no
    /// pause. Right after a [`PauseAction::Pause`], the ones that caused it: an earbud that was
    /// already out when the link opened did not come out.
    pub fn came_out(&self, device: DeviceId) -> Vec<Part> {
        self.devices
            .get(&device)
            .and_then(|e| e.paused.as_ref())
            .map(|p| p.out.iter().copied().collect())
            .unwrap_or_default()
    }

    /// Someone played, paused or otherwise used `player`: it is not resumed.
    pub fn touched(&mut self, player: &PlayerId) {
        for paused in self.devices.values_mut().filter_map(|e| e.paused.as_mut()) {
            paused.players.retain(|p| p != player);
        }
    }
}

impl Ears {
    fn read(
        &mut self,
        device: &DeviceSnapshot,
        wear: &[PartReading<WearState>],
    ) -> Option<PauseAction> {
        // A link that is down is nothing taken out, and nothing put back: start again.
        let LinkState::Connected { since } = device.link else {
            *self = Ears::default();
            return None;
        };
        if self.link != Some(since) {
            *self = Ears {
                link: Some(since),
                ..Ears::default()
            };
        }
        // Nothing it shows is known to be current; wait for it.
        if matches!(device.silence, Silence::Silent { .. }) {
            return None;
        }
        let mut came_out = BTreeSet::new();
        for part in wear {
            match current_out(&part.reading) {
                Some(out) => {
                    let before = self.out.insert(part.part, out);
                    if out && before == Some(false) {
                        came_out.insert(part.part);
                    }
                }
                // Nobody knows where it is, so no change from or to it counts.
                None => {
                    self.out.remove(&part.part);
                }
            }
        }
        let id = device.id;
        let Some(paused) = &mut self.paused else {
            if came_out.is_empty() {
                return None;
            }
            self.paused = Some(Paused {
                out: came_out,
                players: Vec::new(),
            });
            return Some(PauseAction::Pause { device: id });
        };
        paused.out.extend(came_out);
        let back = paused.out.iter().all(|p| self.out.get(p) == Some(&false));
        if !back {
            return None;
        }
        let players = std::mem::take(&mut paused.players);
        self.paused = None;
        (!players.is_empty()).then_some(PauseAction::Resume {
            device: id,
            players,
        })
    }
}

/// Whether a current reading says the earbud is out of the ear; `None` when it says nothing sure.
fn current_out(reading: &Reading<WearState>) -> Option<bool> {
    let Reading::Value { value, freshness } = reading else {
        return None;
    };
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => {}
        Freshness::Stale { .. } => return None,
    }
    match value {
        WearState::Wearing => Some(false),
        WearState::Idle | WearState::Case | WearState::ClosedCase => Some(true),
        // Not connected to the other earbud, or a code we do not know.
        WearState::Disconnected | WearState::Unknown(_) => None,
    }
}

#[cfg(test)]
mod recorded;
#[cfg(test)]
mod tests;
