//! Tests of the Sony wire guard (rule "Wire safety"). They are never loosened: a new command
//! goes on a list with its sources, or it stays off.

use std::collections::BTreeSet;

use super::*;
use crate::model::{NcCycle, SonyCaps, TouchFunction};
use crate::sony::frame::{Frame, FrameError, encode};
use crate::sony::listed::{GENERAL_SLOTS, Listed, ListedSettings};
use crate::sony::v1::{
    self, AutoPowerOff, BatteryKind, EqPreset, ListeningMode, MessageError, NcAsmSetting,
    PowerOffTime, Request, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
};
use crate::sony::v2::{self, Context, PowerOffListing, TenBandPreset, TouchListing, VoiceListing};
use crate::wire::Source;

mod never_sent;
mod tables;

const DIALECTS: [Dialect; 2] = [Dialect::V1, Dialect::V2];
const KINDS: [MessageType; 2] = [MessageType::Command1, MessageType::Command2];

fn key(c: &SentCommand) -> (u8, u8, u8, u8) {
    (c.dialect as u8, kind_byte(c.kind), c.opcode, c.sub)
}

fn kind_byte(kind: MessageType) -> u8 {
    kind.to_byte()
}

// The same opcode means different things on v1 and v2: 0x22 is power off on v1 and the battery
// request on v2. The guard is per dialect and per kind.
#[test]
fn the_same_opcode_is_judged_per_dialect_and_kind() {
    assert!(matches!(
        check(Dialect::V1, MessageType::Command1, &[0x22, 0x00, 0x01]),
        Err(Refusal::NeverSent { opcode: 0x22, .. })
    ));
    assert_eq!(
        check(Dialect::V2, MessageType::Command1, &[0x22, 0x00]),
        Ok(())
    );
    assert!(matches!(
        check(Dialect::V2, MessageType::Command1, &[0x24, 0x03, 0x01]),
        Err(Refusal::NeverSent { opcode: 0x24, .. })
    ));
    // 0x24 is not a power command on v1, and nothing lists it there: refused as unlisted.
    assert!(matches!(
        check(Dialect::V1, MessageType::Command1, &[0x24, 0x03, 0x01]),
        Err(Refusal::NotListed { .. })
    ));
    // 0x46 is sound position on Command 1 and voice notifications on Command 2.
    assert!(matches!(
        check(Dialect::V1, MessageType::Command1, &[0x46, 0x01, 0x01]),
        Err(Refusal::NotListed { .. })
    ));
    assert_eq!(
        check(Dialect::V1, MessageType::Command2, &[0x46, 0x01, 0x01]),
        Ok(())
    );
}

// ---- the guard --------------------------------------------------------------------------------

#[test]
fn every_listed_command_gets_its_verdict() {
    for c in SENT_COMMANDS {
        assert_eq!(
            check(c.dialect, c.kind, &[c.opcode, c.sub, 0x00, 0x00]),
            Ok(()),
            "{c:?}"
        );
    }
    for d in DISABLED_COMMANDS {
        assert_eq!(
            check(d.dialect, d.kind, &[d.opcode, d.sub, 0x00]),
            Err(Refusal::Disabled { reason: d.reason }),
            "{d:?}"
        );
    }
    for n in NEVER_SENT {
        for dialect in DIALECTS {
            if !n.scope.covers(dialect) {
                continue;
            }
            // An entry with no sub-id: whatever the sub-id, and even with none at all. An entry
            // with one: that sub-id, whatever follows it.
            let payloads = match n.sub {
                None => vec![
                    vec![n.opcode],
                    vec![n.opcode, 0x00],
                    vec![n.opcode, 0x7F, 0x01],
                ],
                Some(sub) => vec![vec![n.opcode, sub], vec![n.opcode, sub, 0x01, 0x02]],
            };
            for payload in payloads {
                assert!(
                    matches!(
                        check(dialect, n.kind, &payload),
                        Err(Refusal::NeverSent { opcode, name }) if opcode == n.opcode && name == n.name
                    ),
                    "{n:?} {payload:02x?}"
                );
            }
        }
    }
}

// Fail closed: of every (dialect, kind, opcode, sub), only the sent ones pass.
#[test]
fn everything_not_listed_is_refused() {
    let mut passed = BTreeSet::new();
    for dialect in DIALECTS {
        for kind in KINDS {
            for opcode in 0..=u8::MAX {
                for sub in 0..=u8::MAX {
                    if check(dialect, kind, &[opcode, sub]).is_ok() {
                        passed.insert((dialect as u8, kind_byte(kind), opcode, sub));
                    }
                }
            }
        }
    }
    let listed: BTreeSet<_> = SENT_COMMANDS.iter().map(key).collect();
    assert_eq!(passed, listed);
}

#[test]
fn only_commands_pass_and_acks_with_no_payload() {
    for dialect in DIALECTS {
        assert_eq!(check(dialect, MessageType::Ack, &[]), Ok(()));
        assert!(check(dialect, MessageType::Ack, &[0x00, 0x00]).is_err());
        assert!(check(dialect, MessageType::Unknown(0x55), &[0x00, 0x00]).is_err());
        assert!(check(dialect, MessageType::Unknown(0x55), &[]).is_err());
        for kind in KINDS {
            assert!(check(dialect, kind, &[]).is_err(), "an empty command");
            assert!(check(dialect, kind, &[0x00]).is_err(), "no sub-id byte");
        }
    }
}

// The guard is in the encode path.
#[test]
fn encode_refuses_what_the_guard_refuses_and_writes_what_it_allows() {
    let frame = |kind, payload: &[u8]| Frame {
        kind,
        seq: 0,
        payload: payload.to_vec(),
    };
    assert!(matches!(
        encode(
            Dialect::V1,
            &frame(MessageType::Command1, &[0x22, 0x00, 0x01])
        ),
        Err(FrameError::NeverSent { opcode: 0x22, .. })
    ));
    assert!(matches!(
        encode(Dialect::V2, &frame(MessageType::Command2, &[0x46, 0x03])),
        Err(FrameError::Disabled { .. })
    ));
    assert_eq!(
        encode(Dialect::V2, &frame(MessageType::Command1, &[0x56, 0x31])),
        Err(FrameError::Disabled {
            reason: "not confirmed on this model yet, so Device Center does not show it"
        })
    );
    assert_eq!(
        encode(Dialect::V1, &frame(MessageType::Command1, &[0xFE, 0x00])),
        Err(FrameError::NotListed)
    );
    // The bytes of a frame we do send are exactly the unguarded framing of it.
    let ok = frame(MessageType::Command1, &[0x00, 0x00]);
    assert_eq!(
        encode(Dialect::V1, &ok).as_deref(),
        Ok(&[
            0x3E, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x0E, 0x3C
        ][..])
    );
    // ACKs pass.
    assert!(encode(Dialect::V1, &frame(MessageType::Ack, &[])).is_ok());
}

// ---- structural enumeration -------------------------------------------------------------------

// One entry per `Request` variant, written once: the macro makes `Kind` and `KIND_LIST` from the
// same list. `kind_of` matches `Request` exhaustively (no wildcard), so a new variant fails to
// compile until it has a `Kind`; `values_of` matches `Kind` exhaustively, so a new `Kind` fails to
// compile until its values are listed. A variant cannot be left out of the guard test.
macro_rules! kinds {
    ($($k:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Kind { $($k),* }
        const KIND_LIST: &[Kind] = &[$(Kind::$k),*];
    };
}

kinds!(
    ProtocolInfo,
    Firmware,
    SupportFunctions,
    SupportFunctions2,
    Battery,
    Equalizer,
    NcAsm,
    SetNcAsm,
    SetEqPreset,
    SetEqBands,
    SetTenBands,
    SetTenBandPreset,
    SpeakToChat,
    SetSpeakToChat,
    SpeakToChatConfig,
    SetSpeakToChatConfig,
    PauseWhenTakenOff,
    SetPauseWhenTakenOff,
    AutoPowerOff,
    SetAutoPowerOff,
    Dsee,
    SetDsee,
    VoiceNotifications,
    SetVoiceNotifications,
    PairedHosts,
    TouchFunctions,
    TouchChoices,
    SetTouchFunctions,
    NcCycle,
    SetNcCycle,
    Listed,
    SetListed,
    GeneralName,
    ListedAvailable,
);

fn kind_of(request: &Request) -> Kind {
    match request {
        Request::ProtocolInfo => Kind::ProtocolInfo,
        Request::Firmware => Kind::Firmware,
        Request::SupportFunctions => Kind::SupportFunctions,
        Request::SupportFunctions2 => Kind::SupportFunctions2,
        Request::Battery(_) => Kind::Battery,
        Request::Equalizer => Kind::Equalizer,
        Request::NcAsm { .. } => Kind::NcAsm,
        Request::SetNcAsm(_) => Kind::SetNcAsm,
        Request::SetEqPreset(_) => Kind::SetEqPreset,
        Request::SetEqBands { .. } => Kind::SetEqBands,
        Request::SetTenBands(_) => Kind::SetTenBands,
        Request::SetTenBandPreset(_) => Kind::SetTenBandPreset,
        Request::SpeakToChat => Kind::SpeakToChat,
        Request::SetSpeakToChat(_) => Kind::SetSpeakToChat,
        Request::SpeakToChatConfig => Kind::SpeakToChatConfig,
        Request::SetSpeakToChatConfig { .. } => Kind::SetSpeakToChatConfig,
        Request::PauseWhenTakenOff => Kind::PauseWhenTakenOff,
        Request::SetPauseWhenTakenOff(_) => Kind::SetPauseWhenTakenOff,
        Request::AutoPowerOff => Kind::AutoPowerOff,
        Request::SetAutoPowerOff(_) => Kind::SetAutoPowerOff,
        Request::Dsee => Kind::Dsee,
        Request::SetDsee(_) => Kind::SetDsee,
        Request::VoiceNotifications => Kind::VoiceNotifications,
        Request::SetVoiceNotifications(_) => Kind::SetVoiceNotifications,
        Request::PairedHosts => Kind::PairedHosts,
        Request::TouchFunctions => Kind::TouchFunctions,
        Request::TouchChoices => Kind::TouchChoices,
        Request::SetTouchFunctions { .. } => Kind::SetTouchFunctions,
        Request::NcCycle => Kind::NcCycle,
        Request::SetNcCycle(_) => Kind::SetNcCycle,
        Request::Listed(_) => Kind::Listed,
        Request::SetListed(..) => Kind::SetListed,
        Request::GeneralName(_) => Kind::GeneralName,
        Request::ListedAvailable(_) => Kind::ListedAvailable,
    }
}

const PRESETS: [EqPreset; 13] = [
    EqPreset::Off,
    EqPreset::Bright,
    EqPreset::Excited,
    EqPreset::Mellow,
    EqPreset::Relaxed,
    EqPreset::Vocal,
    EqPreset::TrebleBoost,
    EqPreset::BassBoost,
    EqPreset::Speech,
    EqPreset::Manual,
    EqPreset::Custom1,
    EqPreset::Custom2,
    EqPreset::Unknown(0x77),
];

const TOUCH: [TouchFunction; 10] = [
    TouchFunction::NoiseControl,
    TouchFunction::NoiseControlQuickAccess,
    TouchFunction::Volume,
    TouchFunction::Playback,
    TouchFunction::Nothing,
    TouchFunction::Tracks,
    TouchFunction::QuickAccess,
    TouchFunction::ListeningModeQuickAccess,
    TouchFunction::NoiseControlListeningMode,
    TouchFunction::Unknown(0x45),
];

fn bools(make: fn(bool) -> Request) -> Vec<Request> {
    vec![make(false), make(true)]
}

/// Every value of one kind of request.
#[allow(
    clippy::too_many_lines,
    reason = "one arm per request kind: the enumeration is the point"
)]
fn values_of(kind: Kind) -> Vec<Request> {
    match kind {
        Kind::ProtocolInfo => vec![Request::ProtocolInfo],
        Kind::Firmware => vec![Request::Firmware],
        Kind::SupportFunctions => vec![Request::SupportFunctions],
        Kind::SupportFunctions2 => vec![Request::SupportFunctions2],
        Kind::Battery => [BatteryKind::Single, BatteryKind::Dual, BatteryKind::Case]
            .into_iter()
            .map(Request::Battery)
            .collect(),
        Kind::Equalizer => vec![Request::Equalizer],
        // Every flavour v1 can ask for (`asm_type_for` of any support list); v2 ignores the byte.
        Kind::NcAsm => {
            let mut types: BTreeSet<u8> = (0..=u8::MAX).map(|id| v1::asm_type_for(&[id])).collect();
            types.insert(v1::asm_type_for(&[]));
            types
                .into_iter()
                .map(|asm_type| Request::NcAsm { asm_type })
                .collect()
        }
        Kind::SetNcAsm => {
            let mut all = Vec::new();
            for mode in [
                ListeningMode::NoiseCancelling,
                ListeningMode::Ambient,
                ListeningMode::Wind,
                ListeningMode::Off,
            ] {
                for focus_on_voice in [false, true] {
                    for ambient_level in [0, 1, 20, 21] {
                        all.push(Request::SetNcAsm(NcAsmSetting {
                            mode,
                            focus_on_voice,
                            ambient_level,
                        }));
                    }
                }
            }
            all
        }
        Kind::SetEqPreset => PRESETS.into_iter().map(Request::SetEqPreset).collect(),
        Kind::SetEqBands => PRESETS
            .into_iter()
            .flat_map(|preset| {
                [[0i8; 6], [-10; 6], [10; 6], [11; 6]]
                    .into_iter()
                    .map(move |bands| Request::SetEqBands { preset, bands })
            })
            .collect(),
        Kind::SetTenBands => [[0i8; 10], [-6; 10], [6; 10], [7; 10]]
            .into_iter()
            .map(Request::SetTenBands)
            .collect(),
        Kind::SetTenBandPreset => (0..=u8::MAX)
            .map(|code| Request::SetTenBandPreset(TenBandPreset::from_code(code)))
            .collect(),
        Kind::SpeakToChat => vec![Request::SpeakToChat],
        Kind::SetSpeakToChat => bools(Request::SetSpeakToChat),
        Kind::SpeakToChatConfig => vec![Request::SpeakToChatConfig],
        Kind::SetSpeakToChatConfig => {
            let mut all = Vec::new();
            for sensitivity in [
                Speak2ChatSensitivity::Auto,
                Speak2ChatSensitivity::High,
                Speak2ChatSensitivity::Low,
                Speak2ChatSensitivity::Unknown(9),
            ] {
                for timeout in [
                    Speak2ChatTimeout::Short,
                    Speak2ChatTimeout::Standard,
                    Speak2ChatTimeout::Long,
                    Speak2ChatTimeout::Off,
                    Speak2ChatTimeout::Unknown(9),
                ] {
                    for focus_on_voice in [Some(false), Some(true), None] {
                        all.push(Request::SetSpeakToChatConfig {
                            config: SpeakToChatConfig {
                                sensitivity,
                                timeout,
                            },
                            focus_on_voice,
                        });
                    }
                }
            }
            all
        }
        Kind::PauseWhenTakenOff => vec![Request::PauseWhenTakenOff],
        Kind::SetPauseWhenTakenOff => bools(Request::SetPauseWhenTakenOff),
        Kind::AutoPowerOff => vec![Request::AutoPowerOff],
        Kind::SetAutoPowerOff => [
            AutoPowerOff::Off,
            AutoPowerOff::WhenTakenOff,
            AutoPowerOff::After(PowerOffTime::Min5),
            AutoPowerOff::After(PowerOffTime::Min30),
            AutoPowerOff::After(PowerOffTime::Hour1),
            AutoPowerOff::After(PowerOffTime::Hour3),
            AutoPowerOff::After(PowerOffTime::Unknown(9)),
        ]
        .into_iter()
        .map(Request::SetAutoPowerOff)
        .collect(),
        Kind::Dsee => vec![Request::Dsee],
        Kind::SetDsee => bools(Request::SetDsee),
        Kind::VoiceNotifications => vec![Request::VoiceNotifications],
        Kind::SetVoiceNotifications => bools(Request::SetVoiceNotifications),
        Kind::PairedHosts => vec![Request::PairedHosts],
        Kind::TouchFunctions => vec![Request::TouchFunctions],
        Kind::TouchChoices => vec![Request::TouchChoices],
        Kind::SetTouchFunctions => {
            let mut all = Vec::new();
            for left in TOUCH {
                for right in TOUCH {
                    all.push(Request::SetTouchFunctions { left, right });
                }
            }
            all
        }
        Kind::NcCycle => vec![Request::NcCycle],
        Kind::SetNcCycle => [
            NcCycle::NcAmbientOff,
            NcCycle::NcAmbient,
            NcCycle::NcOff,
            NcCycle::AmbientOff,
            NcCycle::Unknown(0x09),
        ]
        .into_iter()
        .map(Request::SetNcCycle)
        .collect(),
        Kind::Listed => Listed::ALL.into_iter().map(Request::Listed).collect(),
        Kind::SetListed => Listed::ALL
            .into_iter()
            .flat_map(|setting| (0..4).map(move |value| Request::SetListed(setting, value)))
            .collect(),
        Kind::GeneralName => GENERAL_SLOTS
            .into_iter()
            .map(Request::GeneralName)
            .collect(),
        Kind::ListedAvailable => Listed::ALL
            .into_iter()
            .map(Request::ListedAvailable)
            .collect(),
    }
}

fn every_request() -> Vec<Request> {
    for k in KIND_LIST {
        let values = values_of(*k);
        assert!(!values.is_empty(), "{k:?} has no values");
        assert!(
            values.iter().all(|r| kind_of(r) == *k),
            "{k:?} has a value of another kind"
        );
    }
    KIND_LIST.iter().flat_map(|k| values_of(*k)).collect()
}

fn caps_variants() -> Vec<SonyCaps> {
    let mut all = Vec::new();
    for wind in [false, true] {
        for by_time in [false, true] {
            all.push(SonyCaps {
                ambient_sound_control: true,
                wind_noise_reduction: wind,
                auto_power_off_by_time: by_time,
                ..SonyCaps::NONE
            });
            // Every touch sensor function and the noise control cycle, so their requests build.
            all.push(SonyCaps {
                ambient_sound_control: true,
                wind_noise_reduction: wind,
                auto_power_off_by_time: by_time,
                touch_functions: &TOUCH,
                nc_cycle: true,
                ..SonyCaps::NONE
            });
        }
    }
    // The ten-band equalizer and the adaptive-ambient noise control, both writable, and the same
    // on a model that is only read.
    for read_only in [false, true] {
        all.push(SonyCaps {
            ambient_sound_control: true,
            equalizer_ten_bands: true,
            ten_band_writes: true,
            adaptive_ambient_writes: true,
            ten_band_preset_types: &[0x00, 0x04],
            dual_single_writes: true,
            voice_guidance: true,
            read_only,
            ..SonyCaps::NONE
        });
    }
    all
}

/// Adds the adaptive-ambient bytes a device reports before a write of type 0x19 can be built.
// provenance: derived-doc, the ambient push a WH-1000XM6 sent (Sony-Sound-Studio
// docs/research/v2-ncasm-19-schema.md, c089ec8f, read 2026-12-21).
fn adaptive_reported(context: &mut Context) {
    context.note_adaptive(
        MessageType::Command1,
        &[0x69, 0x19, 0x01, 0x01, 0x01, 0x00, 0x01, 0x00, 0x00],
    );
}

/// Every setting a device can list itself, in each of the four places a general setting can have, with the background
/// music reported.
// provenance: derived-doc, the layouts of mos9527 ProtocolV2T1.hpp (GsRetCapability, AudioRetParamBGMMode), 04fedecb.
fn own_listings() -> Vec<ListedSettings> {
    let functions = [0x12, 0x26, 0x2C, 0xE5, 0xE6, 0xE8, 0xE9, 0xF0, 0xFA, 0xFF];
    let mut all = Vec::new();
    for background in [0xE4, 0xEB] {
        for (at, slot) in GENERAL_SLOTS.into_iter().enumerate() {
            let mut t1 = functions.to_vec();
            t1.push(background);
            t1.extend(GENERAL_SLOTS);
            let mut own = ListedSettings::from_support(&t1);
            let settings = [
                Listed::TouchPanel,
                Listed::VoiceInCalls,
                Listed::TapSensitivity,
            ];
            let slots = GENERAL_SLOTS.into_iter().cycle().skip(at);
            for (place, setting) in slots.zip(settings) {
                let message = v1::Message::GeneralNamed {
                    slot: place,
                    setting: Some(setting),
                };
                own.note(&message, &[]);
            }
            let report = v1::Message::Listed {
                setting: Listed::BackgroundMusic,
                value: 0,
                room: Some(0),
                pushed: false,
            };
            own.note(&report, &[0xE7, 0x03, 0x01, slot & 1]);
            all.push(own);
        }
    }
    all
}

/// Contexts the support list can actually produce: each field takes every value
/// [`Context::from_support`] can give it, one field at a time.
fn reachable_contexts() -> Vec<Context> {
    let listed: Vec<Context> = (0..=u8::MAX)
        .map(|id| Context::from_support(&[id]))
        .collect();
    let mut all = vec![Context::default()];
    let base = Context::from_support(&[]);
    for own in own_listings() {
        let mut c = base.clone();
        c.own = own;
        all.push(c);
    }
    // The paired-host type comes from the T2 list ([`Context::learn_t2`]).
    for id in 0..=u8::MAX {
        let mut c = base.clone();
        c.learn_t2(&[id]);
        all.push(c.clone());
        // On a model two sources agree on, it also decides the voice notifications.
        c.voice = VoiceListing::Waiting;
        c.learn_t2(&[id]);
        all.push(c);
    }
    for l in &listed {
        let mut c = base.clone();
        c.battery_single = l.battery_single;
        all.push(c);
        let mut c = base.clone();
        c.battery_dual = l.battery_dual;
        all.push(c);
        let mut c = base.clone();
        c.battery_case = l.battery_case;
        all.push(c);
        let mut c = base.clone();
        c.eq_inquiry = l.eq_inquiry;
        all.push(c.clone());
        c.ten_bands = true;
        all.push(c);
        let mut c = base.clone();
        c.asm_type = l.asm_type;
        all.push(c.clone());
        adaptive_reported(&mut c);
        all.push(c);
        let mut c = base.clone();
        c.touch = l.touch;
        c.nc_cycle = l.nc_cycle;
        all.push(c);
        let mut c = base.clone();
        c.power_off = l.power_off;
        all.push(c);
    }
    all
}

/// Contexts that vary one dimension at a time over all 256 values of it, plus the default.
fn context_variants() -> Vec<Context> {
    let base = Context {
        listed: true,
        battery_single: Some(0x00),
        battery_dual: Some(0x01),
        battery_case: Some(0x02),
        eq_inquiry: 0x00,
        asm_type: Some(0x15),
        connection_type: 0x02,
        touch: TouchListing::Listed,
        touch_choices: None,
        power_off: PowerOffListing::Wearing,
        equalizer: v2::Listing::Listed,
        dsee: v2::Listing::Listed,
        nc_cycle: true,
        ten_bands: false,
        voice: VoiceListing::Listed,
        adaptive: None,
        own: ListedSettings::default(),
    };
    let mut all = vec![Context::default(), base.clone()];
    for own in own_listings() {
        all.push(Context {
            own,
            ..base.clone()
        });
    }
    for touch in [TouchListing::Listed, TouchListing::LimitedOnly] {
        all.push(Context {
            touch,
            touch_choices: Some(v2::TouchChoices {
                left: TOUCH.to_vec(),
                right: TOUCH.to_vec(),
            }),
            ..base.clone()
        });
    }
    for power_off in [PowerOffListing::Timer, PowerOffListing::NotListed] {
        all.push(Context {
            power_off,
            ..base.clone()
        });
    }
    for b in 0..=u8::MAX {
        let mut c = base.clone();
        c.battery_single = Some(b);
        c.battery_dual = Some(b);
        c.battery_case = Some(b);
        all.push(c);
        let mut c = base.clone();
        c.eq_inquiry = b;
        all.push(c.clone());
        c.ten_bands = true;
        all.push(c);
        let mut c = base.clone();
        c.asm_type = Some(b);
        all.push(c.clone());
        adaptive_reported(&mut c);
        all.push(c);
        let mut c = base.clone();
        c.connection_type = b;
        all.push(c);
    }
    all
}

/// The unguarded payload and its kind for each request in each configuration, per dialect, with
/// the v2 contexts the support list can produce.
fn all_built() -> Vec<(Dialect, MessageType, Vec<u8>)> {
    let mut out = Vec::new();
    for request in every_request() {
        for caps in caps_variants() {
            if let Ok(payload) = request.build_unguarded(&caps) {
                out.push((Dialect::V1, request.message_type(), payload));
            }
            for context in reachable_contexts() {
                if let Ok(payload) = v2::build_unguarded(&request, &caps, &context) {
                    out.push((Dialect::V2, v2::message_type(&request), payload));
                }
            }
        }
    }
    out
}

// Every payload any request can build lands on a row of the tables: sent, disabled or never
// sent. A builder that produces an unlisted command (a new request, a new sub-id from a support
// list) fails here, before it can fail on a device.
#[test]
fn every_built_payload_is_on_a_list() {
    for (dialect, kind, payload) in all_built() {
        let listed = SENT_COMMANDS.iter().any(|c| {
            c.dialect == dialect && c.kind == kind && c.opcode == payload[0] && c.sub == payload[1]
        }) || DISABLED_COMMANDS.iter().any(|d| {
            d.dialect == dialect && d.kind == kind && d.opcode == payload[0] && d.sub == payload[1]
        });
        assert!(
            listed,
            "{dialect:?} {kind:?} builds {payload:02x?}, which is on no list"
        );
    }
}

// Independent of the allowlist: nothing a request builds is a command that must never be sent.
#[test]
fn no_request_builds_a_denied_command() {
    for (dialect, kind, payload) in all_built() {
        if let Some(name) = never_sent(dialect, kind, payload[0], payload.get(1).copied()) {
            panic!("{dialect:?} {kind:?} builds {payload:02x?} = {name}, which must never be sent");
        }
    }
}

// The public payload builders run the guard: what they return is on the sent list, and what is
// turned off comes back as `Disabled`, never as bytes.
#[test]
fn the_payload_builders_return_only_sent_commands() {
    let mut seen = BTreeSet::new();
    let mut disabled = 0usize;
    for request in every_request() {
        for caps in caps_variants() {
            let mut results = vec![(Dialect::V1, None, request.payload(&caps))];
            for context in context_variants() {
                results.push((
                    Dialect::V2,
                    context.asm_type,
                    v2::payload(&request, &caps, &context),
                ));
            }
            for (dialect, context_asm, result) in results {
                let kind = match dialect {
                    Dialect::V1 => request.message_type(),
                    Dialect::V2 => v2::message_type(&request),
                };
                match result {
                    Ok(payload) => {
                        assert!(
                            SENT_COMMANDS.iter().any(|c| c.dialect == dialect
                                && c.kind == kind
                                && c.opcode == payload[0]
                                && c.sub == payload[1]),
                            "{request:?} returned {payload:02x?}, which is not sent"
                        );
                        seen.insert((dialect as u8, kind_byte(kind), payload[0], payload[1]));
                    }
                    Err(MessageError::Disabled { .. }) => disabled += 1,
                    // The v2 sweep tries every noise-control type byte, also 0x40, which no support
                    // list gives: the noise-control test mode, refused. Nothing else is reached
                    // (and reachable contexts reach none: `no_request_builds_a_denied_command`).
                    Err(MessageError::NeverSent { opcode, .. }) => {
                        assert!(
                            dialect == Dialect::V2
                                && context_asm == Some(0x40)
                                && matches!(opcode, 0x66 | 0x68),
                            "{request:?} built a command that must never be sent"
                        );
                    }
                    // `NotSent`: an arbitrary context value (not one the support list gives) builds
                    // an id on no list: refused, which is the guard failing closed.
                    Err(
                        MessageError::NotSent
                        | MessageError::Empty
                        | MessageError::TooShort { .. }
                        | MessageError::OutOfRange { .. }
                        | MessageError::UnknownMode { .. }
                        | MessageError::NotOnModel { .. }
                        | MessageError::NotListed { .. }
                        | MessageError::BadUtf8
                        | MessageError::NotPorted { .. }
                        | MessageError::CurrentUnknown { .. },
                    ) => {}
                }
            }
        }
    }
    assert!(disabled > 0, "nothing was turned off");
    // Every deliberate command is produced by some request, so a stale row cannot hide.
    let listed: BTreeSet<_> = SENT_COMMANDS.iter().map(key).collect();
    assert_eq!(
        seen, listed,
        "the allowlist and the commands built differ (a sent row no request builds, or the reverse)"
    );
}

// The turned-off commands: each one is built by some request (so it is a real, known gap) and is
// refused with its reason.
#[test]
fn every_disabled_command_is_built_and_refused() {
    let built: BTreeSet<_> = all_built()
        .into_iter()
        .map(|(d, k, p)| (d as u8, kind_byte(k), p[0], p[1]))
        .collect();
    for d in DISABLED_COMMANDS {
        let k = (d.dialect as u8, kind_byte(d.kind), d.opcode, d.sub);
        assert!(built.contains(&k), "no request builds disabled {d:?}");
    }
}

// A flavour byte `asm_type_for` never gives is on no list: refused, not sent.
#[test]
fn an_unreachable_noise_control_type_is_not_sent() {
    for asm_type in [0x00, 0x04, 0x7F, 0xFF] {
        assert_eq!(
            Request::NcAsm { asm_type }.payload(&SonyCaps::NONE),
            Err(MessageError::NotSent)
        );
    }
}

// The v1 module's own `Request` is the one both dialects use.
#[test]
fn v2_and_v1_share_one_request_type() {
    let _: v1::Request = Request::Firmware;
}

// ---- the bypass ------------------------------------------------------------------------------

// `encode_unchecked` is framing without the guard. Only the codec and the recording scrubber (which
// re-encodes frames it did not send) may call it. This scans the sources of every crate.
#[test]
fn only_the_codec_and_the_scrubber_skip_the_guard() {
    fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == "target") {
                    continue;
                }
                walk(&path, hits);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if text.contains("encode_unchecked") {
                    hits.push(path.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut hits = Vec::new();
    walk(&crates, &mut hits);
    let allowed = [
        "dc-protocol/src/sony/frame.rs",
        "dc-protocol/src/sony/scrub.rs",
        "dc-protocol/src/sony/guard.rs",
        "dc-protocol/src/sony/guard/tests.rs",
    ];
    for hit in &hits {
        assert!(
            allowed.iter().any(|a| hit.ends_with(a)),
            "{hit} calls encode_unchecked, which skips the wire guard"
        );
    }
    assert_ne!(
        hits.len(),
        0,
        "no encode_unchecked caller found: the scan is broken"
    );
}

// A write is applied only when a read-back confirms it (rule A5). A SET that is sent while its
// read-back GET is turned off could never be confirmed, so every sent SET has its GET (opcode two
// lower, same sub-id, same kind) on the sent list.
#[test]
fn every_sent_set_has_its_read_back_get_on_the_sent_list() {
    let is_sent = |dialect: Dialect, kind: MessageType, op: u8, sub: u8| {
        SENT_COMMANDS
            .iter()
            .any(|c| c.dialect == dialect && c.kind == kind && c.opcode == op && c.sub == sub)
    };
    let mut sets = 0usize;
    for request in every_request() {
        if !format!("{request:?}").starts_with("Set") {
            continue;
        }
        for caps in caps_variants() {
            let mut results = vec![(Dialect::V1, request.message_type(), request.payload(&caps))];
            for context in reachable_contexts() {
                results.push((
                    Dialect::V2,
                    v2::message_type(&request),
                    v2::payload(&request, &caps, &context),
                ));
            }
            for (dialect, kind, result) in results {
                let Ok(payload) = result else { continue };
                sets += 1;
                let (op, sub) = (payload[0], payload[1]);
                assert!(
                    is_sent(dialect, kind, op.wrapping_sub(2), sub),
                    "{request:?}: {dialect:?} {kind:?} {op:#04x}/{sub:#04x} is sent but its read-back GET is not"
                );
            }
        }
    }
    assert!(sets > 0, "the sweep found no sent SET");
}
