//! Writes that two separate sources have for the model without a recording of the vendor's app: sent once, and counted only when the state that is asked
//! for after it shows them. The bytes are those of dc-protocol's `captures/sources.rs`, which names both sources of each; the states before are
//! recorded ones, and the states after are those with the changed bytes, made by hand.

use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, GestureAction, NcMode, SoundcoreAutoPowerOff, TransparencyMode,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use super::recorded::{body_of, to_device, written};
use super::rows::{row, unsupported};
use super::*;
use crate::soundcore::SoundcoreSetting as S;

macro_rules! capture {
    ($file:literal) => {
        include_str!(concat!(
            "../../../../../dc-protocol/src/soundcore/captures/",
            $file
        ))
    };
}

const LIBERTY_5: &str = capture!("a3957_03.90.txt");
const LIBERTY_4_PRO: &str = capture!("a3954_04.29.txt");
const LIBERTY_4: &str = capture!("a3953_03.23.txt");
const LIBERTY_3_PRO: &str = capture!("a3952_04.96.txt");
const SPORT_X20: &str = capture!("a3968_01.65.txt");
const LIFE_P3: &str = capture!("a3939_12.14.txt");
const LIFE_Q30: &str = capture!("a3028_04.33.txt");
const R60I: &str = capture!("d1202c_04.89.txt");
const V20I: &str = capture!("a3876_03.15.txt");
const SPACE_2: &str = capture!("d1402_02.59.txt");
const SPACE_ONE: &str = capture!("a3035_06.90.txt");
const SPACE_ONE_PRO: &str = capture!("a3062_03.37.txt");
const R50I: &str = capture!("a3949_19.43.txt");
const SPACE_Q45: &str = capture!("a3040_06.34.txt");

/// One write, and the state with `after` at the offset as the answer.
async fn takes(code: [u8; 2], capture: &str, setting: S, sent: (&str, &str), after: (usize, &str)) {
    let frame = to_device(sent.0, sent.1);
    written(row(code), capture, setting, &frame, after).await;
}

/// A model, its recorded state, a change, where the block is, and the block with the change.
const MODES: [([u8; 2], &str, S, usize, &str); 13] = [
    (
        [0x39, 0x53],
        LIBERTY_4,
        S::WindNoise(false),
        121,
        "02 30 00 00 00 01",
    ),
    (
        [0x39, 0x57],
        LIBERTY_5,
        S::Ambient(AmbientMode::Transparency),
        119,
        "01 50 00 00 00 00 00",
    ),
    (
        [0x14, 0x02],
        SPACE_2,
        S::Ambient(AmbientMode::Normal),
        71,
        "02 5f ff 00 00 01",
    ),
    (
        [0x30, 0x40],
        SPACE_Q45,
        S::Ambient(AmbientMode::Normal),
        49,
        "02 50 01 00 00 05",
    ),
    (
        [0x30, 0x35],
        SPACE_ONE,
        S::Ambient(AmbientMode::Transparency),
        69,
        "01 50 01 00 01 05",
    ),
    (
        [0x30, 0x35],
        SPACE_ONE,
        S::ManualLevel(3),
        69,
        "00 30 00 00 01 05",
    ),
    (
        [0x30, 0x35],
        SPACE_ONE,
        S::NcMode(NcMode::Adaptive),
        69,
        "00 50 00 01 01 05",
    ),
    (
        [0x39, 0x52],
        LIBERTY_3_PRO,
        S::Ambient(AmbientMode::NoiseCancelling),
        121,
        "00 30 00 00 01 01",
    ),
    (
        [0x20, 0x2c],
        R60I,
        S::NcMode(NcMode::MultiScene),
        119,
        "00 41 01 02 01 00 00 00",
    ),
    (
        [0x20, 0x2c],
        R60I,
        S::WindNoise(false),
        119,
        "00 41 01 00 00 00 00 00",
    ),
    (
        [0x39, 0x39],
        LIFE_P3,
        S::Ambient(AmbientMode::NoiseCancelling),
        116,
        "00 01 00 00",
    ),
    (
        [0x39, 0x39],
        LIFE_P3,
        S::Transparency(TransparencyMode::Vocal),
        116,
        "02 01 01 00",
    ),
    (
        [0x30, 0x28],
        LIFE_Q30,
        S::NcMode(NcMode::Indoor),
        35,
        "00 02 00 00",
    ),
];

#[tokio::test(start_paused = true)]
async fn the_noise_control_of_the_opened_models() {
    for (code, capture, setting, at, body) in MODES {
        takes(code, capture, setting, ("06 81", body), (at, body)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn the_switches_and_the_power_off_of_the_opened_models() {
    let off = S::AutoPowerOff(SoundcoreAutoPowerOff::Off);
    let minutes = |m| S::AutoPowerOff(SoundcoreAutoPowerOff::Minutes(m));
    for (code, capture, setting, command, body, at) in [
        (
            [0x39, 0x57],
            LIBERTY_5,
            S::Flag(Flag::GamingMode, true),
            "10 85",
            "01",
            146,
        ),
        ([0x39, 0x54], LIBERTY_4_PRO, off, "01 86", "00 02", 143),
        (
            [0x39, 0x54],
            LIBERTY_4_PRO,
            S::Flag(Flag::LowBatteryPrompt, false),
            "10 82",
            "00",
            140,
        ),
        (
            [0x39, 0x54],
            LIBERTY_4_PRO,
            S::Flag(Flag::AutoPlayPause, false),
            "01 81",
            "00",
            159,
        ),
        (
            [0x39, 0x52],
            LIBERTY_3_PRO,
            S::Flag(Flag::WearingTone, true),
            "01 8c",
            "01",
            136,
        ),
        (
            [0x39, 0x68],
            SPORT_X20,
            S::Flag(Flag::SurroundSound, true),
            "02 86",
            "01",
            124,
        ),
        ([0x39, 0x68], SPORT_X20, off, "01 86", "00 03", 128),
        (
            [0x38, 0x76],
            V20I,
            S::Flag(Flag::GamingMode, true),
            "01 87",
            "01",
            79,
        ),
        ([0x20, 0x2c], R60I, minutes(30), "01 86", "01 02", 132),
        (
            [0x30, 0x62],
            SPACE_ONE_PRO,
            minutes(120),
            "01 86",
            "01 03",
            80,
        ),
    ] {
        takes(code, capture, setting, (command, body), (at, body)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_touch_control_of_the_opened_models() {
    let setting = |press, action| S::Gesture {
        button: Button {
            press,
            side: Side::Left,
        },
        action,
    };
    // the high half, for one earbud alone, stays as it was
    for (code, capture, setting, body, at, after) in [
        (
            [0x39, 0x53],
            LIBERTY_4,
            setting(Press::Double, GestureAction::Next),
            "00 00 33",
            109,
            "33",
        ),
        (
            [0x39, 0x52],
            LIBERTY_3_PRO,
            setting(Press::Double, GestureAction::Previous),
            "00 00 52",
            109,
            "52",
        ),
        (
            [0x39, 0x68],
            SPORT_X20,
            setting(Press::Long, GestureAction::VoiceAssistant),
            "00 01 45",
            114,
            "45",
        ),
        (
            [0x20, 0x2c],
            R60I,
            setting(Press::Triple, GestureAction::NoAction),
            "00 05 ff",
            114,
            "ff",
        ),
    ] {
        let was = body_of(capture)[at];
        let new = u8::from_str_radix(after, 16).unwrap();
        let body = format!("{} {:02x}", &body[..5], (was & 0xf0) | (new & 0x0f));
        let after = body[6..].to_owned();
        takes(code, capture, setting, ("04 81", &body), (at, &after)).await;
    }
}

// The bodies are recorded frames of the vendor's app with a Life P3 (Bass Booster) and those of an owner's Life Q30 (Acoustic).
#[tokio::test(start_paused = true)]
async fn an_equalizer_preset_of_the_life_p3_and_the_life_q30() {
    let twice = "a0 96 82 78 78 78 78 78 78 00";
    let drc = "7b 7a 78 78 78 78 78 78 78 00";
    let p3 = format!("02 00 {twice} {twice} {drc} {drc}");
    let body = p3.as_str();
    let after = &body[..65];
    let preset = S::EqPreset(EqPreset::BassBooster);
    takes([0x39, 0x39], LIFE_P3, preset, ("02 83", body), (32, after)).await;
    let q30 = "01 00 a0 82 8c 8c a0 a0 a0 8c";
    let preset = S::EqPreset(EqPreset::Acoustic);
    takes([0x30, 0x28], LIFE_Q30, preset, ("02 81", q30), (2, q30)).await;
}

// A Space One Pro without a hearing test, firmware 04.39: SoundcoreNext core/data/a3062-eq-custom.json (c1bf3e6), its serial number is zeros there.
const SPACE_ONE_PRO_BEFORE: &str = "< 0101 05 ff 30 34 2e 33 39 30 30 30 30 30 30 30 30 30 30 30 30 30 30 30 30 00 00 78 78 78 78 78 78 78 78 78 00 1e 00 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff 00 00 04 04 0f 03 02 51 01 01 00 05 32 01 00 00 01 01 01 00 5a 00 01 01 00 02 00 00 00 00 00 00";

/// The recorded state of a Space One with the bytes that a recording blanks as they are without a hearing test, and `ff` in byte 35 as the write sends it.
/// Both published states have another value there and are refused.
fn space_one_with_ff() -> String {
    let mut body = body_of(SPACE_ONE);
    for (from, last) in [(38, 47), (53, 62)] {
        body[from..last].fill(0xff);
        body[last] = 0;
    }
    let body: Vec<_> = body.iter().map(|b| format!("{b:02x}")).collect();
    format!("< 0101 {}", body.join(" "))
}

/// The recorded state of a Liberty 4 Pro with byte 66 as the write sends it. No published state has that: the recorded one has 0 and is refused.
fn liberty_4_pro_with_ff() -> String {
    let mut body = body_of(LIBERTY_4_PRO);
    body[66] = 0xff;
    let body: Vec<_> = body.iter().map(|b| format!("{b:02x}")).collect();
    format!("< 0101 {}", body.join(" "))
}

// observed, second hand: the body that a real Space One Pro took and the state after it, from the same file; and Rock of the vendor's app on a Liberty 4 Pro
// (core/data/a3954-eq-presets.json), with 0 where the state has 0, as its owner sent it.
#[tokio::test(start_paused = true)]
async fn an_equalizer_whose_write_carries_the_hearing_test() {
    let own = S::EqCustom([3, -3, 6, 0, -6, 2, 0, -2]);
    let sent = "fe fe 00 00 96 5a b4 78 3c 8c 78 64 78 00 00 00 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff 96 5a b4 78 3c 8c 78 64 78 00 00";
    let after = "fe fe 96 5a b4 78 3c 8c 78 64 78 00";
    let serial = SPACE_ONE_PRO_BEFORE.replace(
        "30 30 30 30 30 30 30 30 30 30 30 30 30 30 30 30",
        "33 30 36 32 30 30 30 30 30 30 30 30 30 30 30 30",
    );
    takes([0x30, 0x62], &serial, own, ("03 87", sent), (23, after)).await;

    // byte 66 as the write sends it: the recorded state has 0 there, and is refused (below)
    let state = liberty_4_pro_with_ff();
    let rock = "96 8c 6e 6e 82 96 a0 aa 78 00";
    let spaced = "96 00 8c 00 6e 00 6e 00 82 00 96 00 a0 00 aa 00 78 00 00 00";
    let test = vec!["00"; 45].join(" ");
    let sent = format!("11 00 00 00 {rock} {rock} ff ff 00 {test} {spaced} {spaced} 00 00");
    let after = format!("11 00 {rock}");
    let preset = S::EqPreset(EqPreset::Rock);
    takes([0x39, 0x54], &state, preset, ("03 87", &sent), (44, &after)).await;

    // HeadphoneCatalyst Sources/SoundcoreDriver.swift:141-152, 943c229
    let bass = "a0 96 82 78 78 78 78 78 78 00";
    let absent = "ff ff ff ff ff ff ff ff ff 00";
    let drc = "7b 7a 78 78 78 78 78 78 78 00";
    let sent = format!("7e 7e 00 00 {bass} ff ff 00 {absent} 00 00 00 00 00 {absent} {drc} 00");
    let after = format!("7e 7e {bass}");
    let state = space_one_with_ff();
    let preset = S::EqPreset(EqPreset::BassBooster);
    takes([0x30, 0x35], &state, preset, ("03 87", &sent), (23, &after)).await;
}

// our rules A2 and H1: earbuds in the case, spatial audio that the change would turn off, and a byte that it would change: nothing is sent, and the page has
// the reason.
#[tokio::test(start_paused = true)]
async fn an_equalizer_that_cannot_be_carried_back_whole_is_not_changed() {
    let liberty = liberty_4_pro_with_ff();
    let liberty = liberty.as_str();
    let space_one = space_one_with_ff();
    let space_one = space_one.as_str();
    for (code, capture, at, value, reason) in [
        (
            [0x39, 0x54],
            liberty,
            1,
            0,
            "take both earbuds out of the case",
        ),
        ([0x39, 0x54], liberty, 148, 1, "spatial audio is on"),
        (
            [0x39, 0x54],
            liberty,
            70,
            0x80,
            "this device reports HearID data",
        ),
        // as recorded: the write would send `ff` where the state has 0
        (
            [0x39, 0x54],
            LIBERTY_4_PRO,
            66,
            0,
            "this device reports HearID data",
        ),
        // as published, but for the value, which is fictional: the write would send `ff` there
        (
            [0x30, 0x35],
            space_one,
            35,
            0x1e,
            "this device reports HearID data",
        ),
        (
            [0x20, 0x2c],
            R60I,
            60,
            0xff,
            "this device reports HearID data",
        ),
        (
            [0x30, 0x62],
            SPACE_ONE_PRO,
            36,
            0xff,
            "this device reports HearID data",
        ),
    ] {
        let mut body = body_of(capture);
        body[at] = value;
        let state = frame_hex(0x0101, body);
        let text = format!("# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n");
        let mut h = start_model(row(code), &text, None).await;
        let s = h.until("the state", |s| s.firmware.value().is_some()).await;
        let shown = s.soundcore.as_ref().unwrap().reported_off.equalizer.clone();
        assert!(shown.is_some_and(|s| s.starts_with(reason)), "{at}");
        // it is still read
        let equalizer = &s.soundcore.as_ref().unwrap().equalizer;
        assert!(equalizer.value().is_some(), "{at}");
        let answer = h.set(Setting::Soundcore(S::EqPreset(EqPreset::Pop))).await;
        let Err(ApiError::NotSupported { reason: said }) = answer.await.unwrap() else {
            panic!("{at}: sent");
        };
        assert!(said.starts_with(reason), "{said}");
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// our rule A2: while HearID is on another curve plays than the preset, and no source shows what a change does then. The state is the recorded
// one of a Life Q30 with the switch of its hearing test on.
#[tokio::test(start_paused = true)]
async fn the_equalizer_is_not_changed_while_hear_id_is_on() {
    let mut body = body_of(LIFE_Q30);
    body[14] = 1;
    let state = frame_hex(0x0101, body);
    let text = format!("# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n");
    let mut h = start_model(row([0x30, 0x28]), &text, None).await;
    let s = h.until("the state", |s| s.firmware.value().is_some()).await;
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(
        r.equalizer.value().map(|w| *w.shown()),
        Some(EqState::HearId { .. })
    ));
    let reason = "HearID is on, and this app does not change the equalizer while it is";
    assert_eq!(r.reported_off.equalizer.as_deref(), Some(reason));
    assert_eq!(unsupported(&r.equalizer), None);
    let answer = h.set(Setting::Soundcore(S::EqPreset(EqPreset::Pop))).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported { reason })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: OpenSCQ30 a3949.rs (the commands and `r50i_set_eq_matches_soundcore_app` for Piano), b9d2bab, on the recorded
// state of an R50i; the states after are derived, with the changed bytes.
#[tokio::test(start_paused = true)]
async fn the_settings_of_the_r50i_are_confirmed_by_the_state() {
    const PIANO: &str = "0e 00 78 96 96 8c a0 aa 96 a0 78 00 77 7b 7a 78 7b 7c 78 7d 78 00";
    let touch = |press, side, action| S::Gesture {
        button: Button { press, side },
        action,
    };
    for (setting, command, body, at, reported) in [
        (S::Flag(Flag::GamingMode, true), "01 87", "01", 71, "01"),
        (S::Flag(Flag::TouchTone, true), "01 83", "01", 72, "01"),
        (
            S::EqPreset(EqPreset::Piano),
            "02 83",
            PIANO,
            32,
            "0e 00 78 96 96 8c a0 aa 96 a0 78 00",
        ),
        (
            touch(Press::Single, Side::Right, GestureAction::VolumeUp),
            "04 81",
            "01 02 f0",
            58,
            "f0",
        ),
        (
            touch(Press::Double, Side::Left, GestureAction::Next),
            "04 81",
            "00 00 63",
            60,
            "63",
        ),
        (
            touch(Press::Long, Side::Left, GestureAction::PlayPause),
            "04 81",
            "00 01 36",
            64,
            "36",
        ),
    ] {
        takes([0x39, 0x49], R50I, setting, (command, body), (at, reported)).await;
    }
}

// derived-upstream: OpenSCQ30 a3948.rs (`touch_tone`, `equalizer_with_drc_tws`, the buttons), b9d2bab, on the recorded state of
// an A20i (dc-protocol captures/a3948_24.56.txt); the states after are derived, with the changed bytes.
#[tokio::test(start_paused = true)]
async fn the_settings_of_the_a20i_are_confirmed_by_the_state() {
    const A20I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3948_24.56.txt");
    const PIANO: &str = "0e 00 78 96 96 8c a0 aa 96 a0 78 00 77 7b 7a 78 7b 7c 78 7d 78 00";
    let next = S::Gesture {
        button: Button {
            press: Press::Double,
            side: Side::Right,
        },
        action: GestureAction::Next,
    };
    for (setting, command, body, at, reported) in [
        (S::Flag(Flag::TouchTone, true), "01 83", "01", 72, "01"),
        (
            S::EqPreset(EqPreset::Piano),
            "02 83",
            PIANO,
            32,
            "0e 00 78 96 96 8c a0 aa 96 a0 78 00",
        ),
        (next, "04 81", "01 00 63", 62, "63"),
    ] {
        takes([0x39, 0x48], A20I, setting, (command, body), (at, reported)).await;
    }
}

// derived-doc: PairFree docs/soundcore/PROTOCOL.md L733-L739 (67877f4, read 2027-01-01) for the P31i's block of eight bytes, on its recorded
// state (dc-protocol captures/d1202_01.83.txt); the state after is derived, with the changed byte.
#[tokio::test(start_paused = true)]
async fn the_noise_control_of_a_p31i_is_confirmed_by_the_state() {
    const P31I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/d1202_01.83.txt");
    let normal = "02 50 00 00 00 00 00 00";
    let setting = S::Ambient(AmbientMode::Normal);
    takes(
        [0x12, 0x02],
        P31I,
        setting,
        ("06 81", normal),
        (119, normal),
    )
    .await;
}

// derived-upstream: OpenSCQ30 a3944.rs (`touch_tone`, the buttons), b9d2bab, on the recorded state of a Life P2 Mini (dc-protocol
// captures/a3944_02.27.txt); the states after are derived, with the changed bytes.
#[tokio::test(start_paused = true)]
async fn the_settings_of_the_p2_mini_are_confirmed_by_the_state() {
    const P2: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3944_02.27.txt");
    let next = S::Gesture {
        button: Button {
            press: Press::Double,
            side: Side::Left,
        },
        action: GestureAction::Next,
    };
    for (setting, command, body, at, reported) in [
        (S::Flag(Flag::TouchTone, false), "01 83", "00", 72, "00"),
        (next, "04 81", "00 00 63", 60, "63"),
    ] {
        takes([0x39, 0x44], P2, setting, (command, body), (at, reported)).await;
    }
}
