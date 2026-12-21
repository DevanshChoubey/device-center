//! Tests of the Pixel Buds wire guard: the lists, and that the encoder obeys them.

use super::*;
use crate::pixel::messages::{
    EqPreset, GestureLoop, HoldAction, NoiseMode, PixelSwitch, Request, SettingId,
};
use crate::pixel::proto::{put_bytes, put_fixed32, put_varint};

fn channel() -> Channel {
    Channel::new(19).unwrap()
}

fn request(method: Method, payload: Vec<u8>) -> RpcPacket {
    RpcPacket {
        kind: PacketType::Request,
        channel: 19,
        service: MAESTRO_SERVICE,
        method,
        payload,
        status: Status::Ok,
        call_id: 101,
    }
}

fn refusal(packet: &RpcPacket) -> Option<Refusal> {
    encode(channel(), packet).err()
}

fn number(id: u32) -> Vec<u8> {
    let mut payload = Vec::new();
    put_varint(&mut payload, 4, id);
    payload
}

fn setting(build: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let (mut inner, mut payload) = (Vec::new(), Vec::new());
    build(&mut inner);
    put_bytes(&mut payload, 4, &inner);
    payload
}

/// derived-doc: <https://pigweed.dev/pw_rpc/> (a method is addressed by the 65599 hash of its name), read
/// 2026-12-05.
fn name_hash(name: &str) -> u32 {
    let mut hash = u32::try_from(name.len()).unwrap();
    let mut factor = 65_599_u32;
    for byte in name.bytes() {
        hash = hash.wrapping_add(factor.wrapping_mul(u32::from(byte)));
        factor = factor.wrapping_mul(65_599);
    }
    hash
}

// Rule H2: everything we send has a second source besides BudsLink that gives the same id.
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    let pinned = |s: &Second| {
        assert!(s.url.starts_with("https://") && s.url.contains("/blob/") && s.url.contains("#L"));
        assert!(!s.url.contains("BudsLink") && !s.url.contains("pbpctrl"));
        assert!(["2026-12-05", "2026-12-21"].contains(&s.date));
    };
    assert_eq!(name_hash("maestro_pw.Maestro"), MAESTRO_SERVICE);
    for m in METHODS {
        pinned(&m.second);
        assert_eq!(name_hash(m.second.name), m.method.id(), "{}", m.budslink);
    }
    for s in SETTINGS {
        pinned(&s.second);
        assert_ne!(s.budslink.is_some(), s.pbpctrl.is_some(), "{}", s.id);
        // As written there: "4:{13:n}" is setting 13 in payload field 4.
        let name = s.second.name;
        let written = name.contains(&format!("4:{{{}:", s.id));
        let named = name.starts_with(&format!("{} ", s.id));
        assert!(written || named && !s.written, "{name}");
    }
}

// Typed out, so a change to the lists cannot move with the test.
// provenance: derived-doc: PROTOCOL.md of tedsluis/opencontrolpixelbudspro2 at 29ca74d, §4.5, and
// maestro_pw.proto of qzed/pbpctrl at 4a59c34 for the settings BudsLink does not have. 21, the
// volume notices, is read and never written.
#[test]
fn encode_reads_and_writes_only_the_listed_settings() {
    let reads = [2, 4, 7, 11, 12, 13, 15, 16, 17, 18, 19, 21, 22, 27, 28, 29];
    let writes = [2, 4, 11, 13, 15, 17, 19, 22, 27, 28, 29];
    for id in 0..=64 {
        let read = refusal(&request(Method::ReadSetting, number(id)));
        assert_eq!(read.is_none(), reads.contains(&id), "{id}");
        let one = setting(|inner| put_varint(inner, id.max(1), 1));
        let write = refusal(&request(Method::WriteSetting, one));
        assert_eq!(write.is_none(), writes.contains(&id), "{id}");
    }
    assert_eq!(METHODS.len(), 4);
}

#[test]
fn every_request_of_the_session_passes() {
    let mut requests = vec![
        Request::SubscribeRuntimeInfo,
        Request::SubscribeSettingsChanges,
        Request::WriteVolumeEq(false),
        Request::WriteVolumeEq(true),
    ];
    requests.extend(
        [
            SettingId::AncGestureLoop,
            SettingId::CurrentAncState,
            SettingId::VolumeEqEnable,
            SettingId::CurrentUserEq,
            SettingId::LastSavedUserEq,
            SettingId::HoldActions,
            SettingId::Balance,
        ]
        .map(Request::Read),
    );
    for switch in PixelSwitch::ALL {
        requests.push(Request::Read(SettingId::Switch(switch)));
        if switch != PixelSwitch::VolumeNotifications {
            requests.push(Request::WriteSwitch(switch, false));
            requests.push(Request::WriteSwitch(switch, true));
        }
    }
    requests.extend([-100, -1, 0, 1, 100].map(Request::WriteBalance));
    let (left, right) = (HoldAction::NoiseControl, HoldAction::VoiceAssistant);
    requests.extend(
        [
            (Some(left), None),
            (None, Some(right)),
            (Some(left), Some(right)),
        ]
        .map(|(left, right)| Request::WriteHold { left, right }),
    );
    requests.push(Request::WriteGestureLoop(GestureLoop {
        active: true,
        off: false,
        aware: true,
        adaptive: false,
    }));
    requests.extend(
        [
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Transparency,
            NoiseMode::Adaptive,
        ]
        .map(Request::WriteAncState),
    );
    requests.extend(EqPreset::ALL.map(|p| Request::WriteEq(p.bands())));
    for r in requests {
        assert!(r.frame(channel(), 101).is_ok(), "{r:?}");
    }
}

#[test]
fn values_the_buds_do_not_have_are_refused() {
    let write = |payload| refusal(&request(Method::WriteSetting, payload));
    for payload in [
        setting(|s| put_varint(s, 13, 0)),
        setting(|s| put_varint(s, 13, 5)),
        setting(|s| put_varint(s, 15, 2)),
        setting(|s| put_varint(s, 16, 1)),
        setting(|s| put_bytes(s, 16, &[])),
        setting(|_| {}),
        Vec::new(),
        // two settings in one write
        setting(|s| {
            put_varint(s, 13, 1);
            put_varint(s, 15, 1);
        }),
        // 7 dB, and NaN
        setting(|s| put_bytes(s, 16, &gains(0x40e0_0000))),
        setting(|s| put_bytes(s, 16, &gains(0x7fc0_0000))),
    ] {
        assert_eq!(
            write(payload.clone()),
            Some(Refusal::Payload),
            "{payload:x?}"
        );
    }
    assert_eq!(
        write(setting(|s| put_bytes(s, 16, &gains(0x40c0_0000)))),
        None
    );
}

#[test]
fn changes_this_app_never_makes_are_refused() {
    let one_mode = GestureLoop {
        active: true,
        off: false,
        aware: false,
        adaptive: false,
    };
    let unknown = Some(HoldAction::Unknown(2));
    for (request, why) in [
        (
            Request::WriteSwitch(PixelSwitch::VolumeNotifications, false),
            Refusal::Setting(21),
        ),
        (Request::WriteGestureLoop(one_mode), Refusal::Payload),
        (Request::WriteBalance(101), Refusal::Payload),
        (Request::WriteBalance(i8::MIN), Refusal::Payload),
        (
            Request::WriteHold {
                left: None,
                right: None,
            },
            Refusal::Payload,
        ),
        (
            Request::WriteHold {
                left: unknown,
                right: Some(HoldAction::NoiseControl),
            },
            Refusal::Payload,
        ),
    ] {
        assert_eq!(request.frame(channel(), 101), Err(why), "{request:?}");
    }
    let write = |payload| refusal(&request(Method::WriteSetting, payload));
    for payload in [
        setting(|s| put_varint(s, 29, 0)),
        setting(|s| put_varint(s, 29, 3)),
        setting(|s| put_varint(s, 2, 2)),
        setting(|s| put_varint(s, 17, 201)),
        // three flags of the four
        setting(|s| put_bytes(s, 12, &[0x08, 1, 0x10, 1, 0x18, 1])),
        // a custom action (field 2) instead of a known one
        setting(|s| put_bytes(s, 7, &[0x0a, 4, 0x22, 2, 0x12, 0])),
    ] {
        assert_eq!(
            write(payload.clone()),
            Some(Refusal::Payload),
            "{payload:x?}"
        );
    }
}

fn gains(bits: u32) -> Vec<u8> {
    let mut eq = Vec::new();
    for band in 1..=5 {
        put_fixed32(&mut eq, band, bits.to_le_bytes());
    }
    eq
}

// What BudsLink sends and we do not: a CLIENT_ERROR ends another client's subscription
// (captures/pro2_budslink.txt).
#[test]
fn only_plain_requests_on_the_frame_s_channel_are_sent() {
    let ok = request(Method::SubscribeRuntimeInfo, Vec::new());
    assert_eq!(refusal(&ok), None);
    for packet in [
        RpcPacket {
            kind: PacketType::ClientError,
            ..ok.clone()
        },
        RpcPacket {
            status: Status::FailedPrecondition,
            ..ok.clone()
        },
        RpcPacket {
            channel: 21,
            ..ok.clone()
        },
        RpcPacket {
            service: 1,
            ..ok.clone()
        },
        request(Method::GetSoftwareInfo, Vec::new()),
        request(Method::Unknown(1), Vec::new()),
    ] {
        assert_eq!(refusal(&packet), Some(Refusal::NotListed), "{packet:?}");
    }
    let payload = request(Method::SubscribeRuntimeInfo, vec![0x08, 0x01]);
    assert_eq!(refusal(&payload), Some(Refusal::Payload));
}

#[test]
fn dangerous_methods_are_refused_by_name() {
    for n in NEVER_SENT {
        let packet = RpcPacket {
            service: n.service,
            ..request(Method::from_id(n.method), Vec::new())
        };
        assert_eq!(refusal(&packet), Some(Refusal::NeverSent(n.name)));
        // The ids are the hashes of the names, so a typo in one cannot hide.
        let method = n.name.rsplit('.').next().unwrap();
        assert_eq!(name_hash(method), n.method, "{}", n.name);
        let service = n
            .name
            .split_once('.')
            .map_or("Maestro", |(service, _)| service);
        assert_eq!(name_hash(&format!("maestro_pw.{service}")), n.service);
        assert_ne!(n.what, "");
    }
}
