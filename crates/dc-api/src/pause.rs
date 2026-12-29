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
//! Galaxy Buds say where each earbud is. `AirPods` say where two earbuds are, not which is which, so
//! there the earbuds are counted: fewer in the ears and more out of them is one that came out, and
//! they are back once as many are in the ears as before. Every other device leads to nothing.

use std::collections::{BTreeMap, BTreeSet};

use dc_core::{DeviceId, Freshness, LinkState, Part, PartReading, Reading, Timestamp};

use crate::airpods::Placement;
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
    /// The last known count, for earbuds that do not say which is which.
    count: Option<Count>,
    paused: Option<Paused>,
}

/// How many of two earbuds are where. One that is not connected is in neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Count {
    worn: u8,
    out: u8,
}

#[derive(Debug, Default)]
struct Paused {
    /// The earbuds that came out since the pause.
    out: BTreeSet<Part>,
    /// Earbuds that do not say which is which: how many were in the ears before the pause, and how
    /// many of those are out now.
    worn_before: u8,
    unnamed: u8,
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
            let ears = self.devices.entry(device.id).or_default();
            if !ears.is_current(device) {
                continue;
            }
            let action = if let Some(galaxy) = &device.galaxy {
                ears.read(device.id, &galaxy.wear)
            } else if let Some(airpods) = &device.airpods {
                ears.read_count(device.id, &airpods.ear_detection)
            } else {
                None
            };
            actions.extend(action);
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
    /// already out when the link opened did not come out. Empty too for earbuds that do not say
    /// which is which ([`EarPause::unnamed_out`]).
    pub fn came_out(&self, device: DeviceId) -> Vec<Part> {
        self.devices
            .get(&device)
            .and_then(|e| e.paused.as_ref())
            .map_or_default(|p| p.out.iter().copied().collect())
    }

    /// How many earbuds of `device` came out since its pause, when it does not say which is which;
    /// 0 for every other device.
    pub fn unnamed_out(&self, device: DeviceId) -> u8 {
        self.devices
            .get(&device)
            .and_then(|e| e.paused.as_ref())
            .map_or_default(|p| p.unnamed)
    }

    /// Whether `device` has a pause whose earbuds are not all back.
    pub fn is_out(&self, device: DeviceId) -> bool {
        self.devices
            .get(&device)
            .is_some_and(|e| e.paused.is_some())
    }

    /// Someone played, paused or otherwise used `player`: it is not resumed.
    pub fn touched(&mut self, player: &PlayerId) {
        for paused in self.devices.values_mut().filter_map(|e| e.paused.as_mut()) {
            paused.players.retain(|p| p != player);
        }
    }
}

impl Ears {
    /// Whether what `device` shows can be compared with what is kept. A link that is down or new
    /// starts again.
    fn is_current(&mut self, device: &DeviceSnapshot) -> bool {
        // A link that is down is nothing taken out, and nothing put back: start again.
        let LinkState::Connected { since } = device.link else {
            *self = Ears::default();
            return false;
        };
        if self.link != Some(since) {
            *self = Ears {
                link: Some(since),
                ..Ears::default()
            };
        }
        // Nothing it shows is known to be current; wait for it.
        !matches!(device.silence, Silence::Silent { .. })
    }

    fn read(&mut self, id: DeviceId, wear: &[PartReading<WearState>]) -> Option<PauseAction> {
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
        let Some(paused) = &mut self.paused else {
            if came_out.is_empty() {
                return None;
            }
            self.paused = Some(Paused {
                out: came_out,
                ..Paused::default()
            });
            return Some(PauseAction::Pause { device: id });
        };
        paused.out.extend(came_out);
        let back = paused.out.iter().all(|p| self.out.get(p) == Some(&false));
        back.then(|| self.resume(id)).flatten()
    }

    /// As [`Ears::read`], for two earbuds that do not say which is which.
    fn read_count(
        &mut self,
        id: DeviceId,
        places: &Reading<[Placement; 2]>,
    ) -> Option<PauseAction> {
        let Some(now) = current_count(places) else {
            // Nobody knows where they are, so no change from or to it counts.
            self.count = None;
            return None;
        };
        let before = self.count.replace(now);
        let Some(paused) = &mut self.paused else {
            let before = before?;
            let gone = before.worn.saturating_sub(now.worn);
            let came_out = gone.min(now.out.saturating_sub(before.out));
            if came_out == 0 {
                return None;
            }
            self.paused = Some(Paused {
                worn_before: before.worn,
                unnamed: came_out,
                ..Paused::default()
            });
            return Some(PauseAction::Pause { device: id });
        };
        paused.unnamed = paused.worn_before.saturating_sub(now.worn);
        (paused.unnamed == 0).then(|| self.resume(id)).flatten()
    }

    /// Ends the pause: what it paused plays again, if anything is left of it.
    fn resume(&mut self, device: DeviceId) -> Option<PauseAction> {
        let players = self.paused.take()?.players;
        (!players.is_empty()).then_some(PauseAction::Resume { device, players })
    }
}

/// How many earbuds a current reading has in the ears and out of them; `None` when it is not
/// current.
fn current_count(reading: &Reading<[Placement; 2]>) -> Option<Count> {
    let Reading::Value { value, freshness } = reading else {
        return None;
    };
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => {}
        Freshness::Stale { .. } => return None,
    }
    let mut count = Count { worn: 0, out: 0 };
    for place in value {
        match place {
            Placement::InEar => count.worn = count.worn.saturating_add(1),
            Placement::OutOfEar | Placement::InCase => count.out = count.out.saturating_add(1),
            Placement::NotConnected => {}
        }
    }
    Some(count)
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
#[cfg(test)]
mod unnamed_tests;
