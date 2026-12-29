//! Tests for the OPPO message codec.

use super::*;
use crate::oppo::gestures::{Gesture, GestureEntry, Side};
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
// length >= 3 gives `eventData.slice(2)`, c7d169b. The second byte is 01 in every captured mode push.
#[test]
fn noise_push() {
    assert_eq!(
        msg(0x0204, &[0x03, 0x01, 0x01, 0x08, 0x00]),
        Ok(Message::NoiseControl {
            event: vec![0x08, 0x00]
        })
    );
}

// observed: Realme Buds Air 7, firmware 1.1.0.62 (BudsLink issue 85, 2026-08-30): `04 01 10` follows the push of
// mode 20 (Auto) and is the strength it chose, not a mode. derived-private: PN-OPPO-37, for `01 02`
// and `02`.
#[test]
fn other_noise_pushes_are_not_the_mode() {
    for payload in [[3, 4, 1, 0x10], [3, 1, 2, 5], [3, 2, 1, 3]] {
        assert!(
            matches!(msg(0x0204, &payload), Ok(Message::Unknown { .. })),
            "{payload:?}"
        );
    }
}

/// The messages of received bytes, as they were on the wire.
fn received(hex: &str) -> Vec<Message> {
    let bytes: Vec<u8> = hex
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    crate::oppo::frame::Decoder::new()
        .push(&bytes)
        .into_iter()
        .map(|f| decode(&f.unwrap()).unwrap())
        .collect()
}

// observed: Realme Buds Air 7, firmware 1.1.0.62, Linux, 2026-08-30 (BudsLink issue 85, log read 2026-12-05). The
// answers to: equalizer 1, vocal enhancement on, then what the press on an earbud reported.
#[test]
fn what_an_air_7_sent() {
    let ack = |command| Message::WriteAck {
        command,
        status: Some(0),
    };
    assert_eq!(
        received("aa 08 00 00 06 84 1e 01 00 00 aa 08 00 00 04 05 1e 01 00 01"),
        [ack(0x0406), Message::EqPreset(1)]
    );
    assert_eq!(
        received("aa 08 00 00 03 84 19 01 00 00 aa 0b 00 00 04 02 18 04 00 03 01 01 02"),
        [ack(0x0403), Message::NoiseControl { event: vec![2] }]
    );
}

// observed: Realme Buds Air 7 Pro, firmware 1.1.0.84, Windows, 2026-10-07 (derived-private: PN-OPPO-24, log read 2026-12-05).
// The answer to `0x010D` after vocal enhancement (09) was turned on. It is padded with zeros.
#[test]
fn what_an_air_7_pro_answered() {
    let padding = " 00".repeat(26);
    let reply = "aa 39 00 00 0d 81 00 32 00 00 18 05 01 04 00 0b 01 11 01 18 01 06 00 1b 00 1d 00 09 01 0c 00 1a 00";
    let messages = received(&format!("{reply}{padding}"));
    let [Message::FeatureSwitches(pairs)] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert_eq!(pairs.len(), 24);
    for (id, value) in [(0x09, 1), (0x1a, 0), (0x11, 1), (0x06, 0)] {
        assert!(pairs.contains(&(id, value)));
    }
    // With no earbud in an ear, noise control is refused (Air 7, BudsLink issue 94, 2026-08-31).
    assert_eq!(
        received("aa 08 00 00 04 84 0d 01 00 0e"),
        [Message::WriteAck {
            command: 0x0404,
            status: Some(0x0e)
        }]
    );
}

// observed: Realme Buds Air 8, firmware 1.1.0.104: the answers utkarshhxd/realme-buds-control keeps as test data
// (tests/test_protocol.py at e0952011a1, read 2026-12-05).
#[test]
fn what_an_air_8_answered() {
    let mut switches = vec![
        0x00, 0x10, 0x06, 0x00, 0x04, 0x01, 0x05, 0x01, 0x0b, 0x00, 0x08, 0x00, 0x11, 0x01, 0x18,
        0x01, 0x09, 0x01, 0x1a, 0x01, 0x0c, 0x00, 0x1d, 0x00, 0x1b, 0x00, 0x26, 0x00,
    ];
    switches.extend([0; 6]);
    let Ok(Message::FeatureSwitches(pairs)) = msg(0x810D, &switches) else {
        panic!("not read");
    };
    for feature in feats(0x06_6812) {
        assert!(
            pairs.iter().any(|(id, _)| *id == feature.id()),
            "{feature:?}"
        );
    }
    let Ok(Message::Battery(list)) = msg(0x8106, &[0, 3, 1, 0x64, 2, 0x64, 3, 0]) else {
        panic!("not read");
    };
    assert_eq!(
        list.iter().map(|e| e.level).collect::<Vec<_>>(),
        [100, 100, 0]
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

// Upstream also sends `0x041E` after the switch (:954-961). Sources disagree about what it changes, and captured
// earbuds take the switch without it.
#[test]
fn set_spatial() {
    assert_eq!(
        Request::SetFeatureSwitch(Feature::SpatialAudio, true)
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x07, 0x02, 0x00, 0x1b, 0x01
        ]
    );
    assert!(guard::encode(0x041E, 7, &[1]).is_err());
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

// observed: Realme Buds Air 7, firmware 1.1.0.62 (BudsLink issue 85): a push for one of its three bass bands, after a
// change of the equalizer. It is not the one bass level.
#[test]
fn a_bass_band_is_not_the_bass_level() {
    assert_eq!(
        msg(0x0508, &[0xfb, 0x05, 0x00, 0x01]),
        Ok(Message::BassTone {
            tone: Tone::Low,
            level: 0
        })
    );
    for payload in [
        [0xfb, 0x05, 0x00, 0x04],
        [0xfb, 0x05, 0x06, 0x01],
        [0x05, 0xfb, 0x00, 0x01],
    ] {
        assert!(matches!(
            msg(0x0508, &payload),
            Err(MessageError::Invalid {
                what: "bass tone",
                ..
            })
        ));
    }
    // An answer to the question for the one level with a band behind it is none.
    assert!(matches!(
        msg(0x8124, &[0x00, 0xfb, 0x05, 0x00, 0x01]),
        Err(MessageError::Invalid {
            what: "bass band",
            ..
        })
    ));
}

// derived-doc: TheMridul/LeyMelody 4f88c54, `reference/docs/OPPO-PROTOCOL.md` section 17, the answer of a realme Buds T310 as
// that document has it: low +3, middle -3, high +2.
#[test]
fn the_three_bass_levels() {
    let reply = [
        0x00, 0x03, 0xFB, 0x05, 0x03, 0x01, 0xFB, 0x05, 0xFD, 0x02, 0xFB, 0x05, 0x02, 0x03,
    ];
    let range = BassRange::new(-5, 5).unwrap();
    let want = Message::BassTones {
        range,
        tones: Tones {
            low: 3,
            middle: -3,
            high: 2,
        },
    };
    assert_eq!(msg(0x812C, &reply), Ok(want));
    // Cut short, a tone twice, another range for one of them, a level outside, more bytes, another number of levels, a status.
    let changed = |at: usize, to: u8| {
        let mut bytes = reply;
        bytes[at] = to;
        msg(0x812C, &bytes)
    };
    assert_eq!(
        msg(0x812C, &reply[..10]),
        Err(MessageError::TooShort { command: 0x812C })
    );
    for (at, to) in [(9, 1), (7, 6), (4, 6), (1, 2), (1, 4), (13, 0)] {
        assert!(changed(at, to).is_err(), "{at}");
    }
    let mut more = reply.to_vec();
    more.push(0);
    assert!(msg(0x812C, &more).is_err());
    assert!(matches!(changed(0, 1), Err(MessageError::Status { .. })));
}

#[test]
fn set_bass() {
    let set = |min, max, level, tone| Request::SetBass {
        range: BassRange::new(min, max).unwrap(),
        level,
        tone,
    };
    assert_eq!(set(-5, 5, 2, None).payload(), [0xfb, 0x05, 0x02]);
    assert_eq!(set(-5, 5, -3, None).payload(), [0xfb, 0x05, 0xfd]);
    assert_eq!(set(-10, 10, -3, None).payload(), [0xf6, 0x0a, 0xfd]);
    assert_eq!(
        set(-5, 5, 2, None).encode(7).unwrap(),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x1b, 0x04, 0x07, 0x03, 0x00, 0xfb, 0x05, 0x02
        ]
    );
    // krolyxon/budctl 0f2d3e5, `docs/protocol/realme_t310.md` L467: low 3 with number 05.
    assert_eq!(
        set(-5, 5, 3, Some(Tone::Low)).encode(5).unwrap(),
        [
            0xaa, 0x0b, 0x00, 0x00, 0x1b, 0x04, 0x05, 0x04, 0x00, 0xfb, 0x05, 0x03, 0x01
        ]
    );
    assert_eq!(Request::BassTones.encode(1).unwrap()[4..6], [0x2c, 0x01]);
}

#[test]
fn set_eq() {
    assert_eq!(
        Request::SetEqPreset(1).encode(7).unwrap(),
        [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x07, 0x01, 0x00, 0x01]
    );
}

// derived-upstream: opoBudsSocket.js `_parseNotificationEvent` GAME_MODE (:436-439), c7d169b. Upstream reads 0x0F
// (:453-456) and 0x10 (:458-461) as spatial and high-res audio; the private protocol notes
// (derived-private: PN-OPPO-36) read them as something else, and no capture has them. So they say nothing.
#[test]
fn game_mode_event() {
    assert_eq!(msg(0x0204, &[0x05, 0x01]), Ok(Message::GameMode(true)));
    for event in [[0x0f, 0x00], [0x10, 0x01]] {
        assert!(matches!(msg(0x0204, &event), Ok(Message::Unknown { .. })));
    }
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
    // A reply this app never asks for and does not decode (`0x8117`, the earphone identity, never
    // sent). This test used `0x8112` before this app decoded it as the dual connection list.
    assert_eq!(
        msg(0x8117, &[1, 2, 3]),
        Ok(Message::Unknown {
            command: 0x8117,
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

// derived-private: PN-OPPO-28. Product id reply `00 <id, 3 bytes LE>` ([CAPTURE]) for
// PN-OPPO-27 (067014) and PN-OPPO-26 (066814), [VENDOR].
#[test]
fn nord_product_id_reply() {
    assert_eq!(
        msg(0x8103, &[0x00, 0x14, 0x70, 0x06]),
        Ok(Message::ProductId { id: 0x06_7014 })
    );
    assert_eq!(
        msg(0x8103, &[0x00, 0x14, 0x68, 0x06]),
        Ok(Message::ProductId { id: 0x06_6814 })
    );
}

// derived-private: the 0x010D read `<count> <ids>` (PN-OPPO-30) with the ids of the models' switch
// lists (PN-OPPO-26, PN-OPPO-27, [VENDOR]) we handle, in order (see models.rs), seq 7, typed out;
// the frame layout is [CAPTURE] (PN-OPPO-28).
#[test]
fn nord_feature_requests() {
    assert_eq!(
        Request::FeatureSwitches(feats(0x06_7014))
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x0c, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x05, 0x00, 0x04, 0x04, 0x11, 0x1b, 0x1d
        ]
    );
    assert_eq!(
        Request::FeatureSwitches(feats(0x06_6814))
            .encode(7)
            .unwrap(),
        [
            0xaa, 0x0d, 0x00, 0x00, 0x0d, 0x01, 0x07, 0x06, 0x00, 0x05, 0x04, 0x11, 0x18, 0x1b,
            0x1d
        ]
    );
}

// derived-private: PN-OPPO-28 (reply `00 01 01 <mode LE>`, push `03`, `01 01 <mode LE, 1-4
// bytes>`, report bits); all [CAPTURE] on Buds 4. Decoded and then named by the Nord table.
#[test]
fn nord_noise_reports_decode_to_modes() {
    let nord = model_by_product_id(0x06_7014).unwrap();
    let mode = |command, payload: &[u8]| match msg(command, payload) {
        Ok(Message::NoiseControl { event }) => nord.mode_of_event(&event),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        mode(0x810C, &[0x00, 0x01, 0x01, 0x08, 0x00]),
        Some(crate::oppo::models::NoiseMode::Off)
    );
    assert_eq!(
        mode(0x810C, &[0x00, 0x01, 0x01, 0x08]),
        Some(crate::oppo::models::NoiseMode::Off)
    );
    assert_eq!(
        mode(0x0204, &[0x03, 0x01, 0x01, 0x00, 0x01]),
        Some(crate::oppo::models::NoiseMode::Transparency)
    );
    assert_eq!(
        mode(0x0204, &[0x03, 0x01, 0x01, 0x80, 0x00]),
        Some(crate::oppo::models::NoiseMode::NoiseCancelling {
            level: Some(crate::oppo::models::AncLevel::Auto)
        })
    );
}

// observed by a third party: a realme Buds Air7 Pro asked for the time and the host answered, in
// hakimifr/realme-buds tests/test_real_capture.py:17-20 (b8122f9), captured 2026-11-07 with
// `--trace status`: the request `AA 0B 00 00 00 05 1B 04 00 AC 01 00 00`, the answer
// `AA 0C 00 00 00 85 1B 05 00 00 BE 6D EF 6A` (time 0x6AEF6DBE, 2026-11-07 18:28:14 UTC). The
// answer echoes the request's sequence number. derived-private: PN-OPPO-246 (`00 <Unix seconds u32
// LE>`, the request's `Seq`, bit 15 set).
#[test]
fn the_time_answer_is_the_captured_frame() {
    let request = crate::oppo::frame::decode_frame(&[
        0xAA, 0x0B, 0x00, 0x00, 0x00, 0x05, 0x1B, 0x04, 0x00, 0xAC, 0x01, 0x00, 0x00,
    ])
    .unwrap();
    let answer = crate::oppo::answer::answer(&request, Some(0x6AEF_6DBE)).unwrap();
    assert_eq!(
        answer.encode().unwrap(),
        [
            0xAA, 0x0C, 0x00, 0x00, 0x00, 0x85, 0x1B, 0x05, 0x00, 0x00, 0xBE, 0x6D, 0xEF, 0x6A
        ]
    );
}

// derived-private: PN-OPPO-248: the gesture table is read with `0x0108` and no payload.
#[test]
fn the_gesture_read_has_no_payload() {
    assert_eq!(Request::Gestures.command(), 0x0108);
    assert_eq!(Request::Gestures.reply_command(), 0x8108);
    assert_eq!(Request::Gestures.payload(), Vec::<u8>::new());
    assert!(Request::Gestures.encode(1).is_ok());
}

// observed by a third party: the frame HeyMelody 117.6.6 sent to set the left double tap to next
// track, `aa0c000001041105000101010206` (Omega-Destroyer/PairFree
// `data/oneplus/emulator_vectors.json:114-117`, 46e760b): command `0x0401`, sequence `0x11`.
#[test]
fn a_gesture_write_is_the_makers_frame() {
    let left_double_next = Request::SetGesture {
        side: Side::Left,
        gesture: Gesture::DoubleTap,
        buttons: 0b10,
        function: 0x06,
    };
    assert_eq!(left_double_next.command(), 0x0401);
    assert_eq!(
        left_double_next.encode(0x11).unwrap(),
        [
            0xaa, 0x0c, 0x00, 0x00, 0x01, 0x04, 0x11, 0x05, 0x00, 0x01, 0x01, 0x01, 0x02, 0x06
        ]
    );
    // Local design: one entry per button of the gesture, in button order.
    let right_double_on_two = Request::SetGesture {
        side: Side::Right,
        gesture: Gesture::DoubleTap,
        buttons: 0b1100,
        function: 0x05,
    };
    assert_eq!(
        right_double_on_two.payload(),
        [0x02, 0x02, 0x02, 0x02, 0x05, 0x02, 0x03, 0x02, 0x05]
    );
}

// derived-private: PN-OPPO-248: the realme Buds Air Pro's captured reply `00 05` and five entries
// `02 01 02 05`, `01 01 03 06`, `02 01 03 06`, `01 01 04 08`, `02 01 04 08`.
#[test]
fn a_gesture_table_reply() {
    let reply = [
        0x00, 0x05, 0x02, 0x01, 0x02, 0x05, 0x01, 0x01, 0x03, 0x06, 0x02, 0x01, 0x03, 0x06, 0x01,
        0x01, 0x04, 0x08, 0x02, 0x01, 0x04, 0x08,
    ];
    let entry = |dev, button, act, function| GestureEntry {
        dev,
        button,
        act,
        function,
    };
    assert_eq!(
        msg(0x8108, &reply),
        Ok(Message::Gestures(vec![
            entry(2, 1, 2, 5),
            entry(1, 1, 3, 6),
            entry(2, 1, 3, 6),
            entry(1, 1, 4, 8),
            entry(2, 1, 4, 8),
        ]))
    );
    // The same earbuds answer an empty read with `00 00` (PN-OPPO-248): no entry.
    assert_eq!(
        msg(0x8108, &[0x00, 0x00]),
        Ok(Message::Gestures(Vec::new()))
    );
    // Local design (as for the battery): fewer entries than the count is too short; a non-zero
    // status is the earbuds' refusal.
    assert_eq!(
        msg(0x8108, &reply[..21]),
        Err(MessageError::TooShort { command: 0x8108 })
    );
    assert_eq!(
        msg(0x8108, &[0x00]),
        Err(MessageError::TooShort { command: 0x8108 })
    );
    assert_eq!(
        msg(0x8108, &[0x02, 0x00]),
        Err(MessageError::Status {
            command: 0x8108,
            status: 0x02
        })
    );
    // The answer to a gesture write is an acknowledgement (PN-OPPO-248: `0x8401 00`).
    assert_eq!(
        msg(0x8401, &[0x00]),
        Ok(Message::WriteAck {
            command: 0x0401,
            status: Some(0x00)
        })
    );
}

// derived-private: PN-OPPO-368 (`0x0122` → `8122 00 <count> <presets>`), with a one-preset list of
// PN-OPPO-376 written out by hand: id 4, "C", not selected, `FA 06`, one band 62 Hz at +3.
#[test]
fn custom_eq_list_reply() {
    assert_eq!(Request::CustomEqList.command(), 0x0122);
    assert_eq!(Request::CustomEqList.reply_command(), 0x8122);
    assert_eq!(Request::CustomEqList.payload(), Vec::<u8>::new());
    let one = [
        0x00, 0x01, 0x00, 0xFA, 0x06, 0x04, 0x01, b'C', 0x01, 0x3E, 0x00, 0x03,
    ];
    let Ok(Message::CustomEq(list)) = msg(0x8122, &one) else {
        panic!("no list");
    };
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].id, list[0].name.as_str()), (4, "C"));
    assert_eq!((list[0].bands[0].hz, list[0].bands[0].gain), (62, 3));
    assert_eq!(
        msg(0x8122, &[0x01]),
        Err(MessageError::Status {
            command: 0x8122,
            status: 0x01
        })
    );
    assert_eq!(
        msg(0x8122, &[]),
        Err(MessageError::TooShort { command: 0x8122 })
    );
}

// The dual connection device list: the reply `0x8112` after a zero status and the push `0x0204` with
// code 06 carry the same list (derived-private: PN-OPPO-415; BudsLink opoBudsSocket.js
// `_parseMultiConnectInfo` :1000-1065, c7d169b, reads both). One entry by hand: address
// 02:00:00:00:00:21 reversed, len 04, state 02, flags 01, name "A".
#[test]
fn dual_connection_list_reply_and_push() {
    assert_eq!(Request::Hosts.command(), 0x0112);
    assert_eq!(Request::Hosts.reply_command(), 0x8112);
    assert_eq!(Request::Hosts.payload(), Vec::<u8>::new());
    assert!(Request::Hosts.encode(1).is_ok());
    let entry = [
        0x21, 0x00, 0x00, 0x00, 0x00, 0x02, 0x04, 0x02, 0x01, 0x01, b'A',
    ];
    let mut reply = vec![0x00, 0x01];
    reply.extend(entry);
    let mut push = vec![0x06, 0x01];
    push.extend(entry);
    for (command, payload) in [(0x8112, reply), (0x0204, push)] {
        let Ok(Message::Hosts(list)) = msg(command, &payload) else {
            panic!("no list: {command:#06x}");
        };
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "A");
        assert_eq!(list[0].state, crate::oppo::hosts::HostState::Connected);
        assert!(list[0].this_device && !list[0].main_audio && !list[0].playing);
    }
    assert_eq!(
        msg(0x8112, &[0x01]),
        Err(MessageError::Status {
            command: 0x8112,
            status: 0x01
        })
    );
    assert_eq!(
        msg(0x8112, &[]),
        Err(MessageError::TooShort { command: 0x8112 })
    );
    assert_eq!(
        msg(0x0204, &[0x06]),
        Err(MessageError::TooShort { command: 0x0204 })
    );
}
