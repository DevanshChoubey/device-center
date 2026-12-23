//! Tests against frames of real devices (`captures/*.txt`, which say where they come from, what was
//! masked and what was left out): our encoder must build the requests the buds accepted, and our
//! decoder must read what they sent.

use super::eq::{EqBands, EqPreset};
use super::hdlc::{Channel, Decoder};
use super::messages::*;
use super::rpc::{self, RpcPacket, Status};

const BUDSLINK: &str = include_str!("captures/pro2_budslink.txt");
const ANDROID: &str = include_str!("captures/pro2_android.txt");
const SETTINGS: &str = include_str!("captures/pro2_settings.txt");

/// The frames after the comment that contains `part`, up to the next one, in order.
fn section(capture: &str, part: &str) -> Vec<(char, Vec<u8>)> {
    let mut lines = capture.lines().skip_while(|l| !l.contains(part));
    let _ = lines.next();
    lines
        .skip_while(|l| l.starts_with("# "))
        .take_while(|l| !l.starts_with('#'))
        .map(|l| {
            let (dir, hex) = l.split_at(1);
            let bytes = hex
                .split_whitespace()
                .map(|b| u8::from_str_radix(b, 16).unwrap())
                .collect();
            (dir.chars().next().unwrap(), bytes)
        })
        .collect()
}

fn sent(frames: &[(char, Vec<u8>)]) -> Vec<Vec<u8>> {
    let sent = frames.iter().filter(|(dir, _)| *dir == '>');
    sent.map(|(_, bytes)| bytes.clone()).collect()
}

fn received(frames: &[(char, Vec<u8>)]) -> Vec<RpcPacket> {
    frames
        .iter()
        .filter(|(dir, _)| *dir == '<')
        .map(|(_, bytes)| {
            let frame = Decoder::new().push(bytes).remove(0).unwrap();
            rpc::decode(&frame.data).unwrap()
        })
        .collect()
}

fn read(packet: &RpcPacket, id: SettingId) -> SettingValue {
    assert_eq!(classify(packet), Inbound::ReadReply);
    decode_setting(&packet.payload, id).unwrap().unwrap()
}

const FULL: PartBattery = PartBattery::Level {
    percent: 100,
    state: ChargeState::NotCharging,
};

// observed: Pixel Buds Pro 2, release_4.467 (captures/pro2_budslink.txt)
#[test]
fn our_requests_are_the_ones_the_buds_answered() {
    let channel = Channel::new(19).unwrap();
    let read = Request::Read;
    let connect = [
        (Request::SubscribeRuntimeInfo, 1),
        (Request::SubscribeSettingsChanges, 4),
        (read(SettingId::AncGestureLoop), 3),
        (read(SettingId::CurrentAncState), 2),
        (read(SettingId::VolumeEqEnable), 5),
        (read(SettingId::CurrentUserEq), 6),
        (read(SettingId::LastSavedUserEq), 7),
    ];
    let ours = |requests: &[(Request, u32)]| -> Vec<Vec<u8>> {
        let frames = requests.iter().map(|(r, id)| r.frame(channel, *id));
        frames.collect::<Result<_, _>>().unwrap()
    };
    assert_eq!(ours(&connect), sent(&section(BUDSLINK, "both buds worn")));

    let back = (read(SettingId::CurrentAncState), 2);
    let writes = [
        (Request::WriteAncState(NoiseMode::Off), 101),
        back,
        (Request::WriteAncState(NoiseMode::NoiseCancelling), 102),
        back,
        (Request::WriteAncState(NoiseMode::Transparency), 103),
        back,
    ];
    let mut theirs = sent(&section(BUDSLINK, "three noise control changes"));
    // what we never send: the two CLIENT_ERRORs
    theirs.retain(|frame| !frame.starts_with(&[0x7e, 0x00, 0x3b, 0x03, 0x08, 0x04]));
    assert_eq!(theirs.len(), 6);
    assert_eq!(ours(&writes), theirs);
}

// observed: the same file
#[test]
fn what_the_buds_send_at_connect_is_read() {
    let all = received(&section(BUDSLINK, "both buds worn"));
    let [info, runtime, gesture, anc, volume_eq, eq, last_saved] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!(classify(info), Inbound::SoftwareInfo);
    assert_eq!(info.call_id, 0xffff_ffff);
    let versions = decode_firmware(&info.payload).unwrap();
    assert_eq!(pick_firmware(&versions), Some("4.467"));
    assert_eq!(classify(runtime), Inbound::RuntimeInfo);
    assert_eq!(
        decode_runtime_info(&runtime.payload),
        Ok(Some(RuntimeBattery {
            left: Some(FULL),
            right: Some(FULL),
            case: None,
        }))
    );
    assert_eq!(
        read(gesture, SettingId::AncGestureLoop),
        SettingValue::GestureLoop(GestureLoop {
            active: true,
            off: false,
            aware: true,
            adaptive: false,
        })
    );
    assert_eq!(
        read(anc, SettingId::CurrentAncState),
        SettingValue::AncState(AncState::Known(NoiseMode::Transparency))
    );
    assert_eq!(
        read(volume_eq, SettingId::VolumeEqEnable),
        SettingValue::VolumeEq(true)
    );
    // a flat equalizer is an empty message
    let flat = EqBands::new([0; 5]).unwrap();
    assert_eq!(
        read(eq, SettingId::CurrentUserEq),
        SettingValue::CurrentEq(flat)
    );
    assert_eq!(
        read(last_saved, SettingId::LastSavedUserEq),
        SettingValue::LastSavedEq(flat)
    );
}

// observed: both files. 0 is "no mode right now", in the case and with nobody wearing the buds.
#[test]
fn buds_in_the_case_have_no_noise_mode() {
    for (capture, part, at) in [(BUDSLINK, "an earlier", 3), (ANDROID, "no noise mode", 0)] {
        let all = received(&section(capture, part));
        assert_eq!(
            read(&all[at], SettingId::CurrentAncState),
            SettingValue::AncState(AncState::Unavailable)
        );
    }
    let all = received(&section(BUDSLINK, "an earlier"));
    let charging = |percent, state| Some(PartBattery::Level { percent, state });
    assert_eq!(
        decode_runtime_info(&all[1].payload),
        Ok(Some(RuntimeBattery {
            left: charging(100, ChargeState::Charging),
            right: charging(100, ChargeState::Charging),
            case: charging(55, ChargeState::NotCharging),
        }))
    );
}

// observed: Pixel Buds Pro 2, release_5.203 (captures/pro2_android.txt). Upstream rounds this to a
// flat equalizer.
#[test]
fn equalizer_gains_keep_their_tenths() {
    let all = received(&section(ANDROID, "0.1, 0.0, 0.3, 0.2, 0.2 dB"));
    let SettingValue::CurrentEq(bands) = read(&all[0], SettingId::CurrentUserEq) else {
        panic!("{all:?}");
    };
    assert_eq!(bands.tenths(), [1, 0, 3, 2, 2]);
    assert_eq!(EqPreset::of(bands), None);
    // Written back, they are the bits the buds sent.
    let channel = Channel::new(21).unwrap();
    let frame = Request::WriteEq(bands).frame(channel, 101).unwrap();
    let sent = Decoder::new().push(&frame).remove(0).unwrap();
    assert_eq!(rpc::decode(&sent.data).unwrap().payload, all[0].payload);
}

// observed: the same file. The answer to a write has no payload: its status is all it says.
#[test]
fn accepted_and_refused_writes_are_told_apart() {
    for (part, status) in [
        ("is accepted: the report", Status::Ok),
        ("refused (status 9)", Status::FailedPrecondition),
        ("volume EQ off is accepted", Status::Ok),
    ] {
        let all = received(&section(ANDROID, part));
        let answer = all.last().unwrap();
        let server_error = false;
        assert_eq!(classify(answer), Inbound::WriteReply { server_error });
        assert_eq!(answer.status, status, "{part}");
        assert_eq!(answer.payload, Vec::<u8>::new());
    }
    let change = received(&section(ANDROID, "is accepted: the report")).remove(0);
    assert_eq!(classify(&change), Inbound::SettingsChange);
    assert_eq!(
        decode_settings_change(&change.payload).unwrap().anc,
        Some(AncState::Known(NoiseMode::NoiseCancelling))
    );
    let eq = received(&section(ANDROID, "flat equalizer after")).remove(0);
    assert_eq!(
        decode_settings_change(&eq.payload).unwrap().eq,
        EqBands::new([0; 5])
    );
}

// observed: the same file . The silence probe of dc-api (`session/pixel/probe.rs`) sends it again.
#[test]
fn the_battery_subscription_is_answered() {
    let all = received(&section(ANDROID, "SubscribeRuntimeInfo is answered"));
    assert_eq!(classify(&all[0]), Inbound::RuntimeInfo);
    let battery = decode_runtime_info(&all[0].payload).unwrap().unwrap();
    assert_eq!((battery.left, battery.right), (Some(FULL), Some(FULL)));
}

const HOLD_BOTH_NOISE: HoldActions = HoldActions {
    left: HoldAction::NoiseControl,
    right: HoldAction::NoiseControl,
};

// provenance: observed: Pixel Buds Pro 2, release_5.203 (captures/pro2_settings.txt; the wearer's
// settings are the ones that project's notes give for CAP-036)
#[test]
fn the_settings_beyond_budslink_are_read() {
    let on = |switch| SettingValue::Switch(switch, true);
    let expected = [
        on(PixelSwitch::InEarDetection),
        on(PixelSwitch::TouchControls),
        SettingValue::HoldActions(HOLD_BOTH_NOISE),
        on(PixelSwitch::Multipoint),
        // zigzag 10 is +5 on the wire, where + is left
        SettingValue::Balance(-5),
        SettingValue::Switch(PixelSwitch::Mono, false),
        on(PixelSwitch::ConversationDetection),
        on(PixelSwitch::CaseAlerts),
        on(PixelSwitch::CaseReturnSound),
        on(PixelSwitch::HeadGestures),
    ];
    let all = received(&section(SETTINGS, "the answers to reading"));
    assert_eq!(all.len(), expected.len());
    for (packet, value) in all.iter().zip(expected) {
        let id = match value {
            SettingValue::Switch(switch, _) => SettingId::Switch(switch),
            SettingValue::Balance(_) => SettingId::Balance,
            SettingValue::GestureLoop(_)
            | SettingValue::AncState(_)
            | SettingValue::VolumeEq(_)
            | SettingValue::CurrentEq(_)
            | SettingValue::LastSavedEq(_)
            | SettingValue::HoldActions(_) => SettingId::HoldActions,
        };
        assert_eq!(read(packet, id), value);
        // A report of a change carries the same message.
        let change = decode_settings_change(&packet.payload).unwrap();
        assert_eq!(change.other, Some(value));
    }
}

// provenance: observed: the same file. Our packets have three more fields around the payload (as
// BudsLink's, which the buds accept), so the payloads are compared.
#[test]
fn our_changes_are_the_ones_the_buds_accepted() {
    let hold = |left, right| Request::WriteHold { left, right };
    for (part, request) in [
        (
            "in-ear detection on",
            Request::WriteSwitch(PixelSwitch::InEarDetection, true),
        ),
        (
            "touch controls off",
            Request::WriteSwitch(PixelSwitch::TouchControls, false),
        ),
        (
            "left bud, voice assistant",
            hold(Some(HoldAction::VoiceAssistant), None),
        ),
        (
            "right bud, noise control",
            hold(None, Some(HoldAction::NoiseControl)),
        ),
        (
            "multipoint off",
            Request::WriteSwitch(PixelSwitch::Multipoint, false),
        ),
        (
            "modes without Adaptive",
            Request::WriteGestureLoop(GestureLoop {
                active: true,
                off: true,
                aware: true,
                adaptive: false,
            }),
        ),
        ("balance 4 to the right", Request::WriteBalance(4)),
        ("balance fully left", Request::WriteBalance(-100)),
        ("mono on", Request::WriteSwitch(PixelSwitch::Mono, true)),
        (
            "conversation detection off",
            Request::WriteSwitch(PixelSwitch::ConversationDetection, false),
        ),
        (
            "case alerts on",
            Request::WriteSwitch(PixelSwitch::CaseAlerts, true),
        ),
        (
            "case return sound off",
            Request::WriteSwitch(PixelSwitch::CaseReturnSound, false),
        ),
        (
            "head gestures off",
            Request::WriteSwitch(PixelSwitch::HeadGestures, false),
        ),
        (
            "head gestures on",
            Request::WriteSwitch(PixelSwitch::HeadGestures, true),
        ),
    ] {
        let theirs = sent(&section(SETTINGS, part)).remove(0);
        let ours = request.frame(Channel::new(19).unwrap(), 101).unwrap();
        let [theirs, ours] = [theirs, ours].map(|bytes| {
            let frame = Decoder::new().push(&bytes).remove(0).unwrap();
            rpc::decode(&frame.data).unwrap()
        });
        assert_eq!(ours.method, theirs.method, "{part}");
        assert_eq!(ours.payload, theirs.payload, "{part}");
    }
}

// provenance: derived-doc: write_encodings in crates/kbuds-protocol/src/settings.rs of
// Allobrogis/kbuds at cc4c762 ("byte sequences verified on hardware", a Pixel Buds Pro), read
// 2026-12-21 (facts only)
#[test]
fn a_pixel_buds_pro_takes_these_payloads() {
    let hold = Request::WriteHold {
        left: Some(HoldAction::NoiseControl),
        right: Some(HoldAction::VoiceAssistant),
    };
    let off = |switch| Request::WriteSwitch(switch, false);
    let expected: [(Request, &[u8]); 4] = [
        (off(PixelSwitch::Multipoint), &[0x22, 2, 0x58, 0]),
        (off(PixelSwitch::InEarDetection), &[0x22, 2, 0x10, 0]),
        (
            off(PixelSwitch::ConversationDetection),
            &[0x22, 3, 0xb0, 1, 0],
        ),
        (
            hold,
            &[
                0x22, 0x0e, 0x3a, 0x0c, 0x0a, 4, 0x22, 2, 8, 5, 0x12, 4, 0x22, 2, 8, 6,
            ],
        ),
    ];
    for (request, payload) in expected {
        let frame = request.frame(Channel::new(19).unwrap(), 101).unwrap();
        let frame = Decoder::new().push(&frame).remove(0).unwrap();
        assert_eq!(rpc::decode(&frame.data).unwrap().payload, payload);
    }
}

// provenance: derived-doc: libmaestro/src/service/settings.rs of qzed/pbpctrl at 4a59c34
// (VolumeAsymmetry: 0 to 200, even is left), read 2026-12-21; 200 is also in the captures above
#[test]
fn balance_is_left_when_even_and_right_when_odd() {
    for (raw, balance) in [
        (0_u8, 0_i8),
        (1, 1),
        (2, -1),
        (100, -50),
        (199, 100),
        (200, -100),
    ] {
        let mut value = vec![0x88, 1];
        crate::pixel::proto::write_varint(&mut value, u64::from(raw));
        let mut payload = vec![0x22, u8::try_from(value.len()).unwrap()];
        payload.extend(value);
        assert_eq!(
            decode_setting(&payload, SettingId::Balance),
            Ok(Some(SettingValue::Balance(balance))),
            "{raw}"
        );
    }
    assert_eq!(
        decode_setting(&[0x22, 4, 0x88, 1, 0xc9, 1], SettingId::Balance),
        Err(MessageError::BalanceOutOfRange(201))
    );
}
