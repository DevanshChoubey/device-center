//! The noise control options that the P30i / R50i NC takes in some modes only.

use dc_protocol::soundcore::messages::{AmbientMode, NcMode, TransportMode};

use super::recorded::{P30I_01_65, body_of, to_device, written};
use super::rows::{applied_body, row};
use super::*;
use crate::soundcore::{SoundcoreSetting, noise_option_off};

const TYPE: SoundcoreSetting = SoundcoreSetting::NcMode(NcMode::Adaptive);
const LEVEL: SoundcoreSetting = SoundcoreSetting::ManualLevel(3);
const PLACE: SoundcoreSetting = SoundcoreSetting::Transport(TransportMode::Indoor);
const WIND: SoundcoreSetting = SoundcoreSetting::WindNoise(true);

/// The recorded state with this mode (byte 64) and type of noise cancelling (byte 67).
fn p30i_body(mode: u8, kind: u8) -> Vec<u8> {
    let mut body = body_of(P30I_01_65);
    assert_eq!(body[64..71], [2, 0x51, 0, 1, 0, 0xff, 0]);
    body[64] = mode;
    body[67] = kind;
    body
}

// provenance: derived-upstream, OpenSCQ30 a3959/structures/sound_modes.rs:21-43, b9d2bab (what each field needs), and observed, second
// hand: dc-protocol captures/a3959_01.65.txt, where each option changes in these modes alone. Modes: 0 noise cancelling, 1
// transparency, 2 normal; types: 0 manual, 1 adaptive, 2 multi-scene.
#[test]
fn an_option_is_offered_in_the_modes_that_take_it() {
    let p30i = row([0x39, 0x59]);
    for (mode, kind, taken) in [
        (0, 0, [true, true, false, true]),
        (0, 1, [true, false, false, true]),
        (0, 2, [true, false, true, true]),
        (1, 0, [false, false, false, true]),
        (1, 2, [false, false, false, true]),
        (2, 0, [false, false, false, false]),
        (2, 2, [false, false, false, false]),
    ] {
        let s = applied_body(p30i, p30i_body(mode, kind));
        let mut s = s;
        s.model = Some(p30i.name);
        let offered = [TYPE, LEVEL, PLACE, WIND].map(|o| noise_option_off(&s, o).is_none());
        assert_eq!(offered, taken, "mode {mode}, type {kind}");
        let mode = SoundcoreSetting::Ambient(AmbientMode::NoiseCancelling);
        assert_eq!(noise_option_off(&s, mode), None);
    }
    // another model has no such rule here
    let mut nc = applied_body(liberty(), state_body());
    nc.model = Some(liberty().name);
    assert_eq!(noise_option_off(&nc, TYPE), None);
}

// Our rule: the session refuses with the reason a front end shows, and sends nothing (an extra frame is a mismatch).
#[tokio::test(start_paused = true)]
async fn an_option_in_another_mode_is_refused_and_not_sent() {
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
        frame_hex(0x0101, p30i_body(2, 0))
    );
    let mut h = start_model(row([0x39, 0x59]), &text, None).await;
    let s = h.until("the state", |s| s.firmware.value().is_some()).await;
    for setting in [TYPE, LEVEL, PLACE, WIND] {
        let reason = noise_option_off(&s, setting).unwrap();
        let answer = h.set(Setting::Soundcore(setting)).await;
        assert_eq!(
            answer.await.unwrap(),
            Err(ApiError::NotSupported { reason }),
            "{setting:?}"
        );
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// provenance: observed, second hand: dc-protocol captures/a3959_01.65.txt: `00 55 00 02 00 00 02`, sent while the type is multi-scene (02).
// The states are the recorded one with the mode and the type of that write.
#[tokio::test(start_paused = true)]
async fn the_kind_of_place_is_set_with_multi_scene() {
    let mut body = p30i_body(0, 2);
    body[65] = 0x55;
    let capture = format!("< 0101 {}", hex_of(&body));
    let set = to_device("06 81", "00 55 00 02 00 00 02");
    let after = (64, "00 55 00 02 00 ff 02");
    written(row([0x39, 0x59]), &capture, PLACE, &set, after).await;
}
