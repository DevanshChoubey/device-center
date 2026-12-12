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

// derived-upstream: Gadgetbridge@a0948ee1cbc2a870f91d313f8e37df5f524465f7
// app/src/test/java/nodomain/freeyourgadget/gadgetbridge/service/devices/oppo/
// OppoHeadphonesProtocolTest.java: the payloads of the three 0x8105 frames at :18, :23 and :28
// (bytes after the 9-byte header `aa len 00/04 00 05 81 seq lenLo lenHi`) and the versions the
// test expects at :21 ("160.160.827", OPPO Enco Air), :26 ("142.142.129", Enco Air2) and :31
// ("1.1.0.75", a Realme model the test does not name). Parse: OppoHeadphonesProtocol.java:143-205
// (triples `part,type,version`; type 2 is firmware; parts 1, 2, 3 joined with '.', stopping after
// the first that already holds a dot). BudsLink c7d169b took the first dotted field, else the
// first field, so the first payload read as "1": the bug fixed here.
#[test]
fn version_joins_gadgetbridge_firmware_triples() {
    for (count, text, want) in [
        (
            0x0a,
            &b"1,1,1,1,2,160,1,3,888,1,4,0,2,1,1,2,2,160,2,3,888,2,4,0,3,1,1,3,2,827\0"[..],
            "160.160.827",
        ),
        (
            0x09,
            &b"1,1,0,1,2,142,1,4,0,2,1,8,2,2,142,2,4,0,3,1,33,3,2,129,3,4,0"[..],
            "142.142.129",
        ),
        (0x03, &b"1,2,1.1.0.75,2,2,1.1.0.75,3,2,001"[..], "1.1.0.75"),
    ] {
        let mut payload = vec![0x00, count];
        payload.extend_from_slice(text);
        assert_eq!(
            msg(0x8105, &payload),
            Ok(Message::Version {
                text: want.to_owned()
            }),
            "{}",
            String::from_utf8_lossy(text)
        );
    }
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
// mode 20 (Auto) and is the strength it chose, not a mode. derived-doc: spizganed/QuickBuds
// docs/OPPO-PROTOCOL.md at 3f8e25c1fc, section 14, for `01 02` and `02`.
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

// observed: Realme Buds Air 7 Pro, firmware 1.1.0.84, Windows, 2026-10-07 (QuickBuds issue 9, log read 2026-12-05).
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
        Err(MessageError::Invalid {
            command: 0x0508,
            what: "bass band",
            raw: 1
        })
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

// derived-upstream: opoBudsSocket.js `_parseNotificationEvent` GAME_MODE (:436-439), c7d169b. Upstream reads 0x0F
// (:453-456) and 0x10 (:458-461) as spatial and high-res audio; spizganed/QuickBuds docs/OPPO-PROTOCOL.md at
// 3f8e25c1fc, section 10, reads them as something else, and no capture has them. So they say nothing.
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

// derived-upstream: QuickBuds, 3f8e25c. Product id reply `00 <id, 3 bytes LE>`
// (OPPO-PROTOCOL.md:316, [CAPTURE]) for models.json :140 (067014) and :136 (066814), [VENDOR].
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

// derived-upstream: the 0x010D read `<count> <ids>` (QuickBuds core/src/cmd.rs `features` :75)
// with the ids of models.json `statusQuery` ([VENDOR]) we handle, in order (see models.rs), seq 7,
// typed out; the frame layout is [CAPTURE] (OPPO-PROTOCOL.md section 2).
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

// derived-upstream: OPPO-PROTOCOL.md:657 (reply `00 01 01 <mode LE>`) and :482 (push `03`,
// `01 01 <mode LE, 1-4 bytes>`); report bits :690-700; all [CAPTURE] on Buds 4. Decoded and then named by the Nord table.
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
