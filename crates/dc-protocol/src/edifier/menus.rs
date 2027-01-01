//! The modes of each noise control group, which a device names in its noise control report.
//!
//! derived-upstream: PairFree 67877f47, `android/protocol/.../edifier/EdifierModeTables.kt` (`ANC_MODES`), which reads Edifier
//! Connect 8.5.8's `ProtocolConfigurations.getANC`, lines 298-408. Modes of the app with no word here (its "standard" and
//! "voice enhancement") are left out: one that is reported shows as a value we do not know, and none of them is sent.

use super::catalog::{Choices, NoiseControl};
use super::messages::NoiseMode::{
    self, Adaptive, Ambient, Broadband, Comfort, Deep, Light, NoiseCancelling, Off, Wind,
};

macro_rules! group {
    ($group:literal, [$(($byte:literal, $mode:ident)),*], [$($settable:ident),*]) => {{
        const KNOWN: &[(u8, NoiseMode)] = &[$(($byte, $mode)),*];
        const SETTABLE: &[NoiseMode] = &[$($settable),*];
        NoiseControl {
            group: $group,
            modes: Choices {
                known: KNOWN,
                settable: SETTABLE,
            },
        }
    }};
}

/// Every group the app has a menu for.
const MENUS: &[NoiseControl] = &[
    group!(
        0x01,
        [(0x01, Off), (0x02, NoiseCancelling), (0x03, Ambient)],
        [Off, NoiseCancelling, Ambient]
    ),
    group!(0x02, [(0x01, Off), (0x02, Ambient)], [Off, Ambient]),
    group!(
        0x03,
        [(0x01, Off), (0x02, NoiseCancelling), (0x03, Ambient)],
        [Off, NoiseCancelling, Ambient]
    ),
    group!(0x04, [(0x01, Ambient), (0x02, Off)], [Ambient, Off]),
    group!(
        0x05,
        [(0x01, Off), (0x02, Deep), (0x03, Comfort), (0x04, Ambient)],
        [Off, Deep, Comfort, Ambient]
    ),
    group!(
        0x06,
        [(0x02, Deep), (0x03, Comfort), (0x04, Ambient)],
        [Deep, Comfort, Ambient]
    ),
    group!(
        0x07,
        [(0x01, Off), (0x02, NoiseCancelling)],
        [Off, NoiseCancelling]
    ),
    group!(
        0x08,
        [(0x02, Deep), (0x03, Comfort), (0x04, Ambient), (0x06, Wind)],
        [Deep, Comfort, Ambient, Wind]
    ),
    group!(
        0x0A,
        [(0x02, Deep), (0x03, Comfort), (0x04, Ambient), (0x05, Wind)],
        [Deep, Comfort, Ambient, Wind]
    ),
    group!(
        0x0C,
        [(0x01, Off), (0x02, NoiseCancelling), (0x03, Ambient)],
        [Off, NoiseCancelling, Ambient]
    ),
    group!(
        0x0D,
        [(0x02, NoiseCancelling), (0x03, Ambient)],
        [NoiseCancelling, Ambient]
    ),
    group!(
        0x0E,
        [(0x01, Off), (0x03, Comfort), (0x04, Deep), (0x05, Adaptive)],
        [Off, Comfort, Deep, Adaptive]
    ),
    group!(
        0x0F,
        [(0x01, Deep), (0x02, Comfort), (0x03, Ambient), (0x05, Wind)],
        [Deep, Comfort, Ambient, Wind]
    ),
    group!(
        0x10,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x11,
        [(0x01, Adaptive), (0x02, Ambient), (0x03, Off)],
        [Adaptive, Ambient, Off]
    ),
    group!(
        0x12,
        [(0x01, Deep), (0x02, Comfort), (0x03, Ambient), (0x04, Off)],
        [Deep, Comfort, Ambient, Off]
    ),
    group!(
        0x13,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Light),
            (0x04, Ambient),
            (0x05, Wind),
            (0x06, Off)
        ],
        [Deep, Comfort, Light, Ambient, Wind, Off]
    ),
    group!(
        0x14,
        [
            (0x01, Deep),
            (0x02, Broadband),
            (0x03, Ambient),
            (0x04, Off)
        ],
        [Deep, Broadband, Ambient, Off]
    ),
    group!(
        0x15,
        [(0x01, Comfort), (0x02, Ambient), (0x03, Wind)],
        [Comfort, Ambient, Wind]
    ),
    group!(
        0x16,
        [
            (0x01, Deep),
            (0x02, Broadband),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Broadband, Wind, Ambient, Off]
    ),
    group!(
        0x17,
        [(0x01, NoiseCancelling), (0x02, Ambient), (0x03, Off)],
        [NoiseCancelling, Ambient, Off]
    ),
    group!(
        0x18,
        [(0x01, NoiseCancelling), (0x02, Ambient), (0x03, Wind)],
        [NoiseCancelling, Ambient, Wind]
    ),
    group!(
        0x19,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Adaptive),
            (0x04, Wind),
            (0x05, Ambient),
            (0x06, Off)
        ],
        [Deep, Comfort, Adaptive, Wind, Ambient, Off]
    ),
    group!(
        0x1A,
        [
            (0x01, Deep),
            (0x02, Light),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Light, Wind, Ambient, Off]
    ),
    group!(
        0x1B,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Broadband),
            (0x04, Wind),
            (0x05, Ambient),
            (0x06, Off)
        ],
        [Deep, Comfort, Broadband, Wind, Ambient, Off]
    ),
    group!(
        0x1C,
        [(0x01, NoiseCancelling), (0x02, Ambient), (0x03, Off)],
        [NoiseCancelling, Ambient, Off]
    ),
    group!(
        0x1D,
        [
            (0x01, Adaptive),
            (0x02, Deep),
            (0x03, Comfort),
            (0x04, Ambient),
            (0x05, Wind),
            (0x06, Off)
        ],
        [Adaptive, Deep, Comfort, Ambient, Wind, Off]
    ),
    group!(
        0x1F,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Light),
            (0x04, Ambient),
            (0x05, Wind),
            (0x06, Off)
        ],
        [Deep, Comfort, Light, Ambient, Wind, Off]
    ),
    group!(
        0x20,
        [
            (0x01, Adaptive),
            (0x02, Deep),
            (0x03, Comfort),
            (0x04, Ambient),
            (0x05, Wind),
            (0x06, Off)
        ],
        [Adaptive, Deep, Comfort, Ambient, Wind, Off]
    ),
    group!(0x21, [(0x01, Light), (0x02, Ambient)], [Light, Ambient]),
    group!(
        0x22,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x23,
        [(0x01, NoiseCancelling), (0x02, Ambient)],
        [NoiseCancelling, Ambient]
    ),
    group!(
        0x24,
        [
            (0x01, Adaptive),
            (0x02, NoiseCancelling),
            (0x03, Ambient),
            (0x04, Wind),
            (0x05, Off)
        ],
        [Adaptive, NoiseCancelling, Ambient, Wind, Off]
    ),
    group!(0x25, [(0x01, Light), (0x02, Off)], [Light, Off]),
    group!(
        0x26,
        [(0x01, NoiseCancelling), (0x02, Off)],
        [NoiseCancelling, Off]
    ),
    group!(0x27, [(0x01, Adaptive), (0x02, Off)], [Adaptive, Off]),
    group!(
        0x28,
        [(0x01, NoiseCancelling), (0x02, Ambient), (0x03, Off)],
        [NoiseCancelling, Ambient, Off]
    ),
    group!(
        0x29,
        [
            (0x01, Adaptive),
            (0x02, Comfort),
            (0x03, Ambient),
            (0x04, Wind),
            (0x05, Off)
        ],
        [Adaptive, Comfort, Ambient, Wind, Off]
    ),
    group!(0x2A, [(0x01, Comfort), (0x02, Off)], [Comfort, Off]),
    group!(
        0x2B,
        [
            (0x01, NoiseCancelling),
            (0x02, Ambient),
            (0x03, Wind),
            (0x04, Off)
        ],
        [NoiseCancelling, Ambient, Wind, Off]
    ),
    group!(
        0x2C,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x2D,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Adaptive),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Adaptive, Ambient, Off]
    ),
    group!(
        0x2E,
        [
            (0x01, Adaptive),
            (0x02, Deep),
            (0x03, Comfort),
            (0x04, Wind),
            (0x05, Ambient),
            (0x06, Off)
        ],
        [Adaptive, Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x2F,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x30,
        [
            (0x01, Adaptive),
            (0x02, Deep),
            (0x03, Comfort),
            (0x04, Wind),
            (0x05, Ambient),
            (0x06, Off)
        ],
        [Adaptive, Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x31,
        [
            (0x01, NoiseCancelling),
            (0x02, Adaptive),
            (0x03, Ambient),
            (0x04, Off)
        ],
        [NoiseCancelling, Adaptive, Ambient, Off]
    ),
    group!(
        0x32,
        [
            (0x01, NoiseCancelling),
            (0x02, Adaptive),
            (0x03, Ambient),
            (0x04, Off)
        ],
        [NoiseCancelling, Adaptive, Ambient, Off]
    ),
    group!(
        0x33,
        [
            (0x01, Deep),
            (0x02, Comfort),
            (0x03, Wind),
            (0x04, Ambient),
            (0x05, Off)
        ],
        [Deep, Comfort, Wind, Ambient, Off]
    ),
    group!(
        0x35,
        [(0x01, Adaptive), (0x02, Wind), (0x03, Ambient), (0x04, Off)],
        [Adaptive, Wind, Ambient, Off]
    ),
    group!(
        0x36,
        [(0x01, NoiseCancelling), (0x02, Ambient), (0x03, Off)],
        [NoiseCancelling, Ambient, Off]
    ),
];

/// The noise control of `group`; `None` for a group the app has no menu for.
#[must_use]
pub fn menu(group: u8) -> Option<NoiseControl> {
    MENUS.iter().find(|m| m.group == group).copied()
}
