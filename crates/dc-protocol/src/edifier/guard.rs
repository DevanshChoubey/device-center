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
    BATTERY, CAPABILITY, DEVICE_STATE, EQ_QUERY, EQ_SET, LDAC_QUERY, NOISE_QUERY, NOISE_SET,
    Request, SOUND_QUERY, SOUND_SET, TIMER_OFF, TIMER_QUERY, TIMER_SET, TOUCH_QUERY, TOUCH_SET,
    VERSION,
};
use super::timer;
use super::touch::{self, Gesture, TouchRow};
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
    // The capability answer, which says whether a listed model has noise control at all (PairFree 67877f47
    // `docs/edifier/PROTOCOL.md` L126-L131: Edifier Connect 8.5.8 reads it on connect, official).
    Sent {
        command: CAPABILITY,
        what: "ask what the device can do (which noise control group, if any)",
        upstream: "not in BudsLink",
        second: [
            Source::Command {
                name: "device_function_query",
                id: 0xD8,
                url: concat!(
                    "https://github.com/Omega-Destroyer/PairFree/blob/",
                    "67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L128"
                ),
                date: "2027-01-01",
            },
            hyperears!("device_function_query", 0xD8, "196"),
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

/// The gestures of `group`, on a model that names its groups.
fn touch_row(protocol: &Protocol, group: u8, gesture: Gesture) -> Option<&'static TouchRow> {
    touch::group(group)
        .filter(|_| protocol.asks_group)?
        .iter()
        .find(|row| row.gesture == gesture)
}

/// The commands of the taps and holds, which rest on the maker's own app alone (rule H2: one official source is enough).
pub static TOUCH_FROM_THE_APP: &[(u8, Source)] = &[
    (
        TOUCH_QUERY,
        Source::Command {
            name: "CommandIndex.getTapQuery (240), asked with [gesture]",
            id: TOUCH_QUERY as u16,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L290",
            date: "2027-01-02",
        },
    ),
    (
        TOUCH_SET,
        Source::Command {
            name: "CommandIndex.getTapSet (241), sent with [gesture, action]",
            id: TOUCH_SET as u16,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L290",
            date: "2027-01-02",
        },
    ),
];

/// The commands of the automatic power-off timer, which rest on the maker's own app alone. Opened by the owner on
/// 2027-01-02. None of them turns the earbuds off at once: that is `CE`, which is never sent.
pub static TIMER_FROM_THE_APP: &[(u8, Source)] = &[
    (
        TIMER_SET,
        Source::Command {
            name: "CommandManager.setTimedShutdown (auto_power_off_set, 209), two bytes of minutes",
            id: TIMER_SET as u16,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L120",
            date: "2027-01-02",
        },
    ),
    (
        TIMER_OFF,
        Source::Command {
            name: "CommandManager.closeTimedShutdown (auto_power_off_cancel, 210)",
            id: TIMER_OFF as u16,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L122",
            date: "2027-01-02",
        },
    ),
    (
        TIMER_QUERY,
        Source::Command {
            name: "CommandManager.getTimedShutdown (auto_power_off_query, 211)",
            id: TIMER_QUERY as u16,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/edifier/PROTOCOL.md#L120",
            date: "2027-01-02",
        },
    ),
];

/// A change of one model that rests on the maker's own app alone (rule H2: one official source is enough).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FromTheApp {
    /// The model, by its name in the catalogue.
    pub model: &'static str,
    /// The command that changes it.
    pub command: u8,
    /// The published reading of the app, and the class and address in it.
    pub source: Source,
    /// Its link.
    pub url: &'static str,
}

const fn from_the_app(
    model: &'static str,
    command: u8,
    name: &'static str,
    url: &'static str,
) -> FromTheApp {
    let source = Source::Command {
        name,
        id: command as u16,
        url,
        date: "2026-12-26",
    };
    FromTheApp {
        model,
        command,
        source,
        url,
    }
}

/// The changes that rest on it. Nobody is known to have tried them on the model (`catalog::not_tried`).
pub static FROM_THE_APP: &[FromTheApp] = &[
    from_the_app(
        "NeoBuds Evo",
        EQ_SET,
        "CommandManager.setEq, classes4.dex 0x004f34c4: 00 classic, 01 dynamic, 02 clear voice, 03 the person's own",
        "https://github.com/trulyliu/NeoBuds-Connect/blob/302ec8157adb94bc216b4658b6dc14e78fe4adae/MECHANICS.md#L144",
    ),
    from_the_app(
        "NeoBuds Evo",
        SOUND_SET,
        "CommandManager.setSceneModeState, classes4.dex 0x004f46dc: 00 off, 01 on",
        "https://github.com/trulyliu/NeoBuds-Connect/blob/302ec8157adb94bc216b4658b6dc14e78fe4adae/MECHANICS.md#L145",
    ),
    // The group is what real earbuds reported (`catalog::NEOBUDS_PRO_3`).
    from_the_app(
        "NeoBuds Pro 3",
        NOISE_SET,
        "ProtocolConfigurations.getANC, group 32: 1 adaptive, 2 high, 3 medium, 4 ambient, 5 wind, 6 off",
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/android/protocol/src/main/kotlin/io/github/omegadestroyer/pairfree/protocol/edifier/EdifierModeTables.kt#L53",
    ),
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
        Request::NoiseControl => ask(NOISE_QUERY, protocol.noise.is_some() || protocol.asks_group),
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
        Request::Capability => ask(CAPABILITY, protocol.asks_group),
        Request::Touch { group, gesture } => {
            touch_row(protocol, group, gesture).map(|_| (TOUCH_QUERY, vec![gesture.wire()]))
        }
        Request::SetTouch {
            group,
            gesture,
            action,
        } => touch_row(protocol, group, gesture)
            .and_then(|row| row.settable(action))
            .map(|index| (TOUCH_SET, vec![gesture.wire(), index])),
        Request::Timer => ask(TIMER_QUERY, protocol.asks_group),
        Request::SetTimer { group, minutes } => protocol
            .asks_group
            .then(|| timer::durations(group))
            .flatten()
            .and_then(|menu| match minutes {
                0 => Some((TIMER_OFF, Vec::new())),
                _ => menu
                    .contains(&minutes)
                    .then(|| (TIMER_SET, minutes.to_be_bytes().to_vec())),
            }),
    };
    let (command, payload) = built.ok_or(Refusal::NotOnModel)?;
    assemble_in(protocol.dialect, command, &payload).ok_or(Refusal::TooLong)
}

#[cfg(test)]
mod tests {
    use super::super::catalog::{MODELS, by_name};
    use super::super::messages::{EqPreset, NoiseMode, SoundMode};
    use super::super::touch::TouchAction;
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

    // derived-doc: PairFree 67877f47 docs/edifier/PROTOCOL.md L290 and `EdifierModeTables.TOUCH_CONTROL`, group 1: a double tap
    // of the left earbud may be told 1 monitor, 2 play or pause, 3 previous, 4 volume up, 5 voice assistant.
    #[test]
    fn a_tap_is_asked_and_changed_as_the_apps_tables_say() {
        let listed = MODELS
            .iter()
            .find(|m| m.protocol.asks_group)
            .unwrap()
            .protocol;
        let ask = Request::Touch {
            group: 1,
            gesture: Gesture::LeftDouble,
        };
        let set = |action| Request::SetTouch {
            group: 1,
            gesture: Gesture::LeftDouble,
            action,
        };
        let bytes = encode_for(listed, ask).unwrap();
        assert_eq!((bytes[2], bytes[5]), (0xF0, 1), "{bytes:02X?}");
        let bytes = encode_for(listed, set(TouchAction::PreviousTrack)).unwrap();
        assert_eq!(
            (bytes[2], &bytes[5..7]),
            (0xF1, &[1, 3][..]),
            "{bytes:02X?}"
        );
        for refused in [
            set(TouchAction::NextTrack),
            Request::SetTouch {
                group: 1,
                gesture: Gesture::LeftTriple,
                action: TouchAction::PlayPause,
            },
            Request::Touch {
                group: 17,
                gesture: Gesture::LeftDouble,
            },
        ] {
            assert_eq!(encode_for(listed, refused), Err(Refusal::NotOnModel));
        }
        // A model that does not say what group it is in is not asked.
        assert_eq!(encode(ask), Err(Refusal::NotOnModel));
        for (command, source) in TOUCH_FROM_THE_APP {
            assert!(source.agrees_id(u16::from(*command)));
            assert!(!NEVER_SENT.iter().any(|n| n.command == *command));
        }
    }

    // Rule H2: the two commands of the taps rest on the named source; without it this fails.
    #[test]
    fn the_touch_commands_have_their_source() {
        for command in [0xF0, 0xF1] {
            assert!(
                TOUCH_FROM_THE_APP.iter().any(|(c, _)| *c == command),
                "{command:02X}"
            );
        }
    }

    // Review of 4171751, 4: no source says what "connection mode" and "Bluetooth mode" switch, and it may be pairing.
    #[test]
    fn what_may_be_pairing_is_never_written() {
        assert!(!TouchAction::ConnectionMode.writable());
        assert!(!TouchAction::BluetoothMode.writable());
    }

    // derived-upstream: PairFree 67877f47 `EdifierSession.kt` `AUTO_POWER_OFF_MENUS` and `data/edifier/commands.json`
    // (`auto_power_off`, 211/209; `auto_power_off_cancel`, 210). Opened by the owner on 2027-01-02.
    #[test]
    fn the_power_off_timer_takes_the_apps_durations_and_nothing_turns_the_earbuds_off() {
        let listed = MODELS
            .iter()
            .find(|m| m.protocol.asks_group)
            .unwrap()
            .protocol;
        let set = |group, minutes| encode_for(listed, Request::SetTimer { group, minutes });
        for (group, menu) in [
            (1, &[10, 20, 30, 60, 90][..]),
            (2, &[5, 15, 30, 60, 180]),
            (3, &[10, 20, 30, 60, 120, 180]),
        ] {
            assert_eq!(timer::durations(group), Some(menu));
            for minutes in 1..=400_u16 {
                let built = set(group, minutes);
                assert_eq!(built.is_ok(), menu.contains(&minutes), "{group} {minutes}");
                if let Ok(bytes) = built {
                    assert_eq!((bytes[2], &bytes[5..7]), (0xD1, &minutes.to_be_bytes()[..]));
                }
            }
            // Off has a command of its own, with nothing after it.
            let bytes = set(group, 0).unwrap();
            assert_eq!((bytes[2], bytes[4]), (0xD2, 0), "{bytes:02X?}");
        }
        assert_eq!(set(0, 30), Err(Refusal::NotOnModel));
        assert_eq!(set(4, 30), Err(Refusal::NotOnModel));
        let bytes = encode_for(listed, Request::Timer).unwrap();
        assert_eq!((bytes[2], bytes[4]), (0xD3, 0));
        assert_eq!(encode(Request::Timer), Err(Refusal::NotOnModel));
        for command in [0xD1, 0xD2, 0xD3] {
            let from_app = TIMER_FROM_THE_APP.iter().find(|(c, _)| *c == command);
            assert!(
                from_app.is_some_and(|(c, s)| s.agrees_id(u16::from(*c))),
                "{command:02X}"
            );
        }
        // Powering off now, disconnecting, pairing and the factory reset stay closed.
        for command in [0x07, 0xCA, 0xCD, 0xCE, 0xCF] {
            assert!(
                NEVER_SENT.iter().any(|n| n.command == command),
                "{command:02X}"
            );
        }
    }

    const TABLE_HASH: u64 = 0xDAAF_91AC_3D2B_002B;

    // derived-upstream: PairFree 67877f47 `EdifierModeTables.TOUCH_CONTROL`, its 82 groups: every gesture's numbers and actions
    // in the order written there, folded into one number by a script that read the Kotlin, not our table.
    #[test]
    fn the_tables_are_the_apps_number_for_number() {
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        let mut fold = |text: &str| {
            for byte in text.bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3);
            }
        };
        for number in 0..=u8::MAX {
            for row in touch::group(number).unwrap_or_default() {
                fold(&format!("{number}/{}:", row.gesture.wire()));
                for (index, action) in row.actions {
                    fold(&format!("{index}={};", action.name()));
                }
            }
        }
        assert_eq!(hash, TABLE_HASH);
    }

    // An action that names an entry of a list of its own is read and never written.
    #[test]
    fn an_action_with_a_list_of_its_own_is_never_written() {
        for number in 0..=u8::MAX {
            for row in touch::group(number).unwrap_or_default() {
                for (_, action) in row.actions {
                    if !action.writable() {
                        assert_eq!(row.settable(*action), None, "{number}");
                    }
                }
            }
        }
        assert_eq!((0..=u8::MAX).filter_map(touch::group).count(), 82);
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

    // provenance: derived-doc: NeoBuds-Connect MECHANICS.md (302ec81) L144 and L145, from Edifier's app 8.5.6; the frame is that of
    // the Evo Pro with these bytes, the sums added up by hand.
    #[test]
    fn what_the_makers_app_alone_shows_has_its_place_in_the_app() {
        for model in super::super::catalog::MODELS {
            let p = model.protocol;
            let of = |command| {
                let mut all = FROM_THE_APP.iter();
                all.find(|a| (a.model, a.command) == (model.name, command))
            };
            let official = |a: &FromTheApp| {
                assert!(a.source.agrees_id(u16::from(a.command)), "{a:?}");
                crate::sources::official(a.url).is_some()
            };
            for command in [NOISE_SET, SOUND_SET, EQ_SET] {
                assert!(
                    of(command).is_none_or(official),
                    "{} {command:02X}",
                    model.name
                );
            }
            if model.name == "NeoBuds Evo" {
                assert!(
                    p.equalizer.is_some_and(|c| !c.settable.is_empty()) && of(EQ_SET).is_some()
                );
                assert!(
                    p.sound_modes.is_some_and(|c| !c.settable.is_empty())
                        && of(SOUND_SET).is_some()
                );
            }
        }
        let evo = by_name(Some("NeoBuds Evo")).unwrap().protocol;
        for (request, bytes) in [
            (
                Request::SetEqualizer(EqPreset::Classic),
                "aa ec c4 00 01 a5 00",
            ),
            (
                Request::SetEqualizer(EqPreset::Dynamic),
                "aa ec c4 00 01 a4 ff",
            ),
            (
                Request::SetEqualizer(EqPreset::Vocal),
                "aa ec c4 00 01 a7 02",
            ),
            (
                Request::SetSoundMode(SoundMode::Music),
                "aa ec 09 00 01 a5 45",
            ),
            (
                Request::SetSoundMode(SoundMode::Game),
                "aa ec 09 00 01 a4 44",
            ),
        ] {
            assert_eq!(encode_for(evo, request).unwrap(), hex(bytes), "{request:?}");
        }
    }

    #[test]
    fn neobuds_pro_3_take_the_modes_of_the_group_they_report() {
        // The six modes: the group and the mode, without a level (PairFree 67877f4
        // docs/edifier/PROTOCOL.md L164-L175; "AmbientSound" has none, "AdjustableAmbientSound" has).
        let pro_3 = by_name(Some("NeoBuds Pro 3")).unwrap();
        let opened = |a: &&FromTheApp| (a.model, a.command) == (pro_3.name, NOISE_SET);
        assert!(FROM_THE_APP.iter().any(|a| opened(&a)));
        for (request, bytes) in [
            (
                Request::SetNoiseControl(NoiseMode::Adaptive),
                "aa ec c1 00 02 85 a4 82",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Deep),
                "aa ec c1 00 02 85 a7 85",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Comfort),
                "aa ec c1 00 02 85 a6 84",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Ambient),
                "aa ec c1 00 02 85 a1 7f",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Wind),
                "aa ec c1 00 02 85 a0 7e",
            ),
            (
                Request::SetNoiseControl(NoiseMode::Off),
                "aa ec c1 00 02 85 a3 81",
            ),
        ] {
            let sent = encode_for(pro_3.protocol, request).unwrap();
            assert_eq!(sent, hex(bytes), "{request:?}");
        }
        assert_eq!(
            encode_for(pro_3.protocol, Request::SetNoiseControl(NoiseMode::Light)),
            Err(Refusal::NotOnModel)
        );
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
            ("NeoBuds Pro 3", Request::Version),
            ("NeoBuds Evo", Request::SetEqualizer(EqPreset::Custom)),
            ("NeoBuds Evo", Request::SetSoundMode(SoundMode::Spatial)),
            ("W200BT Plus", Request::SetEqualizer(EqPreset::Rock)),
            ("WH700NB Pro", Request::Battery),
            ("WH700NB Pro", Request::SetNoiseControl(NoiseMode::Deep)),
            ("WH950NB", Request::DeviceState),
            ("NeoBuds Pro", Request::NoiseControl),
            ("WH950NB", Request::SetNoiseControl(NoiseMode::Deep)),
            ("LolliClip", Request::NoiseControl),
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
