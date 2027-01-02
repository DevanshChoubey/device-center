//! What a VIA keyboard is never sent.
//!
//! The light below the keys, the LED matrix and the light before version 11 were on it until 2026-12-24. They were opened by the
//! coordinator on 2026-12-24 on the owner's general request, where two sources agree: `docs/research/unblock.md`.
//!
//! The knobs, the layout options, and the times for tapping and holding of a Vial keyboard were on it until 2026-12-26, when the owner
//! opened them ("Build all three"): `extras.rs`. The knobs of a plain VIA keyboard (`15`) stay: nobody was seen to set one.

use crate::input::guard::NeverSent;

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

const NO_LOCK: &str = "its lock is left to the person at the keyboard";

/// Never sent: the command byte in the high half, its first argument in the low half where that matters.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        0x0203,
        "switch matrix state",
        "it says which keys are held down",
    ),
    never(0x0305, "device indication", "it switches the lights"),
    never(0x0600, "keymap reset", "it deletes the keymap"),
    never(
        0x0700,
        "set a value of the keyboard's own",
        "what it means differs per keyboard",
    ),
    never(0x0704, "set the sound", "not verified"),
    never(0x0904, "keep the sound", "not verified"),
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
    never(
        0xA911,
        "use another magnetic profile",
        "the keys of the keyboard do that",
    ),
    never(0xA913, "name a magnetic profile", "it is not needed"),
    never(
        0xA91D,
        "reset one magnetic key",
        "it deletes how the key reacts",
    ),
    never(
        0xA91E,
        "reset a magnetic profile",
        "it deletes how all keys react",
    ),
    never(0xA920, "the curve of a stick", "not verified"),
    never(0xA921, "set the curve of a stick", "not verified"),
    never(0xA922, "whether the keys are a stick", "not verified"),
    never(0xA923, "make the keys a stick", "the keyboard stops typing"),
    never(
        0xA930,
        "how deep a key is now",
        "it says which keys are held down",
    ),
    never(
        0xA940,
        "calibrate the magnetic keys",
        "a wrong one makes keys miss",
    ),
    never(
        0xA941,
        "how far a calibration is",
        "nothing is calibrated from here",
    ),
    never(
        0xA942,
        "the calibration of a key",
        "nothing is calibrated from here",
    ),
    never(0xA950, "the kind of the switches", "not verified"),
    never(
        0xA951,
        "set the kind of the switches",
        "a wrong one makes keys miss",
    ),
    never(
        0xA804,
        "set the lamps of Caps Lock and the like",
        "not built",
    ),
    never(
        0xA80D,
        "set which light belongs to which zone",
        "waits for the owner's yes",
    ),
    never(
        0xA80F,
        "set the effects of the zones",
        "waits for the owner's yes",
    ),
    never(
        0xA702,
        "Keychron firmware information",
        "it is for the update of the firmware",
    ),
    never(
        0xA710,
        "set the switch at the back",
        "the switch is for the person",
    ),
    never(0xA711, "Keychron factory reset", "it deletes all settings"),
    never(0xAA00, "Keychron wireless update", "a firmware update"),
    never(0xAB00, "Keychron factory test", "a factory test"),
    never(0xFE05, "whether a Vial keyboard is unlocked", NO_LOCK),
    never(0xFE06, "start to unlock a Vial keyboard", NO_LOCK),
    never(0xFE07, "unlock a Vial keyboard", NO_LOCK),
    never(0xFE08, "lock a Vial keyboard", NO_LOCK),
    never(
        0xFE0C,
        "reset the settings of a Vial keyboard",
        "it deletes them",
    ),
    never(0xFE0D, "more functions of Vial keys", "not verified"),
];
