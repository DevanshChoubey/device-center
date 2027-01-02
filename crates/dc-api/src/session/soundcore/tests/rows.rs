//! What the model table decides in the session: a row that says less shows less, never a guess.

use dc_core::Freshness;
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    CycleSet, Message, NcMode, SoundcoreAutoPowerOff, State, TransparencyMode, TransportMode,
    decode,
};
use dc_protocol::soundcore::models::{Flag, StateLayout};

use super::*;
use crate::session::soundcore::values::apply_state;
use crate::soundcore::{SoundcoreSetting, parts};

/// The state in `body`, read with `model`.
fn decoded(model: &SoundcoreModel, body: Vec<u8>) -> State {
    let frame = Frame {
        command: 0x0101,
        body,
    };
    let Ok(Message::State(state)) = decode(&frame, model) else {
        panic!("not a state");
    };
    *state
}

/// The fictional state of `STATE`, applied with `model`.
fn applied(model: &SoundcoreModel) -> DeviceSnapshot {
    applied_body(model, state_body())
}

pub(super) fn applied_body(model: &SoundcoreModel, body: Vec<u8>) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(liberty().name),
        Some(dc_core::DeviceClass::Earbuds),
    );
    soundcore_unreadable(&mut s, model, &ReadError::NotReadYet);
    apply_state(
        &mut s,
        model,
        &decoded(model, body),
        Freshness::Snapshot { read_at: ms(1) },
    );
    s
}

pub(super) fn low_battery(s: &DeviceSnapshot) -> &Reading<WriteState<bool>> {
    let flags = &s.soundcore.as_ref().unwrap().flags;
    &flags
        .iter()
        .find(|f| f.flag == Flag::LowBatteryPrompt)
        .unwrap()
        .reading
}

// our rule A1: the byte says "on" (the body of `STATE`), but a row with no firmware data does not
// know whether this firmware has the setting, so it is not shown as on. An empty list is a
// firmware that has it nowhere.
#[test]
fn missing_firmware_data_never_shows_the_low_battery_prompt() {
    assert_eq!(
        low_battery(&applied(liberty())),
        &confirmed(true, snapshot_at(1))
    );
    let unknown = SoundcoreModel {
        low_battery_firmware: None,
        ..*liberty()
    };
    assert_eq!(
        low_battery(&applied(&unknown)),
        &Reading::Unsupported {
            reason: "it is not known which firmware of this model has this setting".to_owned()
        }
    );
    let nowhere = SoundcoreModel {
        low_battery_firmware: Some(&[]),
        ..*liberty()
    };
    assert!(matches!(
        low_battery(&applied(&nowhere)),
        Reading::Unsupported { .. }
    ));
}

// our rule A1: a model without a case battery has no case part, and a value its layout lacks is
// "not available", not a zero.
#[test]
fn a_value_the_layout_lacks_is_not_available() {
    let model = SoundcoreModel {
        layout: StateLayout {
            case_battery: None,
            limit_volume: None,
            auto_power_off: None,
            ambient_cycle: None,
            flags: &[],
            ..liberty().layout
        },
        ..*liberty()
    };
    assert_eq!(parts(&model), [Part::Left, Part::Right]);
    let s = applied(&model);
    assert_eq!(part_battery(&s, Part::Case), None);
    let r = s.soundcore.as_ref().unwrap();
    let reason = || "not available on Liberty 4 NC".to_owned();
    assert_eq!(r.volume_limit, Reading::Unsupported { reason: reason() });
    assert_eq!(r.auto_power_off, Reading::Unsupported { reason: reason() });
    assert_eq!(r.cycle, Reading::Unsupported { reason: reason() });
    assert_eq!(r.flags, Vec::new());
}

/// The state a user of a model posted, from the protocol crate's committed captures, as a frame.
fn captured(text: &str) -> String {
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap();
    frame_hex(0x0101, bytes_of(line))
}

pub(super) fn row(code: [u8; 2]) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.code == code).unwrap()
}

pub(super) fn unsupported<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// Whether the state has been read at this time: the firmware, or the right earbud's battery for a model
/// that does not give its firmware there.
fn read_at(s: &DeviceSnapshot, at: Freshness) -> bool {
    matches!(&s.firmware, Reading::Value { freshness, .. } if *freshness == at)
        || matches!(part_battery(s, Part::Right), Some(Reading::Value { freshness, .. }) if *freshness == at)
}

/// Why a part of noise control is shown and not changed.
const ONE_SOURCE: &str = "not confirmed on this model yet, so Device Center only shows it";

/// The settings [`read_session`] tries on every model: each kind of command and each part of noise control.
const TRIED: [SoundcoreSetting; 13] = [
    SoundcoreSetting::Flag(Flag::TouchTone, true),
    SoundcoreSetting::Flag(Flag::GamingMode, true),
    SoundcoreSetting::Flag(Flag::SurroundSound, true),
    SoundcoreSetting::Flag(Flag::LowBatteryPrompt, true),
    SoundcoreSetting::AutoPowerOff(SoundcoreAutoPowerOff::Off),
    SoundcoreSetting::NcMode(NcMode::Manual),
    SoundcoreSetting::ManualLevel(1),
    SoundcoreSetting::Transparency(TransparencyMode::Fully),
    SoundcoreSetting::Transport(TransportMode::Outdoor),
    SoundcoreSetting::WindNoise(true),
    SoundcoreSetting::EqPreset(EqPreset::Pop),
    SoundcoreSetting::EqCustom([0; 8]),
    SoundcoreSetting::NoiseCycle(CycleSet {
        noise_cancelling: true,
        transparency: true,
        normal: false,
    }),
];

/// The settings of [`TRIED`] that a model takes on the word of two sources without a recording of the vendor's app, written out here
/// (docs/soundcore-id-audit.md, "Changes opened under the rule of two sources"). `opened.rs` writes and confirms them. A prompt or a type that its
/// recorded firmware or mode does not take is not here.
fn opened(name: &str) -> Option<&'static [usize]> {
    // the places in `TRIED`
    const TONE: usize = 0;
    const GAMING: usize = 1;
    const SURROUND: usize = 2;
    const PROMPT: usize = 3;
    const OFF: usize = 4;
    const TYPE: usize = 5;
    const LEVEL: usize = 6;
    const KIND: usize = 7;
    const WIND: usize = 9;
    const PRESET: usize = 10;
    const CURVE: usize = 11;
    Some(match name {
        "Space 2" | "Space Q45" | "Life Tune" => &[],
        "Liberty 4" => &[WIND],
        "Liberty 5" => &[GAMING],
        "Liberty 4 Pro" => &[PROMPT, OFF, WIND],
        "Space One Pro" => &[OFF],
        "Liberty 3 Pro" => &[TONE, KIND],
        "Sport X20" => &[TONE, SURROUND, OFF],
        "V20i" => &[GAMING, OFF],
        "R60i NC" => &[TONE, OFF, TYPE, LEVEL, KIND, WIND],
        "Space One" => &[TYPE, LEVEL],
        "Life P3" => &[KIND, PRESET, CURVE],
        "Life Q30 / Q30" => &[PRESET, CURVE],
        // the curve of their own is refused: they have none
        "P20i / P25i / R50i" => &[TONE, GAMING, PRESET],
        "A20i" => &[TONE, PRESET, CURVE],
        "P31i" => &[TYPE, LEVEL, WIND],
        _ => return None,
    })
}

/// What each other model answers to [`TRIED`], written out here. `None` is a setting it takes, which `recorded.rs` writes and confirms.
fn refusal_of(model: &SoundcoreModel, setting: SoundcoreSetting) -> Option<ApiError> {
    use SoundcoreSetting as S;
    const NO_COMMAND: &str = "not confirmed on this model yet, so Device Center only shows it";
    // the recording (a3936_06.43.txt) has 02 86 on the Space A40
    const NOT_YET: &str = "this app does not read or change this setting on this model yet";
    let lacks = |feature| {
        Some(ApiError::FeatureNotOnModel {
            feature,
            model: model.name,
        })
    };
    let reason = match (model.name, setting) {
        ("Space A40", S::Flag(Flag::TouchTone | Flag::GamingMode, _))
        | (
            "P30i / R50i NC",
            S::Flag(Flag::TouchTone | Flag::SurroundSound | Flag::GamingMode, _),
        ) => return None,
        ("Space A40", S::Flag(Flag::SurroundSound, _)) => NOT_YET,
        // what its reading says on firmware 01.64 (`the_low_battery_prompt_is_refused_for_the_reason_it_is_not_shown`)
        ("P30i / R50i NC" | "P40i", S::Flag(Flag::LowBatteryPrompt, _)) => {
            "it is not known which firmware of this model has this setting"
        }
        // no source has these on the model (docs/soundcore-id-audit.md, "Settings that can be changed")
        // the P40i has this byte, which nothing confirms for a change
        ("P40i", S::Flag(Flag::TouchTone, _)) => ONE_SOURCE,
        ("Space A40" | "P30i / R50i NC" | "Q20i" | "P40i", S::Flag(..)) => return lacks("setting"),
        ("Space A40", S::AutoPowerOff(_) | S::NoiseCycle(_)) => NO_COMMAND,
        ("Space A40", S::Transport(_)) => return lacks("transport mode"),
        // the state these tests read, a3936_05.33.txt, has 0 where the recorded earbuds have ff (`recorded.rs` has their writes)
        ("Space A40", S::EqPreset(_) | S::EqCustom(_)) => {
            "this device reports HearID data, and it is not known how to send that back, so this app does not change its \
             equalizer: that could damage a hearing profile"
        }
        ("Space A40", _) | ("Q20i", S::WindNoise(_)) => ONE_SOURCE,
        ("P30i / R50i NC", S::Transparency(_)) => {
            return lacks("transparency mode");
        }
        // the sources read bytes 1 to 3 in two ways, so they are carried (docs/soundcore-id-audit.md)
        ("Q20i", S::NcMode(_) | S::ManualLevel(_) | S::Transparency(_) | S::Transport(_)) => {
            "this app cannot read this part of the noise control of this model yet"
        }
        // its readings say "not available on Q20i": no source has them on this model
        ("Q20i", S::AutoPowerOff(_)) => return lacks("auto power off"),
        ("Q20i", S::NoiseCycle(_)) => return lacks("noise control cycle"),
        ("P30i / R50i NC" | "Q20i", _) => return None,
        // its one change is the immersive experience (`immersive.rs`); the sources do not have these on it
        ("P40i", _) => ONE_SOURCE,
        _ => "Device Center only shows the settings of this model",
    };
    Some(ApiError::NotSupported { reason })
}

/// A session with a model that is asked for its state alone: the state is asked for once and shown, a setting the model does not take is
/// refused before anything is sent, a refresh asks for the state alone, and 10 quiet minutes ask for
/// nothing and end in no verdict. An extra frame would be a mismatch.
pub(super) async fn read_session(model: &'static SoundcoreModel, capture: &str) -> DeviceSnapshot {
    // On the heap: a snapshot holds the readings of every brand, and this future several of them.
    Box::pin(whole_session(model, capture)).await
}

async fn whole_session(model: &'static SoundcoreModel, capture: &str) -> DeviceSnapshot {
    let state = captured(capture);
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n\
         5000 out {OUT_STATE}\n5040 in {state}\n"
    );
    let mut h = start_model(model, &text, None).await;
    let s = h.until("the state", |s| read_at(s, snapshot_at(140))).await;
    for (i, setting) in TRIED.into_iter().enumerate() {
        if let Some(taken) = opened(model.name) {
            if !taken.contains(&i) {
                let answer = h.set(Setting::Soundcore(setting)).await.await.unwrap();
                let refused = matches!(
                    answer,
                    Err(ApiError::NotSupported { .. } | ApiError::FeatureNotOnModel { .. })
                );
                assert!(refused, "{} {setting:?}: {answer:?}", model.name);
            }
            continue;
        }
        let Some(refused) = refusal_of(model, setting) else {
            continue;
        };
        let reply = h.set(Setting::Soundcore(setting)).await;
        assert_eq!(
            reply.await.unwrap(),
            Err(refused),
            "{} {setting:?}",
            model.name
        );
    }
    assert_eq!(*h.state.borrow(), s, "a refused setting changes nothing");
    h.at(5000).await;
    h.refresh().await;
    let again = h
        .until("the refreshed state", |s| read_at(s, snapshot_at(5040)))
        .await;
    let (before, after) = (s.soundcore.as_ref().unwrap(), again.soundcore.unwrap());
    assert_eq!(before.hosts, after.hosts);
    assert_eq!(before.ldac.value(), after.ldac.value());
    h.at(600_000).await;
    let quiet = h.state.borrow().clone();
    assert_eq!(quiet.silence, crate::Silence::Answering, "{}", model.name);
    assert!(matches!(quiet.link, dc_core::LinkState::Connected { .. }));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    s
}

// observed, second hand: dc-protocol captures/a3936_05.33.txt, the values of its `the_space_a40_state`.
#[tokio::test(start_paused = true)]
async fn a_space_a40_is_read() {
    let capture = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
    let s = read_session(row([0x39, 0x36]), capture).await;
    let at = snapshot_at(140);
    for part in [Part::Left, Part::Right] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Value {
                value: battery(100, Some(true)),
                freshness: at
            })
        );
    }
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&Reading::Value {
            value: battery(85, None),
            freshness: at
        })
    );
    assert_eq!(s.firmware.value().map(String::as_str), Some("05.33"));
    let r = s.soundcore.as_ref().unwrap();
    let flags: Vec<_> = r.flags.iter().map(|f| (f.flag, &f.reading)).collect();
    let off = confirmed(false, at);
    assert_eq!(flags, [(Flag::TouchTone, &off), (Flag::GamingMode, &off)]);
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(30), at)
    );
    assert_eq!(r.ldac.value(), Some(&false));
    assert_eq!(r.multipoint.value(), Some(&true));
    assert_eq!(
        unsupported(&r.volume_limit),
        Some("not available on Space A40")
    );
    assert_eq!(
        r.equalizer,
        confirmed(EqState::Preset(EqPreset::SoundcoreSignature), at)
    );
    let reason = unsupported(&r.hosts);
    assert!(reason.is_some_and(|text| !text.starts_with("not available")));
}

// observed, second hand: dc-protocol captures/a3952_04.96.txt, the values of its `the_liberty_3_pro_state`.
#[tokio::test(start_paused = true)]
async fn a_liberty_3_pro_is_read() {
    let capture = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3952_04.96.txt");
    let s = read_session(row([0x39, 0x52]), capture).await;
    let at = snapshot_at(140);
    for (part, charging) in [
        (Part::Left, Some(false)),
        (Part::Right, Some(false)),
        (Part::Case, None),
    ] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Value {
                value: battery(80, charging),
                freshness: at
            })
        );
    }
    let r = s.soundcore.as_ref().unwrap();
    let flags: Vec<_> = r.flags.iter().map(|f| (f.flag, &f.reading)).collect();
    let (on, off) = (confirmed(true, at), confirmed(false, at));
    assert_eq!(
        flags,
        [
            (Flag::TouchTone, &on),
            (Flag::AutoPlayPause, &on),
            (Flag::WearingTone, &off)
        ]
    );
    let none = Some("not available on Liberty 3 Pro");
    assert_eq!(unsupported(&r.multipoint), none);
    assert_eq!(unsupported(&r.hosts), none);
}

// observed, second hand: the states that owners posted, from dc-protocol; its `captures/issues.rs` has their values. Each session asks for the state
// alone and shows the level.
#[tokio::test(start_paused = true)]
async fn every_state_of_an_owner_is_read() {
    macro_rules! capture {
        ($file:literal) => {
            include_str!(concat!(
                "../../../../../dc-protocol/src/soundcore/captures/",
                $file
            ))
        };
    }
    for (code, capture, part, percent) in [
        ([0x39, 0x44], capture!("a3944_02.27.txt"), Part::Left, 100),
        ([0x39, 0x48], capture!("a3948_24.56.txt"), Part::Right, 100),
        ([0x39, 0x49], capture!("a3949_19.43.txt"), Part::Left, 60),
        ([0x39, 0x39], capture!("a3939_12.14.txt"), Part::Left, 80),
        ([0x38, 0x76], capture!("a3876_03.15.txt"), Part::Right, 60),
        ([0x11, 0x01], capture!("d1101_01.28.txt"), Part::Left, 100),
        ([0x12, 0x02], capture!("d1202_01.83.txt"), Part::Case, 40),
        ([0x20, 0x2c], capture!("d1202c_04.89.txt"), Part::Case, 100),
        ([0x13, 0x01], capture!("d1301_01.88.txt"), Part::Left, 50),
        ([0x30, 0x05], capture!("a3005_01.21.txt"), Part::Single, 80),
        ([0x30, 0x35], capture!("a3035_06.90.txt"), Part::Single, 80),
        ([0x30, 0x40], capture!("a3040_06.34.txt"), Part::Single, 60),
    ] {
        let model = row(code);
        let s = read_session(model, capture).await;
        assert_eq!(
            level(part_battery(&s, part)),
            Some(percent),
            "{}",
            model.name
        );
    }
}

// observed, second hand: dc-protocol captures/a3955_01.61.txt, the values of its `the_p40i_state`. The low
// battery prompt byte is on, but no source says which firmware has the setting (rule A1).
#[tokio::test(start_paused = true)]
async fn a_p40i_is_read_and_not_written() {
    let capture = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3955_01.61.txt");
    let s = read_session(row([0x39, 0x55]), capture).await;
    let at = snapshot_at(140);
    for (part, percent, charging) in [
        (Part::Left, 100, Some(false)),
        (Part::Right, 100, Some(true)),
        (Part::Case, 60, None),
    ] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Value {
                value: battery(percent, charging),
                freshness: at
            })
        );
    }
    assert!(unsupported(low_battery(&s)).is_some());
    let r = s.soundcore.as_ref().unwrap();
    let limit = r.volume_limit.value().unwrap();
    assert_eq!((limit.enabled, limit.db), (true, 95));
    assert_eq!(unsupported(&r.ldac), Some("not available on P40i"));
    assert_eq!(r.multipoint.value(), Some(&true));
}

// our rule A1: a state this app cannot decode leaves the readings the model lacks with their reason.
#[tokio::test(start_paused = true)]
async fn a_state_of_another_length_keeps_the_reasons() {
    let state = frame_hex(0x0101, vec![0; 150]);
    let text = format!("# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {state}\n");
    let mut h = start_model(row([0x39, 0x36]), &text, None).await;
    let s = h
        .until("the state", |s| unsupported(&s.firmware).is_some())
        .await;
    let layout = "this firmware's status layout is not supported yet (150 bytes, expected 143)";
    assert_eq!(unsupported(&s.firmware), Some(layout));
    assert_eq!(
        part_battery(&s, Part::Left).and_then(unsupported),
        Some(layout)
    );
    assert_eq!(
        part_battery(&s, Part::Case).and_then(unsupported),
        Some(layout)
    );
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(unsupported(&r.auto_power_off), Some(layout));
    assert_eq!(
        unsupported(&r.volume_limit),
        Some("not available on Space A40")
    );
}

const ONE_EARBUD: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3955_01.72_one_earbud.txt");

/// The `ONE_EARBUD` state with these first two bytes (host side, other earbud connected).
pub(super) fn one_earbud(model: &SoundcoreModel, host: u8, connected: u8) -> DeviceSnapshot {
    let line = ONE_EARBUD
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap();
    let mut body = bytes_of(line);
    body[..2].copy_from_slice(&[host, connected]);
    applied_body(model, body)
}

fn level(reading: Option<&Reading<Battery>>) -> Option<u8> {
    reading?.value().map(|b| b.percent.get())
}

// observed, second hand: dc-protocol captures/a3955_01.72_one_earbud.txt. derived-upstream: the first
// byte is the host side (0 left, 1 right) and the second whether the other earbud is connected
// (OpenSCQ30 common/structures/tws_status.rs:12-58, b9d2bab). Our rule A1: the level of 5 the state keeps
// for the left earbud is not shown.
#[test]
fn an_earbud_that_is_not_connected_is_not_reported() {
    let p40i = row([0x39, 0x55]);
    let s = one_earbud(p40i, 1, 0);
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::NotReported))
    );
    let at = snapshot_at(1);
    for part in [Part::Right, Part::Case] {
        assert_eq!(level(part_battery(&s, part)), Some(100), "{part:?}");
    }
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "01.72".to_owned(),
            freshness: at
        }
    );
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(30), at)
    );
    assert_eq!(r.multipoint.value(), Some(&true));
}

// The same state with the left earbud as the host: the right one is the one that is not there.
#[test]
fn the_host_side_says_which_earbud_is_missing() {
    let s = one_earbud(row([0x39, 0x55]), 0, 0);
    assert_eq!(level(part_battery(&s, Part::Left)), Some(100));
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Error(ReadError::NotReported))
    );
}

/// The state a Liberty 4 NC sent, with these first two bytes (host side, other earbud connected).
fn liberty_link(host: u8, connected: u8) -> DeviceSnapshot {
    let mut body = capture_body(LIBERTY_4_NC);
    body[..2].copy_from_slice(&[host, connected]);
    applied_body(liberty(), body)
}

// observed: dc-protocol captures/liberty_4_nc_08.61.txt, both earbuds at 5 of 5 (`01 01 05 05`). derived-upstream: the
// Liberty 4 NC state starts with the same two link bytes (OpenSCQ30 a3947/packets/state_update.rs:89, b9d2bab), and the two
// states users sent have values it defines (`01 01`, and `00 01` in PairFree A3947_04.88.txt, 46e760b). Our rule A1: the
// level of an earbud that is not there is not shown. No recording has one earbud alone, so the flag is set by hand.
#[test]
fn an_absent_earbud_of_the_liberty_4_nc_is_not_reported() {
    for (host, here, gone) in [(0, Part::Left, Part::Right), (1, Part::Right, Part::Left)] {
        let s = liberty_link(host, 0);
        assert_eq!(
            part_battery(&s, gone),
            Some(&Reading::Error(ReadError::NotReported))
        );
        assert_eq!(level(part_battery(&s, here)), Some(100));
        assert_eq!(s.firmware.value().map(String::as_str), Some("08.61"));
        // everything but the missing earbud reads as it does with both
        let both = liberty_link(host, 1);
        assert_eq!(s.soundcore, both.soundcore);
        assert_eq!(
            part_battery(&s, Part::Case),
            part_battery(&both, Part::Case)
        );
        for part in [Part::Left, Part::Right] {
            assert_eq!(level(part_battery(&both, part)), Some(100), "{part:?}");
        }
    }
    let unknown = liberty_link(1, 2);
    assert_eq!(
        part_battery(&unknown, Part::Left),
        Some(&bad("earbud connection", 2))
    );
}

pub(super) fn bad<T>(what: &'static str, raw: u32) -> Reading<T> {
    Reading::Error(ReadError::InvalidValue { what, raw })
}

// our rule A1: OpenSCQ30 refuses a host other than 0 and 1 (tws_status.rs:60-65) and takes every flag but
// 1 as "not connected" (common/packet/parsing/basics.rs:9-13, b9d2bab). Only 0 and 1 were seen, so for us
// another flag is unknown: the level is not shown either way.
#[test]
fn an_undefined_link_byte_is_not_taken_as_connected() {
    let p40i = row([0x39, 0x55]);
    let flag = one_earbud(p40i, 1, 2);
    assert_eq!(
        part_battery(&flag, Part::Left),
        Some(&bad("earbud connection", 2))
    );
    assert_eq!(level(part_battery(&flag, Part::Right)), Some(100));
    assert_eq!(flag.firmware.value().map(String::as_str), Some("01.72"));
    // one earbud is missing, but the state does not say which
    let host = one_earbud(p40i, 7, 0);
    for part in [Part::Left, Part::Right] {
        assert_eq!(
            part_battery(&host, part),
            Some(&bad("host earbud", 7)),
            "{part:?}"
        );
    }
    assert_eq!(host.firmware, bad("host earbud", 7));
    // both are connected, whichever is the host
    let both = one_earbud(p40i, 7, 1);
    for part in [Part::Left, Part::Right] {
        assert_eq!(level(part_battery(&both, part)), Some(100), "{part:?}");
    }
}

// The two rows with the Liberty 4 NC's layout read the two bytes too, on the fictional body of `STATE` (left 4 of 5).
#[test]
fn the_liberty_rows_read_the_link_bytes() {
    for model in SOUNDCORE_MODELS.iter().take(2) {
        let mut body = state_body();
        let both = applied_body(model, body.clone());
        assert_eq!(level(part_battery(&both, Part::Left)), Some(80));
        body[..2].copy_from_slice(&[1, 0]);
        let alone = applied_body(model, body);
        assert_eq!(
            part_battery(&alone, Part::Left),
            Some(&Reading::Error(ReadError::NotReported)),
            "{}",
            model.name
        );
        assert_eq!(level(part_battery(&alone, Part::Right)), Some(60));
    }
}

/// The body of a committed capture.
pub(super) fn capture_body(text: &str) -> Vec<u8> {
    bytes_of(
        text.lines()
            .find_map(|l| l.strip_prefix("< 0101 "))
            .unwrap(),
    )
}

const LIBERTY_4_NC: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/liberty_4_nc_08.61.txt");
const LIBERTY_5: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3957_03.90.txt");
const LIBERTY_4: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3953_03.23.txt");

// observed, second hand: dc-protocol captures/a3957_03.90.txt. derived-upstream: OpenSCQ30 a3957.rs:68-78 (10
// steps, and a level counts from one step up) and :195-197 (9/10, 9/10, 3/10), b9d2bab. A level of 0 is a
// tenth on this scale, not "not reported".
#[test]
fn a_scale_that_starts_at_one_step() {
    let model = row([0x39, 0x57]);
    let body = capture_body(LIBERTY_5);
    let s = applied_body(model, body.clone());
    assert_eq!(level(part_battery(&s, Part::Left)), Some(90));
    assert_eq!(level(part_battery(&s, Part::Right)), Some(90));
    assert_eq!(level(part_battery(&s, Part::Case)), Some(30));
    let mut other = body;
    other[2..4].copy_from_slice(&[0, 9]);
    other[37] = 10;
    let s = applied_body(model, other.clone());
    assert_eq!(level(part_battery(&s, Part::Left)), Some(10));
    assert_eq!(level(part_battery(&s, Part::Right)), Some(100));
    assert_eq!(
        part_battery(&s, Part::Case),
        Some(&bad("battery level", 10))
    );
    other[2] = 0xff;
    let s = applied_body(model, other);
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&bad("battery level", 255))
    );
}

// our rule A1: the capture holds 5 for every part, and no source knows whether 5 is full. The parts are
// listed with the reason, before and after a state, and a state that cannot be read does not change it.
#[test]
fn a_battery_without_a_known_scale_is_not_shown() {
    let model = row([0x39, 0x53]);
    let body = capture_body(LIBERTY_4);
    assert_eq!((&body[2..4], body[136]), (&[5u8, 5][..], 5));
    let reason = Some("the scale of this model's battery levels is not known");
    let mut s = applied_body(model, body.clone());
    assert_eq!(s.firmware.value().map(String::as_str), Some("03.23"));
    for part in [Part::Left, Part::Right, Part::Case] {
        assert_eq!(
            part_battery(&s, part).and_then(unsupported),
            reason,
            "{part:?}"
        );
    }
    crate::session::soundcore::values::apply_layout_not_ported(&mut s, model, 150);
    for part in [Part::Left, Part::Right, Part::Case] {
        assert_eq!(
            part_battery(&s, part).and_then(unsupported),
            reason,
            "{part:?}"
        );
    }
    assert!(unsupported(&s.firmware).is_some());
    // an earbud that is not there is still not reported
    let mut alone = body;
    alone[1] = 0;
    let s = applied_body(model, alone);
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::NotReported))
    );
}

pub(super) const AEROCLIP: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3388_01.49.txt");
const AEROCLIP_OUT: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3388_01.49_out_of_case.txt");

// observed, second hand: dc-protocol captures/a3388_01.49.txt and a3388_01.49_out_of_case.txt. The state has no
// charging bytes, so charging is not known (our rule A1). derived-upstream: a case level of 0xff is "not
// available" (OpenSCQ30 a3388.rs:239-242, b9d2bab).
#[test]
fn an_aeroclip_does_not_say_if_it_charges() {
    let model = row([0x33, 0x88]);
    let at = snapshot_at(1);
    let s = applied_body(model, capture_body(AEROCLIP));
    for (part, percent) in [(Part::Left, 100), (Part::Right, 100), (Part::Case, 60)] {
        assert_eq!(
            part_battery(&s, part),
            Some(&Reading::Value {
                value: battery(percent, None),
                freshness: at
            }),
            "{part:?}"
        );
    }
    let out = applied_body(model, capture_body(AEROCLIP_OUT));
    assert_eq!(level(part_battery(&out, Part::Left)), Some(80));
    assert_eq!(level(part_battery(&out, Part::Right)), Some(80));
    assert_eq!(
        part_battery(&out, Part::Case),
        Some(&Reading::Error(ReadError::NotReported))
    );
    let r = out.soundcore.as_ref().unwrap();
    assert_eq!(r.multipoint.value(), Some(&true));
}

const LIBERTY_2_PRO: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3909_01.28.txt");

// observed, second hand: dc-protocol captures/a3909_01.28.txt: the left earbud is not connected. The firmware is
// in a reply this app does not ask for, so it says that and not "the device did not report it" (our rule
// A1), whatever the state is.
#[test]
fn a_state_without_a_firmware_version_says_where_it_is() {
    let model = row([0x39, 0x09]);
    let mut s = applied_body(model, capture_body(LIBERTY_2_PRO));
    assert_eq!(
        unsupported(&s.firmware),
        Some("this model gives its firmware version in a reply that this app does not ask for")
    );
    assert_eq!(s.parts, [Part::Left, Part::Right]);
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&Reading::Error(ReadError::NotReported))
    );
    assert_eq!(
        part_battery(&s, Part::Right),
        Some(&Reading::Value {
            value: battery(100, Some(false)),
            freshness: snapshot_at(1)
        })
    );
    let before = s.firmware.clone();
    crate::session::soundcore::values::apply_layout_not_ported(&mut s, model, 40);
    assert_eq!(s.firmware, before);
    assert_eq!(
        part_battery(&s, Part::Right).and_then(unsupported),
        Some("this firmware's status layout is not supported yet (40 bytes, expected 36)")
    );
}

// observed, second hand: the captures named here, from dc-protocol. Each model is asked for its state and
// nothing else, shows it, and refuses what it does not take (rules H1 and H3). The levels are those of the tests above
// and of OpenSCQ30's for the same packets (a3959.rs:167-168, a3968.rs:163-179), b9d2bab.
#[tokio::test(start_paused = true)]
async fn every_other_model_with_a_capture_is_read() {
    const P30I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.64.txt");
    const SPORT_X20: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3968_01.65.txt");
    for (code, capture, levels) in [
        ([0x33, 0x88], AEROCLIP, vec![Some(100), Some(100), Some(60)]),
        ([0x39, 0x09], LIBERTY_2_PRO, vec![None, Some(100)]),
        ([0x39, 0x53], LIBERTY_4, vec![None, None, None]),
        ([0x39, 0x57], LIBERTY_5, vec![Some(90), Some(90), Some(30)]),
        ([0x39, 0x59], P30I, vec![Some(50), Some(60)]),
        (
            [0x39, 0x68],
            SPORT_X20,
            vec![Some(100), Some(100), Some(40)],
        ),
    ] {
        let model = row(code);
        let s = read_session(model, capture).await;
        let read: Vec<_> = s.battery.iter().map(|p| level(Some(&p.reading))).collect();
        assert_eq!(read, levels, "{}", model.name);
        let r = s.soundcore.as_ref().unwrap();
        assert!(unsupported(&r.hosts).is_some(), "{}", model.name);
        for flag in &r.flags {
            let shown = flag.reading.value().is_some();
            assert_eq!(shown, flag.flag != Flag::LowBatteryPrompt, "{}", model.name);
        }
    }
}

const SPORT_X20: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3968_01.65.txt");

// observed, second hand: dc-protocol captures/a3968_01.65.txt (the cycle byte is 0x37). derived-upstream: its low half
// is the set with both earbuds connected and its high half the set with one (OpenSCQ30
// common/structures/ambient_sound_mode_cycle.rs and
// common/modules/ambient_sound_mode_cycle_tws/setting_handler.rs:46-50, b9d2bab). Our rule A1: a link flag other
// than 0 and 1 does not say which half applies, so neither is shown.
#[test]
fn the_sport_x20_cycle_follows_the_earbud_link() {
    let model = row([0x39, 0x68]);
    let cycle = |connected: u8| {
        let mut body = capture_body(SPORT_X20);
        assert_eq!((body[1], body[116]), (1, 0x37));
        body[1] = connected;
        applied_body(model, body).soundcore.unwrap().cycle
    };
    let set = |normal| CycleSet {
        noise_cancelling: true,
        transparency: true,
        normal,
    };
    assert_eq!(cycle(1), confirmed(set(true), snapshot_at(1)));
    assert_eq!(cycle(0), confirmed(set(false), snapshot_at(1)));
    assert_eq!(cycle(2), bad("earbud connection", 2));
}

// derived-upstream: every other model has one set (ambient_sound_mode_cycle in its file, b9d2bab), whatever the
// link flag says: the P40i's byte is 0x33 in this capture, with one earbud.
#[test]
fn another_model_has_one_cycle() {
    let model = row([0x39, 0x55]);
    for connected in [0, 1, 2] {
        let r = one_earbud(model, 1, connected).soundcore.unwrap();
        assert_eq!(
            r.cycle.value().map(|w| w.shown().mask()),
            Some(3),
            "{connected}"
        );
    }
}
