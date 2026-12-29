//! Other wireless devices with a battery: the ones no Bluetooth session of ours runs, such as a
//! mouse, a keyboard, a game controller or a headset on a USB dongle.
//!
//! A [`Peripheral`] says who told us about it ([`Source`]) and carries one [`Reading`] per battery,
//! with the same freshness and errors as every other reading (rules A1, A2). Some devices report
//! only a word ("low", "normal"): that is a [`Charge::Level`], never turned into a percentage.
//!
//! The id is made with [`peripheral_id`]: it says nothing about the serial number or address it was
//! made from (rule D7).

use dc_core::{DeviceId, Freshness, LinkState, PartReading, ReadError, Reading, Timestamp};

pub use dc_core::peripheral::{Charge, Kind, Level, PeripheralBattery};

#[cfg(feature = "desktop")]
mod controllers;
#[cfg(feature = "desktop")]
mod system;
#[cfg(feature = "desktop")]
pub use system::{SystemBatteries, SystemView};

/// Whether the system's list can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SystemStatus {
    /// The first read has not answered yet.
    NotReadYet,
    /// The system's battery service lists the devices.
    Listed,
    /// The battery service (`UPower`) is missing. The kernel's own list is used: Bluetooth devices
    /// that only the service knows are not in it.
    WithoutService,
    /// The battery service is missing and there is no other list.
    ServiceMissing,
    /// The service is there and did not answer. The devices shown are the last ones, stale.
    NotAnswering,
    /// Not available on this system yet (Windows and macOS). Game controllers are listed there: this app reads them itself.
    NotOnThisSystem,
}

impl SystemStatus {
    /// What to tell the user, or `None` when the list is complete or on its way.
    #[must_use]
    pub fn message(self) -> Option<&'static str> {
        match self {
            Self::NotReadYet | Self::Listed => None,
            Self::WithoutService => Some(
                "The system's battery service (UPower) is not running, so some Bluetooth devices \
                 may be missing here.",
            ),
            Self::ServiceMissing => Some(
                "The batteries of other wireless devices cannot be read: the system's battery \
                 service (UPower) is not installed or not running.",
            ),
            Self::NotAnswering => Some(
                "The system's battery service (UPower) did not answer, so the batteries of other \
                 wireless devices are not current.",
            ),
            Self::NotOnThisSystem if cfg!(windows) => Some(
                "The system's own list of batteries is not read on this system yet, only on Linux. \
                 Of the other wireless devices, only game controllers and some mice, keyboards and \
                 gaming headsets on USB are listed.",
            ),
            Self::NotOnThisSystem => Some(
                "The batteries of other wireless devices are not available on this system yet, \
                 only on Linux. Game controllers are listed.",
            ),
        }
    }
}

/// Who reported the device.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Source {
    /// The operating system.
    System,
    /// A headset's own USB dongle, read by this app.
    HeadsetDongle,
    /// A mouse or keyboard, by its own receiver or cable, read by this app.
    InputDevice,
    /// A game controller, read by this app where the system's own list is not (Windows and macOS).
    GameController,
}

/// Whether a device that is connected is known to be on. The base of some headsets answers the same while its headset is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Presence {
    /// It is on.
    #[default]
    Told,
    /// It may be off, and its battery from when it was last on.
    MayBeOff,
    /// The same, but its battery went down since this program first read it, so it was used.
    MayBeOffButUsed,
}

/// A wireless device that no Bluetooth session of ours runs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Peripheral {
    /// Stable, opaque id ([`peripheral_id`]).
    pub id: DeviceId,
    /// The device's name, if the source has one.
    pub name: Option<String>,
    /// What kind of device it is.
    pub kind: Kind,
    /// Who reported it.
    pub source: Source,
    /// Whether the device is there, with the time it changed: [`LinkState::Connected`],
    /// [`LinkState::NotConnected`] once it left, or [`LinkState::Lost`] when the source stopped
    /// answering.
    pub link: LinkState,
    /// Whether it is known to be on.
    #[serde(default)]
    pub presence: Presence,
    /// One reading per battery. A device with one battery has one, of [`dc_core::Part::Single`]; a
    /// battery that is there and not known is an error reading, not a missing entry.
    pub batteries: Vec<PartReading<PeripheralBattery>>,
}

impl Peripheral {
    /// Whether it may be off although it is connected.
    #[must_use]
    pub const fn may_be_off(&self) -> bool {
        matches!(
            self.presence,
            Presence::MayBeOff | Presence::MayBeOffButUsed
        )
    }

    /// The device went away at `at`: its link says so, and every value is stale since then.
    #[must_use]
    pub fn gone(self, at: Timestamp) -> Self {
        let link = LinkState::NotConnected {
            last_seen: Some(at),
        };
        self.not_current(link, &ReadError::NotConnected, at)
    }

    /// The source stopped answering at `at`: whether the device is still there is not known, so its
    /// link is lost, not "not connected", and every value is stale since then.
    #[must_use]
    pub fn out_of_reach(self, at: Timestamp) -> Self {
        self.not_current(LinkState::Lost { at }, &ReadError::LinkDropped, at)
    }

    fn not_current(mut self, link: LinkState, error: &ReadError, at: Timestamp) -> Self {
        self.link = link;
        for battery in &mut self.batteries {
            match &mut battery.reading {
                Reading::Value { freshness, .. } => *freshness = freshness.make_stale(at),
                Reading::Error(e) => *e = error.clone(),
                Reading::Unsupported { .. } => {}
            }
        }
        self
    }

    /// The device without when its current values were read, to compare what two lists show.
    pub(crate) fn undated(mut self) -> Self {
        for battery in &mut self.batteries {
            if let Reading::Value { freshness, .. } = &mut battery.reading {
                *freshness = match *freshness {
                    Freshness::Live { .. } | Freshness::Snapshot { .. } => Freshness::Snapshot {
                        read_at: Timestamp::from_millis(0),
                    },
                    Freshness::Stale { since } => Freshness::Stale { since },
                };
            }
        }
        self
    }

    /// Whether any battery has a value that is current.
    #[must_use]
    pub fn has_current_value(&self) -> bool {
        self.batteries.iter().any(|b| match &b.reading {
            Reading::Value { freshness, .. } => match freshness {
                Freshness::Live { .. } | Freshness::Snapshot { .. } => true,
                Freshness::Stale { .. } => false,
            },
            Reading::Unsupported { .. } | Reading::Error(_) => false,
        })
    }
}

/// The id of the device that `source` knows by `identity` (a serial number, an address, a system
/// path), under this machine's `key` ([`crate::load_or_create_id_key`]).
///
/// The same device has the same id on every run. Nothing about `identity` can be read from the id
/// without the key. The same `identity` from two sources gives two ids.
#[must_use]
pub fn peripheral_id(key: &[u8; 32], source: Source, identity: &[u8]) -> DeviceId {
    let domain: &[u8] = match source {
        Source::System => b"peripheral/system\0",
        Source::HeadsetDongle => b"peripheral/headset-dongle\0",
        Source::InputDevice => b"peripheral/input-device\0",
        Source::GameController => b"peripheral/game-controller\0",
    };
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(domain).update(identity);
    let mut bytes = [0u8; 16];
    for (out, b) in bytes.iter_mut().zip(hasher.finalize().as_bytes()) {
        *out = *b;
    }
    DeviceId::from_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dc_core::Part;

    #[test]
    fn an_id_is_stable_keyed_and_per_source() {
        let id = |key: u8, source, identity: &str| {
            peripheral_id(&[key; 32], source, identity.as_bytes())
        };
        let mouse = id(1, Source::System, "02:00:00:00:00:01");
        assert_eq!(mouse, id(1, Source::System, "02:00:00:00:00:01"));
        assert_ne!(mouse, id(2, Source::System, "02:00:00:00:00:01"));
        assert_ne!(mouse, id(1, Source::System, "02:00:00:00:00:02"));
        assert_ne!(mouse, id(1, Source::HeadsetDongle, "02:00:00:00:00:01"));
    }

    #[test]
    fn a_device_that_went_away_has_only_stale_values() {
        let at = Timestamp::from_millis;
        let read = Freshness::Snapshot { read_at: at(5) };
        let battery = PeripheralBattery {
            charge: Charge::Level(Level::Normal),
            charging: None,
        };
        let p = Peripheral {
            presence: crate::peripherals::Presence::Told,
            id: DeviceId::from_bytes([1; 16]),
            name: None,
            kind: Kind::Mouse,
            source: Source::System,
            link: LinkState::Connected { since: at(1) },
            batteries: vec![
                PartReading {
                    part: Part::Left,
                    reading: Reading::Value {
                        value: battery,
                        freshness: read,
                    },
                },
                PartReading {
                    part: Part::Right,
                    reading: Reading::Error(ReadError::NotReported),
                },
            ],
        };
        assert!(p.has_current_value());
        let gone = p.gone(at(9));
        assert!(!gone.has_current_value());
        assert_eq!(
            gone.link,
            LinkState::NotConnected {
                last_seen: Some(at(9))
            }
        );
        assert_eq!(
            gone.batteries[1].reading,
            Reading::Error(ReadError::NotConnected)
        );
    }
}
