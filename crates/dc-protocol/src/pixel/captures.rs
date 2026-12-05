//! Tests against frames of real devices (`captures/*.txt`, which say where they come from, what was
//! masked and what was left out): our encoder must build the requests the buds accepted, and our
//! decoder must read what they sent.

use super::eq::{EqBands, EqPreset};
use super::hdlc::{Channel, Decoder};
use super::messages::*;
use super::rpc::{self, RpcPacket, Status};

const BUDSLINK: &str = include_str!("captures/pro2_budslink.txt");
const ANDROID: &str = include_str!("captures/pro2_android.txt");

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
        assert_eq!(answer.payload, []);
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
