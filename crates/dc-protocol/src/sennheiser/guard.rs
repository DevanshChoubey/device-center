// The command numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// senhBuds/senhBudsConfig.js (:31-205), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// The second sources are derived-doc, each a note of a real device: skurtz97/momentum-anc (MIT) and
// sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol (numbers only), read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sennheiser wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses a command that is not on
//! [`SENT`], and a payload this app does not build for it. No other vendor's command can be built,
//! Qualcomm's (`001D`) included.

use thiserror::Error;

use super::frame::assemble;
use crate::wire::Source;

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// Where BudsLink has the number (first source), as file and line.
    pub upstream: &'static str,
    /// A note of a real device that gives the same number.
    pub second: Source,
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command.
    pub command: u16,
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of `skurtz97/momentum-anc` `docs/protocol.md`, tried on a real Momentum 4.
macro_rules! momentum4 {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/skurtz97/momentum-anc/blob/",
                "cc9d4a1ba42e44fbbb64a761ac93d0b0b819fb8b/docs/protocol.md#L",
                $line
            ),
            date: "2026-12-05",
        }
    };
}

/// A line of the notes of `sandrolucy`, from captures of a real Momentum True Wireless 4.
macro_rules! tw4 {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol/blob/",
                "63021b546e39ae485d123308ca16fb4adcdcf791/README.md#L",
                $line
            ),
            date: "2026-12-05",
        }
    };
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: 0x1206,
        what: "ask the model id",
        upstream: "senhBudsConfig.js:32",
        second: momentum4!("Model id GET", 0x1206, "80"),
    },
    Sent {
        command: 0x0007,
        what: "ask for reports",
        upstream: "senhBudsConfig.js:35",
        second: tw4!("0x0007 register", 0x0007, "241"),
    },
    Sent {
        command: 0x0603,
        what: "ask the battery levels",
        upstream: "senhBudsConfig.js:41",
        second: momentum4!("Battery % GET", 0x0603, "72"),
    },
    Sent {
        command: 0x0602,
        what: "ask which batteries charge",
        upstream: "senhBudsConfig.js:45",
        second: tw4!("0x0602 charging query", 0x0602, "121"),
    },
    Sent {
        command: 0x1A05,
        what: "ask whether noise cancelling is on",
        upstream: "senhBudsConfig.js:53",
        second: momentum4!("ANC on/off GET", 0x1A05, "74"),
    },
    Sent {
        command: 0x1A04,
        what: "turn noise cancelling on or off",
        upstream: "senhBudsConfig.js:54",
        second: momentum4!("ANC on/off SET", 0x1A04, "73"),
    },
    Sent {
        command: 0x1A01,
        what: "ask the noise control modes",
        upstream: "senhBudsConfig.js:59",
        second: momentum4!("Noise-control modes GET", 0x1A01, "76"),
    },
    Sent {
        command: 0x1A00,
        what: "change a noise control mode",
        upstream: "senhBudsConfig.js:60",
        second: momentum4!("Noise-control modes SET", 0x1A00, "75"),
    },
];

/// Every command we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        command: 0x2C02,
        name: "ring an earbud",
        why: "a sensitive action this app does not offer",
    },
    NeverSent {
        command: 0x2C01,
        name: "stop ringing",
        why: "belongs to ringing, which this app does not offer",
    },
    NeverSent {
        command: 0x1402,
        name: "connect a paired device",
        why: "changes the device's connections",
    },
    NeverSent {
        command: 0x1403,
        name: "disconnect a paired device",
        why: "changes the device's connections",
    },
    NeverSent {
        command: 0x1405,
        name: "remove a paired device",
        why: "deletes data on the device",
    },
    NeverSent {
        command: 0x0040,
        name: "factory reset",
        why: "deletes every setting on the device",
    },
    NeverSent {
        command: 0x1A02,
        name: "set the transparency level",
        why: "the sources disagree about it on the Momentum 4",
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The command is not on [`SENT`].
    #[error("command {0:#06x} is not one this app sends")]
    NotListed(u16),
    /// The payload is not one this app builds for the command.
    #[error("payload of command {0:#06x} is not one this app sends")]
    Payload(u16),
}

/// The frame of a request, if it may be sent.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send.
pub fn encode(command: u16, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    if let Some(never) = NEVER_SENT.iter().find(|n| n.command == command) {
        return Err(Refusal::NeverSent(never.name));
    }
    if !SENT.iter().any(|s| s.command == command) {
        return Err(Refusal::NotListed(command));
    }
    // `0007`: battery reports (03) and noise control reports (0D) only. `1A00`: adaptive noise
    // cancelling (mode 03) only; the meaning of mode 02 is disputed and anti-wind (01) was never
    // seen changed on a real device.
    if !matches!(
        (command, payload),
        (0x1206 | 0x0603 | 0x0602 | 0x1A05 | 0x1A01, [])
            | (0x0007, [0x03 | 0x0D])
            | (0x1A04, [0 | 1])
            | (0x1A00, [0x03, 0 | 1])
    ) {
        return Err(Refusal::Payload(command));
    }
    assemble(command, payload).ok_or(Refusal::Payload(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rule H2.
    #[test]
    fn every_sent_id_has_a_second_source_that_agrees() {
        for s in SENT {
            assert!(s.second.agrees_id(s.command) && !s.what.is_empty());
            assert!(s.upstream.starts_with("senhBudsConfig.js:"));
            let Source::Command { url, date, .. } = s.second else {
                panic!("{:#x} has no pinned source", s.command);
            };
            assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
            assert_eq!(date, "2026-12-05");
        }
    }

    // Typed out, so a change to the lists cannot move with the test. What each one was seen to do:
    // docs/sennheiser-id-audit.md.
    #[test]
    fn only_eight_commands_with_eleven_payloads_pass() {
        let mut passed = Vec::new();
        for command in 0..=u16::MAX {
            if encode(command, &[]).is_ok() {
                passed.push((command, vec![]));
            }
            for a in 0..=u8::MAX {
                if encode(command, &[a]).is_ok() {
                    passed.push((command, vec![a]));
                }
                assert!(encode(command, &[a, 0, 0]).is_err());
            }
        }
        // Two bytes: a command not on `SENT` is refused before its payload is looked at.
        let listed = SENT.iter().map(|s| s.command);
        for command in listed.chain(NEVER_SENT.iter().map(|n| n.command)) {
            for a in 0..=u8::MAX {
                for b in 0..=u8::MAX {
                    if encode(command, &[a, b]).is_ok() {
                        passed.push((command, vec![a, b]));
                    }
                }
            }
        }
        passed.sort();
        let expected: Vec<(u16, Vec<u8>)> = vec![
            (0x0007, vec![0x03]),
            (0x0007, vec![0x0D]),
            (0x0602, vec![]),
            (0x0603, vec![]),
            (0x1206, vec![]),
            (0x1A00, vec![3, 0]),
            (0x1A00, vec![3, 1]),
            (0x1A01, vec![]),
            (0x1A04, vec![0]),
            (0x1A04, vec![1]),
            (0x1A05, vec![]),
        ];
        assert_eq!(passed, expected);
        assert_eq!(
            encode(0x2C02, &[]),
            Err(Refusal::NeverSent("ring an earbud"))
        );
        assert_eq!(encode(0x1A00, &[2, 1]), Err(Refusal::Payload(0x1A00)));
        assert_eq!(encode(0x1A00, &[1, 2]), Err(Refusal::Payload(0x1A00)));
        assert_eq!(encode(0x0003, &[]), Err(Refusal::NotListed(0x0003)));
    }

    #[test]
    fn the_lists_do_not_overlap() {
        for n in NEVER_SENT {
            assert!(
                !SENT.iter().any(|s| s.command == n.command),
                "{:#x}",
                n.command
            );
        }
    }

    // Rule H1: an unguarded builder must not be reachable from a session.
    #[test]
    fn the_unguarded_builder_is_private_to_the_module() {
        let source = include_str!("frame.rs");
        assert!(source.contains("pub(super) fn assemble(") && !source.contains("pub fn assemble("));
    }
}
