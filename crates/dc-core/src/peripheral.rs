//! The battery of a wireless device no Bluetooth session of ours runs: a mouse, a keyboard, a game
//! controller, a headset on a USB dongle. The device itself is `dc_api::peripherals::Peripheral`.

use crate::Percent;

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

/// The battery of a peripheral. An unknown level is a [`Reading`](crate::Reading) without a value, never 0%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct PeripheralBattery {
    /// How full it is.
    pub charge: Charge,
    /// Whether it is charging, if the device says.
    pub charging: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_low_and_critical_are_low() {
        let low = [
            Level::Critical,
            Level::Low,
            Level::Normal,
            Level::High,
            Level::Full,
        ]
        .map(Level::is_low);
        assert_eq!(low, [true, true, false, false, false]);
    }
}
