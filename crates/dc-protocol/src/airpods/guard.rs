// The packets are facts from BudsLink (https://github.com/maniacx/BudsLink),
// airpods/airpodsConfig.js (:128-194), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. BudsLink
// credits MagicPodsCore and librepods for them; those two are the second sources, each read
// 2026-12-05 (derived-doc): steam3d/MagicPodsCore (GPL-3.0) and librepods-org/librepods (GPL-3.0),
// whose `docs/AAP Definitions.md` notes captures of a real AirPods Pro 2.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The AirPods wire guard: which packets this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. Each packet it builds is on
//! [`SENT`]; adaptive noise control is refused.
//!
//! Five settings left [`NEVER_SENT`], allowed by the owner 2026-12-30: conversational awareness,
//! noise cancelling with one earbud and press speed ([`SENT_SETTINGS`], confirmed by a report or by
//! a new link), and the press-and-hold cycle and automatic ear detection ([`SENT_ONE_WAY`], never
//! shown as confirmed). Nobody is known to have tried our exact way. A packet's id here is its first byte and its
//! opcode (byte 4) as one number: `0x0001` the handshake, `0x040F` the request for reports,
//! `0x0409` a setting.

use thiserror::Error;

use super::messages::{HEADER, NOISE_CONTROL, NoiseMode, Request, SETTING};
use super::send::{Cycle, OneWay, OneWayKind};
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

/// A setting of [`super::send`] this app sends and can never read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentOneWay {
    /// Which setting.
    pub kind: OneWayKind,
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
        kind: TuneKind::ConversationalAwareness,
        sources: [
            librepods_control!("Conversation Detect config", "152"),
            magicpods_setter!(
                "AapSetConversationAwarenessStatus",
                "AapSetConversationAwarenessStatus.cpp"
            ),
        ],
    },
    SentSetting {
        kind: TuneKind::OneBudNoiseCancelling,
        sources: [
            librepods_control!("OneBudANCMode", "111"),
            magicpods_setter!(
                "AapSetNoiseCancellationOneAirPod",
                "AapSetNoiseCancellationOneAirPod.cpp"
            ),
        ],
    },
    SentSetting {
        kind: TuneKind::PressSpeed,
        sources: [
            librepods_control!("DoubleClickInterval", "99"),
            magicpods_setter!("AapSetPressSpeed", "AapSetPressSpeed.cpp"),
        ],
    },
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

/// Every setting of [`super::send`] we send. The models that take each one are in
/// [`super::models`].
pub static SENT_ONE_WAY: &[SentOneWay] = &[
    SentOneWay {
        kind: OneWayKind::PressAndHold,
        sources: [
            librepods_control!("ListeningModeConfigs", "107"),
            Source::Command {
                name: "AapSetPressAndHoldAirPodModeAnc",
                id: 0x0409,
                url: "https://github.com/steam3d/MagicPodsCore/blob/31714b419cd9b93368105d0dfb27f4b321a25818/src/sdk/aap/setters/AapSetPressAndHoldAirPodModeAnc.cpp#L19",
                date: "2026-12-30",
            },
        ],
    },
    SentOneWay {
        kind: OneWayKind::EarDetection,
        sources: [
            librepods_control!("Ear Detection", "81"),
            Source::Command {
                name: "SetEarDetectionEnabled",
                id: 0x0409,
                url: "https://github.com/d4rken-org/capod/blob/60e560366443eb527559e85c80b90653d71e7bcc/app/src/main/java/eu/darken/capod/pods/core/apple/aap/protocol/DefaultAapDeviceProfile.kt#L96",
                date: "2026-12-30",
            },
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
        name: "adaptive audio noise level (09 2E)",
        why: "the device does not report a change, so nothing could confirm it",
    },
    NeverSent {
        name: "press-and-hold time (09 18)",
        why: "the device does not report a change, and the owner has not allowed it",
    },
    NeverSent {
        name: "press-and-hold action (09 16)",
        why: "the sources disagree on the action numbers",
    },
    NeverSent {
        name: "allow off in the listening modes (09 34)",
        why: "the device does not report it, so nothing could confirm it",
    },
    NeverSent {
        name: "rename (1A)",
        why: "changes the device's name",
    },
    NeverSent {
        name: "case sounds (12)",
        why: "playing sounds in the ear is not offered",
    },
    NeverSent {
        name: "hearing and transparency tuning (53)",
        why: "hearing settings are health data",
    },
    NeverSent {
        name: "head tracking (17)",
        why: "outside what this app offers",
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The mode is not one this app sends.
    #[error("noise control mode {0:?} is not one this app sends")]
    Mode(NoiseMode),
    /// Press and hold must keep two modes to step through.
    #[error("press and hold needs at least two modes")]
    Cycle,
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
        Request::SendOneWay(what) => {
            if let OneWay::PressAndHold(cycle) = what
                && cycle.modes().len() < Cycle::MIN
            {
                return Err(Refusal::Cycle);
            }
            Ok(packet(&[
                SETTING,
                0x00,
                what.id(),
                what.byte(),
                0x00,
                0x00,
                0x00,
            ]))
        }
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
        use super::super::tune::{PressSpeed, SwipeLength, Tune};
        for (tune, bytes) in [
            (Tune::ConversationalAwareness(true), "28 01"),
            (Tune::ConversationalAwareness(false), "28 02"),
            (Tune::OneBudNoiseCancelling(true), "1b 01"),
            (Tune::OneBudNoiseCancelling(false), "1b 02"),
            (Tune::PressSpeed(PressSpeed::Default), "17 00"),
            (Tune::PressSpeed(PressSpeed::Slower), "17 01"),
            (Tune::PressSpeed(PressSpeed::Slowest), "17 02"),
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

    // Rule H2: the two settings that are only sent, two separate projects each.
    #[test]
    fn every_one_way_setting_has_two_sources_that_agree() {
        let kinds: Vec<_> = SENT_ONE_WAY.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [OneWayKind::PressAndHold, OneWayKind::EarDetection]);
        for s in SENT_ONE_WAY {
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

    // derived-doc: librepods docs/control_commands.md L81-L83, L107-L109; capod
    // DefaultAapDeviceProfile.kt:96-97; MagicPodsCore AapPressAndHoldAirPodModeAnc.h:11-14.
    #[test]
    fn the_one_way_settings_and_their_bytes() {
        use NoiseMode::{Adaptive, NoiseCancelling, Off, Transparency};
        for (what, bytes) in [
            (OneWay::EarDetection(true), "0a 01"),
            (OneWay::EarDetection(false), "0a 02"),
            (
                OneWay::PressAndHold(Cycle::of(&[NoiseCancelling, Transparency])),
                "1a 06",
            ),
            (
                OneWay::PressAndHold(Cycle::of(&[Off, NoiseCancelling, Transparency, Adaptive])),
                "1a 0f",
            ),
        ] {
            assert_eq!(
                encode(Request::SendOneWay(what)),
                Ok(hex(&format!("04 00 04 00 09 00 {bytes} 00 00 00"))),
                "{what:?}"
            );
        }
    }

    // What stayed on the never-sent list when the owner took five settings off it (2026-12-30): no request
    // this app can build is one of these.
    #[test]
    fn nothing_on_the_never_sent_list_can_be_built() {
        use super::super::tune::Tune;
        let modes = [
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Transparency,
            NoiseMode::Adaptive,
        ];
        let mut all = vec![Request::Handshake, Request::Notifications];
        all.extend(modes.map(Request::SetNoiseControl));
        for kind in TuneKind::ALL {
            all.extend((0..=255).filter_map(|raw| Tune::of(kind, raw).ok().map(Request::SetTune)));
        }
        for mask in 0..16 {
            let chosen: Vec<_> = (0..4)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| modes[i])
                .collect();
            all.push(Request::SendOneWay(OneWay::PressAndHold(Cycle::of(
                &chosen,
            ))));
        }
        for packet in all.into_iter().filter_map(|r| encode(r).ok()) {
            // 4D the features packet, 1A rename, 12 / 53 / 17 case sounds, hearing and head tracking
            assert!(
                ![0x4D, 0x1A, 0x12, 0x53, 0x17].contains(&packet[4]),
                "{packet:02x?}"
            );
            if packet[4] == SETTING {
                // 2E adaptive level, 18 press-and-hold time, 16 its action, 34 allow off
                assert!(
                    ![0x2E, 0x18, 0x16, 0x34].contains(&packet[6]),
                    "{packet:02x?}"
                );
                assert_ne!(packet[6..8], [NOISE_CONTROL, 0x04], "{packet:02x?}");
            }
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
