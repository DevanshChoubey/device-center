//! Commands next to ours that must never be sent.
//!
//! Numbers and meanings: echtzeit-solutions/monsgeek-akko-linux b9bce32b, `docs/PROTOCOL.md`, and
//! dniminenn/sharkfin 5402ec28, `docs/PROTOCOL.md`. One source is enough to refuse a command.

use crate::input::guard::NeverSent;

const fn no(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// Commands that must never be sent.
pub static NEVER_SENT: &[NeverSent] = &[
    no(0x01, "factory reset (newer boards)", "erases the settings"),
    no(0x02, "factory reset (older boards)", "erases the settings"),
    no(0x03, "set report rate", "changes the device"),
    no(0x04, "set profile", "changes the device"),
    no(0x06, "set debounce or options", "changes the device"),
    no(0x07, "set lighting", "changes the device"),
    no(0x08, "set side lighting", "changes the device"),
    no(0x09, "set options", "changes the device"),
    no(0x0A, "set keys", "overwrites what the keys type"),
    no(0x0B, "set macros", "overwrites stored macros"),
    no(0x0C, "set key colours", "changes the device"),
    no(0x10, "set Fn layer", "overwrites what the keys type"),
    no(0x11, "set sleep time", "changes the device"),
    no(0x12, "set animation", "overwrites stored pictures"),
    no(
        0x13,
        "set one key (older boards)",
        "overwrites what a key types",
    ),
    no(
        0x15,
        "set one key (older boards)",
        "overwrites what a key types",
    ),
    no(
        0x16,
        "set macros (older boards)",
        "overwrites stored macros",
    ),
    no(0x17, "set system detection", "changes the device"),
    no(0x1C, "calibrate key travel", "overwrites the calibration"),
    no(0x1D, "set key trigger", "changes the device"),
    no(
        0x1E,
        "calibrate key travel, far end",
        "overwrites the calibration",
    ),
    no(0x25, "send screen data", "writes to the screen memory"),
    no(
        0x30,
        "screen bootloader",
        "stops the screen until new firmware is written",
    ),
    no(0x31, "screen firmware transfer", "writes firmware"),
    no(0x65, "set key actuation", "changes the device"),
    no(0x7A, "pairing control", "can break the pairing"),
    no(
        0x7F,
        "bootloader",
        "erases the settings and waits for new firmware",
    ),
    no(0xBA, "bootloader transfer", "writes firmware"),
    no(0xEC, "write memory (changed firmware)", "writes to memory"),
    no(0xF8, "start pairing", "can break the pairing"),
    no(
        0xFE,
        "set answer size (receiver)",
        "changes how the receiver forwards",
    ),
];
