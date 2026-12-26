//! Every change that two sources open without a recording of the vendor's app, against the bytes of both sources, which were opened again at the line
//! for this test (2026-12-25). `OpenSCQ30` is commit b9d2bab; the other source of each is in `guard::MODEL_SENDS` and `guard::MODE_FIELDS`.
//! Nothing here is our own output: a body is copied from a frame a source has, or put together by hand from its list of bytes.

use super::super::eq::{EqChange, EqError, EqFormat, EqPreset, HearingBytes, HearingWrite};
use super::super::guard::Refusal;
use super::super::messages::{
    AmbientMode, GestureAction as A, MessageError, NcMode, Request, SoundModes,
    SoundcoreAutoPowerOff as Off, TransparencyMode, TransportMode,
};
use super::super::models::{
    Button, Flag, Press, SOUNDCORE_MODELS, Side, SoundcoreModel, SoundcoreModelId as M,
};

fn row(id: M) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn sent(id: M, request: &Request) -> (u16, Vec<u8>) {
    let frame = request
        .frame(row(id))
        .unwrap_or_else(|e| panic!("{id:?} {request:?}: {e}"));
    (frame.command, frame.body)
}

/// The bytes sent when `change` is made to a reported block.
fn modes(id: M, reported: &[u8], change: impl Fn(&mut SoundModes)) -> Vec<u8> {
    let (_, format) = row(id).layout.sound_modes.unwrap();
    let mut block = SoundModes::decode(reported, format).unwrap();
    change(&mut block);
    let (command, body) = sent(id, &Request::SetSoundModes(block));
    assert_eq!(command, 0x0681);
    body
}

const CANCEL: AmbientMode = AmbientMode::NoiseCancelling;
const HEAR: AmbientMode = AmbientMode::Transparency;
const NORMAL: AmbientMode = AmbientMode::Normal;

// observed, second hand: ncr/omarchy-headphones docs/captures/soundcore-liberty-5.txt:46, :52 and :58, beb14a2: each answered with 06 81 and read back
// with 06 01. OpenSCQ30 a3957/structures/sound_modes.rs:44-57 has the same seven bytes.
#[test]
fn the_mode_of_the_liberty_5() {
    let reported = [1, 0x50, 0, 0, 0, 0, 0];
    for (mode, body) in [
        (CANCEL, [0, 0x50, 0, 0, 0, 0, 0]),
        (NORMAL, [2, 0x50, 0, 0, 0, 0, 0]),
    ] {
        assert_eq!(modes(M::Liberty5, &reported, |m| m.ambient = mode), body);
    }
    let back = modes(M::Liberty5, &[0, 0x50, 0, 0, 0, 0, 0], |m| m.ambient = HEAR);
    assert_eq!(back, [1, 0x50, 0, 0, 0, 0, 0]);
}

// observed, second hand: soundcore-liberty5-windows docs/protocol-notes.md:19 and :43, 66b6848: 10 85 with 01 and 00, sent by the vendor's app and by
// the project, and heard. OpenSCQ30 a3957/modules/flag.rs has 10 85 too. 01 87 is another model's.
#[test]
fn gaming_mode_of_the_liberty_5() {
    for on in [true, false] {
        let request = Request::SetFlag(Flag::GamingMode, on);
        assert_eq!(sent(M::Liberty5, &request), (0x1085, vec![u8::from(on)]));
    }
}

// observed, second hand: ncr/omarchy-headphones PROTOCOL.md:1747-1761 and tests/pins/soundcore/space-2.json, beb14a2: an owner's Space 2 reports
// 01 1f ff 00 00 03 and takes the block back with another first byte. OpenSCQ30 d1402/structures.rs:60-69 sends the five other bytes back too.
#[test]
fn the_mode_of_the_space_2() {
    let body = modes(M::Space2, &[1, 0x1f, 0xff, 0, 0, 3], |m| m.ambient = CANCEL);
    assert_eq!(body, [0, 0x1f, 0xff, 0, 0, 3]);
    let body = modes(M::Space2, &[0, 0x5f, 0xff, 0, 0, 1], |m| m.ambient = NORMAL);
    assert_eq!(body, [2, 0x5f, 0xff, 0, 0, 1]);
}

// derived-upstream: SoundcoreManager soundcore-lib/src/devices/a3040/sound_mode_update_command.rs:46-51, 131ac40: 00 51 01 01 00 03, for a Space Q45 whose
// states its author recorded. OpenSCQ30 a3040/structures.rs:42-51 has the same order.
#[test]
fn the_mode_of_the_space_q45() {
    let body = modes(M::SpaceQ45, &[2, 0x51, 1, 1, 0, 3], |m| m.ambient = CANCEL);
    assert_eq!(body, [0, 0x51, 1, 1, 0, 3]);
}

// derived-upstream: HeadphoneCatalyst Sources/SoundcoreDriver.swift:105-129, 943c229 (mode, manual level and adaptive level, the mode again, the kind,
// wind, the transparency level), which its author confirmed on a real Space One; OpenSCQ30 a3035/structures.rs:42-51.
#[test]
fn the_noise_control_of_the_space_one() {
    let reported = [0, 0x51, 0, 0, 1, 5];
    let set = |change: &dyn Fn(&mut SoundModes)| modes(M::SpaceOne, &reported, change);
    assert_eq!(set(&|m| m.ambient = NORMAL), [2, 0x51, 2, 0, 1, 5]);
    assert_eq!(set(&|m| m.ambient = HEAR), [1, 0x51, 1, 0, 1, 5]);
    assert_eq!(
        set(&|m| m.nc_mode = Some(NcMode::Adaptive)),
        [0, 0x51, 0, 1, 1, 5]
    );
    assert_eq!(set(&|m| m.manual_level = Some(2)), [0, 0x21, 0, 0, 1, 5]);
}

// derived-upstream: Gadgetbridge SoundcoreProtocolImplV1.java:815-827 with the levels of SoundcoreEarbudsCoordinator.kt:301 (10, 20, 30) and the last byte of
// SoundcoreLibertyProtocol.java:15-17 (01), a96c488; OpenSCQ30 a3952/structures.rs:41-53 (mode, levels, transparency, kind, wind, unknown). The recorded state
// (captures/a3952_04.96.txt) ends in 01 too.
#[test]
fn the_noise_control_of_the_liberty_3_pro() {
    let reported = [2, 0x30, 0, 0, 1, 1];
    let set = |change: &dyn Fn(&mut SoundModes)| modes(M::Liberty3Pro, &reported, change);
    assert_eq!(set(&|m| m.ambient = CANCEL), [0, 0x30, 0, 0, 1, 1]);
    assert_eq!(set(&|m| m.manual_level = Some(1)), [2, 0x10, 0, 0, 1, 1]);
    assert_eq!(
        set(&|m| m.transparency = Some(TransparencyMode::Vocal)),
        [2, 0x30, 1, 0, 1, 1]
    );
    assert_eq!(
        set(&|m| m.nc_mode = Some(NcMode::Adaptive)),
        [2, 0x30, 0, 1, 1, 1]
    );
    assert_eq!(set(&|m| m.wind_noise = Some(false)), [2, 0x30, 0, 0, 0, 1]);
}

// observed, second hand: r60i-control docs/protocol.md:264-278 (the bytes) and :478 (each set and read back on a real R60i NC, the adaptive level as it was
// read), 2719f54; OpenSCQ30 d1202/structures.rs:31-46.
#[test]
fn the_noise_control_of_the_r60i_nc() {
    let reported = [0, 0x45, 0, 0, 0, 0, 0, 1];
    let set = |change: &dyn Fn(&mut SoundModes)| modes(M::R60iNc, &reported, change);
    assert_eq!(set(&|m| m.ambient = HEAR), [1, 0x45, 0, 0, 0, 0, 0, 1]);
    assert_eq!(
        set(&|m| m.manual_level = Some(1)),
        [0, 0x15, 0, 0, 0, 0, 0, 1]
    );
    assert_eq!(
        set(&|m| m.nc_mode = Some(NcMode::MultiScene)),
        [0, 0x45, 0, 2, 0, 0, 0, 1]
    );
    assert_eq!(
        set(&|m| m.transport = Some(TransportMode::Indoor)),
        [0, 0x45, 0, 0, 0, 0, 2, 1]
    );
    assert_eq!(
        set(&|m| m.transparency = Some(TransparencyMode::Vocal)),
        [0, 0x45, 1, 0, 0, 0, 0, 1]
    );
    assert_eq!(
        set(&|m| m.wind_noise = Some(true)),
        [0, 0x45, 0, 0, 1, 0, 0, 1]
    );
}

// observed, second hand: SoundCoreLifeP3 src/LifeP3Client.py:14-19, 1709b0b, frames recorded from the vendor's app with a Life P3; OpenSCQ30
// common/structures/sound_modes.rs:51-98 with a3933.rs:25-40; tuneport P3Controller.swift:354-361, 4a80140, sends the same four bytes to a real one.
#[test]
fn the_noise_control_of_the_life_p3() {
    let from =
        |reported: [u8; 4], change: &dyn Fn(&mut SoundModes)| modes(M::LifeP3, &reported, change);
    let kind = |k| move |m: &mut SoundModes| m.nc_mode = Some(k);
    assert_eq!(
        from([0, 1, 1, 0], &kind(NcMode::Transportation)),
        [0, 0, 1, 0]
    );
    assert_eq!(from([0, 0, 1, 0], &kind(NcMode::Outdoor)), [0, 1, 1, 0]);
    assert_eq!(from([0, 0, 1, 0], &kind(NcMode::Indoor)), [0, 2, 1, 0]);
    let fully = |m: &mut SoundModes| m.transparency = Some(TransparencyMode::Fully);
    let vocal = |m: &mut SoundModes| m.transparency = Some(TransparencyMode::Vocal);
    assert_eq!(from([1, 1, 1, 0], &fully), [1, 1, 0, 0]);
    assert_eq!(from([1, 1, 0, 0], &vocal), [1, 1, 1, 0]);
    assert_eq!(from([1, 1, 1, 0], &|m| m.ambient = NORMAL), [2, 1, 1, 0]);
}

// observed, second hand: SoundcoreDesktop SoundcoreAPI.py:115-125, afbcb0c, its author's Life Q30; OpenSCQ30 common/structures/sound_modes.rs:67-74.
#[test]
fn the_kinds_of_place_of_the_life_q30() {
    for (kind, byte) in [
        (NcMode::Transportation, 0),
        (NcMode::Outdoor, 1),
        (NcMode::Indoor, 2),
    ] {
        let before = [0, u8::from(byte == 0), 1, 0];
        let body = modes(M::LifeQ30, &before, |m| m.nc_mode = Some(kind));
        assert_eq!(body, [0, byte, 1, 0]);
    }
    // the kind with a level of its own is in OpenSCQ30 alone
    let (_, format) = row(M::LifeQ30).layout.sound_modes.unwrap();
    let own = SoundModes {
        nc_mode: Some(NcMode::Manual),
        ..SoundModes::decode(&[0, 0, 1, 0], format).unwrap()
    };
    let refused = Request::SetSoundModes(own).frame(row(M::LifeQ30));
    assert!(matches!(
        refused,
        Err(MessageError::Refused(Refusal::Disabled { .. }))
    ));
}

fn hex(text: &str) -> Vec<u8> {
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        panic!("{text}");
    };
    let byte = |pair: &[u8; 2]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16);
    pairs.iter().map(|pair| byte(pair).unwrap()).collect()
}

/// The bodies of the `02 83` frames that `SoundCoreLifeP3` recorded, `src/LifeP3Client.py:22-65`, 1709b0b.
const LIFE_P3_PRESETS: [&str; 22] = [
    "000078787878787878787800787878787878787878007878787878787878780078787878787878787800",
    "0200a0968278787878787800a09682787878787878007b7a78787878787878007b7a7878787878787800",
    "0100a0828c8ca0a0a08c7800a0828c8ca0a0a08c78007d767b787c7a7c7978007d767b787c7a7c797800",
    "0300505a6e78787878787800505a6e787878787878007576787878787878780075767878787878787800",
    "040096966464788c96a0780096966464788c96a078007a7c7477787a797d78007a7c7477787a797d7800",
    "05005a8ca0a0968c786478005a8ca0a0968c78647800747b7a7b797a78757800747b7a7b797a78757800",
    "06008c5a6e828c8c825a78008c5a6e828c8c825a78007c7378787a797b7378007c7378787a797b737800",
    "07008c8296968c64504678008c8296968c64504678007a777b797b76767378007a777b797b7676737800",
    "0800968c648c828c96967800968c648c828c969678007a7b737d777a7a7b78007a7b737d777a7a7b7800",
    "090064646e7878786464780064646e787878646478007677777878797676780076777778787976767800",
    "0a008c966e6e8c6e8c9678008c966e6e8c6e8c967800797c76767d747b7b7800797c76767d747b7b7800",
    "0b008c8c6464788c96a078008c8c6464788c96a07800797b7577787a797d7800797b7577787a797d7800",
    "0c0078786464647896aa780078786464647896aa78007879767776787a7e78007879767776787a7e7800",
    "0d006e8ca09678648c8278006e8ca09678648c827800767a7b7a78747c787800767a7b7a78747c787800",
    "0e007896968ca0aa96a078007896968ca0aa96a07800777b7a787b7c787d7800777b7a787b7c787d7800",
    "0f006e829696826e645a78006e829696826e645a780077797a7a79777775780077797a7a797777757800",
    "1000b48c64648c9696a07800b48c64648c9696a078007e7976757b7a797d78007e7976757b7a797d7800",
    "1100968c6e6e829696967800968c6e6e8296969678007a7a7677787b7a7b78007a7a7677787b7a7b7800",
    "1200a0968278645a50507800a0968278645a505078007b7a78797676757478007b7a7879767675747800",
    "13005a64828c8c82785a78005a64828c8c82785a780076767a797a787974780076767a797a7879747800",
    "14006464646e828c8ca078006464646e828c8ca0780076777777797a787d780076777777797a787d7800",
    "1500787878645a50503c7800787878645a50503c78007878797677757771780078787976777577717800",
];

/// The bodies of the `02 81` frames of `SoundcoreDesktop`, `SoundcoreAPI.py:16-37`, afbcb0c.
const LIFE_Q30_PRESETS: [&str; 22] = [
    "00007878787878787878",
    "0100a0828c8ca0a0a08c",
    "0200a096827878787878",
    "0300505a6e7878787878",
    "040096966464788c96a0",
    "05005a8ca0a0968c7864",
    "06008c5a6e828c8c825a",
    "07008c8296968c645046",
    "0800968c648c828c9696",
    "090064646e7878786464",
    "0a008c966e6e8c6e8c96",
    "0b008c8c6464788c96a0",
    "0c0078786464647896aa",
    "0d006e8ca09678648c82",
    "0e007896968ca0aa96a0",
    "0f006e829696826e645a",
    "1000b48c64648c9696a0",
    "1100968c6e6e82969696",
    "1200a0968278645a5050",
    "13005a64828c8c82785a",
    "14006464646e828c8ca0",
    "1500787878645a50503c",
];

// observed, second hand: the frames above; for the Life P3 also tuneport Tests/main.swift:179-187, 4a80140: a custom curve a real one took and played.
// derived-upstream: the curves of OpenSCQ30 common/modules/equalizer.rs:106-260. Rock is +3, +3 dB at its end in both lists here and +4, +5 dB in
// OpenSCQ30, so it is not set.
#[test]
fn the_presets_of_the_life_p3_and_the_life_q30() {
    for (id, command, bodies) in [
        (M::LifeP3, 0x0283, &LIFE_P3_PRESETS),
        (M::LifeQ30, 0x0281, &LIFE_Q30_PRESETS),
    ] {
        for text in bodies {
            let body = hex(text);
            let preset = EqPreset::from_id(u16::from_le_bytes([body[0], body[1]]));
            let request = Request::SetEqualizerDrc(EqChange::Preset(preset));
            if preset == EqPreset::Rock {
                assert!(request.frame(row(id)).is_err());
            } else {
                assert_eq!(sent(id, &request), (command, body), "{id:?} {preset:?}");
            }
        }
    }
}

// derived-upstream: SoundcoreDesktop SoundcoreAPI.py:159-176, afbcb0c (`fe fe`, then a band as ten times its decibels and 120); OpenSCQ30
// common/packet/outbound/set_equalizer.rs:3-26. observed, second hand: tuneport Tests/main.swift:179-187, 4a80140: a curve of +10 and -10 dB with the
// compressed bands a real Life P3 played. Our page stops at 6 dB, so that one is compared without a request.
#[test]
fn an_own_curve_of_the_life_q30_and_the_life_p3() {
    let own = Request::SetEqualizerDrc(EqChange::Custom([6, -6, 0, 1, -1, 2, 3, -4]));
    let bands = hex("b43c7882 6e8c9650".replace(' ', "").as_str());
    let (command, body) = sent(M::LifeQ30, &own);
    assert_eq!((command, &body[..2]), (0x0281, &[0xfe, 0xfe][..]));
    assert_eq!(body[2..], bands);
    let (command, body) = sent(M::LifeP3, &own);
    assert_eq!((command, body.len()), (0x0283, 42));
    assert_eq!((&body[2..10], &body[12..20]), (&bands[..], &bands[..]));
    let played: [u8; 10] = hex("dcdc7878141414147878").try_into().unwrap();
    let compressed = hex("7e83717f6d74716e7800");
    assert_eq!(EqFormat::body(0xfefe, &played)[12..], compressed);
}

// observed, second hand: SoundcoreNext .scratch/a3954-settings/issues/04-live-acceptance.md:45-57, c1bf3e6, with the bodies of
// core/crates/models/src/lib.rs (A3954SettingCommand::body): each set, read back and restored on a real one; OpenSCQ30 a3954.rs:72-79.
#[test]
fn the_settings_of_the_liberty_4_pro() {
    for on in [true, false] {
        let flag = |f| sent(M::Liberty4Pro, &Request::SetFlag(f, on));
        assert_eq!(flag(Flag::LowBatteryPrompt), (0x1082, vec![u8::from(on)]));
        assert_eq!(flag(Flag::AutoPlayPause), (0x0181, vec![u8::from(on)]));
        let body = modes(M::Liberty4Pro, &[2, 6, 0, u8::from(!on), 0xff], |m| {
            m.wind_noise = Some(on);
        });
        assert_eq!(body, [2, 6, 0, u8::from(on), 0xff]);
    }
    let off = |v| sent(M::Liberty4Pro, &Request::SetAutoPowerOff(v));
    assert_eq!(off(Off::Minutes(30)), (0x0186, vec![1, 2]));
    assert_eq!(off(Off::Off), (0x0186, vec![0, 2]));
    // the command for sound leak compensation differs between the two
    assert!(
        Request::SetFlag(Flag::SoundLeakCompensation, true)
            .frame(row(M::Liberty4Pro))
            .is_err()
    );
}

// observed, second hand: SoundcoreNext .scratch/windows-complete/issues/05-live-acceptance.md:111-118, c1bf3e6 (moved and restored by its index on a real
// one), with the body of SettingCommand::AutoPowerOff; OpenSCQ30 a3062.rs:51-53. observed, second hand: r60i-control docs/protocol.md:482; d1202.rs:68-70.
// derived-upstream: Gadgetbridge SoundcoreProtocolImplV1.java:708-718, a96c488; OpenSCQ30 a3968.rs:56 and a3876.rs:69-71.
#[test]
fn the_automatic_power_off_of_the_others() {
    for (id, minutes, off) in [
        (M::SpaceOnePro, [30, 60, 90, 120], 0),
        (M::R60iNc, [10, 20, 30, 60], 0),
        (M::SportX20, [10, 20, 30, 60], 3),
        (M::V20i, [10, 20, 30, 60], 3),
    ] {
        for (index, m) in (0u8..).zip(minutes) {
            assert_eq!(
                sent(id, &Request::SetAutoPowerOff(Off::Minutes(m))),
                (0x0186, vec![1, index]),
                "{id:?}"
            );
        }
        assert_eq!(
            sent(id, &Request::SetAutoPowerOff(Off::Off)),
            (0x0186, vec![0, off]),
            "{id:?}"
        );
    }
}

// derived-upstream: Gadgetbridge SoundcoreProtocolImplV1.java:73-84 and :141-152 with the settings each coordinator lists, a96c488; OpenSCQ30
// common/packet/outbound.rs:43-52 with a3952.rs:54-56, a3968.rs:57-58 and a3876.rs:73. observed, second hand: r60i-control docs/protocol.md:483.
#[test]
fn the_switches_of_the_others() {
    for (id, flag, command) in [
        (M::Liberty3Pro, Flag::TouchTone, 0x0183),
        (M::Liberty3Pro, Flag::AutoPlayPause, 0x0181),
        (M::Liberty3Pro, Flag::WearingTone, 0x018C),
        (M::SportX20, Flag::SurroundSound, 0x0286),
        (M::SportX20, Flag::TouchTone, 0x0183),
        (M::V20i, Flag::GamingMode, 0x0187),
        (M::R60iNc, Flag::TouchTone, 0x0183),
        (M::R60iNc, Flag::LowBatteryPrompt, 0x1082),
    ] {
        for on in [true, false] {
            assert_eq!(
                sent(id, &Request::SetFlag(flag, on)),
                (command, vec![u8::from(on)]),
                "{id:?} {flag:?}"
            );
        }
    }
}

// derived-upstream: Gadgetbridge SoundcoreProtocolImplV1.java:192-209, :238-246 and :756-758 (side, press, action) with TapFunction of
// SoundcoreEarbudsCoordinator.kt:165-173, a96c488; OpenSCQ30 common/packet/outbound/set_button_configuration.rs:14-28 with the lists of a3952.rs:230-277,
// a3968.rs:72-120, a3876.rs:90-190 and d1202.rs:93-151. The high half of the action, which is for one earbud alone, goes back as it was, as OpenSCQ30
// and r60i-control (docs/protocol.md:561-564 and :481) do; Gadgetbridge writes a fixed one.
#[test]
fn the_touch_controls_of_the_others() {
    let all = [
        A::VolumeUp,
        A::VolumeDown,
        A::Previous,
        A::Next,
        A::NoiseControl,
        A::VoiceAssistant,
        A::PlayPause,
        A::NoAction,
    ];
    let bytes = [0u8, 1, 2, 3, 4, 5, 6, 0x0f];
    for id in [M::Liberty3Pro, M::SportX20, M::V20i, M::R60iNc] {
        for button in row(id).button_order {
            let Button { press, side } = *button;
            for (action, byte) in all.into_iter().zip(bytes) {
                let request = Request::SetGesture {
                    button: *button,
                    action,
                    current_raw: 0x6f,
                };
                let single = press == Press::Single && id != M::Liberty3Pro;
                // no list of either source has it
                let closed = (action == A::NoiseControl && (single || id == M::V20i))
                    || (action == A::VoiceAssistant && single);
                let label = format!("{id:?} {press:?} {action:?}");
                if closed {
                    assert!(request.frame(row(id)).is_err(), "{label}");
                    continue;
                }
                let press = match press {
                    Press::Single => 2,
                    Press::Double => 0,
                    Press::Long => 1,
                    Press::Triple => 5,
                };
                let side = u8::from(side == Side::Right);
                assert_eq!(
                    sent(id, &request),
                    (0x0481, vec![side, press, 0x60 | byte]),
                    "{label}"
                );
            }
        }
    }
}

/// The equalizer write a state allows: the body, or why there is none.
fn carried(id: M, state: &[u8], change: EqChange) -> Result<Vec<u8>, EqError> {
    let (at, layout) = row(id).layout.equalizer.unwrap();
    let hearing = layout.decode(&state[at..]).unwrap().hearing().unwrap();
    let request = Request::SetEqualizerWithHearing { change, hearing };
    match request.frame(row(id)) {
        Ok(frame) => {
            assert_eq!(frame.command, 0x0387);
            Ok(frame.body)
        }
        Err(MessageError::Equalizer(error)) => Err(error),
        Err(other) => panic!("{other:?}"),
    }
}

fn captured(text: &str) -> Vec<u8> {
    let line = text.lines().find(|l| l.starts_with("< 0101 ")).unwrap();
    hex(&line[7..].replace(' ', ""))
}

const fn preset(preset: EqPreset) -> EqChange {
    EqChange::Preset(preset)
}

// observed, second hand: SoundcoreNext core/data/a3954-eq-presets.json, c1bf3e6: two bodies of the vendor's app to a Liberty 4 Pro, firmware 04.29. The
// recorded state (captures/a3954_04.29.txt) has 0 where the app wrote `ff`: its bytes go back as they were read, which the owner of that project
// did on the same earbuds (.scratch/a3954-settings/issues/04-live-acceptance.md:49-51 and 05-review.md:105-110).
#[test]
fn the_equalizer_of_the_liberty_4_pro() {
    let recorded = captured(include_str!("a3954_04.29.txt"));
    // the write sends `ff` in byte 66, and no source says what a real one reports there after it: refused
    assert_eq!(recorded[66], 0);
    assert_eq!(
        carried(M::Liberty4Pro, &recorded, preset(EqPreset::Rock)),
        Err(EqError::HearingTest)
    );
    let mut zero = recorded;
    zero[66] = 0xff;
    let mut written = zero.clone();
    for (at, len) in [(68, 9), (78, 9), (93, 9), (103, 9)] {
        written[at..at + len].fill(0xff);
    }
    for (change, body) in [
        (
            EqPreset::Rock,
            "11000000968c6e6e8296a0aa7800968c6e6e8296a0aa7800ffff00ffffffffffffffffff00ffffffffffffffffff000000000000ffffffffffffffffff00ffffffffffffffffff0096008c006e006e0082009600a000aa007800000096008c006e006e0082009600a000aa00780000000000",
        ),
        (
            EqPreset::SoundcoreSignature,
            "000000007878787878787878780078787878787878787800ffff00ffffffffffffffffff00ffffffffffffffffff000000000000ffffffffffffffffff00ffffffffffffffffff00780078007800780078007800780078007800000078007800780078007800780078007800780000000000",
        ),
    ] {
        let mut body = hex(body);
        assert_eq!(
            carried(M::Liberty4Pro, &written, preset(change)),
            Ok(body.clone())
        );
        body[27..72].fill(0);
        assert_eq!(carried(M::Liberty4Pro, &zero, preset(change)), Ok(body));
    }
}

// A Space One Pro, firmware 04.39, before a write (SoundcoreNext core/data/a3062-eq-custom.json, c1bf3e6; its serial number is zeros there).
const SPACE_ONE_PRO: &str = "05ff30342e3339303030303030303030303030303030300000787878787878787878001e0000ffffffffffffffffffff0000000000ffffffffffffffffffff000004040f0302510101000532010000010101005a0001010002000000000000";

// observed, second hand: the same file: the body the headphones took, and the state after it. In OpenSCQ30 (a3062/packets/outbound.rs:24-60) an own curve ends in
// 120 and not in 0; the real one decides.
#[test]
fn the_equalizer_of_the_space_one_pro() {
    let own = EqChange::Custom([3, -3, 6, 0, -6, 2, 0, -2]);
    let before = hex(SPACE_ONE_PRO);
    let body = carried(M::SpaceOnePro, &before, own).unwrap();
    assert_eq!(
        body,
        hex(
            "fefe0000965ab4783c8c78647800000000ffffffffffffffffffff0000000000ffffffffffffffffffff965ab4783c8c7864780000"
        )
    );
    let mut after = before;
    after[23..25].copy_from_slice(&body[..2]);
    after[25..35].copy_from_slice(&body[4..14]);
    assert_eq!(
        after,
        hex(
            "05ff30342e333930303030303030303030303030303030fefe965ab4783c8c786478001e0000ffffffffffffffffffff0000000000ffffffffffffffffffff000004040f0302510101000532010000010101005a0001010002000000000000"
        )
    );
}

// The state of a Space One without a hearing test: the recorded one (captures/a3035_06.90.txt) with the bytes that a recording blanks as OpenSCQ30's
// tests have them (a3035.rs, b9d2bab).
fn space_one() -> Vec<u8> {
    let mut state = captured(include_str!("a3035_06.90.txt"));
    state[36] = 0xff;
    for (from, last) in [(38, 47), (53, 62)] {
        state[from..last].fill(0xff);
        state[last] = 0;
    }
    state
}

// derived-upstream: HeadphoneCatalyst Sources/SoundcoreDriver.swift:141-152, 943c229 (presets chosen on a real Space One, firmware 05.94), and OpenSCQ30
// a3035/packets/outbound.rs:24-88, b9d2bab. The compressed bands are those of the recorded writes of the other models.
#[test]
fn the_equalizer_of_the_space_one() {
    let body = carried(M::SpaceOne, &space_one(), preset(EqPreset::BassBooster)).unwrap();
    let start =
        hex("7e7e0000a0968278787878787800ffff00ffffffffffffffffff000000000000ffffffffffffffffff00");
    assert_eq!(body[..42], start);
    let curve = <[u8; 10]>::try_from(&start[4..14]).unwrap();
    assert_eq!(body[42..52], EqFormat::body(0, &curve)[12..]);
    assert_eq!(body[52..], [0]);
    // the state in OpenSCQ30's a3035.rs differs from this one in byte 35, and no source says what the byte is after the write: refused. The value here is
    // fictional, because the byte may be personal
    let mut published = space_one();
    published[35] = 0x1e;
    assert_eq!(
        carried(M::SpaceOne, &published, preset(EqPreset::BassBooster)),
        Err(EqError::HearingTest)
    );
    let own = Request::SetEqualizerWithHearing {
        change: EqChange::Custom([0; 8]),
        hearing: HearingBytes::untested(&HearingWrite::SPACE_ONE),
    };
    assert!(own.frame(row(M::SpaceOne)).is_err());
}

// observed, second hand: r60i-control docs/protocol.md:423-444 and :479, 2719f54 (set on a real R60i NC, `ff` in the hearing test sent back as `ff`); OpenSCQ30
// d1202/packets/outbound.rs:19-99, b9d2bab. The recorded state has `ff` in byte 60, which the write would make 0 (:259-261): refused.
#[test]
fn the_equalizer_of_the_r60i_nc() {
    let recorded = captured(include_str!("d1202c_04.89.txt"));
    let acoustic = preset(EqPreset::Acoustic);
    assert_eq!(
        carried(M::R60iNc, &recorded, acoustic),
        Err(EqError::HearingTest)
    );
    let mut state = recorded;
    state[60] = 0;
    for (at, byte) in [(82, 0xff), (86, 0xff)] {
        state[at] = byte;
    }
    let curve = hex("a0828c8ca0a0a08c7800");
    let spaced: Vec<u8> = curve.iter().flat_map(|b| [*b, 0]).collect();
    let want = [
        &[1, 0, 0, 0][..],
        &curve,
        &curve,
        &[0, 0],
        &state[61..107],
        &spaced,
        &spaced,
        &[0, 0],
    ]
    .concat();
    assert_eq!(want.len(), 114);
    assert_eq!(carried(M::R60iNc, &state, acoustic), Ok(want));
}

// our rule (docs/soundcore-id-audit.md, "The equalizer that carries HearID"): between two writes on one state nothing differs but the preset and the bands, every
// HearID byte goes back as read, and a state with another byte anywhere from the end of the curves to the genre is not written to. The one exception is
// byte 35 of the Space One Pro, which a real one kept through such a write (`SPACE_ONE_PRO`, SoundcoreNext a3062-eq-custom.json, c1bf3e6).
#[test]
fn nothing_but_the_bands_differs_and_no_hearing_test_is_written_over() {
    let mut r60i = captured(include_str!("d1202c_04.89.txt"));
    r60i[60] = 0;
    let mut liberty = captured(include_str!("a3954_04.29.txt"));
    liberty[66] = 0xff;
    for (id, state, channels) in [
        (M::SpaceA40, captured(include_str!("a3936_06.43.txt")), 2),
        (M::Liberty4Pro, liberty, 2),
        (M::R60iNc, r60i, 2),
        (M::SpaceOnePro, hex(SPACE_ONE_PRO), 1),
        (M::SpaceOne, space_one(), 1),
    ] {
        let (at, _) = row(id).layout.equalizer.unwrap();
        // from the byte before the switch to the genre
        let test = at + if channels == 2 { 22 } else { 13 };
        let genre = test + 7 + 20 * channels;
        let one = carried(id, &state, preset(EqPreset::Pop)).unwrap();
        let other = carried(id, &state, preset(EqPreset::Jazz)).unwrap();
        let first = 4 + 10 * channels;
        let last = first + 2 + 6 + 20 * channels;
        assert_eq!(one[2..4], state[genre..genre + 2], "{id:?}");
        assert_eq!(one[first + 2..last], state[test + 1..genre], "{id:?}");
        assert_eq!(one[first..last], other[first..last], "{id:?}");
        for changed in at + 2 + 10 * channels..genre + 2 {
            let mut state = state.clone();
            state[changed] ^= 0x01;
            let want = if (id, changed) == (M::SpaceOnePro, 35) {
                Ok(one.clone())
            } else {
                Err(EqError::HearingTest)
            };
            let got = carried(id, &state, preset(EqPreset::Pop));
            assert_eq!(got, want, "{id:?} {changed}");
        }
    }
}

// derived-upstream, of the vendor's app 6.4.0: OpenSCQ30 a3953/structures.rs:14-46 (A3953CmdService.G1) and a3953.rs:30-84 (CmmBtCmdService.t2,
// BaseControllerSelectVM.sendClickTypeCmd; each press run on a real Liberty 4, 2026-09-14), b9d2bab. The block is that of captures/a3953_03.23.txt.
#[test]
fn wind_noise_and_the_touch_controls_of_the_liberty_4() {
    let reported = [2, 0x30, 0, 0, 1, 1];
    let set = |on| modes(M::Liberty4, &reported, |m| m.wind_noise = Some(on));
    assert_eq!(set(false), [2, 0x30, 0, 0, 0, 1]);
    for (press, id) in [(Press::Single, 2), (Press::Double, 0), (Press::Triple, 5)] {
        for side in [Side::Left, Side::Right] {
            let request = Request::SetGesture {
                button: Button { press, side },
                action: A::NoiseControl,
                current_raw: 0x36,
            };
            let side = u8::from(side == Side::Right);
            assert_eq!(sent(M::Liberty4, &request), (0x0481, vec![side, id, 0x34]));
        }
    }
}
