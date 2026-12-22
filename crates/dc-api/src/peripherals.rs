//! Other wireless devices with a battery: the ones no Bluetooth session of ours runs, such as a
//! mouse, a keyboard, a game controller or a headset on a USB dongle.
//!
//! A [`Peripheral`] says who told us about it ([`Source`]) and carries one [`Reading`] per battery,
//! with the same freshness and errors as every other reading (rules A1, A2). Some devices report
//! only a word ("low", "normal"): that is a [`Charge::Level`], never turned into a percentage.
//!
//! The id is made with [`peripheral_id`]: it says nothing about the serial number or address it was
//! made from (rule D7).

use dc_core::{DeviceId, Freshness, LinkState, PartReading, Percent, Reading};

/// What kind of device it is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Kind {
    /// A mouse, or another pointing device.
    Mouse,
    /// A keyboard.
    Keyboard,
    /// A headset, headphones or earbuds.
    Headset,
    /// A game controller.
    GameController,
    /// A graphics tablet or a tablet computer.
    Tablet,
    /// A pen.
    Stylus,
    /// A speaker.
    Speaker,
    /// A phone.
    Phone,
    /// Anything else, or a device whose kind the source does not say.
    Other,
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
}

/// A coarse battery level, for a device that reports a word and no percentage.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Level {
    /// Nearly empty.
    Critical,
    /// Low.
    Low,
    /// Neither low nor high.
    Normal,
    /// High.
    High,
    /// Full.
    Full,
}

impl Level {
    /// Whether the device itself says the battery is low.
    #[must_use]
    pub fn is_low(self) -> bool {
        match self {
            Self::Critical | Self::Low => true,
            Self::Normal | Self::High | Self::Full => false,
        }
    }
}

/// How full a battery is, as exactly as the device says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Charge {
    /// A percentage.
    Percent(Percent),
    /// Only a word. Shown as that word, never as a percentage.
    Level(Level),
}

/// The battery of a peripheral. An unknown level is a [`Reading`] without a value, never 0%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct PeripheralBattery {
    /// How full it is.
    pub charge: Charge,
    /// Whether it is charging, if the device says.
    pub charging: Option<bool>,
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
    /// Whether the device is there: [`LinkState::Connected`] or [`LinkState::NotConnected`] for
    /// most sources, with the time it changed.
    pub link: LinkState,
    /// One reading per battery. A device with one battery has one, of [`dc_core::Part::Single`]; a
    /// battery that is there and not known is an error reading, not a missing entry.
    pub batteries: Vec<PartReading<PeripheralBattery>>,
}

impl Peripheral {
    /// The device went away at `at`: its link says so, and every value is stale since then.
    #[must_use]
    pub fn gone(mut self, at: dc_core::Timestamp) -> Self {
        self.link = LinkState::NotConnected {
            last_seen: Some(at),
        };
        for battery in &mut self.batteries {
            if let Reading::Value { freshness, .. } = &mut battery.reading {
                *freshness = freshness.make_stale(at);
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
    use dc_core::{Part, ReadError, Timestamp};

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
            Reading::Error(ReadError::NotReported)
        );
    }
}
