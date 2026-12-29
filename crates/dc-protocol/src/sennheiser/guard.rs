// The command numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// senhBuds/senhBudsConfig.js (:31-205), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// The second sources are derived-doc, each a note of a real device: skurtz97/momentum-anc (MIT) and
// sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol (numbers only), read 2026-12-05.
// The settings added 2026-12-21: BudsLink at a7fce9904492641f69b357772cc4635d13612f83, and captures of
// a real Momentum 4 in Ariazonaa/momentum-control (MIT) and gabors0/smartcontrol-linux (no licence,
// numbers only; a real Momentum True Wireless 4). Which model takes which: `models`.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sennheiser wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses a command that is not on
//! [`SENT`], and a payload this app does not build for it. No other vendor's command can be built,
//! Qualcomm's (`001D`) included.

use thiserror::Error;

use super::frame::assemble;
use super::taps::{Press, TapAction};
use crate::wire::Source;

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// Where the first source has the number: BudsLink as file and line, or the source named there.
    pub upstream: &'static str,
    /// A note of a real device that gives the same number, or a published reading of the maker's app.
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

/// A capture of a real Momentum 4 by `Ariazonaa`: the file under `tests/CapturedPackets`, and the
/// line of the frame sent.
macro_rules! capture {
    ($name:literal, $id:literal, $at:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Ariazonaa/momentum-control/blob/",
                "dee4ab1f6240d68b0eda952bbcd46a1e28ae1bef/tests/CapturedPackets/",
                $at
            ),
            date: "2026-12-21",
        }
    };
}

/// A line of the notes of `gabors0`, tried on a real Momentum True Wireless 4.
macro_rules! tw4_tried {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/gabors0/smartcontrol-linux/blob/",
                "786b3963a562c620067b87cf81dc01768ed8d217/docs/PROTOCOL.md#L",
                $line
            ),
            date: "2026-12-21",
        }
    };
}

/// A capture as `capture!`, of the project as it was read on 2026-12-29: a real Momentum 4, or under `M5` a real Momentum 5.
macro_rules! newer {
    ($name:literal, $id:literal, $at:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Ariazonaa/momentum-control/blob/",
                "d838ebb66ebb1d065144b4d1fb346e27906653a8/tests/CapturedPackets/",
                $at
            ),
            date: "2026-12-29",
        }
    };
}

/// A line of `hellzyeahh/earshot`'s notes (MIT) of the maker's app, Smart Control 4.9.3.
macro_rules! notes {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/hellzyeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/",
                "docs/research/research_notes/Top%20brand%20headset%20protocols/sennheiser.md#L",
                $line
            ),
            date: "2026-12-29",
        }
    };
}

/// The maker's app, as the notes in `notes!` have it (the table at L371-L410).
const APP: &str = "Sennheiser Smart Control 4.9.3";
/// Scharkenberg/momentum5 at 212e009, a program for a real Momentum 5.
const MOMENTUM5: &str = "Momentum5.Protocol/Bindings/ToggleBindings.cs:17";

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
    Sent {
        command: 0x1A03,
        what: "ask the noise control dial",
        upstream: "senhBudsConfig.js:65",
        second: capture!(
            "GetAncLevel",
            0x1A03,
            "2026-09-18_fw3.37.3_stage4-state.json#L27"
        ),
    },
    Sent {
        command: 0x1A02,
        what: "turn the noise control dial",
        upstream: "senhBudsConfig.js:66",
        second: capture!(
            "SetAncLevel",
            0x1A02,
            "2026-09-19_fw3.37.3_stage6-8-anc-writes.json#L76"
        ),
    },
    Sent {
        command: 0x1805,
        what: "ask whether transparency is on",
        upstream: "senhBudsConfig.js:71",
        second: capture!(
            "GetTransparentHearingStatus",
            0x1805,
            "2026-09-18_fw3.37.3_stage4-state.json#L34"
        ),
    },
    Sent {
        command: 0x1804,
        what: "turn transparency on or off",
        upstream: "senhBudsConfig.js:72",
        second: capture!(
            "SetTransparentHearingStatus",
            0x1804,
            "2026-09-19_fw3.37.3_stage6-8-anc-writes.json#L92"
        ),
    },
    Sent {
        command: 0x1803,
        what: "ask the transparency dial",
        upstream: "senhBudsConfig.js:77",
        second: tw4_tried!("Transparency level", 0x1803, "60"),
    },
    Sent {
        command: 0x1802,
        what: "turn the transparency dial",
        upstream: "senhBudsConfig.js:78",
        second: tw4_tried!("Transparency level", 0x1802, "60"),
    },
    Sent {
        command: 0x1801,
        what: "ask whether playback pauses in transparency",
        upstream: "senhBudsConfig.js:110",
        second: capture!(
            "GetTransparentHearingMode",
            0x1801,
            "2026-09-19_fw3.38.3_autopause.json#L21"
        ),
    },
    Sent {
        command: 0x1800,
        what: "change whether playback pauses in transparency",
        upstream: "senhBudsConfig.js:111",
        second: capture!(
            "SetTransparentHearingMode",
            0x1800,
            "2026-09-19_fw3.38.3_autopause.json#L13"
        ),
    },
    Sent {
        command: 0x0401,
        what: "ask whether on-head detection is on",
        upstream: "senhBudsConfig.js:115",
        second: capture!(
            "GetOnHeadDetection",
            0x0401,
            "2026-09-19_fw3.37.3_behavior-setters.json#L21"
        ),
    },
    Sent {
        command: 0x0400,
        what: "turn on-head detection on or off",
        upstream: "senhBudsConfig.js:116",
        second: capture!(
            "SetOnHeadDetection",
            0x0400,
            "2026-09-19_fw3.37.3_behavior-setters.json#L13"
        ),
    },
    Sent {
        command: 0x080D,
        what: "ask whether smart pause is on",
        upstream: "senhBudsConfig.js:120",
        second: capture!(
            "GetSmartPause",
            0x080D,
            "2026-09-19_fw3.37.3_behavior-setters.json#L53"
        ),
    },
    Sent {
        command: 0x080C,
        what: "turn smart pause on or off",
        upstream: "senhBudsConfig.js:121",
        second: capture!(
            "SetSmartPause",
            0x080C,
            "2026-09-19_fw3.37.3_behavior-setters.json#L45"
        ),
    },
    Sent {
        command: 0x080B,
        what: "ask whether calls are answered on their own",
        upstream: "senhBudsConfig.js:125",
        second: capture!(
            "GetAutoAnswer",
            0x080B,
            "2026-09-19_fw3.37.3_behavior-setters.json#L85"
        ),
    },
    Sent {
        command: 0x080A,
        what: "change whether calls are answered on their own",
        upstream: "senhBudsConfig.js:126",
        second: capture!(
            "SetAutoAnswer",
            0x080A,
            "2026-09-19_fw3.37.3_behavior-setters.json#L77"
        ),
    },
    Sent {
        command: 0x0815,
        what: "ask whether comfort call is on",
        upstream: "senhBudsConfig.js:105",
        second: capture!(
            "GetComfortCall",
            0x0815,
            "2026-09-19_fw3.37.3_behavior-setters.json#L117"
        ),
    },
    Sent {
        command: 0x0814,
        what: "turn comfort call on or off",
        upstream: "senhBudsConfig.js:106",
        second: capture!(
            "SetComfortCall",
            0x0814,
            "2026-09-19_fw3.37.3_behavior-setters.json#L109"
        ),
    },
    Sent {
        command: 0x1009,
        what: "ask whether bass boost is on",
        upstream: "senhBudsConfig.js:89",
        second: capture!(
            "GetBassBoost",
            0x1009,
            "2026-09-19_fw3.37.3_eq-band-bass-boost.json#L45"
        ),
    },
    Sent {
        command: 0x1008,
        what: "turn bass boost on or off",
        upstream: "senhBudsConfig.js:90",
        second: capture!(
            "SetBassBoost",
            0x1008,
            "2026-09-19_fw3.37.3_eq-band-bass-boost.json#L37"
        ),
    },
    Sent {
        command: 0x0601,
        what: "ask when the device turns itself off",
        upstream: "senhBudsConfig.js:130",
        second: capture!(
            "GetTimer",
            0x0601,
            "2026-09-19_fw3.37.3_auto-power-off.json#L21"
        ),
    },
    Sent {
        command: 0x0600,
        what: "change when the device turns itself off",
        upstream: "senhBudsConfig.js:131",
        second: capture!(
            "SetTimer",
            0x0600,
            "2026-09-19_fw3.37.3_auto-power-off.json#L13"
        ),
    },
    Sent {
        command: 0x0806,
        what: "ask how loud your own voice is on calls",
        upstream: "senhBudsConfig.js:100",
        second: Source::Command {
            name: "Sidetone, lecture",
            id: 0x0806,
            url: concat!(
                "https://github.com/Asfax03L/momentum-5-control/blob/",
                "ee40f99ab20c043e5be108e6dbcd3905119f61b4/docs/MOMENTUM5.md#L548"
            ),
            date: "2026-12-26",
        },
    },
    Sent {
        command: 0x0805,
        what: "change how loud your own voice is on calls",
        upstream: "senhBudsConfig.js:101",
        second: Source::Command {
            name: "Sidetone, écriture",
            id: 0x0805,
            url: concat!(
                "https://github.com/Asfax03L/momentum-5-control/blob/",
                "ee40f99ab20c043e5be108e6dbcd3905119f61b4/docs/MOMENTUM5.md#L549"
            ),
            date: "2026-12-26",
        },
    },
    Sent {
        command: 0x0804,
        what: "ask for the sound mode",
        upstream: "senhBudsConfig.js:83",
        second: Source::Command {
            name: "Mode audio",
            id: 0x0804,
            url: concat!(
                "https://github.com/Asfax03L/momentum-5-control/blob/",
                "ee40f99ab20c043e5be108e6dbcd3905119f61b4/docs/MOMENTUM5.md#L140"
            ),
            date: "2026-12-26",
        },
    },
    Sent {
        command: 0x0803,
        what: "change the sound mode",
        upstream: "senhBudsConfig.js:84",
        second: Source::Command {
            name: "Speech Clarity",
            id: 0x0803,
            url: concat!(
                "https://github.com/Asfax03L/momentum-5-control/blob/",
                "ee40f99ab20c043e5be108e6dbcd3905119f61b4/docs/MOMENTUM5.md#L270"
            ),
            date: "2026-12-26",
        },
    },
    Sent {
        command: 0x1003,
        what: "ask the equalizer gains",
        // BudsLink reads band by band with `1002`, which old firmware takes as a change. This one is
        // from DanSmith888/omarchy-momentum4 (MIT, a real Momentum 4) at 3710f15.
        upstream: "omarchy-momentum4 PROTOCOL.md:157",
        second: capture!(
            "GetEqAllGains",
            0x1003,
            "2026-09-19_fw3.37.3_eq-band-bass-boost.json#L21"
        ),
    },
    Sent {
        command: 0x1001,
        what: "change one equalizer band",
        upstream: "senhBudsConfig.js:146",
        second: capture!(
            "SetEqBand",
            0x1001,
            "2026-09-19_fw3.37.3_eq-band-bass-boost.json#L13"
        ),
    },
    Sent {
        command: 0x1400,
        what: "ask how many devices it is paired with",
        upstream: "senhBudsConfig.js:181",
        second: capture!(
            "GetPairedDeviceCount",
            0x1400,
            "2026-09-18_fw3.37.3_stage4-state.json#L153"
        ),
    },
    Sent {
        command: 0x1401,
        what: "ask about one paired device",
        upstream: "senhBudsConfig.js:190",
        second: capture!(
            "GetPairedDeviceInfo",
            0x1401,
            "2026-09-18_fw3.37.3_stage4-state.json#L160"
        ),
    },
    Sent {
        command: 0x0802,
        what: "ask what the device says and plays by itself",
        upstream: APP,
        second: newer!(
            "GetAudioPromptMode",
            0x0802,
            "2026-09-19_fw3.37.3_prompts-set.json#L21"
        ),
    },
    Sent {
        command: 0x0801,
        what: "change what the device says and plays by itself",
        upstream: APP,
        second: newer!(
            "SetAudioPromptMode",
            0x0801,
            "2026-09-19_fw3.37.3_prompts-set.json#L13"
        ),
    },
    Sent {
        command: 0x1607,
        what: "ask whether the touch controls are locked",
        upstream: APP,
        second: newer!(
            "GetTouchLock",
            0x1607,
            "2026-09-19_fw3.37.3_touch-wear-podcast.json#L37"
        ),
    },
    Sent {
        command: 0x1606,
        what: "lock or unlock the touch controls",
        upstream: APP,
        second: newer!(
            "SetTouchLock",
            0x1606,
            "2026-09-19_fw3.37.3_touch-wear-podcast.json#L29"
        ),
    },
    Sent {
        command: 0x1601,
        what: "ask what a tap does",
        upstream: APP,
        second: newer!(
            "GetMmiConfig",
            0x1601,
            "2026-09-19_fw3.38.3_gesture-write.json#L21"
        ),
    },
    Sent {
        command: 0x1600,
        what: "change what a tap does",
        upstream: APP,
        second: newer!(
            "SetMmiConfig",
            0x1600,
            "2026-09-19_fw3.38.3_gesture-write.json#L13"
        ),
    },
    Sent {
        command: 0x0800,
        what: "ask which codec is in use",
        upstream: APP,
        second: newer!("GetCodec", 0x0800, "2026-09-19_fw3.38.3_codec.json#L13"),
    },
    Sent {
        command: 0x060B,
        what: "ask whether the battery is protected",
        upstream: APP,
        second: newer!(
            "GetBatteryProtection",
            0x060B,
            "M5/m5-6.21.5-battery-protection.json#L16"
        ),
    },
    Sent {
        command: 0x060A,
        what: "change whether the battery is protected",
        upstream: APP,
        second: newer!(
            "SetBatteryProtection",
            0x060A,
            "M5/m5-6.21.5-battery-protection.json#L21"
        ),
    },
    Sent {
        command: 0x3605,
        what: "ask whether immersive audio is on",
        upstream: MOMENTUM5,
        second: newer!(
            "immersive audio, 3605",
            0x3605,
            "M5/m5-6.21.5-immersive.json#L16"
        ),
    },
    Sent {
        command: 0x3604,
        what: "turn immersive audio on or off",
        upstream: MOMENTUM5,
        second: newer!(
            "immersive audio, 3604",
            0x3604,
            "M5/m5-6.21.5-immersive.json#L41"
        ),
    },
    Sent {
        command: 0x3603,
        what: "ask whether head tracking is on",
        upstream: MOMENTUM5,
        second: newer!(
            "head tracking, 3603",
            0x3603,
            "M5/m5-6.21.5-immersive.json#L21"
        ),
    },
    Sent {
        command: 0x3602,
        what: "turn head tracking on or off",
        upstream: MOMENTUM5,
        second: newer!(
            "head tracking, 3602",
            0x3602,
            "M5/m5-6.21.5-immersive.json#L101"
        ),
    },
    Sent {
        command: 0x1000,
        what: "ask how the equalizer is built",
        upstream: APP,
        second: newer!(
            "GetEqConfig",
            0x1000,
            "2026-09-18_fw3.37.3_stage4-state.json#L62"
        ),
    },
    Sent {
        command: 0x0818,
        what: "ask whether low latency is on",
        upstream: APP,
        second: notes!("Low-latency mode, get", 0x0818, "393"),
    },
    Sent {
        command: 0x0817,
        what: "turn low latency on or off",
        upstream: APP,
        second: notes!("Low-latency mode, set", 0x0817, "393"),
    },
    Sent {
        command: 0x2601,
        what: "ask how light a tap may be",
        upstream: APP,
        second: notes!("Tap sensitivity, get", 0x2601, "400"),
    },
    Sent {
        command: 0x2600,
        what: "change how light a tap may be",
        upstream: APP,
        second: notes!("Tap sensitivity, set", 0x2600, "400"),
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
        command: 0x1002,
        name: "equalizer band",
        why: "a question on new firmware and a change on old firmware; `1003` asks instead",
    },
    NeverSent {
        command: 0x0607,
        name: "power command 0607",
        why: "it took a real Momentum 4 offline",
    },
    NeverSent {
        command: 0x0613,
        name: "power command 0613",
        why: "it took a real Momentum 4 offline",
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

/// The model id, reports, batteries and noise control.
const fn allowed(command: u16, payload: &[u8]) -> bool {
    // `0007`: reports of the battery (03), noise control (0D), transparency (0C) and the equalizer
    // (08) only. `1A00`: adaptive noise cancelling (mode 03) and anti-wind (mode 01) only; the
    // meaning of mode 02 is disputed.
    matches!(
        (command, payload),
        (0x1206 | 0x0603 | 0x0602 | 0x1A05 | 0x1A01, [])
            | (0x0007, [0x03 | 0x0D | 0x0C | 0x08])
            | (0x1A04, [0 | 1])
            | (0x1A00, [0x03, 0 | 1] | [0x01, 0..=2])
    )
}

/// The other settings. A band goes up or down by 60 tenths of a decibel (`C4` to `3C`); the bands 5 to 7
/// are the Momentum 5's (Asfax03L/momentum-5-control ee40f99 `docs/MOMENTUM5.md` L261 and Ariazonaa/momentum-control
/// 48e6dee `tests/CapturedPackets/M5/m5-6.21.5-hardware.json` L830-L867, both changed on a real one); the time
/// until the device turns itself off is never, 900, 1800 or 3600 seconds, of the first timer. Your own voice on calls
/// (`0805`) goes from 0 to 4: a real Momentum 5 took each and reported it (Scharkenberg/Momentum5 0f02671,
/// `Momentum5.Tests/Fixtures/captures/2026-10-15-session3-tier1/frames.json` L2968-L3121); a model with less is held to its own
/// highest ([`super::models::SennheiserModel::sidetone_max`]). The sound mode is the equalizer (1) or speech clarity (2) only.
const fn setting_allowed(command: u16, payload: &[u8]) -> bool {
    matches!(
        (command, payload),
        (
            0x1A03 | 0x1805 | 0x1803 | 0x1801 | 0x0401 | 0x080D | 0x080B | 0x0815 | 0x1009 | 0x1400
            | 0x0806 | 0x0804 | 0x0802 | 0x0800 | 0x1607 | 0x060B | 0x3605 | 0x3603 | 0x1000
            | 0x0818 | 0x2601,
            []
        ) | (0x1A02 | 0x1802, [0..=100])
            | (
                0x1804 | 0x1800 | 0x0400 | 0x080C | 0x080A | 0x0814 | 0x1008 | 0x1606 | 0x060A
                | 0x3604 | 0x3602 | 0x0817,
                [0 | 1]
            )
            | (0x0601 | 0x1003, [0])
            | (0x0805, [0..=4])
            | (0x0801 | 0x2600, [0..=2])
            | (0x0803, [0, 1 | 2])
            | (
                0x0600,
                [0, 0, 0] | [0, 0x03, 0x84] | [0, 0x07, 0x08] | [0, 0x0E, 0x10]
            )
            | (0x1001, [0..=7, 0..=60 | 0xC4..=0xFF])
            | (0x1401, [0..=15])
    )
}

/// Four taps on two earbuds, and the functions this app has a name for and chooses: never 8, which powers the device off, or 19,
/// which disconnects it (`super::taps`).
fn tap_allowed(command: u16, payload: &[u8]) -> bool {
    match (command, payload) {
        (0x1601, [button, tap]) => Press::read([*button, *tap]).is_some(),
        (0x1600, [button, tap, function]) => {
            Press::read([*button, *tap]).is_some()
                && TapAction::read(*function).is_ok_and(TapAction::is_sent)
        }
        _ => false,
    }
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
    if !(allowed(command, payload)
        || setting_allowed(command, payload)
        || tap_allowed(command, payload))
    {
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
            // `1003` is not in BudsLink: two notes of real Momentum 4s have it.
            assert!(
                s.upstream.starts_with("senhBudsConfig.js:")
                    || (s.command == 0x1003 && s.upstream == "omarchy-momentum4 PROTOCOL.md:157")
                    || [APP, MOMENTUM5].contains(&s.upstream)
            );
            let Source::Command { url, date, .. } = s.second else {
                panic!("{:#x} has no pinned source", s.command);
            };
            assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
            assert!(matches!(
                date,
                "2026-12-05" | "2026-12-21" | "2026-12-26" | "2026-12-29"
            ));
        }
    }

    // provenance: the captures and notes each command names in `SENT`, and for the ranges:
    // `1A00` 01: innerpulsenet/mo4 docs/PROTOCOL.md L451-L453 at c1ab451 (auto to max and back on a
    // real Momentum 4); `1001`: `GetEqConfig` of stage4-state.json L62 (5 bands, C4 to 3C); `1802`:
    // gabors0 L60; `0007` 0C and 08: register-features-2-12.json and stage5-notifications.json.
    fn settings() -> Vec<(u16, Vec<u8>)> {
        let mut out = vec![
            (0x0007, vec![0x08]),
            (0x0007, vec![0x0C]),
            (0x0601, vec![0]),
            (0x1003, vec![0]),
            (0x1A00, vec![1, 0]),
            (0x1A00, vec![1, 1]),
            (0x1A00, vec![1, 2]),
            (0x0600, vec![0, 0, 0]),
            (0x0600, vec![0, 0x03, 0x84]),
            (0x0600, vec![0, 0x07, 0x08]),
            (0x0600, vec![0, 0x0E, 0x10]),
        ];
        for ask in [
            0x0401, 0x0804, 0x0806, 0x080B, 0x080D, 0x0815, 0x1009, 0x1400, 0x1801, 0x1803, 0x1805,
            0x1A03, 0x0800, 0x0802, 0x1000, 0x1607, 0x060B, 0x0818, 0x2601, 0x3603, 0x3605,
        ] {
            out.push((ask, vec![]));
        }
        for switch in [
            0x0400, 0x080A, 0x080C, 0x0814, 0x1008, 0x1800, 0x1804, 0x1606, 0x060A, 0x0817, 0x3602,
            0x3604,
        ] {
            out.extend([(switch, vec![0]), (switch, vec![1])]);
        }
        for level in 0..=100 {
            out.extend([(0x1A02, vec![level]), (0x1802, vec![level])]);
        }
        for band in 0..8 {
            for gain in -60_i8..=60 {
                out.push((0x1001, vec![band, gain.to_be_bytes()[0]]));
            }
        }
        out.extend((0..16).map(|i| (0x1401, vec![i])));
        out.extend((0..=4).map(|level| (0x0805, vec![level])));
        for choice in 0..=2 {
            out.extend([(0x0801, vec![choice]), (0x2600, vec![choice])]);
        }
        out.extend([(0x0803, vec![0, 1]), (0x0803, vec![0, 2])]);
        for button in 0..=1 {
            out.extend((1..=4).map(|tap| (0x1601, vec![button, tap])));
        }
        // What the right earbud's taps can be set to; the test below has the rest.
        for tap in 1..=4 {
            let functions = [0, 1, 2, 3, 4, 5, 6, 7, 9, 13, 18];
            out.extend(functions.map(|f| (0x1600, vec![0, tap, f])));
        }
        out
    }

    // Typed out, so a change to the lists cannot move with the test. What each one was seen to do:
    // docs/sennheiser-id-audit.md.
    #[test]
    fn only_the_listed_commands_and_payloads_pass() {
        let mut passed = Vec::new();
        for command in 0..=u16::MAX {
            if encode(command, &[]).is_ok() {
                passed.push((command, vec![]));
            }
            for a in 0..=u8::MAX {
                if encode(command, &[a]).is_ok() {
                    passed.push((command, vec![a]));
                }
                // provenance: observed, Ariazonaa/momentum-control
                // 2026-09-19_fw3.37.3_auto-power-off.json L45 at dee4ab1: `06 00 00 00 00`, "never"
                assert_eq!(
                    encode(command, &[a, 0, 0]).is_ok(),
                    (command, a) == (0x0600, 0)
                );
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
        for command in SENT.iter().map(|s| s.command) {
            for seconds in 0..=u16::MAX {
                let [high, low] = seconds.to_be_bytes();
                if encode(command, &[0, high, low]).is_ok() {
                    passed.push((command, vec![0, high, low]));
                }
            }
        }
        passed.sort();
        let mut expected: Vec<(u16, Vec<u8>)> = vec![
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
        expected.extend(settings());
        expected.sort();
        assert_eq!(passed, expected);
        assert_eq!(
            encode(0x2C02, &[]),
            Err(Refusal::NeverSent("ring an earbud"))
        );
        assert_eq!(encode(0x1A00, &[2, 1]), Err(Refusal::Payload(0x1A00)));
        assert_eq!(encode(0x1A00, &[1, 3]), Err(Refusal::Payload(0x1A00)));
        assert_eq!(encode(0x0003, &[]), Err(Refusal::NotListed(0x0003)));
    }

    // derived-doc: PairFree 67877f4, data/sennheiser/touch.json; 8 powers the device off and 19 disconnects it (earshot 2da98aa
    // `sennheiser.md` L618). 15 and 21 need a firmware this app does not read.
    #[test]
    fn a_tap_never_powers_off_or_disconnects() {
        let mut passed = Vec::new();
        for function in 0..=u8::MAX {
            if encode(0x1600, &[1, 4, function]).is_ok() {
                passed.push(function);
            }
        }
        assert_eq!(passed, [0, 1, 2, 3, 4, 5, 6, 7, 9, 13, 18]);
        for refused in [[2, 1, 1], [0, 0, 1], [0, 5, 1]] {
            assert!(encode(0x1600, &refused).is_err());
        }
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
