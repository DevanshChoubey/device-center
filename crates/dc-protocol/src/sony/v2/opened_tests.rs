//! The changes opened on 2026-12-25: what our encoder writes, against the bytes in both sources of
//! each. All read 2026-12-25; the full list with licences is in `docs/sony-id-audit.md`.
//!
//! "Real" is a source whose author changed the setting on that model and saw it reported back.

use super::super::frame::MessageType;
use super::super::models::SONY_MODELS;
use super::super::v1::{
    AutoPowerOff, EqPreset, ListeningMode, Message, MessageError, NcAsmSetting, READ_ONLY_MODEL,
    Request,
};
use super::{Context, NO_VOICE, TenBandPreset, VoiceListing, decode, message_type, payload};
use crate::model::SonyCaps;

const C2: MessageType = MessageType::Command2;

fn caps(model: &str) -> SonyCaps {
    SONY_MODELS
        .iter()
        .find(|m| m.name == model)
        .map(|m| m.caps)
        .unwrap()
}

/// The context after both support lists of a model.
fn context(caps: &SonyCaps, t1: &[u8], t2: &[u8]) -> Context {
    let mut context = Context {
        ten_bands: caps.equalizer_ten_bands,
        voice: VoiceListing::of(caps),
        ..Context::from_support(t1)
    };
    context.learn_t2(t2);
    context
}

fn noise(mode: ListeningMode, focus_on_voice: bool, ambient_level: u8) -> Request {
    Request::SetNcAsm(NcAsmSetting {
        mode,
        focus_on_voice,
        ambient_level,
    })
}

// provenance: derived-doc, `46 01`, `48 01 00` on, `48 01 01` off, `49 01 v`, and the list id of each:
// WH-1000XM5 (41): Gadgetbridge a0948ee1 SonyProtocolImplV2.java L470-486; enxy0/omarchy-sony-xm5
//   34ef5c3 docs/protocol.md L1347 (real).
// WF-1000XM5 (42): mos9527 5e02de2 HeadphonesV2.cpp L914-923; omarchy-sony-xm5 L1004, L1347 (real).
// LinkBuds S (41): Gadgetbridge, as above; Fanxingkeming/sony-headphones-control 5ab5e60
//   docs/linkbuds-capabilities.md L174-182 (a capture of the vendor app).
// WF-C700N (41): mos9527 docs/device-support/WF-C700N.md L21, L94; andreabedini/overheard 91b42ca
//   docs/protocol/05-system-controls-voice-safelistening.md L262-275 (real).
// WF-1000XM6 (42): FireWall-code/Resonance-for-Sound-Connect 9298538 docs/PROTOCOL.md L85 (real);
//   mos9527 docs/device-support/WF-1000XM6.md L16.
// The six after them, since 2026-12-26: Sony's app alone (`rests_on::official`), for a device whose own list has 41 or 42.
#[test]
fn voice_notifications() {
    for (model, listed) in [
        ("WH-1000XM5", 0x41),
        ("WF-1000XM5", 0x42),
        ("LinkBuds S", 0x41),
        ("WF-C700N", 0x41),
        ("WF-1000XM6", 0x42),
        ("LinkBuds", 0x41),
        ("Sony ULT", 0x42),
        ("WF-C500", 0x41),
        ("WF-C510", 0x42),
        ("WH-CH720N", 0x41),
        ("WI-C100", 0x41),
    ] {
        let caps = caps(model);
        let context_of = |t2: &[u8]| context(&caps, &[0x20], t2);
        let ready = context_of(&[0x32, listed]);
        for (request, bytes) in [
            (Request::VoiceNotifications, &[0x46, 0x01][..]),
            (Request::SetVoiceNotifications(true), &[0x48, 0x01, 0x00]),
            (Request::SetVoiceNotifications(false), &[0x48, 0x01, 0x01]),
        ] {
            assert_eq!(payload(&request, &caps, &ready), Ok(bytes.to_vec()));
            assert_eq!(message_type(&request), C2);
            // A list without the id, or with one of the types that have another sub-id.
            for other in [&[][..], &[0x32], &[0x40], &[0x44], &[0x45]] {
                assert_eq!(
                    payload(&request, &caps, &context_of(other)),
                    Err(MessageError::NotListed { what: NO_VOICE }),
                    "{model} {other:02x?}"
                );
            }
        }
        // observed by overheard: `47 01 00 05` is on, in Italian; `49` has no language.
        for (bytes, enabled, pushed) in [
            (&[0x47, 0x01, 0x00, 0x05][..], true, false),
            (&[0x49, 0x01, 0x01], false, true),
        ] {
            assert_eq!(
                decode(C2, bytes, &ready),
                Ok(Message::VoiceNotifications { enabled, pushed })
            );
        }
        assert!(decode(C2, &[0x49, 0x01, 0x02], &ready).is_err());
        assert!(decode(C2, &[0x49, 0x01], &ready).is_err());
    }
}

// provenance: ours (rule H2): the sources differ in the length on a WH-1000XM6 (rivermoon-03/sonus
// 5cbccc8 sends four bytes), and a real WH-XB910N gets four too (DaanHessen/sonyctl), where Sony's app has three. So `46 01` is neither asked nor read there.
#[test]
fn voice_notifications_of_other_models_stay_closed() {
    for model in ["WH-1000XM6", "WH-XB910N"] {
        let caps = caps(model);
        let context = context(&caps, &[0x20], &[0x41, 0x42]);
        for request in [
            Request::VoiceNotifications,
            Request::SetVoiceNotifications(false),
        ] {
            assert!(matches!(
                payload(&request, &caps, &context),
                Err(MessageError::Disabled { .. })
            ));
        }
        assert!(matches!(
            decode(C2, &[0x49, 0x01, 0x01], &context),
            Ok(Message::Unknown { .. })
        ));
    }
}

// provenance: derived-doc, Resonance 9298538 docs/PROTOCOL.md L68-69 ("Tested": `68 19 01 on mode voice
// level auto sensitivity`, `58 04 preset 0A steps`, 6 = 0 dB), its own app reading and its own pair,
// firmware 2.0.5; derived-upstream, BudsLink sonySocketV2.js L413-450, L585-665 and
// deviceConfigs/WF-1000XM6.js, 663e7d1.
#[test]
fn wf_1000xm6_noise_control_and_bands() {
    let caps = caps("WF-1000XM6");
    let mut context = context(&caps, &[0x57, 0x6D], &[]);
    assert!(payload(&noise(ListeningMode::Off, false, 1), &caps, &context).is_err());
    context.note_adaptive(
        MessageType::Command1,
        &[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x0C, 0x01, 0x02],
    );
    for (request, bytes) in [
        (
            noise(ListeningMode::NoiseCancelling, false, 12),
            [0x68, 0x19, 0x01, 0x01, 0x00, 0x00, 0x0C, 0x01, 0x02],
        ),
        (
            noise(ListeningMode::Ambient, true, 20),
            [0x68, 0x19, 0x01, 0x01, 0x01, 0x01, 0x14, 0x01, 0x02],
        ),
    ] {
        assert_eq!(payload(&request, &caps, &context), Ok(bytes.to_vec()));
    }
    let bands = Request::SetTenBands([-6, 0, 0, 0, 0, 0, 0, 0, 0, 6]);
    assert_eq!(
        payload(&bands, &caps, &context),
        Ok(vec![0x58, 0x04, 0xA0, 0x0A, 0, 6, 6, 6, 6, 6, 6, 6, 6, 12])
    );
}

const PRESETS: [(TenBandPreset, u8); 5] = [
    (TenBandPreset::Off, 0x00),
    (TenBandPreset::Heavy, 0x30),
    (TenBandPreset::Clear, 0x31),
    (TenBandPreset::Hard, 0x32),
    (TenBandPreset::Soft, 0x33),
];

// provenance: derived-doc, `58 type id 00`.
// WH-1000XM6, type 00: mos9527 5e02de2 HeadphonesV2.cpp L746-757 (its pull request 48: all four
//   confirmed on a real one); overheard 91b42ca docs/protocol/10-live-device-readout.md L401 (real).
// WH-1000XM6, type 04: ThomasBonnefoy/XmRip 0d1d305 MdrSession.kt L804-813, README.md L95 (real);
//   ruimartins23/xm6-control 3c5afa7 Commands.swift L189, README.md L135 (real).
// WF-1000XM6, type 04 only: Resonance 9298538 docs/PROTOCOL.md L171, Headphones.cs L740-742 (its own
//   pair); tthayer/sony-wf-control-app 6c4d825 SonySettings.kt L117 with the list a real one gave.
// LinkBuds Clip, type 00: mos9527 04fedec docs/device-support/WF-LC900.md L72-L83 (a real one, firmware 2.0.3) with its recording.
#[test]
fn presets_of_the_ten_band_equalizer() {
    for (model, eq_function, kind) in [
        ("WH-1000XM6", 0x50, 0x00),
        ("WH-1000XM6", 0x57, 0x04),
        ("WF-1000XM6", 0x57, 0x04),
        ("LinkBuds Clip", 0x50, 0x00),
    ] {
        let caps = caps(model);
        let context = context(&caps, &[eq_function], &[]);
        for (preset, id) in PRESETS {
            assert_eq!(
                payload(&Request::SetTenBandPreset(preset), &caps, &context),
                Ok(vec![0x58, kind, id, 0x00]),
                "{model}"
            );
        }
        // Not the user's own (one source), Gaming, or a six-band one, which a WH-1000XM6
        // acknowledges and ignores (mos9527 pull request 48).
        for id in [0xA0, 0xA1, 0xA2, 0x20, 0x10] {
            let request = Request::SetTenBandPreset(TenBandPreset::from_code(id));
            assert!(payload(&request, &caps, &context).is_err(), "{id:02x}");
        }
        assert!(payload(&Request::SetEqPreset(EqPreset::Bright), &caps, &context).is_err());
    }
    // Any other pair of model and type is one source or none.
    for (model, eq_function) in [
        ("WF-1000XM6", 0x50),
        ("WH-1000XM6", 0x55),
        ("WH-1000XM4C", 0x57),
        ("LinkBuds Clip", 0x57),
        ("WH-1000XM5", 0x50),
    ] {
        let caps = caps(model);
        let context = context(&caps, &[eq_function], &[]);
        let request = Request::SetTenBandPreset(TenBandPreset::Heavy);
        assert!(payload(&request, &caps, &context).is_err(), "{model}");
    }
}

// provenance: derived-doc, PawDD/SonyBridge a8a3ed2 docs/WH-1000XM4C.md L13-L20, L31, L59 (its owner's,
// real, firmware 1.1.2) with Headphones.cpp L455-463, L634-642, L1291-1296; derived-upstream,
// duckysilicon/BudsLink 61fb995 sonySocketV2.js L425-460, L640-656, L692-698, L933-946 (another owner's).
#[test]
fn wh_1000xm4c() {
    let caps = caps("WH-1000XM4C");
    // DSEE and the equalizer only when the list names them (E2, 57).
    let unlisted = context(&caps, &[0x6A, 0x25], &[]);
    for request in [Request::SetDsee(true), Request::SetTenBands([0; 10])] {
        assert!(matches!(
            payload(&request, &caps, &unlisted),
            Err(MessageError::NotListed { .. })
        ));
    }
    let context = context(&caps, &[0x6A, 0x57, 0x25, 0xE2], &[]);
    for (request, bytes) in [
        (
            noise(ListeningMode::NoiseCancelling, false, 10),
            vec![0x68, 0x16, 0x01, 0x01, 0x00, 0x02, 0x00, 0x0A],
        ),
        (
            noise(ListeningMode::Ambient, true, 20),
            vec![0x68, 0x16, 0x01, 0x01, 0x01, 0x02, 0x01, 0x14],
        ),
        (
            noise(ListeningMode::Off, false, 10),
            vec![0x68, 0x16, 0x01, 0x00, 0x00, 0x02, 0x00, 0x0A],
        ),
        (
            Request::SetTenBands([-6, 0, 0, 0, 0, 0, 0, 0, 0, 6]),
            vec![0x58, 0x04, 0xA0, 0x0A, 0, 6, 6, 6, 6, 6, 6, 6, 6, 12],
        ),
        (Request::SetDsee(true), vec![0xE8, 0x01, 0x01]),
        (Request::SetDsee(false), vec![0xE8, 0x01, 0x00]),
        (
            Request::SetAutoPowerOff(AutoPowerOff::WhenTakenOff),
            vec![0x28, 0x05, 0x10, 0x00],
        ),
        (
            Request::SetAutoPowerOff(AutoPowerOff::Off),
            vec![0x28, 0x05, 0x11, 0x00],
        ),
    ] {
        assert_eq!(payload(&request, &caps, &context), Ok(bytes), "{request:?}");
    }
    // Wind noise reduction: PawDD has yet to try it on its pair (L63).
    assert!(payload(&noise(ListeningMode::Wind, false, 1), &caps, &context).is_err());
    // One owner has it.
    assert_eq!(
        payload(&Request::SetPauseWhenTakenOff(true), &caps, &context),
        Err(MessageError::NotPorted {
            what: READ_ONLY_MODEL
        })
    );
}

// provenance: derived-doc, ridhomujizat/halo-sony-mac 620d3bf docs/PROTOCOL.md L47-51 (real, firmware
// 1.0.3); water-chika/sony-wh-ch520-controller 168116b README.md L20-40 (real, 1.0.4), which sends them
// with mos9527's library.
#[test]
fn wh_ch520() {
    let caps = caps("WH-CH520");
    let context = context(&caps, &[0x20, 0x50, 0xE2], &[]);
    for (request, bytes) in [
        (Request::Equalizer, vec![0x56, 0x00]),
        (
            Request::SetEqPreset(EqPreset::Bright),
            vec![0x58, 0x00, 0x10, 0x00],
        ),
        (
            Request::SetEqBands {
                preset: EqPreset::Manual,
                bands: [-10, 0, 0, 0, 0, 10],
            },
            vec![0x58, 0x00, 0xA0, 0x06, 0, 10, 10, 10, 10, 20],
        ),
        (Request::SetDsee(true), vec![0xE8, 0x01, 0x01]),
    ] {
        assert_eq!(payload(&request, &caps, &context), Ok(bytes), "{request:?}");
    }
    // It acknowledges a noise control change and does nothing.
    assert!(!caps.ambient_sound_control && caps.dual_connection.is_none());
}
