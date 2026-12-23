//! The receivers that are known.
//!
//! Ids: qu1ncky/BatteryTray 6df64dd7, `src/providers/rongyuan.rs` (38EE:0000, 0002, 0004, 0039, 3151:4011,
//! 402D, 5038) and krisgfx9/Wireless-Device-Battery-Monitor c745b8f8, `src/drivers/rongyuan.cpp`.
//! Interface 2, usage FFFF:0002, 64 bytes: the same two, and dniminenn/sharkfin 5402ec28, `docs/PROTOCOL.md`.

use std::time::Duration;

use super::REPORT;
use crate::input::{Channel, Family, Kind, Model, Plug};

const fn receiver(
    vendor: u16,
    product: u16,
    maker: &'static str,
    name: &'static str,
    kind: Kind,
) -> Model {
    Model {
        vendor,
        product,
        maker,
        name,
        kind,
        plug: Plug::Receiver,
        family: Family::RongYuan,
        interface: 2,
        usage: (0xFFFF, 0x0002),
        channel: Channel::Feature(REPORT),
        variant: 0,
        charging: false,
        wait: Duration::from_millis(20),
    }
}

const fn akko(product: u16) -> Model {
    receiver(
        0x38EE,
        product,
        "MonsGeek or Akko",
        "keyboard",
        Kind::Keyboard,
    )
}

/// Every known receiver. A receiver of a mouse or of a keyboard can carry the other kind too.
pub static MODELS: &[Model] = &[
    akko(0x0000),
    akko(0x0002),
    akko(0x0004),
    akko(0x0039),
    // Real device: sharkfin (an X86 keyboard).
    receiver(0x3151, 0x4011, "RongYuan", "keyboard", Kind::Keyboard),
    // Real device: Wireless-Device-Battery-Monitor and BatteryTray (the Attack Shark R3 mouse).
    receiver(0x3151, 0x402D, "RongYuan", "mouse", Kind::Mouse),
    // Real device: Wireless-Device-Battery-Monitor (a MonsGeek keyboard).
    receiver(0x3151, 0x5038, "MonsGeek", "keyboard", Kind::Keyboard),
];
