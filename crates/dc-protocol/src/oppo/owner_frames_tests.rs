//! Replies that owners of `OnePlus` earbuds recorded, read by this family's decoders.
//!
//! provenance: observed, by third parties, on their own earbuds (read 2026-12-21; bytes only):
//! - Buds 4, firmware 138.138.105: shashank99928/BudsDesk `995d0bc`,
//!   `captures/oneplus-buds-4-2026-10-17/frames.hex`.
//! - Buds 3, firmware 127.127.101: Omraj09/MacMelody `d6d076a`, `ManagerAndRegistryTests.swift` L268.
//! - Nord Buds 3 Pro, firmware 155.155.101: chirag3082/nordbuds `4eba62d`, `ProtocolTests.cs` L28, L57,
//!   L69; the noise values also in S1M0N38/opnb3p `c034d1b`, `docs/wire.md`.
//! - Buds Pro, firmware 541.541.510 (as the phone shows it): GazzasaurusRex/oneplus-buds-omarchy
//!   `b85229d`, `tests/fixtures/opo_sessions.json`.

use super::bitmap::Capabilities;
use super::frame::{Decoder, Frame, FrameError, decode_frame};
use super::guard::{Refusal, set_eq_preset, write_off};
use super::messages::{Message, Request, decode};
use super::models::{AncLevel, NoiseMode, OppoModel, all_models, model_by_product_id};

fn bytes(hex: &str) -> Vec<u8> {
    let hex: String = hex.split_whitespace().collect();
    assert!(hex.is_ascii() && hex.len().is_multiple_of(2), "{hex}");
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn frame(hex: &str) -> Frame {
    decode_frame(&bytes(hex)).unwrap()
}

fn version_of(frame: &Frame) -> String {
    match decode(frame) {
        Ok(Message::Version { text }) => text,
        other => panic!("not a version: {other:?}"),
    }
}

fn model(id: u32) -> &'static OppoModel {
    model_by_product_id(id).unwrap()
}

#[test]
fn the_firmware_is_left_right_and_case_not_the_first_field() {
    let buds4 = frame(
        "aa27000005810520000004 312c322c3133382c322c322c3133382c332c312c30312c332c322c313035",
    );
    assert_eq!(version_of(&buds4), "138.138.105");
    let buds_pro = frame(
        "aa4400000581023d000008 312c312c31312c312c322c3534312c312c332c3534312c322c312c31312c322c322c3534312c322c332c3534312c332c312c342c332c322c353130",
    );
    assert_eq!(version_of(&buds_pro), "541.541.510");
    for (count, text, want) in [
        (5, "1,1,01,1,2,127,2,1,01,2,2,127,3,2,101", "127.127.101"),
        (
            9,
            "1,1,111,1,2,155,1,3,155,2,1,111,2,2,155,2,3,155,3,1,111,3,2,101,3,3,101",
            "155.155.101",
        ),
    ] {
        let mut payload = vec![0x00, count];
        payload.extend_from_slice(text.as_bytes());
        let reply = Frame {
            command: 0x8105,
            seq: 1,
            payload,
        };
        assert_eq!(version_of(&reply), want);
    }
}

#[test]
fn the_nord_buds_3_pro_report_off_and_transparency_by_their_own_bit() {
    let m = model(0x06_4414);
    assert_eq!(m.mode_of_event(&[0x01]), Some(NoiseMode::Off));
    assert_eq!(m.mode_of_event(&[0x04]), Some(NoiseMode::Transparency));
    // the reports the other earbuds of this tree send still name the same modes
    assert_eq!(m.mode_of_event(&[0x08, 0x00]), Some(NoiseMode::Off));
    assert_eq!(
        m.mode_of_event(&[0x00, 0x01]),
        Some(NoiseMode::Transparency)
    );
    // noise cancelling with no level is not a mode of theirs
    assert_eq!(m.mode_of_event(&[0x02]), None);
}

// The bit that sets a mode is its report in their table too (PN-OPPO-159), as the recording shows for
// Off. `04` is a level there, not Transparency.
#[test]
fn the_buds_pro_report_off_by_its_own_bit() {
    let m = model(0x06_0C14);
    assert_eq!(m.mode_of_event(&[0x01]), Some(NoiseMode::Off));
    assert_eq!(
        m.mode_of_event(&[0x04]),
        Some(NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Low)
        })
    );
}

#[test]
fn the_buds_pro_handshake_reply_counts_one_byte_too_few() {
    let raw = bytes("aa0d0000008101050000bf17682604");
    let reply = decode_frame(&raw).unwrap();
    assert_eq!(reply.command, 0x8100);
    assert_eq!(reply.payload, [0x00, 0xbf, 0x17, 0x68, 0x26, 0x04]);
    let link = Capabilities::from_reply(&reply.payload).unwrap();
    // bit 8, noise control: the same earbuds answered 010C
    assert!(link.has_bit(8));
    // the frame after it is still found
    let mut two = raw.clone();
    two.extend_from_slice(&raw);
    assert_eq!(Decoder::new().push(&two), [Ok(reply.clone()), Ok(reply)]);
}

// The exception is this one reply: another command whose lengths disagree stays an error.
#[test]
fn another_reply_that_counts_one_byte_too_few_is_an_error() {
    assert_eq!(
        decode_frame(&bytes("aa0d0000068101050000bf17682604")),
        Err(FrameError::LengthMismatch {
            total: 13,
            payload: 5
        })
    );
}

// observed: two owners wrote presets 3, 4 and 5 and read them back (GazzasaurusRex `b85229d`,
// `docs/devices/oneplus-nord-buds-3-pro.md`; S1M0N38/opnb3p `c034d1b`, `docs/wire.md`). The frame is
// typed out from the layout `aa len ctrl 00 cmd seq paylen payload`. The Nord Buds 3 take the same
// three (an owner heard each: chiragverma11/melodyctl issue 1). An owner of an OPPO Enco X3 wrote 0, 1, 2, 3 and 7 and read them
// back (JonathanChan-geek/EncoX3-Mac docs/evidence/2026-09-23-audio-verified.md:11-15, 1aec5e6). The Buds Pro 3, Buds
// Pro 4, Enco X4 and Enco Clip2: `Omega-Destroyer/PairFree` 629c134 `data/oneplus/devices.json` L4239-L4273, L9092-L9130,
// L14330-L14368 and L13647-L13668, and an owner's test or record of each (`guard::TWO_SOURCES`).
#[test]
fn only_the_models_with_their_own_list_take_presets_above_3() {
    let refused = Err(Refusal::Payload(0x0406));
    for m in all_models() {
        for id in 0..=0x10 {
            let sent = Request::SetModelEqPreset(m.product_id, id).encode(1);
            let nord = [0x06_4414, 0x06_5014].contains(&m.product_id) && (3..=5).contains(&id);
            let enco_x3 = m.product_id == 0x06_7410 && [0, 1, 2, 3, 7].contains(&id);
            let same = [0x06_4014, 0x06_7814, 0x06_EC10];
            let two_sources = (same.contains(&m.product_id) && [0, 1, 2, 3, 7].contains(&id))
                || (m.product_id == 0x06_E010 && [0, 2, 3, 4].contains(&id));
            // The maker's own list, `heymelody_app_whitelist.json` L7568-L7593 and L8993-L9006 (`guard::official`).
            let makers = (m.product_id == 0x06_E410 && [0, 2, 3, 4].contains(&id))
                || (m.product_id == 0x06_4C14 && (3..=5).contains(&id));
            if nord || enco_x3 || two_sources || makers {
                assert_eq!(sent, Ok(vec![0xaa, 8, 0, 0, 6, 4, 1, 1, 0, id]));
                assert_eq!(set_eq_preset(m, id).encode(1), sent);
                assert_eq!(write_off(m, &set_eq_preset(m, id)), None);
            } else {
                assert_eq!(sent, refused, "{} {id}", m.name);
                if id > 3 {
                    assert_eq!(set_eq_preset(m, id).encode(1), refused, "{} {id}", m.name);
                }
            }
        }
    }
}
