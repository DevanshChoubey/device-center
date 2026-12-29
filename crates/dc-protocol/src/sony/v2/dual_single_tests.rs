//! Noise control of type `0x16` (dual/single noise cancelling): read, and written on the
//! WH-1000XM4C only (`super::opened_tests`).

// provenance: derived-upstream, two sources that agree on the ids and the eight-byte layout, both
// read 2026-12-21: duckysilicon/BudsLink 61fb995 sonySocketV2.js, run on a real WH-1000XM4C (T1 id
// 0x6A selects type 0x16; byte 5 is kept apart, "not decoded yet"), and mos9527 ProtocolV2T1.hpp
// L1139, L1185-1194 and L5725-5744, 6d6296a (`67 16 change on mode nc voice level`, nc 02 = ON_DUAL).
// No capture is public; the messages below are computed by hand from those layouts.

use super::super::frame::MessageType;
use super::super::v1::{ListeningMode, Message, MessageError, NcAsmSetting, Request};
use super::{ADAPTIVE_AMBIENT, Context, decode, payload};
use crate::model::SonyCaps;

fn listed() -> Context {
    Context::from_support(&[0x28, 0x6A])
}

fn read(bytes: &[u8]) -> Result<Message, MessageError> {
    decode(MessageType::Command1, bytes, &listed())
}

fn is(mode: ListeningMode, focus_on_voice: bool, ambient_level: u8) -> Message {
    Message::NcAsm {
        setting: NcAsmSetting {
            mode,
            focus_on_voice,
            ambient_level,
        },
        pushed: false,
    }
}

#[test]
fn function_6a_is_read_as_type_16() {
    assert_eq!(listed().asm_type, Some(0x16));
    // The fork's order: after 0x6B, before 0x68.
    assert_eq!(Context::from_support(&[0x6A, 0x6B]).asm_type, Some(0x17));
    assert_eq!(Context::from_support(&[0x68, 0x6A]).asm_type, Some(0x16));
    let request = Request::NcAsm { asm_type: 0x02 };
    assert_eq!(
        payload(&request, &SonyCaps::NONE, &listed()),
        Ok(vec![0x66, 0x16])
    );
}

#[test]
fn the_modes_both_sources_name_are_read() {
    let nc = ListeningMode::NoiseCancelling;
    assert_eq!(
        read(&[0x67, 0x16, 0x01, 0x01, 0x00, 0x02, 0x00, 0x0A]),
        Ok(is(nc, false, 10))
    );
    assert_eq!(
        read(&[0x67, 0x16, 0x01, 0x00, 0x00, 0x02, 0x00, 0x0A]),
        Ok(is(ListeningMode::Off, false, 10))
    );
    // Ambient sound does not depend on the byte that is not decoded.
    for byte in [0x00, 0x01, 0x02] {
        assert_eq!(
            read(&[0x67, 0x16, 0x01, 0x01, 0x01, byte, 0x01, 0x0C]),
            Ok(is(ListeningMode::Ambient, true, 12)),
            "{byte:#04x}"
        );
    }
}

// The byte may be the wind noise reduction switch, so nothing but "on, both microphones" is called
// noise cancelling: an error is shown, never a guessed mode.
#[test]
fn noise_cancelling_with_an_undecoded_byte_is_not_guessed() {
    for byte in [0x00, 0x01, 0x03, 0x04, 0x05, 0xFF] {
        assert_eq!(
            read(&[0x67, 0x16, 0x01, 0x01, 0x00, byte, 0x00, 0x0A]),
            Err(MessageError::UnknownMode {
                m0: 0x01,
                m1: 0x00,
                m2: byte
            })
        );
    }
    // Another type's length.
    assert!(read(&[0x67, 0x16, 0x01, 0x01, 0x00, 0x00, 0x0A]).is_err());
}

// provenance: ours (rule H2). A real WH-XB910N took these bytes for each mode (sonyctl 2c24bf3, docs/protocol.md L63-L88), which are the message class of Sony's app
// (mos9527 04fedec `ProtocolV2T1.hpp` L6066, read 2026-12-29; docs/sony-id-audit.md). Until 2026-12-25 the command was on
// `DISABLED_COMMANDS` for every model.
#[test]
fn it_is_written_only_on_the_models_with_a_source() {
    let set = Request::SetNcAsm(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 5,
    });
    let written: Vec<&str> = crate::sony::models::SONY_MODELS
        .iter()
        .filter(|m| payload(&set, &m.caps, &listed()).is_ok())
        .map(|m| m.name)
        .collect();
    assert_eq!(written, ["WH-1000XM4C", "WH-XB910N"]);
    assert_eq!(
        payload(&set, &SonyCaps::NONE, &listed()),
        Err(MessageError::NotPorted {
            what: ADAPTIVE_AMBIENT
        })
    );
}
