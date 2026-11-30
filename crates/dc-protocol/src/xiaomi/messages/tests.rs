use super::*;
use crate::xiaomi::frame::{Decoder, encode as encode_frame};

const SRC: &str = "redmiBudsSocket.js";

fn bytes(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn frame_bytes(r: &Request, seq: u8) -> Vec<u8> {
    r.encode(seq).unwrap()
}

fn rx(kind: u8, opcode: u8, seq: u8, payload: &str) -> Frame {
    Frame {
        kind,
        opcode,
        status: (!is_request(kind)).then_some(0),
        seq,
        payload: bytes(payload),
    }
}

fn config(payload: &str) -> Result<Message, MessageError> {
    decode(&rx(0x04, 0xF3, 8, payload))
}

// derived-upstream: redmiBudsSocket.js _encode (:134-147) with the payloads of _handleAuthentication (:236-282), c7d169b, computed by hand from the algorithm
#[test]
fn auth_frames() {
    let mut c = [0u8; 16];
    for (i, b) in c.iter_mut().enumerate() {
        *b = u8::try_from(i).unwrap();
    }
    assert_eq!(
        frame_bytes(&Request::AuthChallenge(c), 0),
        bytes("fe dc ba c4 50 00 12 00 01 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f ef")
    );
    assert_eq!(
        frame_bytes(&Request::AuthConfirm, 1),
        bytes("fe dc ba c4 51 00 03 01 01 00 ef")
    );
    // derived-upstream: the response is Task 2's `0f 1f … ff` vector (computeChallengeResponse), c7d169b
    let response: [u8; 16] = bytes("54 ef b0 ee 9f 54 13 ba c3 65 a8 de ff 39 4e f1")
        .try_into()
        .unwrap();
    assert_eq!(
        frame_bytes(
            &Request::AuthAnswer {
                seq: 0x20,
                response
            },
            0
        ),
        bytes("fe dc ba 04 50 00 13 00 20 01 54 ef b0 ee 9f 54 13 ba c3 65 a8 de ff 39 4e f1 ef")
    );
    assert_eq!(
        frame_bytes(&Request::AuthConfirmAck { seq: 0x21 }, 0),
        bytes("fe dc ba 04 51 00 03 00 21 01 ef")
    );
}

// derived-upstream: redmiBudsSocket.js _handleAuthentication (:236-282), c7d169b, computed by hand from the algorithm
#[test]
fn auth_messages_by_type() {
    let p17 = "01 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f";
    let want: [u8; 16] = (0..16u8).collect::<Vec<_>>().try_into().unwrap();
    for kind in [0x04, 0x07] {
        assert_eq!(
            decode(&rx(kind, 0x50, 1, p17)),
            Ok(Message::AuthResponse(want))
        );
    }
    assert_eq!(
        decode(&rx(0xC0, 0x50, 0x20, p17)),
        Ok(Message::AuthChallenge {
            seq: 0x20,
            challenge: want
        })
    );
    assert_eq!(decode(&rx(0x04, 0x51, 1, "01")), Ok(Message::AuthConfirmed));
    assert_eq!(
        decode(&rx(0xC0, 0x51, 0x21, "01 00")),
        Ok(Message::AuthConfirmRequest { seq: 0x21 })
    );
    let p16 = "01 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e";
    assert!(matches!(
        decode(&rx(0x04, 0x50, 1, p16)),
        Err(MessageError::TooShort { .. })
    ));
}

// derived-upstream: redmiBudsSocket.js _decodeDeviceInfo (:431-462), _parseFirmware (:398), DeviceInfoRetType (redmiBudsConfig.js:114-118), c7d169b, computed by hand from the algorithm
#[test]
fn device_info_tlv() {
    let m = decode(&rx(
        0x07,
        0x02,
        2,
        "05 01 12 34 56 78 05 03 27 17 50 9d 04 07 50 c6 64",
    ))
    .unwrap();
    let Message::DeviceInfo(info) = m else {
        panic!("device info");
    };
    assert_eq!(info.firmware, Some([0x12, 0x34, 0x56, 0x78]));
    assert_eq!(info.vid_pid, Some((0x2717, 0x509D)));
    assert_eq!(info.battery, Some([0x50, 0xC6, 0x64]));
    assert_eq!(firmware_text([0x12, 0x34, 0x56, 0x78]), "1.2.3.4");
}

// derived-upstream: redmiBudsSocket.js _decodeDeviceInfo (:431-462: an entry needs its bytes), c7d169b, computed by hand from the algorithm
#[test]
fn device_info_partial_entry_is_too_short() {
    assert!(matches!(
        decode(&rx(0x07, 0x02, 2, "05 03 27 17")),
        Err(MessageError::TooShort { .. })
    ));
}

// derived-upstream: redmiBudsSocket.js _parseBatteryInfo (:366-392), c7d169b, computed by hand from the algorithm; the level cap is plan call 7
#[test]
fn battery_bytes() {
    assert_eq!(battery_byte(0x50), Ok(Some((80, false))));
    assert_eq!(battery_byte(0xC6), Ok(Some((70, true))));
    assert_eq!(battery_byte(0xFF), Ok(None));
    assert_eq!(battery_byte(0x00), Ok(Some((0, false))));
    assert!(matches!(
        battery_byte(0xE5),
        Err(MessageError::OutOfRange { raw: 0xE5, .. })
    ));
}

// derived-upstream: redmiBudsSocket.js _decodeDeviceRunInfo (:464-495), c7d169b, computed by hand from the algorithm
#[test]
fn run_info_noise() {
    assert_eq!(
        decode(&rx(0x04, 0x09, 3, "03 09 01 0a")),
        Ok(Message::RunInfo {
            noise: Some((0x01, 0x0A))
        })
    );
    assert_eq!(
        decode(&rx(0x04, 0x09, 3, "03 0a 00 00")),
        Ok(Message::RunInfo { noise: None })
    );
}

// derived-upstream: redmiBudsSocket.js _decodeDeviceUpdate (:497-526), c7d169b, computed by hand from the algorithm
#[test]
fn report_tlv() {
    assert_eq!(
        decode(&rx(0xC7, 0x0E, 0x30, "04 00 4b 4b e4 03 04 02 01")),
        Ok(Message::Report {
            seq: 0x30,
            battery: Some([0x4B, 0x4B, 0xE4]),
            noise: Some((0x02, 0x01)),
        })
    );
}

// derived-upstream: redmiBudsSocket.js _decodeNotifyConfig (:528-560), c7d169b, computed by hand from the algorithm
#[test]
fn notify_entries() {
    assert_eq!(
        decode(&rx(0xC7, 0xF4, 0x31, "03 00 0c 0c")),
        Ok(Message::Notify {
            seq: 0x31,
            in_ear: Some(0x0C),
            noise: None
        })
    );
    assert_eq!(
        decode(&rx(0xC7, 0xF4, 0x32, "04 00 0b 02 01")),
        Ok(Message::Notify {
            seq: 0x32,
            in_ear: None,
            noise: Some((0x02, 0x01))
        })
    );
}

// derived-upstream: redmiBudsSocket.js _getConfig/_setConfig (:642-652), setNoiseControl (:684-687), setSpatialAudioScene (:921-924), setGesture (:992-1009), setLongPressMode (:1025-1034), setAdaptiveNC (:702-705), c7d169b, computed by hand from the algorithm
#[test]
fn get_and_set_frames() {
    assert_eq!(
        frame_bytes(&Request::Get(ConfigType::Anc), 8),
        bytes("fe dc ba c4 f3 00 03 08 00 0b ef")
    );
    let set = |s| frame_bytes(&Request::Set(s), 0x14);
    assert_eq!(
        set(ConfigSet::NoiseControl {
            mode: 1,
            strength: 5
        }),
        bytes("fe dc ba c4 f2 00 06 14 04 00 0b 01 05 ef")
    );
    assert_eq!(
        set(ConfigSet::SpatialScene(3)),
        bytes("fe dc ba c4 f2 00 06 14 04 00 36 01 03 ef")
    );
    assert_eq!(
        set(ConfigSet::Gesture {
            kind: GestureKind::Hold,
            left: Some(6),
            right: None
        }),
        bytes("fe dc ba c4 f2 00 07 14 05 00 02 03 06 ff ef")
    );
    assert_eq!(
        set(ConfigSet::NoiseCycle {
            left: None,
            right: Some(6)
        }),
        bytes("fe dc ba c4 f2 00 06 14 04 00 0a ff 06 ef")
    );
    assert_eq!(
        set(ConfigSet::Bool(BoolConfig::AdaptiveNc, true)),
        bytes("fe dc ba c4 f2 00 05 14 03 00 25 01 ef")
    );
    assert_eq!(
        frame_bytes(&Request::DeviceInfo, 2),
        bytes("fe dc ba c4 02 00 05 02 ff ff ff ff ef")
    );
    assert_eq!(
        frame_bytes(&Request::RunInfo, 3),
        bytes("fe dc ba c4 09 00 05 03 ff ff ff ff ef")
    );
    assert_eq!(
        frame_bytes(
            &Request::StatusAck {
                opcode: 0x0E,
                seq: 0x30
            },
            0
        ),
        bytes("fe dc ba 04 0e 00 02 00 30 ef")
    );
}

// derived-upstream: redmiBudsSocket.js setCustomEq (:763-782), c7d169b, computed by hand from the algorithm (negative gain g is 128 - g)
#[test]
fn custom_eq_set_payload() {
    let gains = [0, 1, 2, 3, -1, -2, -3, 6, -6, 0];
    assert_eq!(
        frame_bytes(&Request::Set(ConfigSet::CustomEq(gains)), 0x15),
        bytes(
            "fe dc ba c4 f2 00 26 15 24 00 37 05 01 01 0a 00 3e 00 00 7d 01 00 fa 02 01 f4 03 \
             03 e8 81 07 d0 82 0f a0 83 1f 40 06 2e e0 86 3e 80 00 ef"
        )
    );
    let bad = [0, 0, 0, 0, 0, 0, 0, 7, 0, 0];
    assert!(matches!(
        Request::Set(ConfigSet::CustomEq(bad)).frame(1),
        Err(MessageError::OutOfRange { .. })
    ));
}

// derived-upstream: redmiBudsSocket.js _parseCustomEq (:741-757: gains at data offsets 9, 12 … 36), setCustomEq (:770-782), c7d169b, computed by hand from the algorithm.
// The reply carries three bytes before the SET layout (SET gains sit at 6, 9 … 33), so the test prepends three 00; plan Task 4 said "padded", recorded as a ruling.
#[test]
fn custom_eq_reply() {
    let gains = [0, 1, 2, 3, -1, -2, -3, 6, -6, 0];
    let frame = Request::Set(ConfigSet::CustomEq(gains)).frame(1).unwrap();
    let curve = frame.payload.get(3..).unwrap().to_vec();
    assert_eq!(curve.len(), 34);
    let mut data = vec![0x00, 0x00, 0x00];
    data.extend_from_slice(&curve);
    assert_eq!(data.len(), 37);
    let mut payload = vec![0x28, 0x00, 0x37];
    payload.extend_from_slice(&data);
    let got = decode(&Frame {
        kind: 0x04,
        opcode: 0xF3,
        status: Some(0),
        seq: 1,
        payload: payload.clone(),
    })
    .unwrap();
    let Message::Config(ConfigReply::CustomEq(raw)) = got else {
        panic!("custom eq");
    };
    let back: Vec<i8> = raw.iter().map(|v| eq_gain_from_wire(*v).unwrap()).collect();
    assert_eq!(back, gains);
    payload.pop();
    let short = Frame {
        kind: 0x04,
        opcode: 0xF3,
        status: Some(0),
        seq: 1,
        payload,
    };
    assert!(matches!(decode(&short), Err(MessageError::TooShort { .. })));
}

// derived-upstream: redmiBudsSocket.js _decodeGetConfig (:562-640) and the parse functions (:654-990), c7d169b, computed by hand from the algorithm
#[test]
fn config_reply_types() {
    assert_eq!(
        config("04 00 0b 01 0a"),
        Ok(Message::Config(ConfigReply::NoiseControl {
            mode: 1,
            strength: 0x0A
        }))
    );
    assert_eq!(
        config("03 00 2f 01"),
        Ok(Message::Config(ConfigReply::Bool(
            BoolConfig::LowLatency,
            1
        )))
    );
    assert_eq!(
        config("0b 00 02 04 08 01 01 01 01 03 06 08"),
        Ok(Message::Config(ConfigReply::Gestures(vec![
            (0x04, 0x08, 0x01),
            (0x01, 0x01, 0x01),
            (0x03, 0x06, 0x08)
        ])))
    );
    assert_eq!(
        config("04 00 0a 07 05"),
        Ok(Message::Config(ConfigReply::NoiseCycle {
            left: 7,
            right: 5
        }))
    );
    assert_eq!(
        config("04 00 36 01 02"),
        Ok(Message::Config(ConfigReply::SpatialScene(2)))
    );
    assert_eq!(
        config("03 00 1d 0b"),
        Ok(Message::Config(ConfigReply::SpatialState(0x0B)))
    );
    assert_eq!(
        config("03 00 07 05"),
        Ok(Message::Config(ConfigReply::EqPreset(5)))
    );
    assert_eq!(
        config("03 00 4f 01"),
        Ok(Message::Config(ConfigReply::PlainImmersive(1)))
    );
    assert_eq!(
        config("03 00 55 01"),
        Ok(Message::Config(ConfigReply::Unknown {
            config: 0x55,
            len: 1
        }))
    );
}

// derived-upstream: redmiBudsSocket.js _parseSerial (:787-797) reads the bytes; we keep none (plan Task 4), c7d169b
#[test]
fn serial_reply_keeps_no_bytes() {
    assert_eq!(
        config("04 00 27 41 42 43"),
        Ok(Message::Config(ConfigReply::Serial { len: 3 }))
    );
}

// derived-upstream: redmiBudsSocket.js _decodeGetConfig (:562-567: `payload.length < 4` returns), c7d169b, computed by hand from the algorithm
#[test]
fn short_config_reply() {
    assert!(matches!(
        config("01 00 0b"),
        Err(MessageError::TooShort { .. })
    ));
}

// derived-upstream: redmiBudsSocket.js _handleMessage default branch (:230-231), c7d169b
#[test]
fn unknown_opcode_is_unknown() {
    assert_eq!(
        decode(&rx(0x04, 0x08, 1, "aa bb")),
        Ok(Message::Unknown { opcode: 8, len: 2 })
    );
}

// derived-upstream: redmiBudsSocket.js has no SET reply handling; the F2 response is decoded and ignored (plan call 1), c7d169b
#[test]
fn set_ack_is_decoded_not_trusted() {
    assert_eq!(
        decode(&rx(0x04, 0xF2, 0x14, "")),
        Ok(Message::SetAck {
            seq: 0x14,
            status: Some(0)
        })
    );
}

// derived-upstream: checkBoxesRowWidget.js:103-117 and configureWindow.js:514 (`minRequired: 2`), c7d169b, computed by hand from the algorithm
#[test]
fn noise_cycle_bits_rule() {
    for ok in [0x03, 0x05, 0x06, 0x07] {
        assert_eq!(noise_cycle_bits(ok), Ok(ok));
    }
    for bad in [0x01, 0x08, 0x00, 0x0B] {
        assert!(noise_cycle_bits(bad).is_err(), "{bad:#x}");
    }
}

// derived-upstream: redmiBudsSocket.js _parseCustomEq (:752-757), setCustomEq (:763-768), configureWindow.js:317-320 (range ±6), c7d169b, computed by hand from the algorithm
#[test]
fn eq_gain_wire_mapping() {
    assert_eq!(eq_gain_to_wire(0), Ok(0));
    assert_eq!(eq_gain_to_wire(6), Ok(6));
    assert_eq!(eq_gain_to_wire(-1), Ok(129));
    assert_eq!(eq_gain_to_wire(-6), Ok(134));
    assert!(eq_gain_to_wire(7).is_err());
    assert_eq!(eq_gain_from_wire(129), Ok(-1));
    assert_eq!(eq_gain_from_wire(134), Ok(-6));
    assert!(eq_gain_from_wire(135).is_err());
    assert!(eq_gain_from_wire(7).is_err());
    assert!(eq_gain_from_wire(128).is_err());
}

#[test]
fn encoded_requests_decode_as_frames() {
    // The encoder's output is a frame the frame decoder accepts.
    let raw = Request::Get(ConfigType::EqPreset).encode(9).unwrap();
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.len(), 1);
    let _ = (SRC, encode_frame);
}

// derived-upstream: the setters of redmiBudsSocket.js each write the config their getter reads
// (`setNoiseControl` :684-687 and `_getNoiseControl` :654-656, `setAdaptiveNC` :702-705 and
// `_getAdaptiveNC` :689-691, `setGesture` :992-1009 and `_getGestures` :927-929, `setLongPressMode`
// :1025-1034 and `_getLongPressMode` :1011-1013), c7d169b: the type to GET to read a SET back.
#[test]
fn config_set_names_the_config_it_writes() {
    assert_eq!(
        ConfigSet::NoiseControl {
            mode: 1,
            strength: 5
        }
        .config(),
        ConfigType::Anc
    );
    assert_eq!(
        ConfigSet::Bool(BoolConfig::AdaptiveNc, true).config(),
        ConfigType::AdaptiveAnc
    );
    assert_eq!(
        ConfigSet::Gesture {
            kind: GestureKind::Hold,
            left: Some(8),
            right: None
        }
        .config(),
        ConfigType::Gestures
    );
    assert_eq!(
        ConfigSet::NoiseCycle {
            left: None,
            right: Some(5)
        }
        .config(),
        ConfigType::LongGestures
    );
    assert_eq!(
        ConfigSet::SpatialScene(4).config(),
        ConfigType::SpatialScene
    );
}
