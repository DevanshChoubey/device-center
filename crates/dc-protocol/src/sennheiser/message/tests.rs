use super::{Kind, Message, MessageError, VENDOR_QCOM, VENDOR_SENH, decode};
use crate::sennheiser::frame::Frame;
use crate::sennheiser::values::{
    AntiWind, AudioMode, AutoPowerOff, ChargeState, Codec, Crossfeed, Wear,
};

fn senh(command: u16, payload: &[u8]) -> Frame {
    Frame {
        vendor: VENDOR_SENH,
        command,
        payload: payload.to_vec(),
    }
}

fn ok(command: u16, payload: &[u8]) -> (Kind, Message) {
    decode(&senh(command, payload)).expect("decodes")
}

fn err(command: u16, payload: &[u8]) -> MessageError {
    decode(&senh(command, payload)).expect_err("fails")
}

#[test]
fn battery_single_80() {
    // derived-upstream: senhBudsSocket.js:631-644 (payload[0] is battery 1), c7d169b
    assert_eq!(
        ok(0x0703, &[0x50]),
        (Kind::Reply, Message::BatteryLevel(vec![80]))
    );
}

#[test]
fn battery_earbuds_three_levels() {
    // derived-upstream: senhBudsSocket.js:636-641 (battery 1, 2 and case levels), c7d169b
    assert_eq!(
        ok(0x0703, &[0x46, 0x41, 0x28]),
        (Kind::Reply, Message::BatteryLevel(vec![70, 65, 40]))
    );
}

#[test]
fn battery_notification_79() {
    // derived-upstream: senhBudsSocket.js:222-225 (BATT_LEVEL_NOTI 0x0683 parsed like the reply), c7d169b
    assert_eq!(
        ok(0x0683, &[0x4f]),
        (Kind::Notification, Message::BatteryLevel(vec![79]))
    );
}

#[test]
fn battery_over_100_is_invalid() {
    // Our rule: a level above 100 percent is not a percentage (0x65 = 101).
    assert_eq!(
        err(0x0703, &[0x65]),
        MessageError::InvalidValue {
            command: 0x0703,
            what: "battery level",
            raw: 101
        }
    );
}

#[test]
fn battery_wrong_lengths() {
    // Our rule (plan Call 6): 1 to 3 levels. Upstream only checks for at least one byte (:632).
    assert_eq!(
        err(0x0703, &[]),
        MessageError::WrongLength {
            command: 0x0703,
            len: 0
        }
    );
    assert_eq!(
        err(0x0703, &[1, 2, 3, 4]),
        MessageError::WrongLength {
            command: 0x0703,
            len: 4
        }
    );
}

#[test]
fn charging_status() {
    // derived-upstream: senhBudsSocket.js:656-661 (1 is charging), c7d169b; 0 and the rest are ours
    assert_eq!(
        ok(0x0702, &[1]),
        (
            Kind::Reply,
            Message::BatteryStatus(vec![ChargeState::Charging])
        )
    );
    assert_eq!(
        ok(0x0682, &[0, 1, 0]),
        (
            Kind::Notification,
            Message::BatteryStatus(vec![
                ChargeState::NotCharging,
                ChargeState::Charging,
                ChargeState::NotCharging
            ])
        )
    );
    assert_eq!(
        ok(0x0702, &[2]),
        (
            Kind::Reply,
            Message::BatteryStatus(vec![ChargeState::Unknown(2)])
        )
    );
}

#[test]
fn in_ear_state() {
    // derived-upstream: senhBudsSocket.js:678-704 (0 unknown, 1 in case, 2 not on head, 3 on head), c7d169b
    assert_eq!(
        ok(0x0502, &[3]),
        (Kind::Reply, Message::InEarState(vec![Wear::OnHead]))
    );
    assert_eq!(
        ok(0x0482, &[1, 2]),
        (
            Kind::Notification,
            Message::InEarState(vec![Wear::InCase, Wear::NotOnHead])
        )
    );
    assert_eq!(
        ok(0x0502, &[0]),
        (Kind::Reply, Message::InEarState(vec![Wear::Unknown]))
    );
    assert_eq!(
        ok(0x0502, &[9]),
        (Kind::Reply, Message::InEarState(vec![Wear::Other(9)]))
    );
    assert_eq!(
        err(0x0502, &[1, 2, 3]),
        MessageError::WrongLength {
            command: 0x0502,
            len: 3
        }
    );
}

#[test]
fn firmware_1_2_3() {
    // derived-upstream: senhBudsSocket.js:605-611 (version is payload[0..3], needs 6 bytes), c7d169b
    assert_eq!(
        ok(0x1302, &[1, 2, 3, 0, 0, 0]),
        (Kind::Reply, Message::Firmware([1, 2, 3]))
    );
}

#[test]
fn firmware_len5_wrong_length() {
    // Our rule (plan Call 6): exactly 6 bytes; upstream's minimum is 6 (:606).
    assert_eq!(
        err(0x1302, &[1, 2, 3, 0, 0]),
        MessageError::WrongLength {
            command: 0x1302,
            len: 5
        }
    );
}

#[test]
fn model_id_keeps_the_bytes() {
    // derived-upstream: senhBudsSocket.js:501-507, c7d169b
    assert_eq!(
        ok(0x1306, b"M4AEBT 02"),
        (Kind::Reply, Message::ModelId(b"M4AEBT 02".to_vec()))
    );
    assert_eq!(
        err(0x1306, &[]),
        MessageError::WrongLength {
            command: 0x1306,
            len: 0
        }
    );
}

#[test]
fn anc_status() {
    // derived-upstream: senhBudsSocket.js:711-722 (booleanFromByte), c7d169b
    assert_eq!(ok(0x1b05, &[1]), (Kind::Reply, Message::Anc(true)));
    assert_eq!(ok(0x1a85, &[0]), (Kind::Notification, Message::Anc(false)));
    assert_eq!(
        err(0x1b05, &[2]),
        MessageError::InvalidValue {
            command: 0x1b05,
            what: "anc status",
            raw: 2
        }
    );
}

#[test]
fn anc_mode() {
    // derived-upstream: senhBudsSocket.js:735-746 (wind byte 1, comfort byte 3, adaptive byte 5) and
    // :748-757 (the SET pairs `[mode, value]` with modes 1, 2, 3), c7d169b
    assert_eq!(
        ok(0x1b01, &[1, 1, 2, 0, 3, 1]),
        (
            Kind::Reply,
            Message::AncMode {
                wind: AntiWind::Max,
                comfort: false,
                adaptive: true
            }
        )
    );
    assert_eq!(
        ok(0x1a81, &[1, 2, 2, 1, 3, 0]),
        (
            Kind::Notification,
            Message::AncMode {
                wind: AntiWind::Auto,
                comfort: true,
                adaptive: false
            }
        )
    );
}

#[test]
fn anc_mode_two_byte_echo_is_wrong_length() {
    // Upstream reads any reply of 2+ bytes (:736) and takes missing bytes as false.
    assert_eq!(
        err(0x1b01, &[1, 1]),
        MessageError::WrongLength {
            command: 0x1b01,
            len: 2
        }
    );
}

#[test]
fn anc_mode_tag_mismatch_is_invalid() {
    // Our rule: the payload is three `[tag, value]` pairs; a different tag order is not guessed at.
    assert_eq!(
        err(0x1b01, &[3, 1, 2, 0, 1, 1]),
        MessageError::InvalidValue {
            command: 0x1b01,
            what: "anc mode tag",
            raw: 3
        }
    );
}

#[test]
fn noise_level() {
    // derived-upstream: senhBudsSocket.js:764-773 and sliderBin.js:60-65 (0 to 100), c7d169b
    assert_eq!(ok(0x1b03, &[70]), (Kind::Reply, Message::NoiseLevel(70)));
    assert_eq!(
        ok(0x1a83, &[100]),
        (Kind::Notification, Message::NoiseLevel(100))
    );
    assert_eq!(
        err(0x1b03, &[101]),
        MessageError::InvalidValue {
            command: 0x1b03,
            what: "noise level",
            raw: 101
        }
    );
}

#[test]
fn audio_mode() {
    // derived-upstream: senhBudsSocket.js:786-797 (mode is payload[1]), c7d169b
    assert_eq!(
        ok(0x0904, &[0, 2]),
        (Kind::Reply, Message::AudioMode(AudioMode::Podcast))
    );
    assert_eq!(
        ok(0x0884, &[0, 4]),
        (Kind::Notification, Message::AudioMode(AudioMode::Peq))
    );
    assert_eq!(
        ok(0x0904, &[0, 9]),
        (Kind::Reply, Message::AudioMode(AudioMode::Unknown(9)))
    );
    assert_eq!(
        err(0x0904, &[2]),
        MessageError::WrongLength {
            command: 0x0904,
            len: 1
        }
    );
}

#[test]
fn eq_bands_are_signed_tenths() {
    // derived-upstream: senhBudsSocket.js:836-854 (signed bytes), c7d169b; values from
    // deviceConfigs/MomentumWireless4.js:27 (rock: 0, 2.0, 2.5, 1.5, -2.0), c7d169b
    assert_eq!(
        ok(0x1102, &[0, 20, 25, 15, 0xec]),
        (Kind::Reply, Message::EqBands([0, 20, 25, 15, -20]))
    );
    assert_eq!(
        ok(0x1082, &[0, 0, 0, 0, 0]),
        (Kind::Notification, Message::EqBands([0; 5]))
    );
}

#[test]
fn eq_bands_wrong_length_and_range() {
    // Our rule (plan Call 6): exactly five gains, each within the range of 6 dB.
    assert_eq!(
        err(0x1102, &[0, 0, 0, 0]),
        MessageError::WrongLength {
            command: 0x1102,
            len: 4
        }
    );
    assert_eq!(
        err(0x1102, &[0, 0, 0, 0, 61]),
        MessageError::InvalidValue {
            command: 0x1102,
            what: "eq gain",
            raw: 61
        }
    );
    assert_eq!(
        err(0x1102, &[0, 0xc3, 0, 0, 0]),
        MessageError::InvalidValue {
            command: 0x1102,
            what: "eq gain",
            raw: 0xc3
        }
    );
}

#[test]
fn eq_payload_holding_the_header_bytes_decodes_whole() {
    // -0.1 dB then +0.3 dB is `ff 03` on the wire (plan Call 5).
    assert_eq!(
        ok(0x1102, &[0xff, 0x03, 0, 0, 0]),
        (Kind::Reply, Message::EqBands([-1, 3, 0, 0, 0]))
    );
}

#[test]
fn booleans() {
    // derived-upstream: deviceUtils.js:9-18 (`booleanFromByte`), senhBudsSocket.js:868-877 (bass boost),
    // :1096-1106 (comfort), :1119-1129 (pause on transparency), :1142-1152 (in-ear setting),
    // :1165-1175 (smart pause), :1188-1198 (auto answer), c7d169b
    assert_eq!(ok(0x1109, &[1]), (Kind::Reply, Message::BassBoost(true)));
    assert_eq!(
        ok(0x1089, &[0]),
        (Kind::Notification, Message::BassBoost(false))
    );
    assert_eq!(ok(0x0915, &[1]), (Kind::Reply, Message::ComfortCall(true)));
    assert_eq!(
        ok(0x1901, &[0]),
        (Kind::Reply, Message::PauseOnTransparency(false))
    );
    assert_eq!(
        ok(0x0501, &[1]),
        (Kind::Reply, Message::OnHeadDetection(true))
    );
    assert_eq!(ok(0x090d, &[1]), (Kind::Reply, Message::SmartPause(true)));
    assert_eq!(ok(0x090b, &[0]), (Kind::Reply, Message::AutoAnswer(false)));
    assert_eq!(
        err(0x1109, &[2]),
        MessageError::InvalidValue {
            command: 0x1109,
            what: "bass boost",
            raw: 2
        }
    );
    assert_eq!(
        err(0x0915, &[]),
        MessageError::WrongLength {
            command: 0x0915,
            len: 0
        }
    );
    assert_eq!(
        err(0x0915, &[1, 1]),
        MessageError::WrongLength {
            command: 0x0915,
            len: 2
        }
    );
}

#[test]
fn crossfeed() {
    // derived-upstream: senhBudsSocket.js:1048-1059 and deviceConfigs/HDB630.js:53-57 (low 0, high 1,
    // off 2), c7d169b
    assert_eq!(
        ok(0x2f01, &[2]),
        (Kind::Reply, Message::Crossfeed(Crossfeed::Off))
    );
    assert_eq!(
        ok(0x2e81, &[0]),
        (Kind::Notification, Message::Crossfeed(Crossfeed::Low))
    );
    assert_eq!(
        ok(0x2f01, &[7]),
        (Kind::Reply, Message::Crossfeed(Crossfeed::Unknown(7)))
    );
}

#[test]
fn sidetone() {
    // derived-upstream: senhBudsSocket.js:1072-1083 (level at most sideTone - 1 = 4), c7d169b
    assert_eq!(ok(0x0906, &[4]), (Kind::Reply, Message::Sidetone(4)));
    assert_eq!(
        err(0x0906, &[5]),
        MessageError::InvalidValue {
            command: 0x0906,
            what: "sidetone",
            raw: 5
        }
    );
}

#[test]
fn auto_power_off() {
    // derived-upstream: senhBudsSocket.js:1212-1227 (seconds are payload[1..3] big endian), c7d169b
    assert_eq!(
        ok(0x0701, &[0, 0x07, 0x08]),
        (Kind::Reply, Message::AutoPowerOff(AutoPowerOff::Min30))
    );
    assert_eq!(
        ok(0x0701, &[0, 0x0e, 0x10]).1,
        Message::AutoPowerOff(AutoPowerOff::Min60)
    );
    assert_eq!(
        ok(0x0701, &[0, 0x03, 0x84]).1,
        Message::AutoPowerOff(AutoPowerOff::Min15)
    );
    assert_eq!(
        ok(0x0701, &[0, 0, 0]).1,
        Message::AutoPowerOff(AutoPowerOff::Never)
    );
    // 901 s: upstream floors this to 15 minutes (:1219); we do not.
    assert_eq!(
        err(0x0701, &[0, 0x03, 0x85]),
        MessageError::InvalidValue {
            command: 0x0701,
            what: "auto power off",
            raw: 901
        }
    );
    assert_eq!(
        err(0x0701, &[0, 0]),
        MessageError::WrongLength {
            command: 0x0701,
            len: 2
        }
    );
}

#[test]
fn codec() {
    // derived-upstream: senhBudsConfig.js:211-224 (`CodecMap`), senhBudsSocket.js:1241-1248, c7d169b
    assert_eq!(ok(0x0900, &[1]), (Kind::Reply, Message::Codec(Codec::Aac)));
    assert_eq!(
        ok(0x0880, &[10]),
        (Kind::Notification, Message::Codec(Codec::Lc3))
    );
    assert_eq!(ok(0x0900, &[255]).1, Message::Codec(Codec::None));
    assert_eq!(ok(0x0900, &[99]).1, Message::Codec(Codec::Unknown(99)));
}

#[test]
fn set_replies_are_acks_whatever_they_carry() {
    // Upstream feeds `1b00` into the six byte mode parser and `1101` into the EQ parser
    // (senhBudsSocket.js:248-251, :292-298). A reply to a SET is an acknowledgement here, never a value.
    assert_eq!(
        ok(0x1b04, &[]),
        (Kind::Reply, Message::SetAck { request: 0x1a04 })
    );
    assert_eq!(
        ok(0x1b04, &[1]),
        (Kind::Reply, Message::SetAck { request: 0x1a04 })
    );
    assert_eq!(
        ok(0x1b00, &[1, 1]),
        (Kind::Reply, Message::SetAck { request: 0x1a00 })
    );
    assert_eq!(
        ok(0x1b02, &[70]),
        (Kind::Reply, Message::SetAck { request: 0x1a02 })
    );
    assert_eq!(
        ok(0x0903, &[0, 2]),
        (Kind::Reply, Message::SetAck { request: 0x0803 })
    );
    assert_eq!(
        ok(0x1101, &[0, 0, 0, 0, 0]),
        (Kind::Reply, Message::SetAck { request: 0x1001 })
    );
    assert_eq!(
        ok(0x0700, &[0, 7, 8]),
        (Kind::Reply, Message::SetAck { request: 0x0600 })
    );
    assert_eq!(
        ok(0x0107, &[]),
        (Kind::Reply, Message::SetAck { request: 0x0007 })
    );
}

#[test]
fn every_set_reply_maps_back_to_its_set() {
    // derived-upstream: senhBudsConfig.js:31-209, the `*_SET` and matching `*_RET`/`*_RET2` pairs, c7d169b.
    // `BASS_BOOST_RET` (0x1108) and `PAUSE_ON_TRANS_RET` (0x1900) answer the SET despite the names.
    let sets = [
        0x0007, 0x1a04, 0x1a00, 0x1a02, 0x0803, 0x1001, 0x1008, 0x2e00, 0x0805, 0x0814, 0x1800,
        0x0400, 0x080c, 0x080a, 0x0600,
    ];
    for set in sets {
        assert_eq!(
            ok(set | 0x0100, &[]).1,
            Message::SetAck { request: set },
            "{set:#06x}"
        );
    }
}

#[test]
fn error_replies_name_the_request() {
    // derived-upstream: senhBudsSocket.js:96-97 (`command | 0x0180`), c7d169b
    assert_eq!(
        ok(0x1b84, &[]),
        (
            Kind::Reply,
            Message::ErrorReply {
                vendor: VENDOR_SENH,
                request: 0x1a04
            }
        )
    );
    assert_eq!(
        ok(0x0783, &[1, 2]).1,
        Message::ErrorReply {
            vendor: VENDOR_SENH,
            request: 0x0603
        }
    );
}

#[test]
fn no_known_request_collides_with_the_error_class() {
    // Review focus: `cmd & 0x0180 == 0x0180` must never shadow a reply (`| 0x100`) or notification
    // (`| 0x80`) of a command in senhBudsConfig.js:31-209.
    let gets = [
        0x1206, 0x1202, 0x0603, 0x0602, 0x0402, 0x1a05, 0x1a01, 0x1a03, 0x0804, 0x1002, 0x1009,
        0x2e01, 0x0806, 0x0815, 0x1801, 0x0401, 0x080d, 0x080b, 0x0601, 0x0800,
    ];
    for get in gets {
        let (reply, noti): (u16, u16) = (get | 0x0100, get | 0x0080);
        assert_ne!(reply & 0x0180, 0x0180, "{get:#06x}");
        assert_ne!(noti & 0x0180, 0x0180, "{get:#06x}");
    }
}

#[test]
fn unknown_commands_keep_no_payload() {
    // derived-upstream: senhBudsSocket.js:196-204 (QCOM serial reply 0x0103) and :483-484 (the rest
    // is "Unhandled"), c7d169b. The serial and the paired-device payloads are personal, so they are
    // dropped.
    assert_eq!(
        decode(&Frame {
            vendor: VENDOR_QCOM,
            command: 0x0103,
            payload: b"SERIAL".to_vec()
        }),
        Ok((
            Kind::Reply,
            Message::Unknown {
                vendor: VENDOR_QCOM,
                command: 0x0103
            }
        ))
    );
    assert_eq!(
        ok(0x1501, b"name"),
        (
            Kind::Reply,
            Message::Unknown {
                vendor: VENDOR_SENH,
                command: 0x1501
            }
        )
    );
    assert_eq!(
        ok(0x1100, &[1, 2, 3, 4, 5]).1,
        Message::Unknown {
            vendor: VENDOR_SENH,
            command: 0x1100
        }
    );
}

#[test]
fn unknown_vendor_is_unknown() {
    // derived-upstream: senhBudsSocket.js:142-143, c7d169b
    assert_eq!(
        decode(&Frame {
            vendor: 0x1234,
            command: 0x0703,
            payload: vec![1]
        }),
        Ok((
            Kind::Reply,
            Message::Unknown {
                vendor: 0x1234,
                command: 0x0703
            }
        ))
    );
}
