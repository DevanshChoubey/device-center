//! Writes to the models whose commands a recording of the vendor's app has (`guard::MODEL_SENDS`): sent once, confirmed by
//! the state, and refused where two sources do not agree. The Liberty 4 and the Life Q30 have two sources and no recording of the vendor's app.

use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, GestureAction, NcMode, SoundcoreAutoPowerOff, TransparencyMode,
    TransportMode,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, SOUNDCORE_MODELS, Side, SoundcoreModel};

use super::*;
use crate::soundcore::SoundcoreSetting;

/// A Space A40 whose single taps are on.
const A40_TAPS_ON: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_06.43.txt");
const A40: &str = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
const P30I: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.64.txt");
/// A P30i with the firmware that the vendor's app changes the low battery prompt on.
pub(super) const P30I_01_65: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.65.txt");
const Q20I: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");

fn row(code: [u8; 2]) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.code == code).unwrap()
}

fn bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

pub(super) fn body_of(capture: &str) -> Vec<u8> {
    bytes(
        capture
            .lines()
            .find_map(|l| l.strip_prefix("< 0101 "))
            .unwrap(),
    )
}

/// A frame to the device, worked out here: header, command, length, body, sum.
pub(super) fn to_device(command: &str, body: &str) -> String {
    let body = bytes(body);
    let mut frame = bytes("08 ee 00 00 00");
    frame.extend(bytes(command));
    frame.extend(
        u16::try_from(body.len())
            .unwrap()
            .saturating_add(10)
            .to_le_bytes(),
    );
    frame.extend(body);
    let sum = frame.iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
    frame.push(sum);
    let text: Vec<_> = frame.iter().map(|b| format!("{b:02x}")).collect();
    text.join(" ")
}

/// A session with `model` in the state of `capture`, one write, and a state with the bytes `at` the offset as the answer.
pub(super) async fn written(
    model: &'static SoundcoreModel,
    capture: &str,
    setting: SoundcoreSetting,
    set: &str,
    (at, reported): (usize, &str),
) -> DeviceSnapshot {
    let before = body_of(capture);
    let mut after = before.clone();
    for (slot, byte) in after[at..].iter_mut().zip(bytes(reported)) {
        *slot = byte;
    }
    let asked = model.timing.tx_gap_ms.saturating_add(1_000);
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n1000 out {set}\n{asked} out {OUT_STATE}\n{} in {}\n",
        frame_hex(0x0101, before),
        asked.saturating_add(50),
        frame_hex(0x0101, after)
    );
    let mut h = start_model(model, &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    h.at(1_000).await;
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert_eq!(
        answer.await.unwrap(),
        Ok(WriteOutcome::Confirmed),
        "{} {setting:?}",
        model.name
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    h.state.borrow().clone()
}

// observed, second hand: dc-protocol captures/a3936_06.43.txt: 06 81 with 02, and the state after it; 01 83 and 01 87 with one byte;
// 04 81 with the high half of the byte kept. The rest of each body is the reported one.
#[tokio::test(start_paused = true)]
async fn a_space_a40_takes_what_its_recording_has() {
    let a40 = row([0x39, 0x36]);
    let normal = "02 30 00 00 00 00";
    let set = to_device("06 81", normal);
    let mode = SoundcoreSetting::Ambient(AmbientMode::Normal);
    let s = written(a40, A40, mode, &set, (117, normal)).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.ambient,
        confirmed(AmbientMode::Normal, snapshot_at(1_300))
    );
    for (flag, command, at) in [
        (Flag::TouchTone, "01 83", 123),
        (Flag::GamingMode, "01 87", 130),
    ] {
        let set = to_device(command, "01");
        written(
            a40,
            A40,
            SoundcoreSetting::Flag(flag, true),
            &set,
            (at, "01"),
        )
        .await;
    }
    // double tap on the left: 63 in the state
    let gesture = SoundcoreSetting::Gesture {
        button: Button {
            press: Press::Double,
            side: Side::Left,
        },
        action: GestureAction::Previous,
    };
    let set = to_device("04 81", "00 00 62");
    written(a40, A40, gesture, &set, (109, "62")).await;
}

// observed, second hand: dc-protocol captures/a3936_06.43.txt: the 03 87 with +6 dB on the first band and the one with preset 0, byte for byte,
// on the state before them. derived-upstream: no state with a custom curve is recorded, so the one that confirms it has the preset and
// the two curves where OpenSCQ30 reads them (a3936/packets/state_update_packet.rs:97, common/structures/equalizer_configuration.rs, b9d2bab).
#[tokio::test(start_paused = true)]
async fn a_space_a40_takes_its_recorded_equalizer_writes() {
    let a40 = row([0x39, 0x36]);
    let body = |start: &str| {
        let sent = |l: &'static str| l.strip_prefix("> 0387 ").filter(|b| b.starts_with(start));
        to_device("03 87", A40_TAPS_ON.lines().find_map(sent).unwrap())
    };
    let bands = [6, 0, 0, 0, 0, 0, 0, 0];
    let curve = "b4 78 78 78 78 78 78 78 78 78";
    let s = written(
        a40,
        A40_TAPS_ON,
        SoundcoreSetting::EqCustom(bands),
        &body("fe fe 00 00 b4"),
        (32, &format!("fe fe {curve} {curve}")),
    )
    .await;
    let r = s.soundcore.as_ref().unwrap();
    let expected = EqState::Custom([60, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(r.equalizer, confirmed(expected, snapshot_at(1_300)));
    let preset = SoundcoreSetting::EqPreset(EqPreset::SoundcoreSignature);
    let s = written(a40, A40_TAPS_ON, preset, &body("00 00"), (32, "00 00")).await;
    let r = s.soundcore.as_ref().unwrap();
    let expected = EqState::Preset(EqPreset::SoundcoreSignature);
    assert_eq!(r.equalizer, confirmed(expected, snapshot_at(1_300)));
}

// derived-upstream: OpenSCQ30 changes the equalizer of this model with both earbuds connected only (a3936.rs:49, with_tws in
// common/modules/equalizer/setting_handler.rs:168, b9d2bab), as in the recording.
#[tokio::test(start_paused = true)]
async fn a_space_a40_equalizer_is_not_changed_for_one_earbud_alone() {
    let mut alone = body_of(A40_TAPS_ON);
    alone[1] = 0;
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
        frame_hex(0x0101, alone)
    );
    let mut h = start_model(row([0x39, 0x36]), &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    let setting = SoundcoreSetting::EqPreset(EqPreset::Pop);
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: "take both earbuds out of the case to change the equalizer of this model"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed, second hand: dc-protocol captures/a3959_01.65.txt (02 83 with Bass Booster, 01 86 with 20 minutes, 02 86) and
// a3004_05.08_app.txt (06 81 with 02, whose wind noise byte is 01, and 02 83 with Rock), byte for byte.
#[tokio::test(start_paused = true)]
async fn a_p30i_and_a_q20i_take_what_their_recordings_have() {
    let p30i = row([0x39, 0x59]);
    let booster = "02 00 a0 96 82 78 78 78 78 78 78 00";
    let set = to_device("02 83", &format!("{booster} 7b 7a 78 78 78 78 78 78 78 00"));
    let preset = SoundcoreSetting::EqPreset(EqPreset::BassBooster);
    let s = written(p30i, P30I, preset, &set, (32, booster)).await;
    let r = s.soundcore.as_ref().unwrap();
    let expected = EqState::Preset(EqPreset::BassBooster);
    assert_eq!(r.equalizer, confirmed(expected, snapshot_at(1_300)));
    let off = SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(20));
    written(p30i, P30I, off, &to_device("01 86", "01 01"), (75, "01 01")).await;
    let surround = SoundcoreSetting::Flag(Flag::SurroundSound, true);
    written(p30i, P30I, surround, &to_device("02 86", "01"), (74, "01")).await;

    let q20i = row([0x30, 0x04]);
    let normal = "02 00 00 00 01 fc";
    let mode = SoundcoreSetting::Ambient(AmbientMode::Normal);
    written(q20i, Q20I, mode, &to_device("06 81", normal), (35, normal)).await;
    let rock = "11 00 96 8c 6e 6e 82 96 a0 aa 78 00";
    let recorded =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08_app.txt");
    let body = recorded
        .lines()
        .find_map(|l| l.strip_prefix("> 0283 ").filter(|b| b.starts_with(rock)))
        .unwrap();
    let preset = SoundcoreSetting::EqPreset(EqPreset::Rock);
    written(q20i, Q20I, preset, &to_device("02 83", body), (23, rock)).await;
}

// observed, second hand: dc-protocol captures/a3959_01.65.txt: 06 81 with byte 5 as 00 where the state has ff, 04 81 with the high half
// of the byte kept, 06 82 with 37 and 01 83 with 00. The kind of place is in `noise_options.rs`. The states are those of a3959_01.64.txt with the changed byte.
#[tokio::test(start_paused = true)]
async fn a_p30i_takes_noise_control_and_touch_controls() {
    let p30i = row([0x39, 0x59]);
    let all = CycleSet {
        noise_cancelling: true,
        transparency: true,
        normal: true,
    };
    let double_left = SoundcoreSetting::Gesture {
        button: Button {
            press: Press::Double,
            side: Side::Left,
        },
        action: GestureAction::Previous,
    };
    let normal = SoundcoreSetting::Ambient(AmbientMode::Normal);
    let wind = SoundcoreSetting::WindNoise(false);
    let adaptive = SoundcoreSetting::NcMode(NcMode::Adaptive);
    let level = SoundcoreSetting::ManualLevel(3);
    let tone = SoundcoreSetting::Flag(Flag::TouchTone, false);
    for (setting, command, body, after) in [
        (
            normal,
            "06 81",
            "02 55 00 00 01 00 01",
            (64, "02 55 00 00 01 ff 01"),
        ),
        (
            wind,
            "06 81",
            "00 55 00 00 00 00 01",
            (64, "00 55 00 00 00 ff 01"),
        ),
        (
            adaptive,
            "06 81",
            "00 55 00 01 01 00 01",
            (64, "00 55 00 01 01 ff 01"),
        ),
        (
            level,
            "06 81",
            "00 35 00 00 01 00 01",
            (64, "00 35 00 00 01 ff 01"),
        ),
        (double_left, "04 81", "00 00 62", (57, "62")),
        (SoundcoreSetting::NoiseCycle(all), "06 82", "37", (63, "37")),
        (tone, "01 83", "00", (72, "00")),
    ] {
        written(p30i, P30I, setting, &to_device(command, body), after).await;
    }
}

// observed, second hand: dc-protocol captures/a3959_01.65.txt: 01 87 with 01 and 00, 10 82 with 00 and 01, and 01 86 with 00 03 for "off",
// byte for byte, each from the state in the same file (gaming mode off, the prompt on, 30 minutes). derived-upstream: the bytes that
// confirm them, 78, 77 and 75 (OpenSCQ30 a3959/packets/inbound/state_update.rs:69-90, b9d2bab). The states after are ours: the recording has none.
#[tokio::test(start_paused = true)]
async fn a_p30i_takes_gaming_mode_the_prompt_and_power_off_off() {
    let p30i = row([0x39, 0x59]);
    let state = body_of(P30I_01_65);
    assert_eq!(state[75..79], [1, 2, 1, 0]);
    let gaming = SoundcoreSetting::Flag(Flag::GamingMode, true);
    let prompt = SoundcoreSetting::Flag(Flag::LowBatteryPrompt, false);
    let off = SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Off);
    for (setting, command, body, after) in [
        (gaming, "01 87", "01", (78, "01")),
        (prompt, "10 82", "00", (77, "00")),
        (off, "01 86", "00 03", (75, "00 03")),
        // our rule: the switch alone says "off", whatever index comes back with it
        (off, "01 86", "00 03", (75, "00 02")),
    ] {
        written(p30i, P30I_01_65, setting, &to_device(command, body), after).await;
    }
    // the older firmware has gaming mode too
    let set = to_device("01 87", "01");
    written(p30i, P30I, gaming, &set, (78, "01")).await;
}

// derived-upstream: OpenSCQ30 a3959/packets/inbound/state_update.rs:125-126 (gaming mode from 01.60 on, on the lower of the two versions) and
// its test `has_no_gaming_mode_on_old_firmware` (01.59), b9d2bab. observed, second hand: captures/a3959_01.65.txt, the one firmware on which
// a recording changes the low battery prompt. Our rule A1: the reading and the refusal give the same reason, and an earbud that is
// away does not count.
#[tokio::test(start_paused = true)]
async fn a_p30i_setting_needs_a_firmware_that_has_it() {
    let p30i = row([0x39, 0x59]);
    let needs_160 = "gaming mode on this model needs firmware 01.60 or newer";
    let not_known = "it is not known which firmware of this model has this setting";
    // the link bytes of this state: the left earbud reports, and the right one is there (01) or not (00)
    for (left, right, connected, gaming, prompt) in [
        ("01.65", "01.65", 1, true, true),
        ("01.64", "01.64", 1, true, false),
        ("01.60", "01.60", 1, true, false),
        ("01.59", "01.59", 1, false, false),
        ("01.65", "01.59", 1, false, false),
        ("01.66", "01.66", 1, true, false),
        ("01.65", "xx.yy", 1, false, false),
        ("01.65", "xx.yy", 0, true, true),
        ("xx.yy", "01.65", 0, false, false),
    ] {
        let mut body = body_of(P30I_01_65);
        assert_eq!(body[..2], [0, 1]);
        body[1] = connected;
        body[6..11].copy_from_slice(left.as_bytes());
        body[11..16].copy_from_slice(right.as_bytes());
        let text = format!(
            "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
            frame_hex(0x0101, body)
        );
        let mut h = start_model(p30i, &text, None).await;
        let s = h.until("the state", |s| s.firmware.value().is_some()).await;
        for (flag, has, reason) in [
            (Flag::GamingMode, gaming, needs_160),
            (Flag::LowBatteryPrompt, prompt, not_known),
        ] {
            let label = format!("{left} {right} {connected} {flag:?}");
            let flags = &s.soundcore.as_ref().unwrap().flags;
            let shown = &flags.iter().find(|f| f.flag == flag).unwrap().reading;
            assert_eq!(shown.value().is_some(), has, "{label}");
            if has {
                continue;
            }
            let expected = Reading::Unsupported {
                reason: reason.to_owned(),
            };
            assert_eq!(*shown, expected, "{label}");
            let setting = SoundcoreSetting::Flag(flag, true);
            let answer = h.set(Setting::Soundcore(setting)).await;
            let refused = Err(ApiError::NotSupported { reason });
            assert_eq!(answer.await.unwrap(), refused, "{label}");
        }
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// Rule H2, per field: for the Space A40 only OpenSCQ30 has these (PairFree's PROTOCOL.md section 6 takes them from it), and for the
// Q20i only PairFree has wind noise (section 12; OpenSCQ30's a3004 has no such field), 46e760b and b9d2bab. The recordings change the
// mode alone. The reading stays, and a value the device already has is refused as well.
#[tokio::test(start_paused = true)]
async fn a_noise_control_field_with_one_source_is_shown_and_not_changed() {
    const ONE_SOURCE: &str = "not confirmed on this model yet, so Device Center only shows it";
    for (code, capture, setting) in [
        ([0x39, 0x36], A40, SoundcoreSetting::NcMode(NcMode::Manual)),
        (
            [0x39, 0x36],
            A40,
            SoundcoreSetting::NcMode(NcMode::Adaptive),
        ),
        ([0x39, 0x36], A40, SoundcoreSetting::ManualLevel(1)),
        ([0x39, 0x36], A40, SoundcoreSetting::ManualLevel(3)),
        (
            [0x39, 0x36],
            A40,
            SoundcoreSetting::Transparency(TransparencyMode::Fully),
        ),
        (
            [0x39, 0x36],
            A40,
            SoundcoreSetting::Transparency(TransparencyMode::Vocal),
        ),
        ([0x39, 0x36], A40, SoundcoreSetting::WindNoise(false)),
        ([0x39, 0x36], A40, SoundcoreSetting::WindNoise(true)),
        ([0x30, 0x04], Q20I, SoundcoreSetting::WindNoise(false)),
        ([0x30, 0x04], Q20I, SoundcoreSetting::WindNoise(true)),
    ] {
        let shown = refused(code, capture, setting, ONE_SOURCE).await;
        let r = shown.soundcore.as_ref().unwrap();
        assert!(r.wind_noise.value().is_some());
        let a40 = code == [0x39, 0x36];
        assert_eq!(r.nc_mode.value().is_some(), a40);
        assert_eq!(r.manual_level.value().is_some(), a40);
        assert_eq!(r.transparency.value().is_some(), a40);
    }
}

const LIBERTY_4: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3953_03.23.txt");
const Q30: &str = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_05.19.txt");

// derived-upstream: OpenSCQ30 a3953/structures.rs:36-46 and common/structures/sound_modes.rs:51-58, b9d2bab. derived-doc: PairFree
// PROTOCOL_RESEARCH_2026_11_13.md:103-111 (the Liberty 4) and data/soundcore/emulator_vectors.json:285-324 (the vendor's app with a simulated Life
// Q30), 0ebba78, read 2026-12-21. The states are recorded (`02 30 00 00 01 01` and `01 01 00 00`), and the second one has the mode changed as
// OpenSCQ30's three states of one Liberty 4 differ (a3953.rs:287, byte 121 alone).
#[tokio::test(start_paused = true)]
async fn a_liberty_4_and_a_life_q30_take_the_noise_control_mode() {
    for (code, capture, at, mode, body) in [
        (
            [0x39, 0x53],
            LIBERTY_4,
            121,
            AmbientMode::NoiseCancelling,
            "00 30 00 00 01 01",
        ),
        (
            [0x39, 0x53],
            LIBERTY_4,
            121,
            AmbientMode::Transparency,
            "01 30 00 00 01 01",
        ),
        (
            [0x30, 0x28],
            Q30,
            35,
            AmbientMode::NoiseCancelling,
            "00 01 00 00",
        ),
        ([0x30, 0x28], Q30, 35, AmbientMode::Normal, "02 01 00 00"),
    ] {
        let set = to_device("06 81", body);
        let setting = SoundcoreSetting::Ambient(mode);
        let s = written(row(code), capture, setting, &set, (at, body)).await;
        let r = s.soundcore.as_ref().unwrap();
        assert_eq!(r.ambient, confirmed(mode, snapshot_at(1_300)));
    }
}

// observed, second hand: a real Space One Pro (SckraT/SoundcoreNext .scratch/windows-sound-modes/issues/01-sound-mode-core.md:32-66, c1bf3e6,
// firmware 04.39) took each mode and showed it at byte 69 with the five bytes after it as they were. derived-upstream: the Space 2,
// OpenSCQ30 d1402.rs:186-200, b9d2bab. The states are captures/a3062_03.37.txt and d1402_02.59.txt.
#[tokio::test(start_paused = true)]
async fn a_space_one_pro_and_a_space_2_take_the_noise_control_mode() {
    use AmbientMode as M;
    let one_pro = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3062_03.37.txt");
    let space_2 = include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_02.59.txt");
    for (code, capture, at, mode, body) in [
        (
            [0x30, 0x62],
            one_pro,
            69,
            M::NoiseCancelling,
            "00 50 01 01 00 05",
        ),
        ([0x30, 0x62], one_pro, 69, M::Normal, "02 50 01 01 00 05"),
        (
            [0x14, 0x02],
            space_2,
            71,
            M::Transparency,
            "01 5f ff 00 00 01",
        ),
        ([0x14, 0x02], space_2, 71, M::Normal, "02 5f ff 00 00 01"),
    ] {
        let set = to_device("06 81", body);
        let setting = SoundcoreSetting::Ambient(mode);
        let s = written(row(code), capture, setting, &set, (at, body)).await;
        let r = s.soundcore.as_ref().unwrap();
        assert_eq!(r.ambient, confirmed(mode, snapshot_at(1_300)));
    }
}

const LIBERTY_4_PRO: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3954_04.29.txt");

// observed, second hand: a real Liberty 4 Pro, firmware 04.29, was set to the places 1, 6 and 11 with their modes and read back (SoundcoreNext
// .scratch/a3954-settings/issues/04-live-acceptance.md:36-45, c1bf3e6). The state is captures/a3954_04.29.txt: noise cancelling at 11, 96 and 98 %,
// the case at 9 of 0 to 9.
#[tokio::test(start_paused = true)]
async fn a_liberty_4_pro_takes_the_noise_control_mode_with_its_place() {
    for (mode, body) in [
        (AmbientMode::Transparency, "01 01 00 01 ff"),
        (AmbientMode::Normal, "02 06 00 01 ff"),
    ] {
        let set = to_device("06 81", body);
        let setting = SoundcoreSetting::Ambient(mode);
        let s = written(row([0x39, 0x54]), LIBERTY_4_PRO, setting, &set, (125, body)).await;
        let r = s.soundcore.as_ref().unwrap();
        assert_eq!(r.ambient, confirmed(mode, snapshot_at(1_400)));
        let levels: Vec<_> = s
            .battery
            .iter()
            .map(|b| b.reading.value().map(|b| b.percent.get()))
            .collect();
        assert_eq!(levels, [Some(96), Some(98), Some(100)]);
    }
}

// observed, second hand: 13 in airplane mode (SoundcoreNext README.md:39, c1bf3e6). Our rule A1: no mode is shown for it, and none is set.
#[tokio::test(start_paused = true)]
async fn a_liberty_4_pro_in_airplane_mode_shows_no_mode() {
    let mut body = body_of(LIBERTY_4_PRO);
    body[125..127].copy_from_slice(&[2, 13]);
    let state = frame_hex(0x0101, body);
    let text = format!("# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n");
    let mut h = start_model(row([0x39, 0x54]), &text, None).await;
    let s = h.until("the state", |s| s.firmware.value().is_some()).await;
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(
        r.ambient,
        Reading::Error(dc_core::ReadError::InvalidValue { .. })
    ));
    assert!(r.reported_off.noise_control.is_some());
    h.at(1_000).await;
    let setting = SoundcoreSetting::Ambient(AmbientMode::Normal);
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert!(answer.await.unwrap().is_err());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A2: a Liberty 4 has no recording of an answer, so a state that does not show the new mode is no confirmation, and nothing is sent again.
#[tokio::test(start_paused = true)]
async fn a_mode_the_state_does_not_show_is_not_confirmed() {
    let state = frame_hex(0x0101, body_of(LIBERTY_4));
    let set = to_device("06 81", "00 30 00 00 01 01");
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n1000 out {set}\n1250 out {OUT_STATE}\n1300 in {state}\n"
    );
    let mut h = start_model(row([0x39, 0x53]), &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    h.at(1_000).await;
    let setting = SoundcoreSetting::Ambient(AmbientMode::NoiseCancelling);
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert_ne!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule H2: a level of 7 is one that no source sends to a Liberty 4 (1 to 6), so the block is not sent back.
#[tokio::test(start_paused = true)]
async fn a_block_no_source_describes_is_not_sent_back() {
    let mut body = body_of(LIBERTY_4);
    body[122] = 0x70;
    let hex: Vec<_> = body.iter().map(|b| format!("{b:02x}")).collect();
    let capture = format!("< 0101 {}\n", hex.join(" "));
    let setting = SoundcoreSetting::Ambient(AmbientMode::NoiseCancelling);
    let reason = "this device reports a noise control value that Device Center does not know, so it does not change its noise control";
    refused([0x39, 0x53], &capture, setting, reason).await;
}

/// A session in the state of `capture` that refuses `setting` with this reason and sends nothing.
async fn refused(
    code: [u8; 2],
    capture: &str,
    setting: SoundcoreSetting,
    reason: &'static str,
) -> DeviceSnapshot {
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
        frame_hex(0x0101, body_of(capture))
    );
    let mut h = start_model(row(code), &text, None).await;
    let before = h.until("the state", |s| s.firmware.value().is_some()).await;
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported { reason }),
        "{setting:?}"
    );
    assert_eq!(*h.state.borrow(), before);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    before
}

// Rules H1 and H2: no command that two sources do not have for the model, and a true reason. A tap that is off on the Space A40
// has its own byte, and no command of ours changes that byte.
#[tokio::test(start_paused = true)]
async fn what_the_recordings_do_not_have_is_refused() {
    const NO_COMMAND: &str = "not confirmed on this model yet, so Device Center only shows it";
    let left = |press| Button {
        press,
        side: Side::Left,
    };
    let gesture = |press, action| SoundcoreSetting::Gesture {
        button: left(press),
        action,
    };
    let half_hour = SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(30));
    let pop = SoundcoreSetting::EqPreset(EqPreset::Pop);
    let hour = SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(60));
    let right_tap = |action| SoundcoreSetting::Gesture {
        button: Button {
            press: Press::Single,
            side: Side::Right,
        },
        action,
    };
    let not_recorded = "not confirmed on this model yet, so Device Center does not set it";
    let not_for_a_tap = "not confirmed on this model yet, so Device Center does not set it";
    let on_or_off =
        "this app cannot turn a touch control of this model on or off, only change what it does";
    let hearing_test = "these earbuds report HearID data that no recording shows how to send back, so this app does not change \
                        their equalizer: that could damage a hearing profile";
    let disputed = "not confirmed on this model yet, so Device Center does not set it";
    for (code, capture, setting, reason) in [
        ([0x39, 0x36], A40, half_hour, NO_COMMAND),
        ([0x39, 0x36], A40, pop, hearing_test),
        (
            [0x39, 0x36],
            A40_TAPS_ON,
            SoundcoreSetting::EqPreset(EqPreset::Rock),
            disputed,
        ),
        (
            [0x39, 0x36],
            A40,
            gesture(Press::Single, GestureAction::Next),
            on_or_off,
        ),
        (
            [0x39, 0x36],
            A40,
            gesture(Press::Double, GestureAction::NoAction),
            on_or_off,
        ),
        (
            [0x39, 0x59],
            P30I,
            SoundcoreSetting::EqPreset(EqPreset::Rock),
            disputed,
        ),
        ([0x39, 0x59], P30I, hour, not_recorded),
        (
            [0x39, 0x36],
            A40_TAPS_ON,
            right_tap(GestureAction::NoiseControl),
            not_for_a_tap,
        ),
        (
            [0x39, 0x36],
            A40_TAPS_ON,
            right_tap(GestureAction::VoiceAssistant),
            not_for_a_tap,
        ),
    ] {
        refused(code, capture, setting, reason).await;
    }
}

// derived-upstream: the link bytes and the two halves of an action byte (OpenSCQ30 common/structures/tws_status.rs:12-58), b9d2bab. Our
// rule: the write sets the half for both earbuds, which is not the one shown, so it could not be confirmed.
#[tokio::test(start_paused = true)]
async fn a_touch_control_is_not_changed_for_one_earbud_alone() {
    let mut alone = body_of(P30I);
    alone[1] = 0;
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
        frame_hex(0x0101, alone)
    );
    let mut h = start_model(row([0x39, 0x59]), &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    let setting = SoundcoreSetting::Gesture {
        button: Button {
            press: Press::Double,
            side: Side::Left,
        },
        action: GestureAction::Next,
    };
    let answer = h.set(Setting::Soundcore(setting)).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: "take both earbuds out of the case to change a touch control"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Why the low battery prompt is not shown.
fn prompt_reason(s: &DeviceSnapshot) -> Option<String> {
    let flags = &s.soundcore.as_ref()?.flags;
    let prompt = flags.iter().find(|f| f.flag == Flag::LowBatteryPrompt)?;
    match &prompt.reading {
        Reading::Unsupported { reason } => Some(reason.clone()),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// The reason a session gives for `setting` in the state `body`, and what the low battery prompt's reading says.
async fn prompt_answers(
    model: &'static SoundcoreModel,
    body: Vec<u8>,
    setting: SoundcoreSetting,
) -> (String, String) {
    let state = frame_hex(0x0101, body);
    // a Liberty 4 NC is asked for more than its state
    let text = if model.id == liberty().id {
        init().replace(STATE, &state)
    } else {
        format!("# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n")
    };
    let mut h = start_model(model, &text, None).await;
    let s = h.until("the state", |s| prompt_reason(s).is_some()).await;
    let shown = prompt_reason(&s).unwrap();
    let answer = h.set(Setting::Soundcore(setting)).await;
    let reason = match answer.await.unwrap() {
        Err(ApiError::NotSupported { reason }) => reason,
        other => panic!("{setting:?}: {other:?}"),
    };
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    (shown, reason.to_owned())
}

// our rule A1: a reading and the refusal of a change to it give the same reason. observed, second hand: the state of a P30i
// (a3959_01.64.txt); a recording changes the setting on 01.65, and no source says which other firmware has it. derived-upstream: `STATE`, with a version (bytes 6 and 11, the
// model's layout) below 03.81, the first one that has the setting on a Liberty 4 NC (docs/soundcore-id-audit.md, "Off").
#[tokio::test(start_paused = true)]
async fn the_low_battery_prompt_is_refused_for_the_reason_it_is_not_shown() {
    let mut older = state_body();
    older[6..11].copy_from_slice(b"03.80");
    older[11..16].copy_from_slice(b"03.80");
    for (model, body, expected) in [
        (
            row([0x39, 0x59]),
            body_of(P30I),
            "it is not known which firmware of this model has this setting",
        ),
        (
            liberty(),
            older,
            "this firmware has no low battery prompt setting",
        ),
    ] {
        let setting = SoundcoreSetting::Flag(Flag::LowBatteryPrompt, true);
        let (shown, refused) = prompt_answers(model, body, setting).await;
        assert_eq!(shown, expected, "{}", model.name);
        assert_eq!(refused, expected, "{}", model.name);
    }
}

// our rule A1: a state that this app cannot read does not mean that the firmware has no such setting. 158 bytes is not the length of a
// Liberty 4 NC's state (159, docs/soundcore-id-audit.md).
#[tokio::test(start_paused = true)]
async fn a_state_that_cannot_be_read_is_the_reason_for_a_refusal() {
    for setting in [
        SoundcoreSetting::Flag(Flag::LowBatteryPrompt, true),
        SoundcoreSetting::Flag(Flag::TouchTone, true),
        SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(30)),
        SoundcoreSetting::Ambient(AmbientMode::Normal),
        SoundcoreSetting::EqPreset(EqPreset::Pop),
    ] {
        let (shown, refused) = prompt_answers(liberty(), vec![0; 158], setting).await;
        assert_eq!(
            shown,
            "this firmware's status layout is not supported yet (158 bytes, expected 159)"
        );
        assert_eq!(
            refused,
            "this firmware's status layout is not supported yet, so a change could not be confirmed"
        );
    }
}

// our rule A1: the models have the setting, and it is this value that they lack. The kinds are those of `ModesFormat`: the P30i has
// multi-scene and no transportation, and places and no vehicles (OpenSCQ30 a3959/structures/sound_modes.rs, b9d2bab).
#[tokio::test(start_paused = true)]
async fn a_value_the_model_lacks_is_not_called_a_missing_setting() {
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {}\n",
        frame_hex(0x0101, body_of(P30I))
    );
    let mut h = start_model(row([0x39, 0x59]), &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    for (setting, feature) in [
        (
            SoundcoreSetting::NcMode(NcMode::Transportation),
            "this noise cancelling mode",
        ),
        (
            SoundcoreSetting::Transport(TransportMode::Plane),
            "this transport mode",
        ),
    ] {
        let answer = h.set(Setting::Soundcore(setting)).await;
        assert_eq!(
            answer.await.unwrap(),
            Err(ApiError::FeatureNotOnModel {
                feature,
                model: "P30i / R50i NC"
            })
        );
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
