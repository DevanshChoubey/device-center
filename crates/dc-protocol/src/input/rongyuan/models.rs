//! The receivers and cables that are known, and the ids of keyboards that wait for new firmware.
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

/// A keyboard on its cable. Many models share an id; the keyboard says which one it is.
const fn cable(vendor: u16, product: u16, maker: &'static str) -> Model {
    let mut model = receiver(vendor, product, maker, "keyboard", Kind::Keyboard);
    model.plug = Plug::Cable;
    model.wait = Duration::from_millis(30);
    model
}

/// USB ids of a keyboard, or its receiver, in its bootloader. It must be left alone: what is sent there is taken
/// for new firmware. They are never in [`MODELS`].
///
/// sharkfin 5402ec28, `docs/PROTOCOL.md` lines 1175 to 1195; monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md` lines
/// 1184 to 1193; `PlayerintheBUG/monsgeek-m1v5-recovery` 53ee67e5, `docs/08-usb-protocol.md` lines 14 to 18.
pub const BOOTLOADERS: [(u16, u16); 9] = [
    (0x3151, 0x502A),
    (0x3151, 0x4016),
    (0x3151, 0x4036),
    (0x3151, 0x504D),
    (0x046A, 0x012E),
    (0x046A, 0x0130),
    (0x3141, 0x504A),
    (0x3141, 0x404A),
    (0x2E3C, 0xDF11),
];

/// Every known receiver, and the cable ids seen on a real keyboard. A receiver of a mouse or of a keyboard can carry the other kind too.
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
    // Real device: OpenFun60 (the FUN60 Ultra); BatteryTray and monsgeek-akko-linux list it too.
    receiver(0x3151, 0x502B, "RongYuan", "keyboard", Kind::Keyboard),
    // Real device: akko-air01-linux (an Akko Air01); BatteryTray and monsgeek-akko-linux list it too.
    receiver(0x3151, 0x5006, "RongYuan", "keyboard", Kind::Keyboard),
    // Real device: Wireless-Device-Battery-Monitor (an AJAZZ AJ159 APEX on its dock); BatteryTray lists it too.
    receiver(0x3151, 0x5007, "RongYuan", "mouse", Kind::Mouse),
    // Cables: each seen on a real keyboard, and in the maker's list as M has it. Who saw it, and which keyboard:
    // docs/input-id-audit.md.
    cable(0x38EE, 0x0005, "MonsGeek or Akko"),
    cable(0x38EE, 0x0040, "MonsGeek or Akko"),
    // Official, from the maker's list of models alone: sharkfin 5402ec28, `app/src-tauri/data/devices.json`, and
    // monsgeek-akko-linux b9bce32b, `data/devices.json`. What is plugged in must still answer 8F with a model that is known.
    // An Akko TAC75 HE shares 0016 and speaks another protocol (monsgeek-akko-linux, `docs/BACKENDS.md` L8-L11): it has FF60 where
    // ours needs FFFF, so it is not opened.
    cable(0x38EE, 0x0001, "MonsGeek or Akko"),
    cable(0x38EE, 0x0003, "MonsGeek or Akko"),
    cable(0x38EE, 0x0009, "MonsGeek or Akko"),
    cable(0x38EE, 0x000A, "MonsGeek or Akko"),
    cable(0x38EE, 0x0016, "MonsGeek or Akko"),
    cable(0x38EE, 0x0046, "MonsGeek or Akko"),
    cable(0x3151, 0x4010, "RongYuan"),
    cable(0x3151, 0x4015, "RongYuan"),
    cable(0x3151, 0x4018, "RongYuan"),
    cable(0x3151, 0x4035, "RongYuan"),
    cable(0x3151, 0x5002, "RongYuan"),
    cable(0x3151, 0x5029, "RongYuan"),
    cable(0x3151, 0x502D, "RongYuan"),
    cable(0x3151, 0x502F, "RongYuan"),
    cable(0x3151, 0x5030, "RongYuan"),
    cable(0x3151, 0x5041, "RongYuan"),
    cable(0x3151, 0x5054, "RongYuan"),
    cable(0x046A, 0x012D, "Cherry"),
];
