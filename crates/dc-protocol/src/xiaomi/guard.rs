// The commands are derived from BudsLink (https://github.com/maniacx/BudsLink),
// redmiBuds/redmiBudsConfig.js (`MessageType`, `Opcode`, `ConfigType` :71-112), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// The second sources are derived-doc: thetriu/OpenXia (f2650cf) and creeperkafasi/redmi-buds-linux
// (e8a9b48), read 2026-12-05. Neither credits BudsLink or Gadgetbridge.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi wire guard: which frames this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses a command that is not on
//! [`SENT`], a setting it does not list, and a payload this app does not build.

use thiserror::Error;

use super::frame::{Frame, assemble};
use crate::wire::Source;

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The frame kind.
    pub kind: u8,
    /// The opcode.
    pub opcode: u8,
    /// The config id inside a settings read or change.
    pub config: Option<u16>,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// thetriu/OpenXia: captures of the official app and a Redmi Buds 6 Play, and the client built
    /// from them. For auto answer and automatic noise cancelling, which it does not have, what the app itself does.
    pub second: Source,
    /// creeperkafasi/redmi-buds-linux: notes from the vendor app and a capture, tried on a Redmi
    /// Buds 6 Play and 6 Lite. `None` where it does not send the frame.
    pub third: Option<Source>,
}

impl Sent {
    /// The id the sources name: the config id, or the opcode.
    #[must_use]
    pub fn id(&self) -> u16 {
        self.config.unwrap_or(u16::from(self.opcode))
    }
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The opcode.
    pub opcode: u8,
    /// The config id, for a settings read or change; `None` for the whole opcode.
    pub config: Option<u16>,
    /// What it is called.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

macro_rules! openxia {
    ($name:literal, $id:literal, $at:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/thetriu/OpenXia/blob/",
                "f2650cfbc62f8ebbd3c6ded9baac4027053c8f60/",
                $at
            ),
            date: "2026-12-05",
        }
    };
}

macro_rules! rbl {
    ($name:literal, $id:literal, $at:literal) => {
        Some(Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/creeperkafasi/redmi-buds-linux/blob/",
                "e8a9b48b7c15cd4a9dec2fc9d1779a7a1bafad6a/",
                $at
            ),
            date: "2026-12-05",
        })
    };
}

macro_rules! watch_control {
    ($name:literal, $id:literal, $at:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Sam11112222/xiaomi-buds-watch-control/blob/",
                "c4f9e0fd3de97104ac2b341a3bc208cd4cdfe544/",
                $at
            ),
            date: "2026-12-21",
        }
    };
}

/// A public reading of the maker's own app: the settings that are one byte, 0 or 1.
macro_rules! pair_free {
    ($name:literal, $id:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/",
                "629c1344a354dc25a29b02ee1e3cf8718f97fafa/",
                "docs/xiaomi/PROTOCOL.md#L59"
            ),
            date: "2026-12-29",
        }
    };
}

/// The maker's app changes the level with this setting while its mode is in force.
macro_rules! strength {
    () => {
        Source::Command {
            name: "Noise state and level",
            id: 0x000B,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/",
                "629c1344a354dc25a29b02ee1e3cf8718f97fafa/",
                "docs/xiaomi/PROTOCOL.md#L56"
            ),
            date: "2026-12-29",
        }
    };
}

/// The app's own frame, from its log with a real Redmi Buds 8 Pro.
macro_rules! frame_of_the_app {
    () => {
        Source::Command {
            name: "auto answer on",
            id: 0x0003,
            url: concat!(
                "https://github.com/Sam11112222/xiaomi-buds-watch-control/blob/",
                "9bd48654e445a0627b4b3a98f59525f21b832d0e/",
                "app/src/test/java/ProtocolSelfTest.java#L42"
            ),
            date: "2026-12-29",
        }
    };
}

const REQ: u8 = 0xC4;
const RSP: u8 = 0x04;

/// Every command we send, except the answers to reports ([`REPORT_ANSWERS`]).
pub static SENT: &[Sent] = &[
    Sent {
        kind: REQ,
        opcode: 0x50,
        config: None,
        budslink: "AUTH_CHALLENGE",
        second: openxia!("AuthCheckCmd", 0x50, "docs/auth-validation-results.md#L63"),
        third: rbl!("AUTH_CHECK", 0x50, "PROTOCOL.md#L91"),
    },
    Sent {
        kind: REQ,
        opcode: 0x51,
        config: None,
        budslink: "AUTH_CONFIRM",
        second: openxia!(
            "AuthSendCalcResultCmd",
            0x51,
            "docs/auth-validation-results.md#L81"
        ),
        third: rbl!("AUTH_SEND_CALC_RESULT", 0x51, "PROTOCOL.md#L93"),
    },
    Sent {
        kind: RSP,
        opcode: 0x50,
        config: None,
        budslink: "AUTH_CHALLENGE",
        second: openxia!(
            "AuthCheck response",
            0x50,
            "docs/auth-validation-results.md#L102"
        ),
        third: rbl!("0x50 rsp", 0x50, "PROTOCOL.md#L103"),
    },
    Sent {
        kind: RSP,
        opcode: 0x51,
        config: None,
        budslink: "AUTH_CONFIRM",
        second: openxia!(
            "AuthSendCalcResult response",
            0x51,
            "docs/auth-validation-results.md#L114"
        ),
        third: None,
    },
    Sent {
        kind: REQ,
        opcode: 0x02,
        config: None,
        budslink: "GET_DEVICE_INFO",
        second: openxia!(
            "GetTargetInfo",
            0x02,
            "docs/auth-validation-results.md#L282"
        ),
        third: rbl!("GET_TARGET_INFO", 0x02, "PROTOCOL.md#L215"),
    },
    // BudsLink names it and never sends it: it writes config 0x000B instead (see NEVER_SENT).
    Sent {
        kind: REQ,
        opcode: 0x08,
        config: None,
        budslink: "SET_DEVICE_INFO",
        second: openxia!(
            "CMD_SET_TARGET_INFO VendorData{type=4, length=2}",
            0x08,
            "docs/xiaomi-earbuds-analysis.md#L154"
        ),
        third: rbl!("SET_TARGET_INFO attribute 4", 0x08, "PROTOCOL.md#L317"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x0002),
        budslink: "GET_CONFIG GESTURES",
        second: openxia!(
            "app→dev 0xF3 get 0x0002",
            0x0002,
            "docs/feature-capture-findings.md#L191"
        ),
        third: rbl!("gesture click set", 0x0002, "PROTOCOL.md#L291"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x0007),
        budslink: "GET_CONFIG EQ_PRESET",
        second: openxia!(
            "read 0x0007",
            0x0007,
            "docs/feature-capture-findings.md#L83"
        ),
        third: rbl!("sound effect / EQ preset", 0x0007, "PROTOCOL.md#L293"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x000B),
        budslink: "GET_CONFIG ANC",
        second: openxia!(
            "F3 read type=0x000b",
            0x000B,
            "docs/feature-capture-findings.md#L58"
        ),
        third: rbl!("ANC state + level", 0x000B, "PROTOCOL.md#L296"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x002F),
        budslink: "GET_CONFIG LOW_LATENCY",
        second: openxia!(
            "0xF3 type 0x002F",
            0x002F,
            "app/src/main/kotlin/dev/xiabuds/earbuds/deviceconfig/LowLatency.kt#L29"
        ),
        third: rbl!("low latency / game mode", 0x002F, "PROTOCOL.md#L380"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x0002),
        budslink: "SET_CONFIG GESTURES",
        second: openxia!(
            "app→dev 0xF2 single tap",
            0x0002,
            "docs/feature-capture-findings.md#L186"
        ),
        third: rbl!("gestures", 0x0002, "PROTOCOL.md#L381"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x0007),
        budslink: "SET_CONFIG EQ_PRESET",
        second: openxia!("set mode 5", 0x0007, "docs/feature-capture-findings.md#L84"),
        third: rbl!("EQ preset", 0x0007, "PROTOCOL.md#L379"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x002F),
        budslink: "SET_CONFIG LOW_LATENCY",
        second: openxia!(
            "Low latency (0x002f)",
            0x002F,
            "docs/feature-capture-findings.md#L98"
        ),
        third: rbl!("low latency / game mode", 0x002F, "PROTOCOL.md#L380"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x0003),
        budslink: "GET_CONFIG AUTO_ANSWER",
        second: pair_free!("Auto answer", 0x0003),
        third: rbl!("auto-answer", 0x0003, "PROTOCOL.md#L292"),
    },
    Sent {
        kind: REQ,
        opcode: 0xF3,
        config: Some(0x0025),
        budslink: "GET_CONFIG ADAPTIVE_ANC",
        second: pair_free!("Automatic noise cancellation", 0x0025),
        third: None,
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x0003),
        budslink: "SET_CONFIG AUTO_ANSWER",
        second: frame_of_the_app!(),
        third: None,
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x0025),
        budslink: "SET_CONFIG ADAPTIVE_ANC",
        second: pair_free!("Automatic noise cancellation", 0x0025),
        third: None,
    },
    Sent {
        kind: REQ,
        opcode: 0xF2,
        config: Some(0x000B),
        budslink: "SET_CONFIG ANC",
        second: strength!(),
        third: None,
    },
];

/// Our answers to the reports the earbuds send on their own (`0E` status, `F4` a changed setting): status `0`,
/// the report's number and nothing else.
///
/// Here `second` is Sam11112222/xiaomi-buds-watch-control. Its frame for `0E` is from the official app's
/// log with a Redmi Buds 8 Pro (`FEDCBA040E00020003EF`), and its client answers both on a real pair.
/// `docs/xiaomi-id-audit.md`, "Answering the earbuds' reports", has the sources that send another first byte.
pub static REPORT_ANSWERS: &[Sent] = &[
    Sent {
        kind: RSP,
        opcode: 0x0E,
        config: None,
        budslink: "REPORT_STATUS",
        second: watch_control!(
            "ack status push",
            0x0E,
            "app/src/test/java/ProtocolSelfTest.java#L57"
        ),
        third: None,
    },
    Sent {
        kind: RSP,
        opcode: 0xF4,
        config: None,
        budslink: "NOTIFY_CONFIG",
        second: watch_control!(
            "NOTIFY_DEVICE_CONFIG, Packet.response",
            0xF4,
            "app/src/main/java/dev/budswatch/transport/Session.java#L254-L259"
        ),
        third: None,
    },
];

/// Every command we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        opcode: 0x03,
        config: None,
        name: "REBOOT_DEVICE",
        why: "restarts the earbuds",
    },
    NeverSent {
        opcode: 0x06,
        config: None,
        name: "disconnect",
        why: "drops the earbuds' link",
    },
    NeverSent {
        opcode: 0x09,
        config: None,
        name: "GET_DEVICE_RUN_INFO",
        why: "its reply carries the earbuds' addresses, and the sources disagree on what it says",
    },
    NeverSent {
        opcode: 0x42,
        config: None,
        name: "FIND_DEVICE",
        why: "rings the earbuds",
    },
    NeverSent {
        opcode: 0xE1,
        config: None,
        name: "OTA",
        why: "firmware update (0xE1 to 0xE7)",
    },
    NeverSent {
        opcode: 0xF2,
        config: Some(0x0009),
        name: "SET_CONFIG RING_MY_BUDS",
        why: "rings the earbuds",
    },
    NeverSent {
        opcode: 0xF2,
        config: Some(0x000B),
        // Narrowed on 2026-12-29 by the owner, asked "Should I open noise strength for Xiaomi and Redmi earbuds, leaving out the Redmi
        // Buds 6 Lite?": "Open noise strength". The owner later opened transparency types 0 to 2 for the eleven listed models.
        name: "SET_CONFIG ANC",
        why: "a Redmi Buds 6 Lite stores the mode and reads it back but does not switch the sound",
    },
    NeverSent {
        opcode: 0xF2,
        config: Some(0x0037),
        name: "SET_CONFIG EQ_CURVE",
        why: "the sources disagree on what config 0x37 is",
    },
    NeverSent {
        opcode: 0xF3,
        config: Some(0x0027),
        name: "GET_CONFIG SERIAL_NUMBER",
        why: "the serial number is never read",
    },
];

/// Why the guard refused a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The command is not on [`SENT`] or [`REPORT_ANSWERS`].
    #[error("command {kind:#04x} {opcode:#04x} (setting {config:?}) is not one this app sends")]
    NotListed {
        /// The frame kind.
        kind: u8,
        /// The opcode.
        opcode: u8,
        /// The config id, if any.
        config: Option<u16>,
    },
    /// The payload is not one this app builds for the command.
    #[error("payload of command {0:#04x} is not one this app sends")]
    Payload(u8),
}

/// The config ids a settings read or change names; `None` when the payload does not parse.
fn config_ids(frame: &Frame) -> Option<Vec<u16>> {
    match (frame.opcode, frame.payload.as_slice()) {
        (0xF3, ids) if !ids.is_empty() && ids.len() % 2 == 0 => Some(
            ids.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect(),
        ),
        (0xF2, [_, hi, lo, ..]) => Some(vec![u16::from_be_bytes([*hi, *lo])]),
        _ => None,
    }
}

/// The permitted changes of `0x000B`: a cancelling level or an approved transparency type.
/// Which model takes which level is checked before (`dc-api`), because a frame does not say its model.
#[must_use]
pub fn is_strength(frame: &Frame) -> bool {
    frame.opcode == 0xF2
        && (matches!(frame.payload.as_slice(), [0x04, 0x00, 0x0B, 0x01, level] if *level < STRENGTHS)
            || matches!(frame.payload.as_slice(), [0x04, 0x00, 0x0B, 0x02, level] if *level <= 2))
}

/// The most steps a model's list has.
const STRENGTHS: u8 = 20;

fn never(opcode: u8, config: Option<u16>) -> Option<&'static NeverSent> {
    let ota = (0xE1..=0xE7).contains(&opcode);
    NEVER_SENT.iter().find(|n| {
        (n.opcode == opcode || (ota && n.opcode == 0xE1))
            && n.config.is_none_or(|c| Some(c) == config)
    })
}

/// Actions a tap may be given (`8`: none).
const TAP_ACTIONS: [u8; 6] = [1, 2, 3, 4, 5, 8];
/// Actions touch and hold may be given: also `0`, the voice assistant, and `6`, noise control. `9`, a
/// photo, changes the single tap too, and is given to neither.
const HOLD_ACTIONS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 8];

fn gesture_side(kind: u8, action: u8) -> bool {
    action == 0xFF
        || match kind {
            1 | 2 | 4 => TAP_ACTIONS.contains(&action),
            3 => HOLD_ACTIONS.contains(&action),
            _ => false,
        }
}

fn payload_ok(frame: &Frame) -> bool {
    let p = frame.payload.as_slice();
    match (frame.kind, frame.opcode, frame.status) {
        (REQ, 0x50, None) | (RSP, 0x50, Some(0)) => p.len() == 17 && p.first() == Some(&0x01),
        (REQ, 0x51, None) => p == [0x01, 0x00],
        (RSP, 0x51, Some(0)) => p == [0x01],
        (RSP, 0x0E | 0xF4, Some(0)) => p.is_empty(),
        (REQ, 0x02, None) => p == [0xFF; 4],
        // The noise control mode (attribute 4) and no other attribute: 2 switches voice detection
        // and 6 wear detection.
        (REQ, 0x08, None) => matches!(p, [0x02, 0x04, 0..=2]),
        (REQ, 0xF3, None) => {
            let ids = config_ids(frame).unwrap_or_default();
            let unique = ids
                .iter()
                .enumerate()
                .all(|(i, id)| !ids.iter().skip(i.saturating_add(1)).any(|o| o == id));
            !ids.is_empty() && unique
        }
        (REQ, 0xF2, None) => match p {
            [0x03, 0x00, 0x07, preset] => {
                [0, 1, 5, 6, 7, 10, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x15].contains(preset)
            }
            [0x04, 0x00, 0x0B, ..] => is_strength(frame),
            [0x03, 0x00, 0x03 | 0x25 | 0x2F, on] => *on <= 1,
            [0x05, 0x00, 0x02, kind, left, right] => {
                (*left, *right) != (0xFF, 0xFF)
                    && gesture_side(*kind, *left)
                    && gesture_side(*kind, *right)
            }
            _ => false,
        },
        _ => false,
    }
}

/// The bytes of a frame, if it may be sent.
///
/// # Errors
/// [`Refusal`] for anything that is not a frame we send.
pub fn encode(frame: &Frame) -> Result<Vec<u8>, Refusal> {
    let configs: Vec<Option<u16>> = match frame.opcode {
        0xF2 | 0xF3 => match config_ids(frame) {
            Some(ids) => ids.into_iter().map(Some).collect(),
            None => return Err(Refusal::Payload(frame.opcode)),
        },
        _ => vec![None],
    };
    for config in &configs {
        if let Some(n) = never(frame.opcode, *config).filter(|_| !is_strength(frame)) {
            return Err(Refusal::NeverSent(n.name));
        }
        let listed = SENT
            .iter()
            .chain(REPORT_ANSWERS)
            .any(|s| s.kind == frame.kind && s.opcode == frame.opcode && s.config == *config);
        if !listed {
            return Err(Refusal::NotListed {
                kind: frame.kind,
                opcode: frame.opcode,
                config: *config,
            });
        }
    }
    if !payload_ok(frame) {
        return Err(Refusal::Payload(frame.opcode));
    }
    assemble(frame).map_err(|_| Refusal::Payload(frame.opcode))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rule H2.
    #[test]
    fn every_sent_id_has_a_second_source_that_agrees() {
        for s in SENT {
            assert_ne!(s.budslink, "");
            let new =
                matches!(s.config, Some(0x03 | 0x25)) || (s.opcode, s.config) == (0xF2, Some(0x0B));
            let second = match (s.opcode, s.config) {
                (0xF2, Some(0x03)) => "xiaomi-buds-watch-control",
                _ if new => "Omega-Destroyer/PairFree",
                _ => "thetriu/OpenXia",
            };
            for (source, repo) in [(Some(s.second), second), (s.third, "redmi-buds-linux")] {
                let Some(source) = source else { continue };
                assert!(source.agrees_id(s.id()), "{:#x} {:#x}", s.opcode, s.id());
                let Source::Command { url, date, .. } = source else {
                    panic!("{:#x} has no pinned source", s.id());
                };
                assert!(url.contains(repo) && url.contains("/blob/") && url.contains("#L"));
                assert!(!url.contains("BudsLink") && !url.contains("Gadgetbridge"));
                let own = new && repo == second;
                assert_eq!(date, if own { "2026-12-29" } else { "2026-12-05" });
            }
        }
    }

    fn frame(kind: u8, opcode: u8, payload: Vec<u8>) -> Frame {
        Frame {
            kind,
            opcode,
            status: (kind & 0x80 == 0).then_some(0),
            seq: 1,
            payload,
        }
    }

    // Rule H2, for the answers to reports. provenance: derived-doc: the frame is
    // Sam11112222/xiaomi-buds-watch-control ProtocolSelfTest.java:57, c4f9e0f (from the official app's log
    // with a Redmi Buds 8 Pro); the second is the same layout for F4 (Session.java:257-259 there, and
    // BudsLink redmiBudsSocket.js:226, a7fce99). Read 2026-12-21.
    #[test]
    fn reports_are_answered_with_their_number_and_nothing_else() {
        for s in REPORT_ANSWERS {
            assert!(s.second.agrees_id(s.id()));
            let Source::Command { url, .. } = s.second else {
                panic!("{:#x} has no pinned source", s.id());
            };
            assert!(url.contains("xiaomi-buds-watch-control/blob/") && url.contains("#L"));
        }
        let answer = |opcode, seq, payload: Vec<u8>| {
            encode(&Frame {
                seq,
                ..frame(RSP, opcode, payload)
            })
        };
        assert_eq!(
            answer(0x0E, 3, vec![]),
            Ok(vec![0xFE, 0xDC, 0xBA, 0x04, 0x0E, 0, 2, 0, 3, 0xEF])
        );
        assert_eq!(
            answer(0xF4, 9, vec![]),
            Ok(vec![0xFE, 0xDC, 0xBA, 0x04, 0xF4, 0, 2, 0, 9, 0xEF])
        );
        for opcode in [0x0E, 0xF4] {
            assert!(answer(opcode, 3, vec![0]).is_err());
            // Never as a request of our own, nor with another status.
            assert!(encode(&frame(REQ, opcode, vec![])).is_err());
            let mut refused = frame(RSP, opcode, vec![]);
            refused.status = Some(1);
            assert!(encode(&refused).is_err());
        }
        // An empty answer to anything else is refused.
        for opcode in 0..=0xFFu8 {
            let ok = answer(opcode, 1, vec![]).is_ok();
            assert_eq!(ok, matches!(opcode, 0x0E | 0xF4), "{opcode:#x}");
        }
    }

    // Typed out, so a change to the lists cannot move with the test (docs/xiaomi-id-audit.md).
    #[test]
    fn only_these_changes_pass() {
        let mut passed = Vec::new();
        for id in 0..=0xFFu8 {
            for len in [3u8, 4, 5] {
                for value in 0..=0xFFu8 {
                    let mut payload = vec![len, 0x00, id, value];
                    if len == 5 {
                        payload.push(0xFF);
                    }
                    if encode(&frame(REQ, 0xF2, payload.clone())).is_ok() {
                        passed.push(payload);
                    }
                }
            }
        }
        let want: Vec<Vec<u8>> = [
            // provenance: observed by others: the official app's log with a real Redmi Buds 8 Pro, "auto answer on"
            // (Sam11112222/xiaomi-buds-watch-control ProtocolSelfTest.java:42, 9bd4865), read 2026-12-29
            [3, 0, 0x03, 0],
            [3, 0, 0x03, 1],
            [3, 0, 0x07, 0],
            [3, 0, 0x07, 1],
            [3, 0, 0x07, 5],
            [3, 0, 0x07, 6],
            [3, 0, 0x07, 7],
            // provenance: derived-doc: muirbil/Komimi docs/PROTOCOL.md:267 (10, Custom, tried on a
            // Redmi Buds 6 Lite), e1ffbd3, and Omega-Destroyer/PairFree
            // data/xiaomi/products.json (function 2016 of the 5 Pro, 6 Lite, 6 Pro and 8 Pro),
            // 0ebba78, read 2026-12-21
            [3, 0, 0x07, 10],
            // provenance: derived-upstream: BudsLink XiaomiOpenWearStereoPro.js:12-18 (583a2a9, by the
            // owner of a pair), and derived-doc: Omega-Destroyer/PairFree data/xiaomi/products.json
            // (function 2016 of that model: 21, 14, 15, 1, 6), 629c134, read 2026-12-25
            // 11, 12 and 13: the vendor's app (SoundEffectExt, in redmi-buds-linux PROTOCOL.md:400-415,
            // e8a9b48, and PairFree docs/xiaomi/PROTOCOL.md:57, 629c134), of the Xiaomi Buds 4 Pro and 5
            [3, 0, 0x07, 0x0B],
            [3, 0, 0x07, 0x0C],
            [3, 0, 0x07, 0x0D],
            [3, 0, 0x07, 0x0E],
            [3, 0, 0x07, 0x0F],
            [3, 0, 0x07, 0x15],
            // provenance: derived-doc: Omega-Destroyer/PairFree docs/xiaomi/PROTOCOL.md:59 (the app's items that are one byte,
            // 0 or 1), 629c134, read 2026-12-29
            [3, 0, 0x25, 0],
            [3, 0, 0x25, 1],
            [3, 0, 0x2F, 0],
            [3, 0, 0x2F, 1],
        ]
        .iter()
        .map(|p| p.to_vec())
        .collect();
        assert_eq!(passed, want);
        // Gestures: one side, the other left alone.
        let gesture = |kind, left, right| frame(REQ, 0xF2, vec![5, 0, 2, kind, left, right]);
        let mut gestures = Vec::new();
        for kind in 0..=0xFFu8 {
            for action in 0..=0xFFu8 {
                if encode(&gesture(kind, action, 0xFF)).is_ok() {
                    gestures.push((kind, action));
                }
                assert_eq!(
                    encode(&gesture(kind, action, 0xFF)).is_ok(),
                    encode(&gesture(kind, 0xFF, action)).is_ok()
                );
            }
        }
        let mut want = Vec::new();
        for kind in [1, 2, 4] {
            want.extend([1, 2, 3, 4, 5, 8].map(|a| (kind, a)));
        }
        // provenance: derived-doc: redmi-buds-linux PROTOCOL.md:381 (0 to 5 and 8 on a real 6 Play),
        // e8a9b48; xiaomi-buds-watch-control README.md:22 (touch and hold on a real 8 Pro), c4f9e0f
        want.extend([0, 1, 2, 3, 4, 5, 6, 8].map(|a| (3, a)));
        want.sort_unstable();
        assert_eq!(gestures, want);
        assert!(encode(&gesture(4, 0xFF, 0xFF)).is_err());
    }

    // provenance: observed by others: ChristianVeneko/redmi-buds-bar
    // Tests/BudsProtocolTests/Fixtures.swift:19-20 (8c2bedb), recorded with a real Redmi Buds 8, read
    // 2026-12-25
    #[test]
    fn a_noise_control_change_is_the_recorded_frame() {
        for (seq, mode, bytes) in [
            (0x0A, 0, "fedcbac40800040a020400ef"),
            (0x0B, 1, "fedcbac40800040b020401ef"),
        ] {
            let sent = encode(&Frame {
                seq,
                ..frame(REQ, 0x08, vec![2, 4, mode])
            })
            .unwrap();
            let sent: Vec<String> = sent.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(sent.concat(), bytes);
        }
    }

    #[test]
    fn reads_and_the_handshake() {
        let get = |ids: &[u8]| encode(&frame(REQ, 0xF3, ids.to_vec()));
        assert!(get(&[0, 0x02, 0, 0x07, 0, 0x0B, 0, 0x2F]).is_ok());
        assert!(get(&[0, 0x07, 0, 0x07]).is_err());
        assert_eq!(
            get(&[0, 0x27]),
            Err(Refusal::NeverSent("GET_CONFIG SERIAL_NUMBER"))
        );
        assert!(matches!(get(&[0, 0x04]), Err(Refusal::NotListed { .. })));
        assert!(get(&[]).is_err() && get(&[0]).is_err());
        let mut challenge = vec![0x01];
        challenge.extend([0xAB; 16]);
        assert!(encode(&frame(REQ, 0x50, challenge.clone())).is_ok());
        assert!(encode(&frame(RSP, 0x50, challenge)).is_ok());
        assert!(encode(&frame(REQ, 0x51, vec![1, 0])).is_ok());
        assert!(encode(&frame(REQ, 0x51, vec![1, 1])).is_err());
        assert!(encode(&frame(RSP, 0x51, vec![1])).is_ok());
        assert!(encode(&frame(REQ, 0x02, vec![0xFF; 4])).is_ok());
        assert!(encode(&frame(REQ, 0x02, vec![0xFF; 3])).is_err());
        // A refused answer is never sent.
        let mut refused = frame(RSP, 0x51, vec![1]);
        refused.status = Some(1);
        assert!(encode(&refused).is_err());
    }

    #[test]
    fn never_sent_wins() {
        assert_eq!(
            encode(&frame(REQ, 0xF2, vec![4, 0, 0x0B, 0, 0])),
            Err(Refusal::NeverSent("SET_CONFIG ANC"))
        );
        assert_eq!(
            encode(&frame(REQ, 0xF2, vec![4, 0, 0x09, 1, 3])),
            Err(Refusal::NeverSent("SET_CONFIG RING_MY_BUDS"))
        );
        for opcode in [0x03, 0x06, 0x09, 0x42, 0xE1, 0xE4, 0xE7] {
            assert!(matches!(
                encode(&frame(REQ, opcode, vec![0xFF; 4])),
                Err(Refusal::NeverSent(_))
            ));
        }
        // Every other opcode is refused too.
        for opcode in 0..=0xFFu8 {
            for kind in [REQ, RSP, 0xC1, 0x01, 0xC7, 0x07] {
                let ok = encode(&frame(kind, opcode, vec![0xFF; 4])).is_ok();
                assert_eq!(ok, kind == REQ && opcode == 0x02, "{kind:#x} {opcode:#x}");
            }
        }
    }

    // The owner opened cancelling strength and the listed transparency types. Other modes and values remain closed.
    #[test]
    fn only_approved_levels_and_transparency_types_pass_with_000b() {
        let mut passed = Vec::new();
        for len in 0..=0xFFu8 {
            let mode = |mode, level| vec![len, 0, 0x0B, mode, level];
            for m in 0..=0xFFu8 {
                for level in 0..=0xFFu8 {
                    if encode(&frame(REQ, 0xF2, mode(m, level))).is_ok() {
                        passed.push((len, m, level));
                    }
                }
            }
        }
        let mut want: Vec<(u8, u8, u8)> = (0..20).map(|level| (4, 1, level)).collect();
        want.extend((0..3).map(|level| (4, 2, level)));
        assert_eq!(passed, want);
        for payload in [
            vec![3, 0, 0x0B, 1],
            vec![4, 0, 0x0B, 1, 0, 0],
            vec![5, 0, 0x0B, 1, 0, 0],
            vec![4, 0, 0x0B, 1, 0, 3, 0, 0x07, 0],
        ] {
            assert_eq!(
                encode(&frame(REQ, 0xF2, payload)),
                Err(Refusal::NeverSent("SET_CONFIG ANC"))
            );
        }
    }

    // provenance: derived-doc: creeperkafasi/redmi-buds-linux PROTOCOL.md:317-319 (e8a9b48) and
    // muirbil/Komimi docs/PROTOCOL.md:164,184 (e1ffbd3), each with a real Redmi Buds 6 Lite;
    // thetriu/OpenXia docs/xiaomi-earbuds-analysis.md:154 (f2650cf, the vendor's app), read 2026-12-21
    #[test]
    fn only_the_noise_control_mode_of_the_target_info_is_set() {
        let set = |payload: &[u8]| encode(&frame(REQ, 0x08, payload.to_vec()));
        for len in 0..=0xFFu8 {
            for kind in 0..=0xFFu8 {
                for value in [0, 1, 2, 3, 4, 0x7F, 0xFF] {
                    let ok = set(&[len, kind, value]).is_ok();
                    assert_eq!(ok, len == 2 && kind == 4 && value <= 2);
                }
            }
        }
        assert!(set(&[]).is_err() && set(&[2, 4]).is_err());
        assert!(set(&[2, 4, 1, 2, 6, 1]).is_err());
        assert!(encode(&frame(RSP, 0x08, vec![2, 4, 1])).is_err());
    }

    // Rule H1: an unguarded builder must not be reachable from a session.
    #[test]
    fn the_unguarded_builder_is_private_to_the_module() {
        let source = include_str!("frame.rs");
        assert!(source.contains("pub(super) fn assemble(") && !source.contains("pub fn assemble("));
    }
}
