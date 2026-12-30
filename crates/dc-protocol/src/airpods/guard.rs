// The packets are facts from BudsLink (https://github.com/maniacx/BudsLink),
// airpods/airpodsConfig.js (:128-194), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. BudsLink
// credits MagicPodsCore and librepods for them; those two are the second sources, each read
// 2026-12-05 (derived-doc): steam3d/MagicPodsCore (GPL-3.0) and librepods-org/librepods (GPL-3.0),
// whose `docs/AAP Definitions.md` notes captures of a real AirPods Pro 2.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The AirPods wire guard: which packets this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. Each packet it builds is on
//! [`SENT`]; adaptive noise control is refused. A packet's id here is its first byte and its
//! opcode (byte 4) as one number: `0x0001` the handshake, `0x040F` the request for reports,
//! `0x0409` a setting.

use thiserror::Error;

use super::messages::{HEADER, NOISE_CONTROL, NoiseMode, Request, SETTING};
use super::tune::TuneKind;
use crate::wire::Source;

/// A packet we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Its id (see the module documentation).
    pub id: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// Where BudsLink has it (first source), as file and line.
    pub upstream: &'static str,
    /// The two sources BudsLink credits, each giving the same bytes.
    pub second: [Source; 2],
}

/// A setting of [`super::tune`] this app changes: a packet `0x0409` with its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentSetting {
    /// Which setting.
    pub kind: TuneKind,
    /// Two separate projects, each with the number and the values.
    pub sources: [Source; 2],
}

/// A packet that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of librepods `docs/AAP Definitions.md`.
macro_rules! librepods {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/librepods-org/librepods/blob/",
                "89356c08cea3db0b6b54792d9329d09a87cc85fa/docs/AAP%20Definitions.md#L",
                $line
            ),
            date: "2026-12-05",
        }
    };
}

/// A line of librepods `docs/control_commands.md`.
macro_rules! librepods_control {
    ($name:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: 0x0409,
            url: concat!(
                "https://github.com/librepods-org/librepods/blob/",
                "89356c08cea3db0b6b54792d9329d09a87cc85fa/docs/control_commands.md#L",
                $line
            ),
            date: "2026-12-30",
        }
    };
}

/// A line of a `MagicPodsCore` setter under `src/sdk/aap/`, read 2026-12-30.
macro_rules! magicpods_setter {
    ($name:literal, $file:literal) => {
        Source::Command {
            name: $name,
            id: 0x0409,
            url: concat!(
                "https://github.com/steam3d/MagicPodsCore/blob/",
                "31714b419cd9b93368105d0dfb27f4b321a25818/src/sdk/aap/setters/",
                $file,
                "#L18"
            ),
            date: "2026-12-30",
        }
    };
}

/// A line of a `MagicPodsCore` file under `src/sdk/aap/`.
macro_rules! magicpods {
    ($name:literal, $id:literal, $file:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/steam3d/MagicPodsCore/blob/",
                "31714b419cd9b93368105d0dfb27f4b321a25818/src/sdk/aap/",
                $file,
                "#L",
                $line
            ),
            date: "2026-12-05",
        }
    };
}

/// Every packet we send.
pub static SENT: &[Sent] = &[
    Sent {
        id: 0x0001,
        what: "open the session",
        upstream: "airpodsConfig.js:133",
        second: [
            librepods!("Handshake", 0x0001, "9"),
            magicpods!("AapInit", 0x0001, "setters/AapInit.cpp", "15"),
        ],
    },
    Sent {
        id: 0x040F,
        what: "ask for every report",
        upstream: "airpodsConfig.js:142",
        second: [
            librepods!("Requesting notifications", 0x040F, "41"),
            magicpods!(
                "AapEnableNotifications",
                0x040F,
                "setters/AapEnableNotifications.cpp",
                "16"
            ),
        ],
    },
    Sent {
        id: 0x0409,
        what: "change the noise control mode (off, noise cancelling, transparency)",
        upstream: "airpodsConfig.js:176",
        second: [
            librepods!("Changing Noise Control", 0x0409, "196"),
            magicpods!("AapSetAnc", 0x0409, "setters/AapSetAnc.cpp", "19"),
        ],
    },
];

/// Every setting of [`super::tune`] we change. The models that have each one are in
/// [`super::models`]. The earbuds report these when the link opens and not when they change.
pub static SENT_SETTINGS: &[SentSetting] = &[
    SentSetting {
        kind: TuneKind::PersonalizedVolume,
        sources: [
            librepods_control!("Adaptive Volume Config", "145"),
            magicpods_setter!("AapSetPersonalizedVolume", "AapSetPersonalizedVolume.cpp"),
        ],
    },
    SentSetting {
        kind: TuneKind::VolumeSwipe,
        sources: [
            librepods_control!("VolumeSwipeMode", "141"),
            magicpods_setter!("AapSetVolumeSwipe", "AapSetVolumeSwipe.cpp"),
        ],
    },
    SentSetting {
        kind: TuneKind::VolumeSwipeLength,
        sources: [
            librepods_control!("VolumeSwipeInterval", "134"),
            magicpods_setter!("AapSetVolumeSwipeLength", "AapSetVolumeSwipeLength.cpp"),
        ],
    },
];

/// Every packet we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        name: "set specific features (4D)",
        why: "it changes how the earbuds behave and each source sends other bytes",
    },
    NeverSent {
        name: "adaptive noise control (09 0D 04)",
        why: "it works only after the specific features packet, which is never sent",
    },
    NeverSent {
        name: "conversational awareness (09 28)",
        why: "the device does not report a change, so nothing could confirm it",
    },
    NeverSent {
        name: "adaptive audio noise level (09 2E)",
        why: "the device does not report a change, so nothing could confirm it",
    },
    NeverSent {
        name: "noise cancelling with one earbud (09 1B)",
        why: "the device does not report a change, so nothing could confirm it",
    },
    NeverSent {
        name: "press speed, press-and-hold time and press-and-hold action (09 17, 09 18, 09 16)",
        why: "the device does not report a change, and the sources disagree on the action numbers",
    },
    NeverSent {
        name: "ear detection on or off (09 0A)",
        why: "no source shows the device reporting a change",
    },
    NeverSent {
        name: "listening mode and press-and-hold cycle (09 34, 09 1A)",
        why: "the device does not report them, so nothing could confirm them",
    },
    NeverSent {
        name: "rename (1A)",
        why: "changes the device's name",
    },
    NeverSent {
        name: "case sounds, hearing and transparency tuning, head tracking (12, 53, 17)",
        why: "outside what this app offers; hearing settings are health data",
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The mode is not one this app sends.
    #[error("noise control mode {0:?} is not one this app sends")]
    Mode(NoiseMode),
}

/// The packet of a request, if it may be sent.
///
/// # Errors
/// [`Refusal::Mode`] for adaptive noise control.
pub fn encode(request: Request) -> Result<Vec<u8>, Refusal> {
    match request {
        Request::Handshake => Ok(vec![
            0x00, 0x00, 0x04, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ]),
        Request::Notifications => Ok(packet(&[0x0F, 0x00, 0xFF, 0xFF, 0xFF, 0xFF])),
        Request::SetNoiseControl(
            mode @ (NoiseMode::Off | NoiseMode::NoiseCancelling | NoiseMode::Transparency),
        ) => Ok(packet(&[
            SETTING,
            0x00,
            NOISE_CONTROL,
            mode.byte(),
            0x00,
            0x00,
            0x00,
        ])),
        Request::SetNoiseControl(mode @ NoiseMode::Adaptive) => Err(Refusal::Mode(mode)),
        Request::SetTune(tune) => Ok(packet(&[
            SETTING,
            0x00,
            tune.kind().id(),
            tune.byte(),
            0x00,
            0x00,
            0x00,
        ])),
    }
}

fn packet(body: &[u8]) -> Vec<u8> {
    let mut out = HEADER.to_vec();
    out.extend_from_slice(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    fn id(packet: &[u8]) -> u16 {
        u16::from_be_bytes([packet[0], packet[4]])
    }

    // Rule H2: two sources each, neither of them BudsLink.
    #[test]
    fn every_sent_packet_has_two_sources_that_agree() {
        for s in SENT {
            assert!(s.upstream.starts_with("airpodsConfig.js:") && !s.what.is_empty());
            for source in s.second {
                assert!(source.agrees_id(s.id));
                let Source::Command { url, date, .. } = source else {
                    panic!("{:#x} has no pinned source", s.id);
                };
                assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
                assert_eq!(date, "2026-12-05");
            }
        }
    }

    // Rule H2: two separate projects each, pinned.
    #[test]
    fn every_setting_has_two_sources_that_agree() {
        let kinds: Vec<_> = SENT_SETTINGS.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, TuneKind::ALL);
        for s in SENT_SETTINGS {
            let projects = s.sources.map(|source| {
                assert!(source.agrees_id(0x0409));
                let Source::Command { url, date, .. } = source else {
                    panic!("{:?} has no pinned source", s.kind);
                };
                assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
                assert_eq!(date, "2026-12-30");
                url.split('/').nth(4)
            });
            assert_ne!(projects[0], projects[1]);
        }
    }

    // derived-doc: librepods docs/control_commands.md L134-L148; MagicPodsCore
    // AapSetVolumeSwipe.cpp:18, AapVolumeSwipeLengthMode.h.
    #[test]
    fn every_setting_and_its_bytes() {
        use super::super::tune::{SwipeLength, Tune};
        for (tune, bytes) in [
            (Tune::PersonalizedVolume(true), "26 01"),
            (Tune::PersonalizedVolume(false), "26 02"),
            (Tune::VolumeSwipe(true), "25 01"),
            (Tune::VolumeSwipe(false), "25 02"),
            (Tune::VolumeSwipeLength(SwipeLength::Default), "23 00"),
            (Tune::VolumeSwipeLength(SwipeLength::Longer), "23 01"),
            (Tune::VolumeSwipeLength(SwipeLength::Longest), "23 02"),
        ] {
            let built = encode(Request::SetTune(tune));
            assert_eq!(
                built,
                Ok(hex(&format!("04 00 04 00 09 00 {bytes} 00 00 00"))),
                "{tune:?}"
            );
            assert!(built.is_ok_and(|p| SENT.iter().any(|s| s.id == id(&p))));
        }
    }

    // Typed out, so a change to the guard cannot move with the test. derived-doc: librepods
    // docs/AAP Definitions.md L9, L41, L196-L204; MagicPodsCore AapInit.cpp:15,
    // AapSetAnc.cpp:19.
    #[test]
    fn every_request_and_its_bytes() {
        let all = [
            Request::Handshake,
            Request::Notifications,
            Request::SetNoiseControl(NoiseMode::Off),
            Request::SetNoiseControl(NoiseMode::NoiseCancelling),
            Request::SetNoiseControl(NoiseMode::Transparency),
            Request::SetNoiseControl(NoiseMode::Adaptive),
        ];
        let built: Vec<_> = all.iter().map(|r| encode(*r)).collect();
        assert_eq!(
            built,
            vec![
                Ok(hex("00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00")),
                Ok(hex("04 00 04 00 0f 00 ff ff ff ff")),
                Ok(hex("04 00 04 00 09 00 0d 01 00 00 00")),
                Ok(hex("04 00 04 00 09 00 0d 02 00 00 00")),
                Ok(hex("04 00 04 00 09 00 0d 03 00 00 00")),
                Err(Refusal::Mode(NoiseMode::Adaptive)),
            ]
        );
        for packet in built.into_iter().flatten() {
            assert!(SENT.iter().any(|s| s.id == id(&packet)));
        }
    }
}
