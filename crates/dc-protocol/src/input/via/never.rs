//! What a VIA keyboard is never sent.

use crate::input::guard::NeverSent;

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

const NOT_KEPT: &str = "nobody shows that a keyboard kept it";

const NO_LOCK: &str = "its lock is left to the person at the keyboard";

/// Never sent: the command byte in the high half, its first argument in the low half where that matters.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        0x0203,
        "switch matrix state",
        "it says which keys are held down",
    ),
    never(0x0302, "set layout options", "not verified"),
    never(0x0305, "device indication", "it switches the lights"),
    never(0x0600, "keymap reset", "it deletes the keymap"),
    never(
        0x0700,
        "set a value of the keyboard's own",
        "what it means differs per keyboard",
    ),
    never(0x0702, "set the light below", "not verified"),
    never(0x0704, "set the sound", "not verified"),
    never(0x0705, "set the LED matrix", "not verified"),
    never(0x0780, "set the brightness before version 11", NOT_KEPT),
    never(0x0781, "set the effect before version 11", NOT_KEPT),
    never(0x0782, "set the speed before version 11", NOT_KEPT),
    never(0x0783, "set the colour before version 11", NOT_KEPT),
    never(0x0900, "keep the light before version 11", NOT_KEPT),
    never(0x0902, "keep the light below", "not verified"),
    never(0x0904, "keep the sound", "not verified"),
    never(0x0905, "keep the LED matrix", "not verified"),
    never(0x0A00, "memory reset", "it deletes all settings"),
    never(0x0B00, "bootloader", "the keyboard stops being one"),
    never(0x0E00, "read macros", "they may hold passwords"),
    never(0x0F00, "write macros", "it overwrites them"),
    never(0x1000, "macro reset", "it deletes the macros"),
    never(0x1300, "write the keymap", "keys are set one by one"),
    never(0x1500, "set a knob", "not verified"),
    never(
        0xA400,
        "battery of one custom firmware",
        "it means something else on others",
    ),
    never(0xAA00, "Keychron wireless update", "a firmware update"),
    never(0xAB00, "Keychron factory test", "a factory test"),
    never(0xFE03, "read a knob of a Vial keyboard", "not verified"),
    never(0xFE04, "set a knob of a Vial keyboard", "not verified"),
    never(0xFE05, "whether a Vial keyboard is unlocked", NO_LOCK),
    never(0xFE06, "start to unlock a Vial keyboard", NO_LOCK),
    never(0xFE07, "unlock a Vial keyboard", NO_LOCK),
    never(0xFE08, "lock a Vial keyboard", NO_LOCK),
    never(0xFE09, "which settings a Vial keyboard has", "not verified"),
    never(0xFE0A, "read a setting of a Vial keyboard", "not verified"),
    never(0xFE0B, "set a setting of a Vial keyboard", "not verified"),
    never(
        0xFE0C,
        "reset the settings of a Vial keyboard",
        "it deletes them",
    ),
    never(0xFE0D, "more functions of Vial keys", "not verified"),
];
