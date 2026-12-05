//! When to warn that a battery is low (feature 5). Pure logic: the front end shows the warning.
//!
//! A part (an earbud, the case, a single battery) warns once at each of [`THRESHOLDS`]. A reading
//! below several of them warns once, for the lowest, and uses up the ones above it. A part that
//! says it is charging does not warn.
//!
//! A threshold is armed again only after a charge, once the level is above it. A charge is a
//! reading that says the part is charging, or, for devices that never say, a rise of 10 points
//! or more since the lowest level read.
//!
//! Only a current reading counts: never a stale or unknown one, nor one of a link that is down or
//! silent (rules A1, A2). What was warned about is kept across reconnects, in memory only, and
//! forgotten when the device is no longer paired.

use std::collections::BTreeMap;

use dc_core::{DeviceId, Freshness, LinkState, Part, Percent, Reading};

use crate::{DeviceSnapshot, Silence};

/// The levels that warn, in percent, highest first.
pub const THRESHOLDS: [u8; 3] = [20, 10, 5];

/// A warning to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryAlert {
    /// The device.
    pub device: DeviceId,
    /// Its part.
    pub part: Part,
    /// The threshold reached.
    pub threshold: u8,
    /// The level read.
    pub level: Percent,
}

/// What has been warned about. Keep one for the life of the app and give it every list of devices.
#[derive(Debug, Default)]
pub struct BatteryAlerts {
    parts: BTreeMap<(DeviceId, Part), PartState>,
}

/// A rise at least this big is taken as a charge on a device that does not say it is charging.
/// Batteries recover a few points at rest; that is no charge.
const CHARGE_RISE: u8 = 10;

#[derive(Debug)]
struct PartState {
    /// Which of [`THRESHOLDS`] can still warn.
    armed: [bool; 3],
    /// The part was charged since the last warning, so a threshold it is above is armed again.
    charged: bool,
    /// The lowest level read since the last warning.
    lowest: u8,
}

impl PartState {
    fn new(level: u8) -> Self {
        Self {
            armed: [true; 3],
            charged: false,
            lowest: level,
        }
    }

    /// The threshold this reading reaches, if it warns.
    fn read(&mut self, level: u8, charging: Option<bool>) -> Option<u8> {
        let is_charging = charging == Some(true);
        if is_charging || level >= self.lowest.saturating_add(CHARGE_RISE) {
            self.charged = true;
        }
        if self.charged {
            for (armed, threshold) in self.armed.iter_mut().zip(THRESHOLDS) {
                *armed |= level > threshold;
            }
        }
        self.lowest = self.lowest.min(level);
        if is_charging {
            return None;
        }
        // The lowest threshold reached; the ones above it are used up with it.
        let reached = THRESHOLDS
            .iter()
            .zip(self.armed)
            .rposition(|(threshold, armed)| armed && level <= *threshold)?;
        for armed in self.armed.iter_mut().take(reached.saturating_add(1)) {
            *armed = false;
        }
        self.charged = false;
        self.lowest = level;
        THRESHOLDS.get(reached).copied()
    }
}

impl BatteryAlerts {
    /// The warnings the devices call for now. A device no longer in the list is forgotten.
    pub fn check(&mut self, devices: &[DeviceSnapshot]) -> Vec<BatteryAlert> {
        self.parts
            .retain(|(id, _), _| devices.iter().any(|d| d.id == *id));
        let mut alerts = Vec::new();
        for device in devices.iter().filter(|d| is_current(d)) {
            for reading in &device.battery {
                let Reading::Value { value, freshness } = &reading.reading else {
                    continue;
                };
                if !is_fresh(freshness) {
                    continue;
                }
                let level = value.percent.get();
                let state = self
                    .parts
                    .entry((device.id, reading.part))
                    .or_insert_with(|| PartState::new(level));
                if let Some(threshold) = state.read(level, value.charging) {
                    alerts.push(BatteryAlert {
                        device: device.id,
                        part: reading.part,
                        threshold,
                        level: value.percent,
                    });
                }
            }
        }
        alerts
    }
}

/// The link is up and answering, so its readings can be current.
fn is_current(device: &DeviceSnapshot) -> bool {
    let up = match device.link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    };
    let answering = match device.silence {
        Silence::Answering => true,
        Silence::Silent { .. } => false,
    };
    up && answering
}

fn is_fresh(freshness: &Freshness) -> bool {
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => true,
        Freshness::Stale { .. } => false,
    }
}

#[cfg(test)]
mod tests;
