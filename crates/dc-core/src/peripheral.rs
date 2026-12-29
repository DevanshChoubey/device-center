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

/// Whether a device that the kernel shows with a keyboard and a pointer is a mouse all the same: `device` is its product
/// id, and `receiver` the USB vendor and product id of the receiver that the kernel's driver made it for.
///
/// derived-upstream: torvalds/linux 204d9a62, `drivers/hid/hid-logitech-dj.c`, read 2026-12-24. That driver gives every
/// device of a Lightspeed receiver a keyboard with its lights, for the macros of a mouse
/// (`logi_hidpp_recv_queue_notif`), and a pointer only to a mouse and to the two keyboards of
/// `kbd_builtin_touchpad_ids` (`logi_hidpp_dev_conn_notif_equad`). At a Unifying receiver (`recvr_type_dj`) the device
/// says itself what it has, so a mouse with keys and a keyboard with a touchpad look the same.
#[must_use]
pub fn is_mouse_with_keys(receiver: (u16, u16), device: u16) -> bool {
    const LOGITECH: u16 = 0x046D;
    const UNIFYING: [u16; 2] = [0xC52B, 0xC532];
    const KEYBOARDS_WITH_TOUCHPAD: [u16; 2] = [0xB309, 0xB30C];
    receiver.0 == LOGITECH
        && !UNIFYING.contains(&receiver.1)
        && !KEYBOARDS_WITH_TOUCHPAD.contains(&device)
}

/// Whether the kernel's own percentage of this Bluetooth device is not one: the ids are those of an Xbox controller, whose
/// "battery strength" is a byte of flags (two bits of level, two for the kind of battery, one for charging, one for being
/// on). The kernel's HID driver takes it for a number from 0 to 255, so a full and an empty battery both come out near 52%.
/// Copies with the same ids (some of 8BitDo, `GuliKit` and `GameSir`) send the same byte.
///
/// derived-upstream: atar-axis/xpadneo b4af7636, `docs/reports/xb1s_battery_event.md` (the byte),
/// `docs/descriptors/xb1s_linux.md` (0 to 255) and `src/xpadneo/core.c` (the ids); torvalds/linux ec4bfec8,
/// `drivers/hid/hid-input.c`, `hidinput_scale_battery_capacity`. Read 2026-12-28.
#[must_use]
pub fn is_battery_flags(vendor: u16, product: u16) -> bool {
    const MICROSOFT: u16 = 0x045E;
    const XBOX_ON_BLUETOOTH: [u16; 7] = [0x02E0, 0x02FD, 0x0B05, 0x0B13, 0x0B20, 0x0B21, 0x0B22];
    vendor == MICROSOFT && XBOX_ON_BLUETOOTH.contains(&product)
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
