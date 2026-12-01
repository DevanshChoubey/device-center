//! Tests for the OPPO message codec.

use super::*;
use crate::oppo::models::{OPPO_MODELS, model_by_product_id};
use proptest::prelude::*;

fn fr(command: u16, payload: &[u8]) -> Frame {
    Frame {
        command,
        seq: 0,
        payload: payload.to_vec(),
    }
}

fn msg(command: u16, payload: &[u8]) -> Result<Message, MessageError> {
    decode(&fr(command, payload))
}

fn feats(id: u32) -> &'static [Feature] {
    model_by_product_id(id).unwrap().features
}

// derived-upstream: opoBudsSocket.js `_parseData` PRODUCT_ID_RSP (:321-329), c7d169b, bytes
// computed by hand from the algorithm (`p[1] | p[2] << 8 | p[3] << 16`).
#[test]
fn product_id_reply() {
    assert_eq!(
        msg(0x8103, &[0x00, 0x12, 0x48, 0x06]),
        Ok(Message::ProductId { id: 0x06_4812 })
    );
    assert_eq!(
        msg(0x8103, &[0x00, 0x14, 0x54, 0x06]),
        Ok(Message::ProductId { id: 0x06_5414 })
    );
    assert_eq!(
        msg(0x8103, &[0x00, 0x05, 0x00, 0x20]),
        Ok(Message::ProductId { id: 0x20_0005 })
    );
}

// Deviation, plan call 7: upstream ignores a non-zero status (:322).
#[test]
fn product_id_bad_status() {
    assert_eq!(
        msg(0x8103, &[0x01, 0x12, 0x48, 0x06]),
        Err(MessageError::Status {
            command: 0x8103,
            status: 1
        })
    );
    assert_eq!(
        msg(0x8103, &[0x00, 0x12]),
        Err(MessageError::TooShort { command: 0x8103 })
    );
}

// derived-upstream: opoBudsSocket.js `_parseFirmwareVersion` (:507-520), c7d169b: the text
// after two bytes, trailing NULs removed, split on ',', first dotted part.
#[test]
fn version_selects_dotted_part() {
    let mut payload = vec![0x00, 0x00];
    payload.extend_from_slice(b"BT,1.2.3.4\0\0");
    assert_eq!(
        msg(0x8105, &payload),
        Ok(Message::Version {
            text: "1.2.3.4".to_owned()
        })
    );
}

#[test]
fn version_falls_back_to_first_part() {
    let mut payload = vec![0x00, 0x00];
    payload.extend_from_slice(b"abc,def");
    assert_eq!(
        msg(0x8105, &payload),
        Ok(Message::Version {
            text: "abc".to_owned()
        })
    );
    assert!(matches!(
        msg(0x8105, &[0x00, 0x00]),
        Err(MessageError::Invalid { .. })
    ));
}

// derived-upstream: opoBudsSocket.js `_parseBatteryResponse` / `_parseBatteryEntries`
// (:526-565), c7d169b, bytes computed by hand: 0x48 = 72, 0xc1 = 0x80 | 65, 0x28 = 40.
#[test]
fn battery_reply() {
    let want = Ok(Message::Battery(vec![
        BatteryEntry {
            component: 1,
            level: 72,
            charging: false,
        },
        BatteryEntry {
            component: 2,
            level: 65,
            charging: true,
        },
        BatteryEntry {
            component: 3,
            level: 40,
            charging: false,
        },
    ]));
    assert_eq!(
        msg(0x8106, &[0x00, 0x03, 0x01, 0x48, 0x02, 0xc1, 0x03, 0x28]),
        want
    );
}

// derived-upstream: opoBudsSocket.js `_parseNotificationEvent` BATTERY (:428-430), c7d169b.
#[test]
fn battery_push() {
    let got = msg(0x0204, &[0x01, 0x03, 0x01, 0x47, 0x02, 0x41, 0x03, 0x28]).unwrap();
    let Message::Battery(list) = got else {
        panic!("not a battery message")
    };
    let levels: Vec<(u8, u8, bool)> = list
        .iter()
        .map(|e| (e.component, e.level, e.charging))
        .collect();
    assert_eq!(levels, vec![(1, 71, false), (2, 65, false), (3, 40, false)]);
}

// Deviation, plan call 5: upstream keeps the partial list (:541-547).
#[test]
fn battery_short_list_is_too_short() {
    assert_eq!(
        msg(0x8106, &[0x00, 0x03, 0x01, 0x48, 0x02, 0xc1]),
        Err(MessageError::TooShort { command: 0x8106 })
    );
}

// derived-upstream: opoBudsSocket.js `_getNoiseControl` (:761-764), c7d169b, frame computed
// by hand from `_encode` and re-derived with a scratch encoder.
#[test]
fn noise_get_payload() {
    assert_eq!(
        Request::NoiseControl.encode(6).unwrap(),
        [
            0xaa, 0x09, 0x00, 0x00, 0x0c, 0x01, 0x06, 0x02, 0x00, 0x01, 0x01
        ]
    );
}

// derived-upstream: opoBudsSocket.js `_parseAncResponse` (:783-813), c7d169b: with a payload
// of four or more bytes the mode bytes are `payload.slice(3)`, else `[payload[2]]`.
#[test]
fn noise_reply_uses_bytes_from_3() {
    assert_eq!(
        msg(0x810C, &[0x00, 0x01, 0x01, 0x08]),
        Ok(Message::NoiseControl { event: vec![0x08] })
    );
    assert_eq!(
        msg(0x810C, &[0x00, 0x01, 0x01, 0x10, 0x00]),
        Ok(Message::NoiseControl {
            event: vec![0x10, 0x00]
        })
    );
}

#[test]
fn noise_reply_short_uses_byte_2() {
    assert_eq!(
        msg(0x810C, &[0x00, 0x01, 0x08]),
        Ok(Message::NoiseControl { event: vec![0x08] })
    );
    assert_eq!(
        msg(0x810C, &[0x00, 0x01]),
        Err(MessageError::TooShort { command: 0x810C })
    );
}

// derived-upstream: upstream ignores a reply to the noise GET whose action is not 1
// (`_parseAncResponse`, opoBudsSocket.js:783-812, c7d169b). A reply that answers our GET must
// still end as a typed reading (cross-brand ruling), so the action byte is an invalid value
// with its raw value kept; a push (`event`) owes no reading and stays `Unknown`.
#[test]
fn noise_reply_with_an_unknown_action_is_invalid_with_raw_kept() {
    assert_eq!(
        msg(0x810C, &[0x00, 0x02, 0x01, 0x05]),
        Err(MessageError::Invalid {
            command: 0x810C,
            what: "noise control action",
            raw: 0x02
        })
    );
}

// derived-upstream: opoBudsSocket.js `_parseAncEvent` (:815-840): action 1, `eventData`
// length >= 3 gives `eventData.slice(2)`, c7d169b.
#[test]
fn noise_push() {
    assert_eq!(
        msg(0x0204, &[0x03, 0x01, 0x00, 0x08, 0x00]),
        Ok(Message::NoiseControl {
            event: vec![0x08, 0x00]
        })
    );
}

// derived-upstream: opoBudsSocket.js `setNoiseControl` (:842-856), c7d169b: payload
// `[01 01, …set]`; frame computed by hand.
#[test]
fn set_noise_transparency_air7() {
    assert_eq!(
        Request::SetNoiseControl(&[0x02]).encode(7).unwrap(),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x07, 0x03, 0x00, 0x01, 0x01, 0x02
        ]
    );
}

// derived-upstream: opoBudsSocket.js `_getFeatureSwitches` (:858-873), c7d169b, frame computed
// by hand. Find my phone (0x26) is not asked for (owner ruling 3): upstream's list for this
// model has ten ids, ours nine.
#[test]
fn feature_get_lists_model_features_only() {
    assert_eq!(
        Request::FeatureSwitches(feats(0x06_4812))
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x11, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x0a, 0x00, 0x09, 0x04, 0x06, 0x11, 0x1a,
            0x09, 0x1b, 0x18, 0x1d, 0x08
        ]
    );
    assert_eq!(
        Request::FeatureSwitches(feats(0x06_5414))
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x0e, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x07, 0x00, 0x06, 0x04, 0x06, 0x11, 0x1b,
            0x18, 0x1d
        ]
    );
    assert_eq!(
        Request::FeatureSwitches(feats(0x20_0005))
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x0b, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x04, 0x00, 0x03, 0x06, 0x1b, 0x1d
        ]
    );
    for m in &OPPO_MODELS {
        let p = Request::FeatureSwitches(m.features).payload();
        assert!(!p.contains(&0x26), "{}", m.name);
    }
}

// derived-upstream: opoBudsSocket.js `_parseFeatureSwitchResponse` (:875-882) and
// `_parseFeatureSwitchEvent` (:884-891), c7d169b.
#[test]
fn feature_reply() {
    assert_eq!(
        msg(0x810D, &[0x00, 0x02, 0x04, 0x01, 0x06, 0x00]),
        Ok(Message::FeatureSwitches(vec![(0x04, 1), (0x06, 0)]))
    );
}

#[test]
fn feature_push_0503() {
    assert_eq!(
        msg(0x0503, &[0x02, 0x04, 0x01, 0x06, 0x00]),
        Ok(Message::FeatureSwitches(vec![(0x04, 1), (0x06, 0)]))
    );
    assert_eq!(
        msg(0x0503, &[0x02, 0x04, 0x01]),
        Err(MessageError::TooShort { command: 0x0503 })
    );
}

// derived-upstream: opoBudsSocket.js `setFeatureSwitch` (:911-915) and `setSpatialAudio`
// (:954-961), c7d169b; frames computed by hand.
#[test]
fn set_feature() {
    assert_eq!(
        Request::SetFeatureSwitch(Feature::GameMode, true)
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x07, 0x02, 0x00, 0x06, 0x01
        ]
    );
    assert_eq!(
        Request::SetFeatureSwitch(Feature::SpatialAudio, true).payload(),
        [0x1b, 0x01]
    );
}

#[test]
fn set_spatial() {
    assert_eq!(
        Request::SetSpatial(true).encode(7).unwrap(),
        [0xaa, 0x08, 0x00, 0x00, 0x1e, 0x04, 0x07, 0x01, 0x00, 0x01]
    );
}

// derived-upstream: opoBudsSocket.js `_parseEqResponse` (:571-578), `_parseEqNotify`
// (:580-587), c7d169b.
#[test]
fn eq_reply() {
    assert_eq!(msg(0x810F, &[0x00, 0x01]), Ok(Message::EqPreset(1)));
    assert_eq!(
        msg(0x810F, &[0x00]),
        Err(MessageError::TooShort { command: 0x810F })
    );
}

#[test]
fn eq_push_0504() {
    assert_eq!(msg(0x0504, &[0x00, 0x02]), Ok(Message::EqPreset(2)));
    assert_eq!(msg(0x0504, &[0x03]), Ok(Message::EqPreset(3)));
}

// derived-upstream: opoBudsSocket.js `_parseDynamicBassOpo` (:609-629) and `setBassLevel`
// (:631-640), c7d169b, bytes computed by hand (0xfb = -5).
#[test]
fn bass_reply() {
    assert_eq!(
        msg(0x8124, &[0x00, 0xfb, 0x05, 0x02]),
        Ok(Message::BassLevel {
            min: -5,
            max: 5,
            current: 2
        })
    );
}

#[test]
fn bass_push_no_status() {
    assert_eq!(
        msg(0x0508, &[0xfb, 0x05, 0xff]),
        Ok(Message::BassLevel {
            min: -5,
            max: 5,
            current: -1
        })
    );
    assert!(matches!(
        msg(0x0508, &[0xfb, 0x05, 0x09]),
        Err(MessageError::Invalid { .. })
    ));
    assert_eq!(
        msg(0x0508, &[0xfb, 0x05]),
        Err(MessageError::TooShort { command: 0x0508 })
    );
}

#[test]
fn set_bass() {
    assert_eq!(Request::SetBassLevel(2).payload(), [0xfb, 0x05, 0x02]);
    assert_eq!(Request::SetBassLevel(-3).payload(), [0xfb, 0x05, 0xfd]);
    assert_eq!(
        Request::SetBassLevel(2).encode(7).unwrap(),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x1b, 0x04, 0x07, 0x03, 0x00, 0xfb, 0x05, 0x02
        ]
    );
}

#[test]
fn set_eq() {
    assert_eq!(
        Request::SetEqPreset(1).encode(7).unwrap(),
        [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x07, 0x01, 0x00, 0x01]
    );
}

// derived-upstream: opoBudsSocket.js `_parseNotificationEvent` GAME_MODE (:436-439), 0x0F
// (:453-456), 0x10 (:458-461), c7d169b.
#[test]
fn game_mode_event() {
    assert_eq!(msg(0x0204, &[0x05, 0x01]), Ok(Message::GameMode(true)));
    assert_eq!(msg(0x0204, &[0x0f, 0x00]), Ok(Message::Spatial(false)));
    assert_eq!(msg(0x0204, &[0x10, 0x01]), Ok(Message::HighRes(true)));
    assert!(matches!(
        msg(0x0204, &[0x05, 0x07]),
        Err(MessageError::Invalid { raw: 7, .. })
    ));
}

// derived-upstream: opoBudsSocket.js `_handleMessage` (:262-270): a `0x84xx` response only
// completes the request; its payload is not read.
#[test]
fn write_ack() {
    assert_eq!(
        msg(0x8404, &[0x00]),
        Ok(Message::WriteAck {
            command: 0x0404,
            status: Some(0)
        })
    );
    assert_eq!(
        msg(0x8403, &[]),
        Ok(Message::WriteAck {
            command: 0x0403,
            status: None
        })
    );
}

// derived-upstream: opoBudsSocket.js `_parseData` default (:413-416), c7d169b (rule A9).
#[test]
fn unknown_command_is_unknown() {
    assert_eq!(
        msg(0x8112, &[1, 2, 3]),
        Ok(Message::Unknown {
            command: 0x8112,
            len: 3
        })
    );
}

#[test]
fn unknown_event_code_is_unknown() {
    assert_eq!(
        msg(0x0204, &[0x0e, 0x01, 0x02]),
        Ok(Message::Unknown {
            command: 0x0204,
            len: 3
        })
    );
}

#[test]
fn handshake_and_registration_acks() {
    assert_eq!(msg(0x8100, &[]), Ok(Message::HandshakeAck));
    assert_eq!(msg(0x8205, &[0x00]), Ok(Message::NotificationAck));
}

#[test]
fn requests_name_their_reply() {
    assert_eq!(Request::Battery.reply_command(), 0x8106);
    assert_eq!(Request::SetNoiseControl(&[1]).reply_command(), 0x8404);
}

proptest! {
    #[test]
    fn decode_never_panics(
        command in any::<u16>(),
        payload in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        let _ = decode(&Frame { command, seq: 0, payload });
    }
}
