//! Denied commands in the general Corsair input frame path.

use crate::input::guard::NeverSent;

/// A command of another kind than reading: its number is command and argument.
const fn never(command: u8, argument: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: u16::from_be_bytes([command, argument]),
        name,
        why,
    }
}

const MODE: &str = "it changes how the buttons and keys work";
const MEMORY: &str = "it writes the device's memory: profiles, lights or pairing keys";
const SETTING: &str = "settings are only read here";

/// Only [`super::SENT`] is let through; this names the commands that would do harm.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        0x01,
        0x03,
        "switch between hardware and software mode",
        MODE,
    ),
    never(0x01, 0x01, "report rate", SETTING),
    never(0x01, 0x02, "brightness", SETTING),
    never(0x01, 0x21, "resolution", SETTING),
    never(0x01, 0x4F, "Profile 1 DPI stage", SETTING),
    never(0x0D, 0x00, "open a part of the memory", MEMORY),
    never(0x06, 0x00, "write data", MEMORY),
    never(0x07, 0x00, "write more data", MEMORY),
    never(0x05, 0x01, "close a part of the memory", MEMORY),
];
