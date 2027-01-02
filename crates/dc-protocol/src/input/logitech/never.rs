//! What is never sent to a Logitech device or receiver. Numbers: a feature id as it is, or a receiver
//! register as its sub id and address. None of them can be built here ([`super::command_of`]).

use crate::input::guard::NeverSent;

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// Firmware, reset, key changes, pairing and the receiver's registers. Onboard profiles (8100) are not
/// here: which of them is used, and a whole profile of a mouse, are written ([`super::SENT`]); their list and the factory's
/// never are.
///
/// Macros were never written before 2026-12-25. On that day the owner decided: a macro may be written into an empty sector,
/// and a button may point to it ("Build Logitech & Razer"); a sector that holds byte for byte a macro this app made, and that
/// no button plays, may be emptied and used again ("Allow reuse"). Nothing else in a sector for macros is ever written: not one
/// of another program, not one that could not be read, not one that a button plays. `wire::MacroUse` holds the guard to that.
///
/// 1814 (another computer) and 1C00 (keys kept in the keyboard) were here until 2026-12-26, when the owner allowed them ("Build all three"),
/// only as far as `super::extras` goes: one key at a time, and a computer that the device says it knows, after a question.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x00C0, "firmware update control", "firmware update"),
    never(0x00C1, "firmware update control", "firmware update"),
    never(0x00C2, "firmware update control", "firmware update"),
    never(0x00C3, "firmware update control", "firmware update"),
    never(0x00D0, "firmware update", "firmware update"),
    never(0x0003, "device information", "carries serial numbers"),
    never(0x1802, "device reset", "resets the device"),
    never(
        0x1E00,
        "hidden features",
        "opens functions meant for the maker",
    ),
    never(
        0x1B04,
        "key reassignment",
        "only a diversion that the device does not keep passes, through `Frame::logitech_buttons`",
    ),
    never(
        0x8071,
        "lights under the program's control",
        "takes the lights over from the device",
    ),
    never(0x8000, "receiver notifications", "writes to the receiver"),
    never(
        0x8002,
        "receiver connection state",
        "writes to the receiver",
    ),
    never(0x80B2, "receiver pairing", "pairs or unpairs"),
    never(0x82C0, "Bolt discovery", "pairing"),
    never(0x82C1, "Bolt pairing", "pairs or unpairs"),
    never(0x83B5, "receiver pairing record", "carries serial numbers"),
];
