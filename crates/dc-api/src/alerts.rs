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
//!
//! The other wireless devices ([`BatteryAlerts::check_peripherals`]) follow the same rules. One
//! that reports a word and no percentage warns only when the word says low: once at "low" and
//! once at "critical".

use std::collections::BTreeMap;

use dc_core::{DeviceId, Freshness, LinkState, Part, Percent, Reading};

use crate::peripherals::{Charge, Level, Peripheral, Presence, Source};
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

/// How low the battery of a peripheral is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Low {
    /// A percentage reached a threshold.
    Percent {
        /// The threshold reached.
        threshold: u8,
        /// The level read.
        level: Percent,
    },
    /// The device says this word, [`Level::Low`] or [`Level::Critical`], and no percentage.
    Level(Level),
}

/// A warning about a device no Bluetooth session of ours runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeripheralAlert {
    /// The device.
    pub device: DeviceId,
    /// Its part.
    pub part: Part,
    /// How low it is.
    pub low: Low,
}

/// What has been warned about. Keep one for the life of the app and give it every list of devices.
#[derive(Debug, Default)]
pub struct BatteryAlerts {
    parts: BTreeMap<(DeviceId, Part), PartState>,
    peripherals: BTreeMap<(DeviceId, Part), PeripheralState>,
}

/// What was read of a peripheral's battery, in each way it can say its level.
#[derive(Debug, Default)]
struct PeripheralState {
    percent: Option<PartState>,
    level: LevelState,
}

/// The words already warned about since the last charge.
#[derive(Debug, Default)]
struct LevelState {
    low: bool,
    critical: bool,
    /// The part said it was charging since the last warning.
    charged: bool,
}

impl LevelState {
    /// Whether this word warns. As with a percentage, a warning is armed again only by a charge:
    /// the part says it is charging, or it is high or full again. "Normal" alone is not one, since a
    /// battery at rest recovers a little.
    fn read(&mut self, level: Level, charging: Option<bool>) -> bool {
        let is_charging = charging == Some(true);
        let refilled = match level {
            Level::High | Level::Full => true,
            Level::Critical | Level::Low | Level::Normal => false,
        };
        self.charged |= is_charging || refilled;
        if self.charged && !level.is_low() {
            *self = Self {
                charged: true,
                ..Self::default()
            };
        }
        if is_charging {
            return false;
        }
        let warned = match level {
            Level::Critical => std::mem::replace(&mut self.critical, true),
            Level::Low => self.critical || self.low,
            Level::Normal | Level::High | Level::Full => return false,
        };
        // The lower word uses up the higher one.
        self.low = true;
        self.charged = false;
        !warned
    }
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

    /// The warnings the other wireless devices call for now. A device no longer in the list is
    /// forgotten.
    pub fn check_peripherals(&mut self, peripherals: &[Peripheral]) -> Vec<PeripheralAlert> {
        self.peripherals
            .retain(|(id, _), _| peripherals.iter().any(|p| p.id == *id));
        let mut alerts = Vec::new();
        for (p, battery) in peripherals
            .iter()
            .filter(|p| is_up(p.link))
            // Its base may still say the level from when it was last on, until that level goes down.
            .filter(|p| p.presence != Presence::MayBeOff)
            .flat_map(|p| p.batteries.iter().map(move |b| (p, b)))
            // The case of earbuds with a dongle says a level from when an earbud was last put in.
            .filter(|(p, b)| p.source != Source::HeadsetDongle || b.part != Part::Case)
        {
            let Reading::Value { value, freshness } = &battery.reading else {
                continue;
            };
            if !is_fresh(freshness) {
                continue;
            }
            let state = self.peripherals.entry((p.id, battery.part)).or_default();
            let low = match value.charge {
                Charge::Percent(level) => state
                    .percent
                    .get_or_insert_with(|| PartState::new(level.get()))
                    .read(level.get(), value.charging)
                    .map(|threshold| Low::Percent { threshold, level }),
                Charge::Level(level) => state
                    .level
                    .read(level, value.charging)
                    .then_some(Low::Level(level)),
            };
            if let Some(low) = low {
                alerts.push(PeripheralAlert {
                    device: p.id,
                    part: battery.part,
                    low,
                });
            }
        }
        alerts
    }
}

/// The link is up and answering, so its readings can be current.
fn is_current(device: &DeviceSnapshot) -> bool {
    let answering = match device.silence {
        Silence::Answering => true,
        Silence::Silent { .. } => false,
    };
    is_up(device.link) && answering
}

fn is_up(link: LinkState) -> bool {
    match link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    }
}

fn is_fresh(freshness: &Freshness) -> bool {
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => true,
        Freshness::Stale { .. } => false,
    }
}

#[cfg(test)]
mod tests;
