//! Message tests. Expected values: derived-upstream, `soundcoreSocket.js` `_handleState`
//! :133-171, `deviceConfigs/Liberty-4-NC.js`, c7d169b. The state is a fictional body checked with
//! upstream's own decoders; frames come from upstream's `buildPacket` under node.

use super::*;
use crate::soundcore::eq::EqPreset;
use crate::soundcore::frame::{Direction, decode_frame, encode};
use crate::soundcore::models::{
    Body, Press, SOUNDCORE_MODELS, Side, SoundcoreModelId, StateLayout,
};

const STATE: &str = "09 ff 00 00 01 01 01 a9 00 00 01 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d5";

fn model() -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.first().expect("model")
}

fn bytes(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex"))
        .collect()
}

fn hex(raw: &[u8]) -> String {
    raw.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn message(hex_frame: &str) -> Message {
    let frame = decode_frame(Direction::DeviceToHost, &bytes(hex_frame)).expect("frame");
    decode(&frame, model()).expect("message")
}

fn state() -> State {
    match message(STATE) {
        Message::State(s) => *s,
        Message::StateLayoutNotPorted { .. }
        | Message::StateOfAnotherModel
        | Message::Ldac(_)
        | Message::SoundModes(_)
        | Message::HostsPage { .. }
        | Message::Unknown { .. } => panic!("not a state"),
    }
}

fn sent(request: &Request) -> String {
    let frame = request.frame(model()).expect("frame");
    hex(&encode(Direction::HostToDevice, &frame).expect("encode"))
}

/// The hearing test bytes of a Space A40 without one (observed, second hand:
/// `captures/a3936_06.43.txt`, from byte 32 of the state).
fn untested() -> HearingBytes {
    let capture = include_str!("../captures/a3936_06.43.txt");
    let line = capture.lines().find_map(|l| l.strip_prefix("< 0101 "));
    HearingBytes::decode(
        &crate::soundcore::eq::HearingWrite::SPACE_A40,
        &bytes(line.unwrap())[32..],
    )
    .unwrap()
}

fn button(press: Press, side: Side) -> Button {
    Button { press, side }
}

#[test]
fn liberty_state_decodes() {
    let s = state();
    assert_eq!((s.left, s.right, s.case), (4, Some(3), Some(5)));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(1)));
    assert_eq!(s.firmware_left.as_deref(), Ok("08.61"));
    assert_eq!(s.firmware_right.as_deref(), Ok("08.60"));
    assert_eq!(s.dual_enabled, Some(1));
    let on: Vec<Flag> = s
        .flags
        .iter()
        .filter(|(_, v)| *v == 1)
        .map(|(f, _)| *f)
        .collect();
    assert_eq!(
        on,
        [
            Flag::SoundLeakCompensation,
            Flag::TouchTone,
            Flag::AutoPlayPause,
            Flag::LowBatteryPrompt
        ]
    );
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!(s.volume_limit, Some((0, 90, 0)));
    let g: Vec<(GestureAction, u8)> = s.gestures.iter().map(|(_, g)| (g.action, g.raw)).collect();
    assert_eq!(
        g,
        [
            (GestureAction::PlayPause, 0x06),
            (GestureAction::PlayPause, 0x06),
            (GestureAction::Next, 0x03),
            (GestureAction::Previous, 0x02),
            (GestureAction::NoiseControl, 0x04),
            (GestureAction::NoiseControl, 0x04),
            (GestureAction::NoAction, 0x0f),
            (GestureAction::VoiceAssistant, 0xf5),
        ]
    );
    assert_eq!(s.cycle, Some(0x33));
    let cycle = CycleSet::from_byte(s.cycle.unwrap());
    assert!(cycle.noise_cancelling && cycle.transparency && !cycle.normal);
    let m = s.sound_modes.unwrap();
    assert_eq!(m.ambient, AmbientMode::NoiseCancelling);
    assert_eq!((m.manual_level, m.adaptive_level), (Some(3), Some(2)));
    assert_eq!(m.transparency, Some(TransparencyMode::Fully));
    assert_eq!(m.nc_mode, Some(NcMode::Adaptive));
    assert_eq!(
        (m.wind_noise, m.environment_detection),
        (Some(false), Some(true))
    );
    assert_eq!(m.transport, Some(TransportMode::Plane));
    assert_eq!(
        s.equalizer.as_ref().unwrap().state(),
        Ok(crate::soundcore::eq::EqState::Preset(EqPreset::BassBooster))
    );
}

#[test]
fn state_of_other_length_is_layout_not_ported() {
    let frame = Frame {
        command: 0x0101,
        body: vec![0; 158],
    };
    assert_eq!(
        decode(&frame, model()),
        Ok(Message::StateLayoutNotPorted { len: 158 })
    );
}

#[test]
fn sound_modes_push_decodes() {
    let m = match message("09 ff 00 00 01 06 01 11 00 01 32 01 01 00 01 00 57") {
        Message::SoundModes(m) => m,
        Message::State(_)
        | Message::StateLayoutNotPorted { .. }
        | Message::StateOfAnotherModel
        | Message::Ldac(_)
        | Message::HostsPage { .. }
        | Message::Unknown { .. } => panic!("not sound modes"),
    };
    assert_eq!(m.ambient, AmbientMode::Transparency);
    assert_eq!(m.transparency, Some(TransparencyMode::Vocal));
    assert_eq!(m.nc_mode, Some(NcMode::Adaptive));
}

#[test]
fn ldac_reply_decodes() {
    assert_eq!(
        message("09 ff 00 00 01 01 7f 0b 00 00 94"),
        Message::Ldac(0)
    );
    let empty = Frame {
        command: 0x017f,
        body: vec![],
    };
    assert!(matches!(
        decode(&empty, model()),
        Err(MessageError::TooShort { .. })
    ));
}

#[test]
fn hosts_page_decodes() {
    let Message::HostsPage {
        total,
        index,
        hosts,
    } = message(
        "09 ff 00 00 01 0b 01 35 00 01 01 13 01 02 00 00 00 00 0a 44 65 73 6b 20 4c 61 70 74 6f 70 16 00 02 00 00 00 00 0b 50 6f 63 6b 65 74 20 50 68 6f 6e 65 00 00 26",
    )
    else {
        panic!("not a hosts page");
    };
    assert_eq!((total, index), (1, 1));
    let names: Vec<(&str, bool)> = hosts
        .iter()
        .map(|h| (h.name.as_str(), h.connected))
        .collect();
    assert_eq!(names, [("Desk Laptop", true), ("Pocket Phone", false)]);
    assert!(!format!("{hosts:?}").contains("Desk"));
}

#[test]
fn host_entry_shorter_than_8_ends_the_page() {
    let frame = Frame {
        command: 0x0b01,
        body: vec![1, 1, 7, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0, 0, 0, 0x41],
    };
    assert_eq!(
        decode(&frame, model()),
        Ok(Message::HostsPage {
            total: 1,
            index: 1,
            hosts: vec![]
        })
    );
}

#[test]
fn out_of_set_values_are_unknown() {
    let m =
        SoundModes::decode(&[3, 0x32, 5, 7, 0, 1, 9], &ModesFormat::LIBERTY_4_NC).expect("modes");
    assert_eq!(m.ambient, AmbientMode::Unknown(3));
    assert_eq!(m.nc_mode, Some(NcMode::Unknown(7)));
    assert_eq!(m.transparency, Some(TransparencyMode::Unknown(5)));
    assert_eq!(m.transport, Some(TransportMode::Unknown(9)));
    assert_eq!(GestureAction::from_byte(0x09), GestureAction::Unknown(9));
    assert_eq!(
        auto_power_off(model(), 1, 4),
        SoundcoreAutoPowerOff::Unknown {
            enabled: 1,
            index: 4
        }
    );
    assert_eq!(
        m.encode(),
        Err(MessageError::Unknown {
            what: "ambient mode",
            raw: 3
        })
    );
}

fn check(cases: Vec<(Request, &str)>) {
    for (request, expected) in cases {
        assert_eq!(sent(&request), expected, "{request:?}");
    }
}

fn modes(edit: impl FnOnce(&mut SoundModes)) -> Request {
    let mut m = state().sound_modes.unwrap();
    edit(&mut m);
    Request::SetSoundModes(m)
}

#[test]
fn encodes_sound_modes() {
    // derived-upstream: soundcoreSocket.js / soundcoreConfig.js buildPacket, encodeSoundModes,
    // c7d169b, produced by upstream's functions under node.
    check(vec![
        (
            modes(|m| m.ambient = AmbientMode::Transparency),
            "08 ee 00 00 00 06 81 11 00 01 32 00 01 00 01 00 c3",
        ),
        (
            modes(|m| m.ambient = AmbientMode::Normal),
            "08 ee 00 00 00 06 81 11 00 02 32 00 01 00 01 00 c4",
        ),
        (
            modes(|m| {
                m.nc_mode = Some(NcMode::Manual);
                m.manual_level = Some(5);
            }),
            "08 ee 00 00 00 06 81 11 00 00 52 00 00 00 01 00 e1",
        ),
        (
            modes(|m| m.wind_noise = Some(true)),
            "08 ee 00 00 00 06 81 11 00 00 32 00 01 01 01 00 c3",
        ),
        (
            modes(|m| {
                m.nc_mode = Some(NcMode::Transportation);
                m.transport = Some(TransportMode::Car);
            }),
            "08 ee 00 00 00 06 81 11 00 00 32 00 02 00 01 03 c6",
        ),
    ]);
}

#[test]
fn encodes_flags_and_power_off() {
    // derived-upstream: soundcoreSocket.js setFlag/setAutoPowerOff :255-266, c7d169b, produced by
    // upstream's buildPacket under node.
    check(vec![
        (
            Request::SetFlag(Flag::SoundLeakCompensation, true),
            "08 ee 00 00 00 10 86 0b 00 01 98",
        ),
        (
            Request::SetFlag(Flag::GamingMode, false),
            "08 ee 00 00 00 10 85 0b 00 00 96",
        ),
        (
            Request::SetFlag(Flag::TouchTone, true),
            "08 ee 00 00 00 01 83 0b 00 01 86",
        ),
        (
            Request::SetFlag(Flag::SurroundSound, false),
            "08 ee 00 00 00 02 86 0b 00 00 89",
        ),
        (
            Request::SetFlag(Flag::AutoPlayPause, false),
            "08 ee 00 00 00 01 81 0b 00 00 83",
        ),
        (
            Request::SetFlag(Flag::WearingTone, true),
            "08 ee 00 00 00 01 8c 0b 00 01 8f",
        ),
        (
            Request::SetFlag(Flag::LowBatteryPrompt, false),
            "08 ee 00 00 00 10 82 0b 00 00 93",
        ),
        (
            Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Minutes(10)),
            "08 ee 00 00 00 01 86 0c 00 01 00 8a",
        ),
        (
            Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Off),
            "08 ee 00 00 00 01 86 0c 00 00 00 89",
        ),
    ]);
}

#[test]
fn encodes_gestures_cycle_and_gets() {
    // derived-upstream: soundcoreSocket.js setGesture/setAmbientCycle :291-310, c7d169b, produced
    // by upstream's buildPacket under node.
    check(vec![
        (
            Request::SetGesture {
                button: button(Press::Single, Side::Left),
                action: GestureAction::Next,
                current_raw: 0x06,
            },
            "08 ee 00 00 00 04 81 0d 00 00 02 03 8d",
        ),
        (
            Request::SetGesture {
                button: button(Press::Triple, Side::Right),
                action: GestureAction::PlayPause,
                current_raw: 0xf5,
            },
            "08 ee 00 00 00 04 81 0d 00 01 05 f6 84",
        ),
        (
            Request::SetGesture {
                button: button(Press::Double, Side::Right),
                action: GestureAction::NoAction,
                current_raw: 0x02,
            },
            "08 ee 00 00 00 04 81 0d 00 01 00 0f 98",
        ),
        (
            Request::SetGesture {
                button: button(Press::Long, Side::Left),
                action: GestureAction::VoiceAssistant,
                current_raw: 0x04,
            },
            "08 ee 00 00 00 04 81 0d 00 00 01 05 8e",
        ),
        (
            Request::SetCycle {
                set: CycleSet {
                    noise_cancelling: true,
                    transparency: false,
                    normal: true,
                },
                current_raw: 0x50,
            },
            "08 ee 00 00 00 06 82 0b 00 55 de",
        ),
        (
            Request::SetCycle {
                set: CycleSet {
                    noise_cancelling: true,
                    transparency: true,
                    normal: true,
                },
                current_raw: 0x70,
            },
            "08 ee 00 00 00 06 82 0b 00 77 00",
        ),
        (Request::GetState, "08 ee 00 00 00 01 01 0a 00 02"),
        (Request::GetLdac, "08 ee 00 00 00 01 7f 0a 00 80"),
        (Request::GetHosts, "08 ee 00 00 00 0b 01 0a 00 0c"),
    ]);
}

#[test]
fn ranges_are_checked() {
    let refused = |request: Request| request.frame(model()).is_err();
    assert!(refused(modes(|m| m.manual_level = Some(0))));
    assert!(refused(modes(|m| m.manual_level = Some(6))));
    assert!(refused(Request::SetCycle {
        set: CycleSet {
            noise_cancelling: true,
            transparency: false,
            normal: false
        },
        current_raw: 0x00,
    }));
    assert_eq!(
        Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Minutes(45)).frame(model()),
        Err(MessageError::NotOnModel {
            what: "this auto power off time"
        })
    );
    assert_eq!(
        Request::SetGesture {
            button: button(Press::Single, Side::Left),
            action: GestureAction::Unknown(9),
            current_raw: 0
        }
        .frame(model()),
        Err(MessageError::Unknown {
            what: "gesture action",
            raw: 9
        })
    );
}

#[test]
fn no_sensitive_request_exists() {
    let forbidden: [u16; 7] = [0x0b81, 0x0b82, 0x0b83, 0x0b84, 0x01ff, 0x2081, 0x2082];
    let every = [
        Request::GetState,
        Request::GetLdac,
        Request::GetHosts,
        Request::SetSoundModes(state().sound_modes.unwrap()),
        Request::SetFlag(Flag::TouchTone, true),
        Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Off),
        Request::SetImmersive(Immersive::Game),
        Request::SetGesture {
            button: button(Press::Single, Side::Left),
            action: GestureAction::Next,
            current_raw: 0,
        },
        Request::SetCycle {
            set: CycleSet {
                noise_cancelling: true,
                transparency: true,
                normal: false,
            },
            current_raw: 0x00,
        },
        Request::SetEqualizer(Box::new(state().equalizer.unwrap().into_block().unwrap())),
        Request::SetEqualizerDrc(EqChange::Custom([0; 8])),
        Request::SetEqualizerWithHearing {
            change: EqChange::Custom([0; 8]),
            hearing: untested(),
        },
    ];
    let p30i = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::P30i)
        .unwrap();
    let a40 = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::SpaceA40)
        .unwrap();
    // An exhaustive match: a new variant must be added here to compile.
    for request in &every {
        match request {
            Request::GetState
            | Request::GetLdac
            | Request::GetHosts
            | Request::SetSoundModes(_)
            | Request::SetFlag(..)
            | Request::SetAutoPowerOff(_)
            | Request::SetImmersive(_)
            | Request::SetGesture { .. }
            | Request::SetCycle { .. }
            | Request::SetEqualizer(_)
            | Request::SetEqualizerDrc(_)
            | Request::SetEqualizerWithHearing { .. } => {}
        }
        // the Liberty 4 NC has another equalizer command, and only the P40i has the immersive experience
        let p40i = SOUNDCORE_MODELS
            .iter()
            .find(|m| m.id == SoundcoreModelId::P40i)
            .unwrap();
        let frame = if matches!(request, Request::SetImmersive(_)) {
            request.frame(p40i)
        } else if matches!(request, Request::SetEqualizerDrc(_)) {
            request.build(p30i)
        } else if matches!(request, Request::SetEqualizerWithHearing { .. }) {
            request.frame(a40)
        } else {
            request.frame(model())
        }
        .expect("frame");
        assert!(!forbidden.contains(&frame.command), "{request:?}");
    }
}

// derived-upstream: `_toggle1ButtonClicked` (`soundcoreDevice.js:325-334`) sends the stored
// modes back with one field changed, so a level or a byte the device reported goes back as
// reported; the 1 to 5 range is the configure window's (`configureWindow.js:171`), c7d169b. The
// expected bytes are the reported bytes with the one edit, worked by hand.
#[test]
fn reported_bytes_are_carried_back_and_only_new_values_are_checked() {
    // manual level 0 (high nibble), adaptive 2, wind noise byte 2, environment byte 0
    let reported = [0u8, 0x02, 0, 0, 2, 0, 0];
    let modes = SoundModes::decode(&reported, &ModesFormat::LIBERTY_4_NC).expect("modes");
    assert_eq!(modes.encode(), Ok(reported.to_vec()));
    let mut changed = modes;
    changed.ambient = AmbientMode::Transparency;
    assert_eq!(changed.encode(), Ok(vec![1, 0x02, 0, 0, 2, 0, 0]));
    // a new manual level is checked
    let mut level = modes;
    level.manual_level = Some(6);
    assert!(level.encode().is_err());
    level.manual_level = Some(0x20 >> 4);
    assert_eq!(level.encode(), Ok(vec![0, 0x22, 0, 0, 2, 0, 0]));
    // wind noise turned off by the user: the reported byte is replaced
    let mut off = modes;
    off.raw[4] = 0;
    assert_eq!(off.encode(), Ok(vec![0, 0x02, 0, 0, 0, 0, 0]));
    // turned on: 1
    let mut on = modes;
    on.wind_noise = Some(true);
    assert_eq!(on.encode(), Ok(vec![0, 0x02, 0, 0, 1, 0, 0]));
}

// derived-doc: the high nibble is the cycle for one earbud alone (`OpenSCQ30`
// `ambient_sound_mode_cycle.rs`, c395747), and a Liberty 4 NC reported different halves (`PairFree`
// `A3947_04.88.txt`, 46e760b: 37). A change to the one must not change the other.
#[test]
fn the_cycle_for_one_earbud_is_kept() {
    let request = Request::SetCycle {
        set: CycleSet::from_byte(5),
        current_raw: 0x37,
    };
    assert_eq!(request.frame(model()).unwrap().body, [0x35]);
}

// derived-doc: docs/soundcore-id-audit.md: only BudsLink's line has `04 86`.
#[test]
fn touch_lock_is_not_written() {
    assert!(matches!(
        Request::SetFlag(Flag::TouchLock, true).frame(model()),
        Err(MessageError::Refused(Refusal::Disabled { .. }))
    ));
}

/// Headphones with two known state lengths: level, charging, firmware, then bytes that are not read.
fn headphones() -> SoundcoreModel {
    SoundcoreModel {
        body: Body::Headband,
        layout: StateLayout {
            body_len: 8,
            other_lens: &[10],
            earbud_link: None,
            battery: 0,
            charging: Some(1),
            case_battery: None,
            sound_modes: None,
            firmware_left: Some((2, 5)),
            firmware_right: None,
            serial: None,
            dual_enabled: None,
            flags: &[],
            auto_power_off: None,
            limit_volume: None,
            buttons: None,
            ambient_cycle: None,
            equalizer: None,
            ..model().layout
        },
        ..*model()
    }
}

// our rule A1: headphones have one battery, so the bytes after its level and its charging byte are not
// taken for a second one.
#[test]
fn headphones_have_one_battery() {
    let body = [4, 1, b'0', b'1', b'.', b'2', b'3', 9];
    let frame = Frame {
        command: 0x0101,
        body: body.to_vec(),
    };
    let Ok(Message::State(state)) = decode(&frame, &headphones()) else {
        panic!("not a state");
    };
    assert_eq!((state.left, state.right), (4, None));
    assert_eq!((state.left_charging, state.right_charging), (Some(1), None));
    assert_eq!(state.firmware_left.as_deref(), Ok("01.23"));
    assert_eq!(state.firmware_right, Err(FieldError::Empty));
    let reads: Vec<_> = (0..8).filter(|at| headphones().reads(*at)).collect();
    assert_eq!(reads, [0, 1, 2, 3, 4, 5, 6]);
}

// our rule A1: a state is read at the lengths a capture has, and at no length between them.
#[test]
fn a_layout_can_have_more_than_one_length() {
    for (len, read) in [(7, false), (8, true), (9, false), (10, true), (11, false)] {
        let frame = Frame {
            command: 0x0101,
            body: vec![b'0'; len],
        };
        let got = decode(&frame, &headphones()).unwrap();
        assert_eq!(matches!(got, Message::State(_)), read, "{len}");
        if !read {
            assert_eq!(got, Message::StateLayoutNotPorted { len });
        }
    }
}
