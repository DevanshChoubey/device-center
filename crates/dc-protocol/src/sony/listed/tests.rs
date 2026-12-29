use super::*;
use crate::model::SonyCaps;
use crate::sony::v1::Request;
use crate::sony::v2::{self, Context};

const C1: MessageType = MessageType::Command1;

// provenance: observed, the T1 list and the answers of a real WF-1000XM5 (firmware 6.1.0): mos9527/SonyHeadphonesClient
// 04fedecb, tests/WF-1000XM5-6.1.0, packets 22, 31 to 43, 53 and 109, MIT, read 2026-12-28. The ids alone, without the
// priorities between them.
const XM5: [u8; 45] = [
    0x10, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x23, 0x25, 0x27, 0x29, 0x2A, 0x92, 0x50, 0x6B, 0x70,
    0x90, 0xA1, 0xC1, 0xC2, 0xE2, 0xF1, 0xFC, 0x93, 0xF6, 0xF9, 0xD1, 0x94, 0x40, 0x42, 0x44, 0xFF,
    0x2D, 0xF3, 0xE7, 0xD2, 0xFD, 0xB6, 0xB0, 0xB2, 0xB8, 0xB7, 0x34, 0xF4, 0xF5,
];

fn named(slot: u8, kind: u8, name: &str, rest: &[u8]) -> Vec<u8> {
    let mut out = vec![0xD1, slot, kind, 0x01];
    for text in [name.to_owned(), format!("{name}_SUMMARY")] {
        out.push(u8::try_from(text.len()).unwrap());
        out.extend(text.as_bytes());
    }
    out.extend(rest);
    out
}

fn heard(own: &mut ListedSettings, payload: &[u8]) -> Message {
    let message = own.decode(C1, payload).unwrap().unwrap();
    own.note(&message, payload);
    message
}

#[test]
fn a_real_xm5_has_what_it_lists_and_names() {
    let mut own = ListedSettings::from_support(&XM5);
    assert_eq!(own.all(), [Listed::Codec, Listed::HeadGestures]);
    assert_eq!(own.unnamed(), [0xD1, 0xD2]);
    // Its own voice in calls is a switch, and two devices at once is not ours to change.
    heard(&mut own, &named(0xD1, 0, "SIDETONE_SETTING", &[]));
    heard(&mut own, &named(0xD2, 0, "MULTIPOINT_SETTING", &[]));
    assert_eq!(
        own.all(),
        [Listed::Codec, Listed::HeadGestures, Listed::VoiceInCalls]
    );
    assert_eq!(own.unnamed(), [0u8; 0]);
    let value = |own: &ListedSettings, payload: &[u8]| own.decode(C1, payload);
    assert_eq!(
        value(&own, &[0xD7, 0xD1, 0x00, 0x01]),
        Some(Ok(Message::Listed {
            setting: Listed::VoiceInCalls,
            value: 0,
            room: None,
            pushed: false
        }))
    );
    assert_eq!(value(&own, &[0xD7, 0xD2, 0x00, 0x00]), None, "multipoint");
    assert_eq!(
        value(&own, &[0x13, 0x02, 0x02]),
        Some(Ok(Message::Listed {
            setting: Listed::Codec,
            value: 2,
            room: None,
            pushed: false
        }))
    );
    assert_eq!(
        value(&own, &[0xF7, 0x0F, 0x01]),
        Some(Ok(Message::Listed {
            setting: Listed::HeadGestures,
            value: 0,
            room: None,
            pushed: false
        }))
    );
}

// provenance: derived-doc, mos9527 ProtocolV2T1.hpp at 04fedecb: SystemSetParamCommon, GsSetParamBoolean,
// GsSetParamList, PowerSetParamSettingOnOff, AudioSetParam*; `OnOffSettingValue` has ON = 0.
#[test]
fn each_change_is_the_apps_message() {
    let mut own = ListedSettings::from_support(&[
        0x26, 0x2C, 0xD1, 0xD2, 0xD3, 0xE5, 0xE6, 0xE8, 0xE9, 0xEB, 0xF0, 0xFA, 0xFF,
    ]);
    heard(&mut own, &named(0xD1, 0, "TOUCH_PANEL_SETTING", &[]));
    heard(
        &mut own,
        &named(0xD3, 1, "TAP_SENSITIVITY_SETTING", &taps()),
    );
    let set = |own: &ListedSettings, setting, value| own.set(setting, value);
    for (setting, value, bytes) in [
        (Listed::HeadGestures, 1, vec![0xF8, 0x0F, 0x00]),
        (Listed::HeadGestures, 0, vec![0xF8, 0x0F, 0x01]),
        (Listed::AdaptiveVolume, 1, vec![0xF8, 0x0A, 0x00]),
        (Listed::Vibration, 0, vec![0xF8, 0x00, 0x01]),
        (Listed::BatteryCare, 1, vec![0x28, 0x0C, 0x00]),
        (Listed::PowerSaving, 1, vec![0x28, 0x06, 0x00]),
        (Listed::TouchPanel, 0, vec![0xD8, 0xD1, 0x00, 0x01]),
        (Listed::TapSensitivity, 1, vec![0xD8, 0xD3, 0x01, 0x01]),
        (Listed::Cinema, 1, vec![0xE8, 0x04, 0x00]),
        (Listed::VoiceBoost, 1, vec![0xE8, 0x06, 0x00]),
        (Listed::LessLeakage, 0, vec![0xE8, 0x07, 0x01]),
    ] {
        assert_eq!(set(&own, setting, value), Ok(bytes), "{setting:?}");
    }
    assert!(matches!(
        set(&own, Listed::VoiceInCalls, 1),
        Err(MessageError::NotListed { .. })
    ));
    assert!(matches!(
        set(&own, Listed::HeadGestures, 2),
        Err(MessageError::OutOfRange { raw: 2, .. })
    ));
}

fn taps() -> Vec<u8> {
    let mut out = vec![0x02];
    for name in ["LOW", "HIGH"] {
        out.push(0x01);
        for text in [
            format!("TAP_SENSITIVITY_SETTING_ELEM_{name}"),
            format!("TAP_SENSITIVITY_SETTING_ELEM_{name}_SUMMARY"),
        ] {
            out.push(u8::try_from(text.len()).unwrap());
            out.extend(text.as_bytes());
        }
    }
    out
}

// provenance: observed, a real LinkBuds Clip (firmware 2.0.3): mos9527 04fedecb, tests/WF-LC900-2.0.3-listening, packets
// 24, 41, 45, 83 to 91, 141 and 154, MIT, read 2026-12-28.
#[test]
fn a_real_clip_reports_its_ways_of_listening() {
    let mut own = ListedSettings::from_support(&[
        0x12, 0xD2, 0xD3, 0xE1, 0xE2, 0xEB, 0xE6, 0xE8, 0xE9, 0xF3, 0xFA, 0xFD,
    ]);
    assert_eq!(
        own.all(),
        [
            Listed::Codec,
            Listed::BackgroundMusic,
            Listed::RoomSize,
            Listed::VoiceBoost,
            Listed::LessLeakage,
            Listed::AdaptiveVolume,
        ]
    );
    // Unknown until reported: one message sets both halves.
    assert!(matches!(
        own.set(Listed::BackgroundMusic, 0),
        Err(MessageError::CurrentUnknown { .. })
    ));
    heard(
        &mut own,
        &named(0xD3, 1, "TAP_SENSITIVITY_SETTING", &taps()),
    );
    assert!(own.has(Listed::TapSensitivity));
    assert_eq!(
        heard(&mut own, &[0xE7, 0x09, 0x00, 0x02]),
        Message::Listed {
            setting: Listed::BackgroundMusic,
            value: 1,
            room: Some(2),
            pushed: false
        }
    );
    assert_eq!(
        own.set(Listed::BackgroundMusic, 0),
        Ok(vec![0xE8, 0x09, 0x01, 0x02])
    );
    assert_eq!(
        own.set(Listed::RoomSize, 0),
        Ok(vec![0xE8, 0x09, 0x00, 0x00])
    );
    assert_eq!(own.get(Listed::RoomSize), Ok(vec![0xE6, 0x09]));
    assert_eq!(own.ask_available(Listed::VoiceBoost), Ok(vec![0xE2, 0x06]));
    assert_eq!(
        heard(&mut own, &[0xE9, 0x06, 0x00]),
        Message::Listed {
            setting: Listed::VoiceBoost,
            value: 1,
            room: None,
            pushed: true
        }
    );
    assert_eq!(
        heard(&mut own, &[0xE3, 0x09, 0x01, 0x00]),
        Message::ListedAvailable {
            setting: Listed::BackgroundMusic,
            available: false,
            pushed: false
        }
    );
}

#[test]
fn a_name_of_another_kind_or_other_steps_is_not_used() {
    let list = |payload: &[u8]| super::named(payload);
    assert_eq!(
        list(&named(0xD1, 0, "TOUCH_PANEL_SETTING", &[])),
        Some(Listed::TouchPanel)
    );
    assert_eq!(list(&named(0xD1, 1, "TOUCH_PANEL_SETTING", &[])), None);
    assert_eq!(
        list(&named(0xD1, 1, "TAP_SENSITIVITY_SETTING", &taps())),
        Some(Listed::TapSensitivity)
    );
    assert_eq!(
        list(&named(0xD1, 1, "TAP_SENSITIVITY_SETTING", &[0x03])),
        None
    );
    assert_eq!(list(&named(0xD1, 0, "SOMETHING_ELSE", &[])), None);
    let mut raw = named(0xD1, 0, "TOUCH_PANEL_SETTING", &[]);
    raw[3] = 0x00;
    assert_eq!(list(&raw), None, "a text for people, not a name");
    for len in 0..raw.len() {
        assert_eq!(list(&raw[..len]), None);
    }
}

#[test]
fn without_the_list_nothing_is_asked_or_read() {
    let context = Context::default();
    for setting in Listed::ALL {
        let request = Request::Listed(setting);
        assert!(matches!(
            v2::payload(&request, &SonyCaps::NONE, &context),
            Err(MessageError::NotListed { .. })
        ));
    }
    for payload in [
        &[0xF7, 0x0F, 0x01][..],
        &[0x13, 0x02, 0x02],
        &[0xE7, 0x04, 0x00],
    ] {
        assert!(matches!(
            v2::decode(C1, payload, &context),
            Ok(Message::Unknown { .. })
        ));
    }
    // The ways of listening need the function that groups them, as in the app.
    assert_eq!(ListedSettings::from_support(&[0xE4, 0xE5, 0xE8]).all(), []);
}

#[test]
fn a_value_no_source_names_is_an_error() {
    let own = ListedSettings::from_support(&[0xFF, 0xE4, 0xE6]);
    for payload in [&[0xF7, 0x0F, 0x02][..], &[0xE7, 0x03, 0x00, 0x03]] {
        assert!(matches!(
            own.decode(C1, payload),
            Some(Err(MessageError::OutOfRange { .. }))
        ));
    }
    assert!(matches!(
        own.decode(C1, &[0xF7, 0x0F]),
        Some(Err(MessageError::TooShort { .. }))
    ));
}

// The owner's rule of 2026-12-25 (H2): each setting names the app and the place in it.
#[test]
fn every_setting_has_an_official_source() {
    for setting in Listed::ALL {
        let (id, basis) = setting.rests_on();
        assert!(matches!(basis, Basis::Official { .. }), "{setting:?}");
        assert_eq!(basis.lacks(id), None, "{setting:?}");
    }
}

// The names are the device's own; `MULTIPOINT_SETTING` is what a real WF-1000XM5 names its second slot (see above).
// Which devices are connected is never ours to change, and a name we do not know could mean anything.
#[test]
fn a_general_setting_that_is_not_ours_is_neither_asked_nor_changed() {
    let mut own = ListedSettings::from_support(&[
        0x10, 0x12, 0x26, 0x2C, 0xD1, 0xD2, 0xD3, 0xD4, 0xE4, 0xE5, 0xE6, 0xE8, 0xE9, 0xEB, 0xF0,
        0xFA, 0xFF,
    ]);
    heard(&mut own, &named(0xD1, 0, "SIDETONE_SETTING", &[]));
    heard(&mut own, &named(0xD2, 0, "MULTIPOINT_SETTING", &[]));
    heard(&mut own, &named(0xD3, 0, "A_NEW_SETTING", &[]));
    // D4 has not been named
    let context = Context {
        own,
        ..Context::default()
    };
    let mut ours = 0;
    for setting in Listed::ALL {
        let mut requests = vec![Request::Listed(setting), Request::ListedAvailable(setting)];
        requests.extend((0..=u8::MAX).map(|value| Request::SetListed(setting, value)));
        for request in requests {
            let Ok(sent) = v2::payload(&request, &SonyCaps::NONE, &context) else {
                continue;
            };
            match sent.as_slice() {
                [0xD6 | 0xD8, slot, ..] => {
                    assert_eq!(
                        (*slot, setting),
                        (0xD1, Listed::VoiceInCalls),
                        "{request:?}"
                    );
                    ours += 1;
                }
                other => assert!(!matches!(other, [0xD0..=0xDF, ..]), "{request:?}"),
            }
        }
    }
    // the question, off and on
    assert_eq!(ours, 3);
}
