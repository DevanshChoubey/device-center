//! A state whose serial number starts with another model's code is not read and not written to (our rules A1 and H2): the Bluetooth service
//! and the status must name the same model. The serial numbers here are the fictional ones of the captures, with another code in front.

use dc_protocol::soundcore::eq::EqPreset;
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, GestureAction, SoundcoreAutoPowerOff,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use super::*;
use crate::soundcore::SoundcoreSetting;

const P30I: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.64.txt");
const P40I: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3955_01.61.txt");

const REASON: &str = "this device reports another model number than its Bluetooth service, so this app does not read or change it";

fn row(code: [u8; 2]) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.code == code).unwrap()
}

/// The state of `capture` with `code` as the first four digits of the serial number, which are at 16 in both captures.
fn state_naming(capture: &str, code: [u8; 4]) -> String {
    let line = capture.lines().find_map(|l| l.strip_prefix("< 0101 "));
    let mut body = bytes_of(line.unwrap());
    body[16..20].copy_from_slice(&code);
    frame_hex(0x0101, body)
}

fn why<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// No battery, firmware, noise control, touch, switch or equalizer reading has a value, and each says why.
fn nothing_is_shown(s: &DeviceSnapshot) {
    assert_eq!(why(&s.firmware), Some(REASON));
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(why(&r.ambient), Some(REASON));
    assert_eq!(why(&r.wind_noise), Some(REASON));
    assert_eq!(why(&r.equalizer), Some(REASON));
    assert!(s.battery.iter().all(|p| p.reading.value().is_none()));
    assert!(r.gestures.iter().all(|g| why(&g.reading) == Some(REASON)));
    assert!(r.flags.iter().all(|f| why(&f.reading) == Some(REASON)));
    // the serial number is nowhere in what a front end gets
    assert!(!format!("{s:?}").contains("FICTION"));
}

// A P30i / R50i NC by its service, whose state says 3955 (the P40i). The pushes (06 01, the block of the capture) come before and after the
// state: neither shows a value, and neither is a base for a write. An extra frame to the device would be a mismatch.
#[tokio::test(start_paused = true)]
async fn a_writable_model_that_names_another_is_sent_the_state_request_alone() {
    let push = frame_hex(0x0601, vec![0, 0x55, 0, 0, 1, 0, 1]);
    let state = state_naming(P30I, *b"3955");
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n120 in {push}\n140 in {state}\n200 in {push}\n"
    );
    let mut h = start_model(row([0x39, 0x59]), &text, None).await;
    h.at(130).await;
    let early = h.state.borrow().clone();
    assert_eq!(early.soundcore.unwrap().ambient.value(), None);
    h.until("the state", |s| why(&s.firmware).is_some()).await;
    h.at(300).await;
    nothing_is_shown(&h.state.borrow());
    let double_left = Button {
        press: Press::Double,
        side: Side::Left,
    };
    for setting in [
        SoundcoreSetting::Ambient(AmbientMode::Normal),
        SoundcoreSetting::WindNoise(false),
        SoundcoreSetting::Flag(Flag::TouchTone, true),
        SoundcoreSetting::Flag(Flag::SurroundSound, true),
        SoundcoreSetting::Flag(Flag::LowBatteryPrompt, true),
        SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(30)),
        SoundcoreSetting::EqPreset(EqPreset::Pop),
        SoundcoreSetting::Gesture {
            button: double_left,
            action: GestureAction::Next,
        },
        SoundcoreSetting::NoiseCycle(CycleSet {
            noise_cancelling: true,
            transparency: true,
            normal: true,
        }),
    ] {
        let answer = h.set(Setting::Soundcore(setting)).await;
        assert_eq!(
            answer.await.unwrap(),
            Err(ApiError::NotSupported { reason: REASON }),
            "{setting:?}"
        );
    }
    h.at(60_000).await;
    nothing_is_shown(&h.state.borrow());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A P40i by its service, whose state says 3952: the Liberty 3 Pro's has the same length (153) and other offsets.
#[tokio::test(start_paused = true)]
async fn a_display_only_model_that_names_another_shows_nothing() {
    let state = state_naming(P40I, *b"3952");
    let text = format!("# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n");
    let mut h = start_model(row([0x39, 0x55]), &text, None).await;
    h.until("the state", |s| why(&s.firmware).is_some()).await;
    nothing_is_shown(&h.state.borrow());
    let mode = SoundcoreSetting::Ambient(AmbientMode::Normal);
    let answer = h.set(Setting::Soundcore(mode)).await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported { .. })
    ));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
