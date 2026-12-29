//! The ten-band equalizer, and the noise-control write of the adaptive-ambient type (`0x19`).
//!
//! Sources: `LinkBuds` Clip frames are observed, mos9527/SonyHeadphonesClient
//! `tests/WF-LC900-2.0.3*` (commit 6d6296ad48e02d58a9d1eb65a6f546a3a8069824, firmware 2.0.3).
//! WH-1000XM6 facts are derived-doc, Sony-Sound-Studio (commit
//! c089ec8fa7766f6f0b5f0931c96be37a60739fcd, firmware 3.1.5). Both read 2026-12-21.

use super::super::frame::MessageType;
use super::super::models::SONY_MODELS;
use super::super::v1::{
    EqPreset, ListeningMode, Message, MessageError, NcAsmSetting, READ_ONLY_MODEL, Request,
};
use super::{
    ADAPTIVE_AMBIENT, Context, Listing, TEN_BANDS_READ_ONLY, TenBandPreset, decode, payload,
};
use crate::model::SonyCaps;

const C1: MessageType = MessageType::Command1;

fn caps(model: &str) -> SonyCaps {
    SONY_MODELS
        .iter()
        .find(|m| m.name == model)
        .map(|m| m.caps)
        .unwrap()
}

fn ten(eq_inquiry: u8) -> Context {
    Context {
        eq_inquiry,
        equalizer: Listing::Listed,
        ten_bands: true,
        ..Context::default()
    }
}

fn ten_band(bytes: &[u8]) -> Result<Message, MessageError> {
    decode(C1, bytes, &ten(0x00))
}

// provenance: observed, LinkBuds Clip (the Heavy, Clear, Hard and Soft presets applied in turn,
// and the state at connection). A gain is the byte minus 6 (derived-upstream: BudsLink
// sonySocketV2.js L585-665, c7d169b).
#[test]
fn ten_band_messages_are_read() {
    let cases: [(&[u8], TenBandPreset, [i8; 10], bool); 6] = [
        (
            &[0x57, 0, 0x00, 0x0a, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6],
            TenBandPreset::Off,
            [0; 10],
            false,
        ),
        (
            &[0x59, 0, 0x30, 0x0a, 10, 10, 5, 5, 6, 6, 6, 6, 6, 6],
            TenBandPreset::Heavy,
            [4, 4, -1, -1, 0, 0, 0, 0, 0, 0],
            true,
        ),
        (
            &[0x59, 0, 0x31, 0x0a, 6, 6, 6, 6, 6, 6, 6, 8, 8, 9],
            TenBandPreset::Clear,
            [0, 0, 0, 0, 0, 0, 0, 2, 2, 3],
            true,
        ),
        (
            &[0x59, 0, 0x32, 0x0a, 10, 10, 5, 5, 6, 6, 6, 8, 8, 9],
            TenBandPreset::Hard,
            [4, 4, -1, -1, 0, 0, 0, 2, 2, 3],
            true,
        ),
        (
            &[0x59, 0, 0x33, 0x0a, 3, 4, 5, 7, 7, 7, 6, 6, 4, 3],
            TenBandPreset::Soft,
            [-3, -2, -1, 1, 1, 1, 0, 0, -2, -3],
            true,
        ),
        (
            &[0x57, 0, 0xa0, 0x0a, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6],
            TenBandPreset::Custom,
            [0; 10],
            false,
        ),
    ];
    for (bytes, preset, bands, pushed) in cases {
        assert_eq!(
            ten_band(bytes),
            Ok(Message::TenBandEqualizer {
                preset,
                bands,
                pushed
            }),
            "{bytes:02x?}"
        );
    }
}

// provenance: derived-upstream, the frame layout above (BudsLink sonySocketV2.js L585-665); every
// other shape is an error, never a partial reading (project rule A8).
#[test]
fn malformed_ten_band_messages_are_errors() {
    for bytes in [
        &[0x57, 0, 0xa0][..],
        &[0x57, 0, 0xa0, 0x06, 10, 10, 10, 10, 10, 10],
        &[0x57, 0, 0xa0, 0x0a, 6, 6, 6, 6, 6, 6, 6, 6, 6],
        &[0x57, 0, 0xa0, 0x0a, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6],
        &[0x57, 0, 0xa0, 0x0a, 13, 6, 6, 6, 6, 6, 6, 6, 6, 6],
        &[0x57, 0, 0xa0, 0x0a, 0xff, 6, 6, 6, 6, 6, 6, 6, 6, 6],
    ] {
        assert!(ten_band(bytes).is_err(), "{bytes:02x?}");
    }
}

// provenance: derived-doc, mos9527 `EqPresetId` (ProtocolV2T1.hpp, 6d6296ad).
#[test]
fn ten_band_preset_codes_round_trip() {
    for code in 0..=u8::MAX {
        assert_eq!(TenBandPreset::from_code(code).code(), code);
    }
    assert_eq!(TenBandPreset::from_code(0xA1), TenBandPreset::User1);
    assert_eq!(TenBandPreset::from_code(0x16), TenBandPreset::Unknown(0x16));
}

// provenance: derived-doc, Sony-Sound-Studio discovery.rs L1343-1353 (type 0x04, WH-1000XM6), and
// derived-upstream, BudsLink sonySocketV2.js L585-665 (the same bytes; type from the support
// list). mos9527 HeadphonesV2.cpp L746-790 writes type 0x00.
#[test]
fn ten_bands_are_written_as_the_custom_preset() {
    let request = Request::SetTenBands([-6, -5, -4, -3, -2, -1, 0, 1, 2, 6]);
    for kind in [0x00, 0x04] {
        assert_eq!(
            payload(&request, &caps("WH-1000XM6"), &ten(kind)),
            Ok(vec![0x58, kind, 0xa0, 0x0a, 0, 1, 2, 3, 4, 5, 6, 7, 8, 12])
        );
    }
    // Every other type is refused.
    for kind in [0x01, 0x02, 0x31, 0x7f] {
        assert!(payload(&request, &caps("WH-1000XM6"), &ten(kind)).is_err());
    }
    for bad in [-7, 7, i8::MIN, i8::MAX] {
        assert!(matches!(
            payload(
                &Request::SetTenBands([bad; 10]),
                &caps("WH-1000XM6"),
                &ten(0x04)
            ),
            Err(MessageError::OutOfRange { .. })
        ));
    }
}

// provenance: ours (rule H2). The WF-1000XM6 stood here until a second source was found on 2026-12-25, and the LinkBuds
// Clip until 2026-12-28 (`super::opened_tests`). No model is only read now, so the flag is set by hand.
#[test]
fn ten_band_writes_without_a_second_source_are_refused() {
    let request = Request::SetTenBands([0; 10]);
    let one_source = SonyCaps {
        ten_band_writes: false,
        ..caps("WF-1000XM6")
    };
    assert_eq!(
        payload(&request, &one_source, &ten(0x04)),
        Err(MessageError::NotPorted {
            what: TEN_BANDS_READ_ONLY
        })
    );
    assert_eq!(
        payload(&request, &only_read(), &ten(0x00)),
        Err(MessageError::NotPorted {
            what: READ_ONLY_MODEL
        })
    );
    assert!(matches!(
        payload(&request, &caps("WH-1000XM5"), &ten(0x00)),
        Err(MessageError::NotOnModel { .. })
    ));
    assert!(matches!(
        request.payload(&caps("WH-1000XM6")),
        Err(MessageError::NotPorted { .. })
    ));
    // Type 0x04 is sent for ten bands; nothing for six bands may slip through with it.
    let six_on_04 = Context {
        ten_bands: false,
        ..ten(0x04)
    };
    for six in [
        Request::Equalizer,
        Request::SetEqPreset(EqPreset::Bright),
        Request::SetEqBands {
            preset: EqPreset::Manual,
            bands: [0; 6],
        },
    ] {
        assert!(matches!(
            payload(&six, &caps("WH-1000XM5"), &six_on_04),
            Err(MessageError::Disabled { .. })
        ));
        if six != Request::Equalizer {
            assert!(matches!(
                payload(&six, &caps("WH-1000XM6"), &ten(0x00)),
                Err(MessageError::NotPorted { .. })
            ));
        }
    }
}

fn only_read() -> SonyCaps {
    SonyCaps {
        read_only: true,
        ..caps("LinkBuds Clip")
    }
}

// provenance: ours: nothing is changed on a model that is only read, whatever the setting.
#[test]
fn a_read_only_model_refuses_every_change_and_is_still_read() {
    let caps = only_read();
    for request in [Request::SetDsee(true), Request::SetVoiceNotifications(true)] {
        let refused = Err(MessageError::NotPorted {
            what: READ_ONLY_MODEL,
        });
        assert_eq!(payload(&request, &caps, &ten(0x00)), refused);
        assert_eq!(request.payload(&caps), refused);
    }
    assert_eq!(
        payload(&Request::Equalizer, &caps, &ten(0x00)),
        Ok(vec![0x56, 0x00])
    );
}

fn adaptive(report: &[u8]) -> Context {
    let mut context = Context {
        asm_type: Some(0x19),
        ..Context::default()
    };
    context.note_adaptive(C1, report);
    context
}

fn setting(mode: ListeningMode, focus_on_voice: bool, ambient_level: u8) -> Request {
    Request::SetNcAsm(NcAsmSetting {
        mode,
        focus_on_voice,
        ambient_level,
    })
}

// provenance: derived-doc, the frames a WH-1000XM6 sent (Sony-Sound-Studio
// docs/research/v2-ncasm-19-schema.md): noise cancelling, off, ambient.
#[test]
fn adaptive_ambient_reports_are_read() {
    for (bytes, mode, pushed) in [
        (
            [0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00],
            ListeningMode::NoiseCancelling,
            false,
        ),
        (
            [0x69, 0x19, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00],
            ListeningMode::Off,
            true,
        ),
        (
            [0x69, 0x19, 0x01, 0x01, 0x01, 0x00, 0x01, 0x00, 0x00],
            ListeningMode::Ambient,
            true,
        ),
    ] {
        assert_eq!(
            decode(C1, &bytes, &adaptive(&bytes)),
            Ok(Message::NcAsm {
                setting: NcAsmSetting {
                    mode,
                    focus_on_voice: false,
                    ambient_level: 1
                },
                pushed
            })
        );
    }
}

// provenance: derived-doc, `68 19 01 on mode voice level auto sensitivity`: Sony-Sound-Studio
// discovery.rs L2439-2453 and mos9527 ProtocolV2T1.hpp L6040-6058; derived-upstream, BudsLink
// sonySocketV2.js L413-450. The last two bytes are the reported ones, here auto on, low.
#[test]
fn adaptive_ambient_is_written_with_the_reported_last_bytes() {
    let context = adaptive(&[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x01, 0x02]);
    for (request, want) in [
        (
            setting(ListeningMode::NoiseCancelling, false, 5),
            [0x68, 0x19, 0x01, 0x01, 0x00, 0x00, 0x05, 0x01, 0x02],
        ),
        (
            setting(ListeningMode::Ambient, true, 20),
            [0x68, 0x19, 0x01, 0x01, 0x01, 0x01, 0x14, 0x01, 0x02],
        ),
        (
            setting(ListeningMode::Off, false, 5),
            [0x68, 0x19, 0x01, 0x00, 0x00, 0x00, 0x05, 0x01, 0x02],
        ),
    ] {
        assert_eq!(
            payload(&request, &caps("WH-1000XM6"), &context),
            Ok(want.to_vec()),
            "{request:?}"
        );
    }
}

// provenance: derived-doc, as above. A later report (a push, `69 19`) replaces the bytes: a write
// sends back the latest ones, never the first.
#[test]
fn the_latest_report_decides_the_last_bytes() {
    let mut context = adaptive(&[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00]);
    for (auto, sensitivity) in [(0x01, 0x02), (0x01, 0x01), (0x00, 0x00)] {
        let report = [0x69, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, auto, sensitivity];
        assert!(context.note_adaptive(C1, &report));
        assert_eq!(
            payload(
                &setting(ListeningMode::Off, false, 5),
                &caps("WH-1000XM6"),
                &context
            ),
            Ok(vec![
                0x68,
                0x19,
                0x01,
                0x00,
                0x00,
                0x00,
                0x05,
                auto,
                sensitivity
            ])
        );
    }
}

// provenance: ours: a value the device did not report on this link is never made up (rule A2),
// and a model without a second source is refused (rule H2).
#[test]
fn adaptive_ambient_writes_are_refused_without_a_report_or_a_second_source() {
    let on = setting(ListeningMode::Ambient, false, 5);
    let known: &[u8] = &[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00];
    let mut context = adaptive(&[]);
    assert!(context.awaits_adaptive());
    assert!(matches!(
        payload(&on, &caps("WH-1000XM6"), &context),
        Err(MessageError::NotListed { .. })
    ));
    context.note_adaptive(C1, known);
    assert!(!context.awaits_adaptive());
    // The other message kind and other types change nothing; an unknown sensitivity forgets.
    context.note_adaptive(MessageType::Command2, &[0x67, 0x19]);
    context.note_adaptive(C1, &[0x67, 0x17, 0x01, 0x01, 0x00, 0x00, 0x01]);
    assert!(!context.awaits_adaptive());
    context.note_adaptive(C1, &[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x03]);
    assert!(context.awaits_adaptive());

    // A model without a source for it. The LinkBuds Fit stood here until 2026-12-26 (`rests_on`), and takes the bytes of the
    // app's type 19: changed, on, mode, voice, level, noise adaptation, sensitivity (PairFree PROTOCOL.md L115).
    assert_eq!(
        payload(&on, &caps("LinkBuds Fit"), &adaptive(known)),
        Ok(vec![0x68, 0x19, 0x01, 0x01, 0x01, 0x00, 0x05, 0x00, 0x00])
    );
    assert_eq!(
        payload(&on, &caps("WF-1000XM5"), &adaptive(known)),
        Err(MessageError::NotPorted {
            what: ADAPTIVE_AMBIENT
        })
    );
    assert!(matches!(
        payload(
            &setting(ListeningMode::Wind, false, 5),
            &caps("WH-1000XM6"),
            &adaptive(known)
        ),
        Err(MessageError::NotOnModel { .. })
    ));
}
