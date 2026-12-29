// The command numbers are derived from BudsLink (https://github.com/maniacx/BudsLink),
// cambridgeBuds/cambridgeBudsConfig.js (`CaCmd` :60-81), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// The second sources are derived-doc: Sa1-t/a100-anc-widget, read 2026-12-05 (facts only).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Melomania A100 wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses a command that is not on
//! [`SENT`], and a payload this app does not build for it. No other vendor's command can be built.

use thiserror::Error;

use super::frame::assemble;
use crate::wire::Source;

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source that gives the same number.
    pub second: Source,
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command.
    pub command: u16,
    /// What it is called.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of the notes and sources of `Sa1-t/a100-anc-widget`, tried on a real A100.
macro_rules! second {
    ($name:literal, $id:literal, $at:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Sa1-t/a100-anc-widget/blob/",
                "9583b5184c901557521b30cc452ec4bd497cbd60/docs/",
                $at
            ),
            date: "2026-12-05",
        }
    };
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: 0x000E,
        budslink: "SET_NOISE_CONTROL",
        second: second!(
            "SWITCH_AMBIENT_NOISE_MODE",
            0x000E,
            "single-ear-mode.md#L66"
        ),
    },
    Sent {
        command: 0x0208,
        budslink: "SET_MONO",
        second: second!("SET_MONO_MODE", 0x0208, "audio-features.md#L35"),
    },
    Sent {
        command: 0x0209,
        budslink: "GET_MONO",
        second: second!("GET_MONO_MODE", 0x0209, "audio-features.md#L34"),
    },
];

/// Every command we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[NeverSent {
    command: 0x000F,
    name: "ANC SET",
    why: "a real A100 neither answers it nor changes its mode",
}];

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
    // 03 of `000E` is "toggle": which mode it ends in is not known beforehand.
    if !matches!(
        (command, payload),
        (0x000E, [0..=2]) | (0x0208, [0 | 1]) | (0x0209, [])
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
            assert!(s.second.agrees_id(s.command) && !s.budslink.is_empty());
            let Source::Command { url, date, .. } = s.second else {
                panic!("{:#x} has no pinned source", s.command);
            };
            assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
            assert_eq!(date, "2026-12-05");
        }
    }

    // Typed out, so a change to the lists cannot move with the test. What each one was seen to do:
    // docs/cambridge-id-audit.md.
    #[test]
    fn only_three_commands_with_six_payloads_pass() {
        let mut passed = Vec::new();
        for command in 0..=u16::MAX {
            if encode(command, &[]).is_ok() {
                passed.push((command, None));
            }
            for value in 0..=u8::MAX {
                if encode(command, &[value]).is_ok() {
                    passed.push((command, Some(value)));
                }
                assert!(encode(command, &[value, 0]).is_err());
            }
        }
        assert_eq!(
            passed,
            [
                (0x000E, Some(0)),
                (0x000E, Some(1)),
                (0x000E, Some(2)),
                (0x0208, Some(0)),
                (0x0208, Some(1)),
                (0x0209, None),
            ]
        );
        assert_eq!(encode(0x000F, &[1]), Err(Refusal::NeverSent("ANC SET")));
        assert_eq!(encode(0x000D, &[]), Err(Refusal::NotListed(0x000D)));
        assert_eq!(encode(0x000E, &[3]), Err(Refusal::Payload(0x000E)));
    }

    // Rule H1: an unguarded builder must not be reachable from a session.
    #[test]
    fn the_unguarded_builder_is_private_to_the_module() {
        let source = include_str!("frame.rs");
        assert!(source.contains("pub(super) fn assemble(") && !source.contains("pub fn assemble("));
    }
}

/// Encode a request for the five Melomania Connect models. The A100 remains on `encode`.
///
/// Commands use the GAIA v3 feature in bits 9 onward, with command type zero. Writes require
/// a subsequent matching readback in the session; a successful encode is not confirmation.
///
/// # Errors
/// Returns a refusal for unknown models, unsupported controls, commands or payloads.
pub fn encode_connect(model: &str, command: u16, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    let caps = super::models::connect_caps(model).ok_or(Refusal::NotListed(command))?;
    let allowed = match (command, payload) {
        // API level, battery, firmware, timeout and ambient reads.
        (0x0002..=0x0004 | 0x0009 | 0x0010, []) => true,
        // Off, high/medium/low ANC, and low/high/voice transparency.
        (0x000F, [0..=6]) => true,
        // Never, thirty minutes, or one hour, in hours/minutes/seconds.
        (0x0008, [0, 0, 0] | [0, 30, 0] | [1, 0, 0]) => true,
        (0x0200 | 0x0206, [0 | 1]) | (0x0201 | 0x0207, []) => true,
        (0x0208, [0 | 1]) | (0x0209, []) => caps.mono,
        (0x020A, [0 | 1]) | (0x020B, []) => caps.sleep,
        (0x0014, [0 | 1]) | (0x0015, []) => caps.loudness,
        (0x0019, [0 | 1]) | (0x001A, []) => caps.side_tone,
        _ => false,
    };
    if !allowed {
        return Err(Refusal::Payload(command));
    }
    assemble(command, payload).ok_or(Refusal::Payload(command))
}

#[cfg(test)]
mod connect_tests {
    use super::*;

    #[test]
    fn model_scope_and_optional_controls_are_enforced() {
        for name in [
            "Melomania A100 SE",
            "Melomania M100",
            "Melomania P100",
            "Melomania P100 SE",
            "Melomania X100",
        ] {
            assert!(encode_connect(name, 0x000F, &[5]).is_ok());
            assert!(encode_connect(name, 0x000F, &[7]).is_err());
            assert!(encode_connect(name, 0x0008, &[0, 30, 0]).is_ok());
            assert!(encode_connect(name, 0x0008, &[0, 20, 0]).is_err());
        }
        assert!(encode_connect("Melomania A100", 0x000F, &[1]).is_err());
        assert!(encode(0x000F, &[1]).is_err());
        assert!(encode_connect("Melomania X100", 0x0208, &[1]).is_err());
        assert!(encode_connect("Melomania M100", 0x0208, &[1]).is_ok());
        assert!(encode_connect("Melomania P100", 0x0019, &[1]).is_ok());
        assert!(encode_connect("Melomania M100", 0x0019, &[1]).is_err());
    }
}
