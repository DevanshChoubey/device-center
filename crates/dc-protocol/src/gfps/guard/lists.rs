// derived-upstream (the BudsLink names): gfpsConfig.js lines 7-23, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources are derived-doc: captures of a Pixel Buds Pro 2
// described by tedsluis/opencontrolpixelbudspro2, read 2026-12-05 (facts only). The denylist is
// derived-doc: Google's Fast Pair specification, read 2026-12-05. See docs/gfps-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Fast Pair guard's lists. They are data; [`super`] checks them.

use super::{NeverSent, Sent};
use crate::wire::Source;

const fn never(
    group: u8,
    first: u8,
    last: u8,
    name: &'static str,
    what: &'static str,
) -> NeverSent {
    NeverSent {
        group,
        first,
        last,
        name,
        what,
    }
}

/// Every message we send, with the payload length a real device was seen to accept.
pub static SENT: &[Sent] = &[
    Sent {
        group: 0x08,
        code: 0x11,
        len: 0,
        budslink: "GET_ANC_STATE",
        second: Source::Command {
            name: "Get ANC state",
            id: 0x0811,
            url: "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L684",
            date: "2026-12-05",
        },
    },
    Sent {
        group: 0x08,
        code: 0x12,
        len: 20,
        budslink: "SET_ANC_STATE",
        second: Source::Command {
            name: "Set ANC state",
            id: 0x0812,
            url: "https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L685",
            date: "2026-12-05",
        },
    },
];

/// What must never be sent.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        0x04,
        0x00,
        0xff,
        "Device action event",
        "rings the device, which can hurt someone wearing it",
    ),
    never(
        0x06,
        0x00,
        0xff,
        "Device capability sync event",
        "the phone's part in tracking and capability updates",
    ),
    never(
        0x07,
        0x00,
        0xff,
        "Audio switch",
        "moves the audio between hosts and changes multipoint",
    ),
];
