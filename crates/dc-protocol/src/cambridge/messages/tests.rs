//! Tests of the Cambridge request and reply codecs.

use super::*;

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn frame_of(text: &str) -> Frame {
    let mut d = super::super::frame::Decoder::new();
    let mut frames = d.push(&hex(text));
    assert_eq!(frames.len(), 1, "{text}");
    frames.remove(0).unwrap()
}

fn decoded(text: &str) -> Result<Message, MessageError> {
    decode(&frame_of(text))
}

fn bytes(r: &Request) -> Vec<u8> {
    super::super::frame::encode(&r.frame()).unwrap()
}

const ROCK_REPLY: &str = "ff 04 00 33 00 1d 0b 05 00 06 00 00 00 00 00 00 54 01 00 00 00 00 01 20 02 00 00 00 \
     00 00 42 03 00 00 00 00 00 18 04 00 00 00 00 00 54 05 00 00 00 00 00 30 06 00 00 00 \
     00 ff 9a";

// derived-upstream: cambridgeBudsSocket.js postConnectInitialization (:37-63) and _buildFrame
// (:65-72), c7d169b, computed by hand from the algorithm (independent script).
#[test]
fn encodes_every_init_request() {
    let mut init = vec![Request::CsrHello, Request::SetTransportInfo];
    init.extend(NOTIFICATION_FEATURES.map(Request::RegisterNotification));
    init.extend([
        Request::GetAppVersion,
        Request::GetBattery,
        Request::GetEqSlot,
        Request::GetEqBands,
    ]);
    init.extend(
        [
            Gesture::Single,
            Gesture::Triple,
            Gesture::Double,
            Gesture::Long,
        ]
        .map(Request::GetGesture),
    );
    init.extend([
        Request::GetNoiseControl,
        Request::GetVoicePrompt,
        Request::GetAutoPowerOff,
        Request::GetDynamicEq,
        Request::GetGamingMode,
        Request::GetWearDetection,
        Request::GetMono,
        Request::GetSleep,
        Request::GetCodecs,
    ]);
    let expected = [
        "ff 01 00 00 00 0a 03 00",
        "ff 03 00 05 00 1d 00 0d 07 00 00 00 04",
        "ff 03 00 01 00 1d 00 07 00",
        "ff 03 00 01 00 1d 00 07 0d",
        "ff 03 00 01 00 1d 00 07 0c",
        "ff 03 00 01 00 1d 00 07 0b",
        "ff 03 00 01 00 1d 00 07 05",
        "ff 03 00 01 00 1d 00 07 08",
        "ff 03 00 01 00 1d 00 07 01",
        "ff 03 00 01 00 1d 00 07 06",
        "ff 03 00 01 00 1d 00 07 07",
        "ff 04 00 00 00 1d 00 05",
        "ff 04 00 04 00 1d 1a 01 03 01 02 00",
        "ff 04 00 00 00 1d 0a 02",
        "ff 04 00 02 00 1d 0a 05 00 06",
        "ff 04 00 02 00 1d 16 04 00 00",
        "ff 04 00 02 00 1d 16 04 01 00",
        "ff 04 00 02 00 1d 16 04 05 00",
        "ff 04 00 02 00 1d 16 04 06 00",
        "ff 04 00 00 0b 9e 00 0d",
        "ff 04 00 00 0b 9e 00 06",
        "ff 04 00 00 0b 9e 00 09",
        "ff 04 00 00 0b 9e 00 15",
        "ff 04 00 00 0b 9e 02 01",
        "ff 04 00 00 0b 9e 02 07",
        "ff 04 00 00 0b 9e 02 09",
        "ff 04 00 00 0b 9e 02 0b",
        "ff 04 00 00 0b 9e 04 01",
    ];
    assert_eq!(init.len(), 28);
    for (request, text) in init.iter().zip(expected) {
        assert_eq!(bytes(request), hex(text), "{text}");
    }
}

// derived-upstream: cambridgeBudsSocket.js setters (:272-322), c7d169b, computed by hand.
#[test]
fn encodes_writes() {
    let rock = EqGains([84, 288, 66, 24, 84, 48, -102]);
    let cases: Vec<(Request, &str)> = vec![
        (
            Request::SetEqBands(rock),
            "ff 04 00 10 00 1d 0a 06 00 06 00 54 01 20 00 42 00 18 00 54 00 30 ff 9a",
        ),
        (
            Request::SetEqSlot(EqSlot::User),
            "ff 04 00 01 00 1d 0a 03 3f",
        ),
        (
            Request::SetNoiseControl(NoiseControl::Anc),
            "ff 04 00 01 0b 9e 00 0e 01",
        ),
        (
            Request::SetAutoPowerOff(PowerOffMinutes(30)),
            "ff 04 00 03 0b 9e 00 08 00 1e 00",
        ),
        (
            Request::SetToggle(Toggle::Mono, true),
            "ff 04 00 01 0b 9e 02 08 01",
        ),
        (Request::SetLdac(false), "ff 04 00 02 0b 9e 04 00 00 01"),
        (
            Request::SetGesture(Gesture::Double, vec![0x4083, 0x8010]),
            "ff 04 00 06 00 1d 16 05 05 00 40 83 80 10",
        ),
    ];
    for (request, text) in cases {
        assert_eq!(bytes(&request), hex(text), "{text}");
    }
}

// The same frames the task text lists for the other writes: voice prompt, the remaining
// toggles and LDAC on, from the setters (socket :288-298) and `CaCmd` (config :60-81).
#[test]
fn encodes_the_remaining_writes() {
    assert_eq!(
        bytes(&Request::SetVoicePrompt(VoicePrompt::Off)),
        hex("ff 04 00 01 0b 9e 00 07 ff")
    );
    assert_eq!(
        bytes(&Request::SetToggle(Toggle::DynamicEq, false)),
        hex("ff 04 00 01 0b 9e 00 14 00")
    );
    assert_eq!(
        bytes(&Request::SetToggle(Toggle::Sleep, true)),
        hex("ff 04 00 01 0b 9e 02 0a 01")
    );
    assert_eq!(
        bytes(&Request::SetLdac(true)),
        hex("ff 04 00 06 0b 9e 04 00 00 01 02 03 04 09")
    );
}

// derived-upstream: cambridgeBudsSocket.js:194-205 (gain = bytes 5-6 of each 7-byte record,
// two's complement). The header and record bytes 0-4 are synthetic (Global Constraints).
#[test]
fn decodes_eq_bands_reply() {
    assert_eq!(
        decoded(ROCK_REPLY),
        Ok(Message::EqBands(EqGains([84, 288, 66, 24, 84, 48, -102])))
    );
}

// derived-upstream: cambridgeBudsSocket.js:196-203 accepts only 7 records; plan call 9 makes
// the length exact.
#[test]
fn eq_bands_reply_of_other_length_is_bad_length() {
    let mut f = frame_of(ROCK_REPLY);
    f.payload.pop();
    assert_eq!(
        decode(&f),
        Err(MessageError::BadLength {
            command: 0x0B05,
            len: 50
        })
    );
    f.payload.extend([0, 0]);
    assert_eq!(
        decode(&f),
        Err(MessageError::BadLength {
            command: 0x0B05,
            len: 52
        })
    );
}

// derived-upstream: cambridgeBudsSocket.js:156-164, c7d169b; synthetic levels.
#[test]
fn decodes_battery_reply() {
    assert_eq!(
        decoded("ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff"),
        Ok(Message::Battery(vec![
            (BatteryId::Case, 40),
            (BatteryId::Left, 72),
            (BatteryId::Right, 65),
            (BatteryId::Single, 255),
        ]))
    );
}

// synthetic, from plan call 4 and fix round 1 (coordinator ruling: an empty or odd payload is
// `BadLength`): upstream reads pairs of (id, level) at :156-160, so 3 bytes end in half a pair, and
// an empty payload names no part at all. c7d169b.
#[test]
fn odd_battery_reply_is_bad_length() {
    assert_eq!(
        decoded("ff 04 00 03 00 1d 1b 01 03 28 01"),
        Err(MessageError::BadLength {
            command: 0x1B01,
            len: 3
        })
    );
}

// derived-upstream: cambridgeBudsSocket.js:212-216 (levels at payload 4, 5, 6); bytes 0-3
// synthetic.
#[test]
fn decodes_status_push() {
    assert_eq!(
        decoded("ff 04 00 07 0b 9e 01 03 00 00 00 00 47 41 28"),
        Ok(Message::StatusBattery {
            left: 71,
            right: 65,
            case: 40
        })
    );
}

// synthetic, from plan call 9: upstream reads levels at payload 4, 5 and 6 (:212-216), so 6 bytes
// are one short. c7d169b.
#[test]
fn short_status_push_is_bad_length() {
    assert_eq!(
        decoded("ff 04 00 06 0b 9e 01 03 00 00 00 00 47 41"),
        Err(MessageError::BadLength {
            command: 0x0103,
            len: 6
        })
    );
}

// derived-upstream: cambridgeBudsConfig.js:83-96 (`CaRsp`) with `CaCmd` (:60-81): a reply id
// is its request id + 0x0100. Not the array order, which is numeric.
#[test]
fn get_and_set_replies_are_told_apart() {
    let cases: [(u16, u16, &str); 8] = [
        (0x0106, 0x0107, "voice"),
        (0x0109, 0x0108, "power"),
        (0x010D, 0x010E, "noise"),
        (0x0115, 0x0114, "dyn"),
        (0x0301, 0x0300, "gaming"),
        (0x0307, 0x0306, "wear"),
        (0x0309, 0x0308, "mono"),
        (0x030B, 0x030A, "sleep"),
    ];
    let ops = |command: u16| {
        let payload = if command == 0x0108 || command == 0x0109 {
            vec![0, 30, 0]
        } else {
            vec![1]
        };
        let f = Frame {
            version: Version::V4,
            vendor: Vendor::CAMBRIDGE,
            command,
            payload,
        };
        match decode(&f) {
            Ok(
                Message::NoiseControl { reply_to, .. }
                | Message::VoicePrompt { reply_to, .. }
                | Message::AutoPowerOff { reply_to, .. }
                | Message::Toggle { reply_to, .. },
            ) => Some(reply_to),
            Ok(_) | Err(_) => None,
        }
    };
    for (get, set, what) in cases {
        assert_eq!(ops(get), Some(Op::Get), "{what}");
        assert_eq!(ops(set), Some(Op::Set), "{what}");
    }
}

// derived-upstream: cambridgeBudsSocket.js:240 (a toggle is 0 or 1; anything else dropped).
#[test]
fn toggle_byte_02_is_not_a_toggle() {
    assert_eq!(
        decoded("ff 04 00 01 0b 9e 03 09 02"),
        Ok(Message::Toggle {
            toggle: Toggle::Mono,
            value: Err(ValueError::NotAToggle(2)),
            reply_to: Op::Get
        })
    );
}

// derived-upstream: cambridgeBudsConfig.js:132-137 (bytesToAutoPowerOff), c7d169b; worked by hand.
#[test]
fn auto_power_off_rounds_seconds() {
    let minutes = |text: &str| match decoded(text) {
        Ok(Message::AutoPowerOff { minutes, .. }) => Some(minutes.0),
        Ok(_) | Err(_) => None,
    };
    assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 01 00 00"), Some(60));
    assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 00 1e 1d"), Some(30));
    assert_eq!(minutes("ff 04 00 03 0b 9e 01 09 00 1e 1e"), Some(31));
    assert_eq!(
        decoded("ff 04 00 02 0b 9e 01 09 00 1e"),
        Err(MessageError::BadLength {
            command: 0x0109,
            len: 2
        })
    );
}

// derived-upstream: cambridgeBudsSocket.js:218-221 and CodecListLdacOn/Off (config :104-106).
#[test]
fn codecs_with_09_is_ldac_on() {
    assert_eq!(
        decoded("ff 04 00 06 0b 9e 05 01 00 01 02 03 04 09"),
        Ok(Message::Ldac(true))
    );
    assert_eq!(
        decoded("ff 04 00 02 0b 9e 05 01 00 01"),
        Ok(Message::Ldac(false))
    );
}

// derived-upstream: cambridgeBudsSocket.js:152-154 (String.fromCharCode); plan call 9.
#[test]
fn firmware_text() {
    assert_eq!(
        decoded("ff 04 00 05 00 1d 01 05 31 2e 32 2e 30"),
        Ok(Message::AppVersion(Ok("1.2.0".to_owned())))
    );
    assert_eq!(
        decoded("ff 04 00 02 00 1d 01 05 31 07"),
        Ok(Message::AppVersion(Err(ValueError::NotAscii)))
    );
}

// derived-upstream: cambridgeBudsSocket.js:178-187 (odd length, entries big-endian pairs).
#[test]
fn gesture_reply() {
    assert_eq!(
        decoded("ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80"),
        Ok(Message::Gesture {
            gesture: Gesture::Single,
            entries: vec![0x8100, 0x8080, 0x4100, 0x4080]
        })
    );
    assert_eq!(
        decoded("ff 04 00 01 00 1d 17 04 01"),
        Ok(Message::Gesture {
            gesture: Gesture::Triple,
            entries: vec![]
        })
    );
    assert_eq!(
        decoded("ff 04 00 02 00 1d 17 04 00 81"),
        Err(MessageError::BadLength {
            command: 0x1704,
            len: 2
        })
    );
}

// derived-upstream: cambridgeBudsSocket.js:173-176 and :189-192 (notifications re-read).
#[test]
fn notifications() {
    assert_eq!(
        decoded("ff 04 00 00 00 1d 0a 82"),
        Ok(Message::EqBandsChanged)
    );
    assert_eq!(
        decoded("ff 04 00 01 00 1d 16 80 05"),
        Ok(Message::GestureChanged(Gesture::Double))
    );
}

// derived-upstream: cambridgeBudsSocket.js:143-148 (only Qualcomm and Cambridge handled).
#[test]
fn csr_and_unknown_frames_are_unknown() {
    assert_eq!(
        decoded("ff 01 00 01 00 0a 03 00 99"),
        Ok(Message::Unknown {
            vendor: 0x000A,
            command: 0x0300,
            len: 1
        })
    );
    assert_eq!(
        decoded("ff 04 00 02 0b 9e 09 99 01 02"),
        Ok(Message::Unknown {
            vendor: 0x0B9E,
            command: 0x0999,
            len: 2
        })
    );
}

// synthetic, from the fix-round-1 ruling (an empty payload is `BadLength`): upstream reads pairs
// of (id, level) at :156-160; a reply with no pair names no part, so it answers nothing.
#[test]
fn empty_battery_reply_is_bad_length() {
    assert_eq!(
        decoded("ff 04 00 00 00 1d 1b 01"),
        Err(MessageError::BadLength {
            command: 0x1B01,
            len: 0
        })
    );
}

// synthetic, same ruling: upstream's version handler (:152-154) reads the payload as text; an empty
// text is no version.
#[test]
fn empty_firmware_reply_is_bad_length() {
    assert_eq!(
        decoded("ff 04 00 00 00 1d 01 05"),
        Err(MessageError::BadLength {
            command: 0x0105,
            len: 0
        })
    );
}

// synthetic, same ruling: upstream looks for the LDAC codec id in the list (:218-221); an empty
// list is a reply with no list, not "LDAC off".
#[test]
fn empty_codec_reply_is_bad_length() {
    assert_eq!(
        decoded("ff 04 00 00 0b 9e 05 01"),
        Err(MessageError::BadLength {
            command: 0x0501,
            len: 0
        })
    );
}
