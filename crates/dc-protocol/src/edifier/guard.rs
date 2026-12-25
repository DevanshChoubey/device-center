// The command numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsConfig.js (:64-111), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Each
// is in the X5 Pro log of BudsLink pull request 76 (observed, committed as a fixture) and in
// silverpoetry/HyperEars `docs/edifier-bes-protocol.md` (GPL-3.0, frames of real W860NB PRO and
// 花再 Evo Pro), read 2026-12-05. The commands never sent are from
// marcwgls/earbuds-tray-windows `docs/PROTOCOLS_EDIFIER.md` (GPL-3.0), read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode_for`] (and [`encode`], for a device whose model is not known) is the only way a session
//! builds bytes to send. Every command it builds is on [`SENT`], and only when the model's
//! [`Protocol`] says the model has it. A change goes out only with a value on the model's settable
//! list; for an unknown model that is group `17` (the X5 Pro's) with one of the three modes seen set
//! and reported back on a real X5 Pro.

use thiserror::Error;

use super::catalog::{FAMILY, Protocol};
use super::frame::assemble_in;
use super::messages::{
    BATTERY, DEVICE_STATE, EQ_QUERY, EQ_SET, LDAC_QUERY, NOISE_QUERY, NOISE_SET, Request,
    SOUND_QUERY, SOUND_SET, VERSION,
};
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
    /// Frames of real devices, from two sources that are not BudsLink.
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

/// A line of the `Fit900NB` capture (`OldWooood/edifier-fit900nb`, facts only: its licence is its own).
macro_rules! fit900 {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/OldWooood/edifier-fit900nb/blob/",
                "259d49b6925ed3ef5a544216c73bfb0447d135f2/docs/fit900nb-protocol.md#L",
                $line
            ),
            date: "2026-12-21",
        }
    };
}

/// A line of the W820NB Double Gold capture (`wh201906/mEDIFIER`, MIT).
macro_rules! double_gold {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/wh201906/mEDIFIER/blob/",
                "10056b51ce1b354fdf2b18e35e61f8a0b8520cd5/",
                "doc/KnownCommands/W820NB_Double_Gold.txt#L",
                $line
            ),
            date: "2026-12-21",
        }
    };
}

/// A line of the W830NB capture (`jeromeof/devicePEQ`, 0BSD).
macro_rules! w830 {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/jeromeof/devicePEQ/blob/",
                "f4630d2ef8a7218e850fb5a404b8c7fb91fbd289/",
                "bluetooth_tools/cli_tools/EDIFIER_W830NB_FINDINGS.md#L",
                $line
            ),
            date: "2026-12-21",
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
        what: "change the noise control mode (the modes on the model's settable list)",
        upstream: "edifierBudsConfig.js:70",
        second: [OBSERVED, hyperears!("Set ANC (cmd 0xC1 / 193)", 0xC1, "72")],
    },
    Sent {
        command: BATTERY,
        what: "ask the battery of headphones",
        upstream: "edifierBudsConfig.js:67 (a7fce99)",
        second: [
            fit900!("AA EC D0 00 00 66", 0xD0, "177"),
            double_gold!("sendData:AA01D02194", 0xD0, "172"),
        ],
    },
    Sent {
        command: SOUND_QUERY,
        what: "ask the sound mode (game mode)",
        upstream: "edifierBudsConfig.js:85 (a7fce99)",
        second: [
            fit900!("AA EC 08 00 00 9E", 0x08, "235"),
            double_gold!("sendData:AA010820CC", 0x08, "179"),
        ],
    },
    Sent {
        command: SOUND_SET,
        what: "change the sound mode (game mode)",
        upstream: "edifierBudsConfig.js:86 (a7fce99)",
        second: [
            fit900!("AA EC 09 00 01 01 A1", 0x09, "239"),
            double_gold!("sendData:AA02090120CF", 0x09, "102"),
        ],
    },
    Sent {
        command: EQ_QUERY,
        what: "ask the equalizer preset",
        upstream: "edifierBudsConfig.js:72 (a7fce99)",
        second: [
            w830!("AA EC D5 00 00 6B", 0xD5, "68"),
            double_gold!("sendData:AA01D52199", 0xD5, "111"),
        ],
    },
    Sent {
        command: EQ_SET,
        what: "change the equalizer preset",
        upstream: "edifierBudsConfig.js:73 (a7fce99)",
        second: [
            w830!("AA EC C4 00 01 A5 00", 0xC4, "51"),
            double_gold!("sendData:AA02C401218A", 0xC4, "114"),
        ],
    },
    Sent {
        command: LDAC_QUERY,
        what: "ask the LDAC setting",
        upstream: "edifierBudsConfig.js:95 (a7fce99)",
        second: [
            double_gold!("sendData:AA0148210C", 0x48, "194"),
            Source::Command {
                name: "cmd_read_ldac",
                id: 0x48,
                url: concat!(
                    "https://github.com/Twilight-Xin/SimpleEdifier/blob/",
                    "475d1022a1da1725c495352b4e0f1ce7055bce83/",
                    "app/src/main/res/values/commands.xml#L28"
                ),
                date: "2026-12-21",
            },
        ],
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
    /// The model is not known to have the feature, or to take the value.
    #[error("the model is not known to take this request")]
    NotOnModel,
}

/// The bytes of a request to a device whose model is not known.
///
/// # Errors
/// [`Refusal::NotOnModel`] for what only some models have.
pub fn encode(request: Request) -> Result<Vec<u8>, Refusal> {
    encode_for(&FAMILY, request)
}

/// The bytes of a request to a model that speaks `protocol`.
///
/// # Errors
/// [`Refusal::NotOnModel`] when the model is not known to have the feature or to take the value.
/// [`Refusal::TooLong`], which no request this app builds reaches.
pub fn encode_for(protocol: &Protocol, request: Request) -> Result<Vec<u8>, Refusal> {
    let ask = |command, has: bool| has.then(|| (command, Vec::new()));
    let set = |command, byte: Option<u8>| byte.map(|byte| (command, vec![byte]));
    let built = match request {
        Request::DeviceState | Request::Battery if request != protocol.battery_command() => None,
        Request::DeviceState => ask(DEVICE_STATE, true),
        Request::Battery => ask(BATTERY, true),
        Request::Version => ask(VERSION, protocol.version),
        Request::NoiseControl => ask(NOISE_QUERY, protocol.noise.is_some()),
        Request::SetNoiseControl(mode) => protocol
            .noise
            .and_then(|n| n.payload(mode))
            .map(|payload| (NOISE_SET, payload)),
        Request::SoundMode => ask(SOUND_QUERY, protocol.sound_modes.is_some()),
        Request::SetSoundMode(mode) => set(
            SOUND_SET,
            protocol.sound_modes.and_then(|c| c.settable_byte(mode)),
        ),
        Request::Equalizer => ask(EQ_QUERY, protocol.equalizer.is_some()),
        Request::SetEqualizer(preset) => set(
            EQ_SET,
            protocol.equalizer.and_then(|c| c.settable_byte(preset)),
        ),
        Request::Ldac => ask(LDAC_QUERY, protocol.ldac),
    };
    let (command, payload) = built.ok_or(Refusal::NotOnModel)?;
    assemble_in(protocol.dialect, command, &payload).ok_or(Refusal::TooLong)
}

#[cfg(test)]
mod tests {
    use super::super::catalog::by_name;
    use super::super::messages::{EqPreset, NoiseMode, SoundMode};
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

    // provenance: derived-doc, frames of real devices: mEDIFIER W820NB_Double_Gold.txt (10056b5)
    // L7, L13, L19, L102, L105, L110-L124, L172-L194; edifier-fit900nb docs/fit900nb-protocol.md
    // (259d49b) L133, L219-L253; HyperEars docs/edifier-bes-protocol.md (4b5ab1a) L89, L148, L161;
    // edifier-atom-max investigacao-edifier-atom-max.md (b8dd216) L83, L90
    #[expect(clippy::too_many_lines, reason = "one row per captured frame")]
    #[test]
    fn a_model_gets_the_frames_of_its_own_capture() {
        for (model, request, bytes) in [
            ("W820NB Double Gold", Request::Battery, "aa 01 d0 21 94"),
            ("W820NB Double Gold", Request::Version, "aa 01 c6 21 8a"),
            (
                "W820NB Double Gold",
                Request::NoiseControl,
                "aa 01 cc 21 90",
            ),
            ("W820NB Double Gold", Request::SoundMode, "aa 01 08 20 cc"),
            ("W820NB Double Gold", Request::Equalizer, "aa 01 d5 21 99"),
            ("W820NB Double Gold", Request::Ldac, "aa 01 48 21 0c"),
            (
                "W820NB Double Gold",
                Request::SetNoiseControl(NoiseMode::Off),
                "aa 02 c1 01 21 87",
            ),
            (
                "W820NB Double Gold",
                Request::SetNoiseControl(NoiseMode::NoiseCancelling),
                "aa 02 c1 02 21 88",
            ),
            (
                "W820NB Double Gold",
                Request::SetNoiseControl(NoiseMode::Ambient),
                "aa 02 c1 03 21 89",
            ),
            (
                "W820NB Double Gold",
                Request::SetSoundMode(SoundMode::Game),
                "aa 02 09 01 20 cf",
            ),
            (
                "W820NB Double Gold",
                Request::SetSoundMode(SoundMode::Music),
                "aa 02 09 00 20 ce",
            ),
            (
                "W820NB Double Gold",
                Request::SetEqualizer(EqPreset::Classic),
                "aa 02 c4 00 21 89",
            ),
            (
                "W820NB Double Gold",
                Request::SetEqualizer(EqPreset::Rock),
                "aa 02 c4 03 21 8c",
            ),
            ("Fit900NB", Request::Battery, "aa ec d0 00 00 66"),
            ("Fit900NB", Request::SoundMode, "aa ec 08 00 00 9e"),
            (
                "Fit900NB",
                Request::SetNoiseControl(NoiseMode::Wind),
                "aa ec c1 00 02 10 03 6c",
            ),
            (
                "Fit900NB",
                Request::SetSoundMode(SoundMode::Spatial),
                "aa ec 09 00 01 02 a2",
            ),
            // provenance: derived-doc: QuietFlow docs/protocol-fit900nb.md L56 (f861e06): `C4 [03]`
            // is rock. The sums of these three were added up by hand from the documented layout.
            (
                "Fit900NB",
                Request::SetEqualizer(EqPreset::Rock),
                "aa ec c4 00 01 03 5e",
            ),
            // provenance: derived-doc: edifier-control README.md L58-L68 (08a4f96): `C4 A6` is
            // bass, `09 A7` spatial.
            (
                "W820NB Plus",
                Request::SetEqualizer(EqPreset::Bass),
                "aa ec c4 00 01 a6 01",
            ),
            (
                "W820NB Plus",
                Request::SetSoundMode(SoundMode::Spatial),
                "aa ec 09 00 01 a7 47",
            ),
            // provenance: derived-doc: EncoDeck EdifierSettings.cs L182-L186 (8ee8018).
            (
                "W830NB",
                Request::SetSoundMode(SoundMode::Spatial),
                "aa ec 09 00 01 a7 47",
            ),
            (
                "W860NB PRO",
                Request::SetNoiseControl(NoiseMode::Wind),
                "aa ec c1 00 02 b5 a6 b4",
            ),
            (
                "花再 Evo Pro",
                Request::SetNoiseControl(NoiseMode::Wind),
                "aa ec c1 00 02 be a1 b8",
            ),
            (
                "FitBuds Turbo",
                Request::SetNoiseControl(NoiseMode::Deep),
                "aa ec c1 00 02 1b 01 75",
            ),
            (
                "Atom Max",
                Request::SetNoiseControl(NoiseMode::Off),
                "aa ec c1 00 02 10 05 6e",
            ),
            (
                "Atom Max",
                Request::SetNoiseControl(NoiseMode::Deep),
                "aa ec c1 00 02 10 01 6a",
            ),
        ] {
            let protocol = by_name(Some(model)).unwrap().protocol;
            let built = encode_for(protocol, request).unwrap();
            assert_eq!(built, hex(bytes), "{model} {request:?}");
            assert!(SENT.iter().any(|s| s.command == bytes_command(&built)));
        }
    }

    /// The command of a frame of either version: both have it third.
    fn bytes_command(frame: &[u8]) -> u8 {
        frame[2]
    }

    // What a model is not known to take is never built. FitClip Ultra drops the link on `CC`
    // (EncoDeck EdifierProfiles.cs, 50f492e).
    #[test]
    fn what_a_model_is_not_known_to_take_is_refused() {
        for (model, request) in [
            ("FitClip Ultra", Request::NoiseControl),
            (
                "FitClip Ultra",
                Request::SetNoiseControl(NoiseMode::NoiseCancelling),
            ),
            ("FitClip Ultra", Request::SetSoundMode(SoundMode::Game)),
            ("W820NB", Request::Equalizer),
            ("W820NB", Request::SetEqualizer(EqPreset::Rock)),
            ("W820NB", Request::DeviceState),
            ("W820NB", Request::SetNoiseControl(NoiseMode::Deep)),
            ("W820NB", Request::SetSoundMode(SoundMode::Spatial)),
            ("W820NB Plus", Request::SetNoiseControl(NoiseMode::Wind)),
            ("W820NB Plus", Request::SetEqualizer(EqPreset::Custom)),
            ("Fit900NB", Request::SetEqualizer(EqPreset::Bass)),
            ("W830NB", Request::SetEqualizer(EqPreset::Rock)),
            ("W830NB", Request::SetNoiseControl(NoiseMode::Ambient)),
            ("Atom Max", Request::SetNoiseControl(NoiseMode::Comfort)),
            ("NeoBuds Pro 3", Request::NoiseControl),
            ("NeoBuds Evo", Request::SetEqualizer(EqPreset::Dynamic)),
            ("WH950NB", Request::Battery),
            ("WH950NB", Request::SetNoiseControl(NoiseMode::Deep)),
        ] {
            let protocol = by_name(Some(model)).unwrap().protocol;
            assert_eq!(
                encode_for(protocol, request),
                Err(Refusal::NotOnModel),
                "{model} {request:?}"
            );
        }
        for request in [
            Request::Battery,
            Request::SoundMode,
            Request::Equalizer,
            Request::Ldac,
            Request::SetSoundMode(SoundMode::Game),
            Request::SetEqualizer(EqPreset::Classic),
        ] {
            assert_eq!(encode(request), Err(Refusal::NotOnModel), "{request:?}");
        }
    }
}
