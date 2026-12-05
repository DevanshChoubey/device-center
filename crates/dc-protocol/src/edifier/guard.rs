// The command numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsConfig.js (:64-111), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Each
// is in the X5 Pro log of BudsLink pull request 76 (observed, committed as a fixture) and in
// silverpoetry/HyperEars `docs/edifier-bes-protocol.md` (GPL-3.0, frames of real W860NB PRO and
// 花再 Evo Pro), read 2026-12-05. The commands never sent are from
// marcwgls/earbuds-tray-windows `docs/PROTOCOLS_EDIFIER.md` (GPL-3.0), read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. Every command it builds is on
//! [`SENT`]. A noise control change goes only to group `17` (the X5 Pro's), with one of the three
//! modes seen set and reported back on a real X5 Pro.

use thiserror::Error;

use super::frame::assemble;
use super::messages::{DEVICE_STATE, GROUP_X5, NOISE_QUERY, NOISE_SET, Request, VERSION};
use crate::wire::Source;

/// The committed X5 Pro log every sent command is in.
pub const X5_PRO_CAPTURE: &str = "crates/dc-api/tests/fixtures/edifier_x5_pro_observed.txt";

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command byte.
    pub command: u8,
    /// What it does, in our words.
    pub what: &'static str,
    /// Where BudsLink has it (first source), as file and line.
    pub upstream: &'static str,
    /// The X5 Pro log, and a note of other real devices.
    pub second: [Source; 2],
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command byte.
    pub command: u8,
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of `HyperEars` `docs/edifier-bes-protocol.md`.
macro_rules! hyperears {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/silverpoetry/HyperEars/blob/",
                "361d27970002ea86a778a7eaf722c3c022975591/docs/edifier-bes-protocol.md#L",
                $line
            ),
            date: "2026-12-05",
        }
    };
}

const OBSERVED: Source = Source::Observed {
    capture: X5_PRO_CAPTURE,
};

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: DEVICE_STATE,
        what: "ask the device state (the batteries)",
        upstream: "edifierBudsConfig.js:80",
        second: [OBSERVED, hyperears!("device_state_query", 0xF2, "193")],
    },
    Sent {
        command: NOISE_QUERY,
        what: "ask the noise control mode",
        upstream: "edifierBudsConfig.js:69",
        second: [
            OBSERVED,
            hyperears!("Query ANC (cmd 0xCC / 204)", 0xCC, "92"),
        ],
    },
    Sent {
        command: VERSION,
        what: "ask the firmware version",
        upstream: "edifierBudsConfig.js:75",
        second: [OBSERVED, hyperears!("version_query", 0xC6, "194")],
    },
    Sent {
        command: NOISE_SET,
        what: "change the noise control mode (group 17: noise cancelling, ambient, off)",
        upstream: "edifierBudsConfig.js:70",
        second: [OBSERVED, hyperears!("Set ANC (cmd 0xC1 / 193)", 0xC1, "72")],
    },
];

/// A line of `marcwgls/earbuds-tray-windows` `docs/PROTOCOLS_EDIFIER.md`.
const DANGER: &str = "marcwgls/earbuds-tray-windows docs/PROTOCOLS_EDIFIER.md L95-L106";

/// Every command we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        command: 0x07,
        name: "factory reset",
        why: DANGER,
    },
    NeverSent {
        command: 0xCA,
        name: "rename",
        why: DANGER,
    },
    NeverSent {
        command: 0xCD,
        name: "disconnect",
        why: DANGER,
    },
    NeverSent {
        command: 0xCE,
        name: "power off",
        why: DANGER,
    },
    NeverSent {
        command: 0xCF,
        name: "start pairing again",
        why: DANGER,
    },
    NeverSent {
        command: 0xD1,
        name: "power-off timer",
        why: DANGER,
    },
    NeverSent {
        command: 0xD2,
        name: "power-off timer",
        why: DANGER,
    },
    NeverSent {
        command: 0xD3,
        name: "power-off timer",
        why: DANGER,
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The frame could not be built.
    #[error("the request does not fit in a frame")]
    TooLong,
}

/// The bytes of a request.
///
/// # Errors
/// [`Refusal::TooLong`], which no request this app builds reaches.
pub fn encode(request: Request) -> Result<Vec<u8>, Refusal> {
    let built = match request {
        Request::DeviceState => assemble(DEVICE_STATE, &[]),
        Request::NoiseControl => assemble(NOISE_QUERY, &[]),
        Request::Version => assemble(VERSION, &[]),
        Request::SetNoiseControl(mode) => assemble(NOISE_SET, &[GROUP_X5, mode.byte()]),
    };
    built.ok_or(Refusal::TooLong)
}

#[cfg(test)]
mod tests {
    use super::super::messages::NoiseMode;
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    // Rule H2: two sources each, neither of them BudsLink.
    #[test]
    fn every_sent_command_has_two_sources_that_agree() {
        for s in SENT {
            for source in s.second {
                assert!(source.agrees_id(u16::from(s.command)), "{:02X}", s.command);
            }
            assert!(!NEVER_SENT.iter().any(|n| n.command == s.command));
        }
    }

    // Every request, byte for byte. observed: the X5 Pro log (edifier_x5_pro_observed.txt)
    #[test]
    fn every_request_is_on_the_list_and_matches_the_capture() {
        let capture = include_str!("../../../dc-api/tests/fixtures/edifier_x5_pro_observed.txt");
        for (request, bytes) in [
            (Request::DeviceState, "aa ec f2 00 00 88"),
            (Request::NoiseControl, "aa ec cc 00 00 62"),
            (Request::Version, "aa ec c6 00 00 5c"),
            (
                Request::SetNoiseControl(NoiseMode::NoiseCancelling),
                "aa ec c1 00 02 b2 a4 af",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Ambient),
                "aa ec c1 00 02 b2 a7 b2",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Off),
                "aa ec c1 00 02 b2 a6 b1",
            ),
        ] {
            let built = encode(request).unwrap();
            assert_eq!(built, hex(bytes), "{request:?}");
            assert!(SENT.iter().any(|s| s.command == built[2]), "{request:?}");
            assert!(capture.contains(&format!("out {bytes}")), "{bytes}");
        }
    }
}
