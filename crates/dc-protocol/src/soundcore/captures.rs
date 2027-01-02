//! Tests against a capture of a real Liberty 4 NC (`captures/liberty_4_nc_08.61.txt`, which says
//! where it comes from and what was masked): our encoders must build the bytes the earbuds
//! accepted, and our decoder must read the states they sent.

use super::eq::{Channel, EqBlock, EqChange, EqPreset, EqState, apply, encode_set};
use super::frame::Frame;
use super::messages::{
    AmbientMode, CycleSet, GestureAction, Message, ModesFormat, NcMode, Request,
    SOUND_MODES_LENGTH, SoundModes, SoundcoreAutoPowerOff, State, TransportMode, decode,
};
use super::models::{Button, Flag, Press, SOUNDCORE_MODELS, Side, SoundcoreModel};

mod earbuds;
mod features;
mod headphones;
mod issues;
mod sources;
mod states;
mod writes;

const CAPTURE: &str = include_str!("captures/liberty_4_nc_08.61.txt");

fn model() -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.first().unwrap()
}

/// The frames of the Liberty 4 NC capture in one direction, in order.
fn frames(dir: &str) -> Vec<Frame> {
    frames_of(CAPTURE, dir)
}

/// The frames of a capture in one direction (`>` to the earbuds, `<` from them), in order.
fn frames_of(capture: &str, dir: &str) -> Vec<Frame> {
    capture
        .lines()
        .filter_map(|line| line.strip_prefix(dir))
        .map(|line| {
            let mut parts = line.split_whitespace();
            Frame {
                command: u16::from_str_radix(parts.next().unwrap(), 16).unwrap(),
                body: parts.map(|b| u8::from_str_radix(b, 16).unwrap()).collect(),
            }
        })
        .collect()
}

fn bodies(command: u16) -> Vec<Vec<u8>> {
    frames(">")
        .into_iter()
        .filter(|f| f.command == command)
        .map(|f| f.body)
        .collect()
}

fn states() -> Vec<State> {
    frames("<")
        .iter()
        .filter(|f| f.command == 0x0101)
        .map(|f| {
            let Message::State(state) = decode(f, model()).unwrap() else {
                panic!("not a state");
            };
            *state
        })
        .collect()
}

// observed: Liberty 4 NC, firmware 08.61, Linux, 2026-10-13.
#[test]
fn every_write_in_the_capture_was_answered() {
    let sent = frames(">");
    let received = frames("<");
    for write in sent.iter().filter(|f| f.command & 0x80 != 0) {
        assert!(
            received.iter().any(|f| f.command == write.command),
            "{:#06x}",
            write.command
        );
    }
}

// Our rule: no personal data in a fixture. Byte 59 is the age on the sibling models, and 25 is its copy in an equalizer write.
#[test]
fn the_capture_has_no_age() {
    let ages = |frames: Vec<Frame>, id: u16, at: usize| -> Vec<u8> {
        let of_id = frames.into_iter().filter(|f| f.command == id);
        of_id.map(|f| f.body[at]).collect()
    };
    assert_eq!(ages(frames("<"), 0x0101, 59), [0xff; 4]);
    assert_eq!(ages(frames(">"), 0x0387, 25), [0xff; 7]);
}

// observed: the same capture. The first and the last state, with the settings made in between.
#[test]
fn states_decode() {
    let states = states();
    assert_eq!(states.len(), 4);
    let first = states.first().unwrap();
    let last = states.last().unwrap();
    assert_eq!((first.left, first.right, first.case), (5, Some(5), Some(5)));
    assert_eq!(first.firmware_left.as_deref(), Ok("08.61"));
    assert_eq!(first.firmware_right.as_deref(), Ok("08.61"));
    assert_eq!(first.sound_modes.unwrap().ambient, AmbientMode::Normal);
    assert_eq!(first.sound_modes.unwrap().manual_level, Some(1));
    assert_eq!(last.sound_modes.unwrap().ambient, AmbientMode::Normal);
    assert_eq!(last.sound_modes.unwrap().manual_level, Some(5));
    assert_eq!(
        last.sound_modes.unwrap().nc_mode,
        Some(NcMode::Transportation)
    );
    assert_eq!(
        last.sound_modes.unwrap().transport,
        Some(TransportMode::Car)
    );
    assert!(
        last.sound_modes.unwrap().wind_noise == Some(true)
            && last.sound_modes.unwrap().environment_detection == Some(true)
    );
    // the last `06 82` was 33
    assert_eq!(CycleSet::from_byte(last.cycle.unwrap()).mask(), 3);
    // the last `04 81` for a left triple tap was f1
    let triple = last
        .gestures
        .iter()
        .find(|(b, _)| (b.press, b.side) == (Press::Triple, Side::Left))
        .unwrap();
    assert_eq!(triple.1.action, GestureAction::VolumeDown);
    // the last `03 87` was a custom curve, whose first band is 0x89
    let Ok(EqState::Custom(bands)) = last.equalizer.as_ref().unwrap().state() else {
        panic!("not a custom curve");
    };
    assert_eq!(bands.first(), Some(&17));
}

// observed: the same capture.
#[test]
fn sound_mode_writes_are_built_the_same() {
    let captured = bodies(0x0681);
    assert_eq!(captured.len(), 15);
    for body in captured {
        let modes = SoundModes::decode(&body, &ModesFormat::LIBERTY_4_NC).unwrap();
        // without the reported bytes, so every field comes from its typed value
        let typed = SoundModes {
            raw: [0; SOUND_MODES_LENGTH],
            ..modes
        };
        assert_eq!(typed.encode().unwrap(), body);
    }
}

// observed: the same capture. The curve compression (DRC) and the layout of the 93 bytes.
#[test]
fn equalizer_writes_are_built_the_same() {
    let reported = states()
        .swap_remove(0)
        .equalizer
        .unwrap()
        .into_block()
        .unwrap();
    let captured = bodies(0x0387);
    assert_eq!(captured.len(), 7);
    let mut presets = 0;
    for body in captured {
        let channel: Channel = body.get(4..14).unwrap().try_into().unwrap();
        let id = u16::from_le_bytes([body[0], body[1]]);
        let base = EqBlock {
            music: body[2],
            hear_type: body[51],
            ..reported.clone()
        };
        let block = EqBlock {
            preset_id: id,
            eq: [Some(channel), None],
            ..base.clone()
        };
        assert_eq!(encode_set(&block), body, "{id:#06x}");
        if let preset
        @ (EqPreset::SoundcoreSignature | EqPreset::Acoustic | EqPreset::BassBooster) =
            EqPreset::from_id(id)
        {
            presets += 1;
            let next = apply(&base, EqChange::Preset(preset)).unwrap();
            assert_eq!(encode_set(&next), body, "{preset:?}");
        }
    }
    assert_eq!(presets, 4);
}

// observed: the same capture.
#[test]
fn the_other_writes_are_built_the_same() {
    let built = |request: Request| request.frame(model()).unwrap().body;
    for body in bodies(0x0481) {
        let [side, press, raw] = body[..] else {
            panic!("{body:?}");
        };
        let button = Button {
            side: [Side::Left, Side::Right]
                .into_iter()
                .find(|s| s.wire() == side)
                .unwrap(),
            press: [Press::Single, Press::Double, Press::Long, Press::Triple]
                .into_iter()
                .find(|p| p.wire() == press)
                .unwrap(),
        };
        let request = Request::SetGesture {
            button,
            action: GestureAction::from_byte(raw),
            current_raw: raw & 0xF0,
        };
        assert_eq!(built(request), body);
    }
    // one mode alone is not offered by us, so 11 and 22 are not built
    for body in bodies(0x0682) {
        let set = CycleSet::from_byte(body[0]);
        if set.count() >= 2 {
            let request = Request::SetCycle {
                set,
                current_raw: body[0],
            };
            assert_eq!(built(request), body);
        }
    }
    let half_hour = SoundcoreAutoPowerOff::Minutes(30);
    assert_eq!(
        vec![built(Request::SetAutoPowerOff(half_hour))],
        bodies(0x0186)
    );
    for (flag, command) in [
        (Flag::SoundLeakCompensation, 0x1086),
        (Flag::GamingMode, 0x1085),
        (Flag::TouchTone, 0x0183),
        (Flag::SurroundSound, 0x0286),
        (Flag::AutoPlayPause, 0x0181),
        (Flag::WearingTone, 0x018C),
        (Flag::LowBatteryPrompt, 0x1082),
    ] {
        let captured = bodies(command);
        assert!(!captured.is_empty(), "{flag:?}");
        for body in captured {
            let frame = Request::SetFlag(flag, body == [1]).frame(model()).unwrap();
            assert_eq!((frame.command, frame.body), (command, body));
        }
    }
}

/// The state a real P30i sent (firmware 01.65).
pub(super) fn state_frame_of_p30i() -> Frame {
    states::state_frame(include_str!("captures/a3959_01.65.txt"))
}
