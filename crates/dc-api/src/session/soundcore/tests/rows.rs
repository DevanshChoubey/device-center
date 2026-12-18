//! What the model table decides in the session: a row that says less shows less, never a guess.

use dc_core::Freshness;
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, GestureAction, Message, NcMode, SoundcoreAutoPowerOff, State,
    TransparencyMode, TransportMode, decode,
};
use dc_protocol::soundcore::models::{Body, Flag, StateLayout};

use super::*;
use crate::session::soundcore::values::apply_state;
use crate::soundcore::{SoundcoreSetting, class, parts};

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

fn applied_body(model: &SoundcoreModel, body: Vec<u8>) -> DeviceSnapshot {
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

fn low_battery(s: &DeviceSnapshot) -> &Reading<WriteState<bool>> {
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

fn row(code: [u8; 2]) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.code == code).unwrap()
}

fn unsupported<T>(reading: &Reading<T>) -> Option<&str> {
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
const ONE_SOURCE: &str = "only one source shows how to change this part of noise control on this model, so this app only shows it";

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

/// What each model answers to [`TRIED`], written out here. `None` is a setting it takes, which `recorded.rs` writes and confirms.
fn refusal_of(model: &SoundcoreModel, setting: SoundcoreSetting) -> Option<ApiError> {
    use SoundcoreSetting as S;
    const NO_COMMAND: &str = "this app has no command for this setting of this model that two independent sources confirm";
    // the recordings (a3959_01.65.txt, a3936_06.43.txt) have 01 87 on the P30i and 02 86 on the Space A40
    const NOT_YET: &str = "this app does not read or change this setting on this model yet";
    let lacks = |feature| {
        Some(ApiError::FeatureNotOnModel {
            feature,
            model: model.name,
        })
    };
    let reason = match (model.name, setting) {
        ("Space A40", S::Flag(Flag::TouchTone | Flag::GamingMode, _))
        | ("P30i / R50i NC", S::Flag(Flag::TouchTone | Flag::SurroundSound, _)) => return None,
        ("Space A40", S::Flag(Flag::SurroundSound, _))
        | ("P30i / R50i NC", S::Flag(Flag::GamingMode, _)) => NOT_YET,
        // what its reading says (`the_low_battery_prompt_is_refused_for_the_reason_it_is_not_shown`)
        ("P30i / R50i NC", S::Flag(Flag::LowBatteryPrompt, _)) => {
            "it is not known which firmware of this model has this setting"
        }
        // no source has these on the model (docs/soundcore-id-audit.md, "Settings that can be changed")
        ("Space A40" | "P30i / R50i NC" | "Q20i", S::Flag(..)) => return lacks("setting"),
        ("Space A40", S::AutoPowerOff(_) | S::NoiseCycle(_)) => NO_COMMAND,
        ("Space A40", S::Transport(_)) => return lacks("transport mode"),
        // two sources have the command, which this app does not build
        ("Space A40", S::EqPreset(_) | S::EqCustom(_)) => {
            "this app cannot write the equalizer of this model yet, only show it"
        }
        ("Space A40", _) | ("Q20i", S::WindNoise(_)) => ONE_SOURCE,
        ("P30i / R50i NC", S::AutoPowerOff(_)) => {
            "sources disagree on how automatic power off is turned off on this model, so this app only \
             sets a time"
        }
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
        _ => "this app only shows this model: it cannot change its settings yet",
    };
    Some(ApiError::NotSupported { reason })
}

/// A session with a model that is asked for its state alone: the state is asked for once and shown, a setting the model does not take is
/// refused before anything is sent, a refresh asks for the state alone, and 10 quiet minutes ask for
/// nothing and end in no verdict. An extra frame would be a mismatch.
async fn read_session(model: &'static SoundcoreModel, capture: &str) -> DeviceSnapshot {
    let state = captured(capture);
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {state}\n\
         5000 out {OUT_STATE}\n5040 in {state}\n"
    );
    let mut h = start_model(model, &text, None).await;
    let s = h.until("the state", |s| read_at(s, snapshot_at(140))).await;
    for setting in TRIED {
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
async fn a_liberty_3_pro_is_read_and_not_written() {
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
    let layout = "this firmware's status layout is not ported (150 bytes, expected 143)";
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
fn one_earbud(model: &SoundcoreModel, host: u8, connected: u8) -> DeviceSnapshot {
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

fn bad<T>(what: &'static str, raw: u32) -> Reading<T> {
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

// The Liberty rows do not read the two bytes: a separate change (docs/soundcore-id-audit.md).
#[test]
fn the_liberty_rows_do_not_read_the_link_bytes() {
    for model in SOUNDCORE_MODELS.iter().take(2) {
        let mut body = state_body();
        let before = applied_body(model, body.clone());
        body[..2].copy_from_slice(&[1, 0]);
        assert_eq!(applied_body(model, body), before, "{}", model.name);
        assert_eq!(level(part_battery(&before, Part::Left)), Some(80));
    }
}

/// The body of a committed capture.
fn capture_body(text: &str) -> Vec<u8> {
    bytes_of(
        text.lines()
            .find_map(|l| l.strip_prefix("< 0101 "))
            .unwrap(),
    )
}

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

const AEROCLIP: &str =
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
        Some("this firmware's status layout is not ported (40 bytes, expected 36)")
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

// our rule A1: headphones have one battery and one firmware version. The case and the earbud link are absent:
// not zero, and not "not reported". A charging byte with no known meaning says nothing.
#[test]
fn headphones_have_one_part() {
    let headphones = SoundcoreModel {
        body: Body::Headband,
        layout: StateLayout {
            body_len: 7,
            earbud_link: None,
            battery: 0,
            charging: Some(1),
            firmware_left: Some((2, 5)),
            firmware_right: None,
            buttons: None,
            ..row([0x39, 0x09]).layout
        },
        unported: &[],
        ..*row([0x39, 0x09])
    };
    assert_eq!(parts(&headphones), [Part::Single]);
    assert_eq!(class(&headphones), dc_core::DeviceClass::Headphones);
    assert_eq!(class(liberty()), dc_core::DeviceClass::Earbuds);
    for (byte, charging) in [(0, Some(false)), (1, Some(true)), (0xff, None)] {
        let s = applied_body(&headphones, vec![3, byte, b'0', b'1', b'.', b'2', b'3']);
        assert_eq!(
            s.battery,
            [dc_core::PartReading {
                part: Part::Single,
                reading: Reading::Value {
                    value: battery(60, charging),
                    freshness: snapshot_at(1)
                }
            }]
        );
        assert_eq!(s.firmware.value().map(String::as_str), Some("01.23"));
    }
}

// observed, second hand: the captures named here, from dc-protocol. The levels are 5 of 5, 2 of 5, and one more than the
// byte of ten (OpenSCQ30 a3062.rs:115 and d1402.rs:130 and :158, b9d2bab). Only the level and the firmware
// version of one part are shown.
#[tokio::test(start_paused = true)]
async fn headphones_are_read() {
    const Q30: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_04.33.txt");
    const Q30_LONGER: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_05.19.txt");
    const Q20I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    const ONE_PRO: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3062_03.37.txt");
    const SPACE_2: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_02.59.txt");
    const SPACE_2_OLDER: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_01.59.txt");
    let still = Some(false);
    for (code, capture, percent, charging, firmware, preset) in [
        ([0x30, 0x28], Q30, 100, still, "04.33", EqPreset::Piano),
        (
            [0x30, 0x28],
            Q30_LONGER,
            100,
            still,
            "05.19",
            EqPreset::SoundcoreSignature,
        ),
        ([0x30, 0x04], Q20I, 40, still, "05.08", EqPreset::Rock),
        ([0x30, 0x62], ONE_PRO, 50, None, "03.37", EqPreset::Podcast),
        (
            [0x14, 0x02],
            SPACE_2,
            30,
            still,
            "02.59",
            EqPreset::Acoustic,
        ),
        (
            [0x14, 0x02],
            SPACE_2_OLDER,
            50,
            still,
            "01.59",
            EqPreset::SoundcoreSignature,
        ),
    ] {
        let model = row(code);
        let s = read_session(model, capture).await;
        assert_eq!(s.class, Some(dc_core::DeviceClass::Headphones));
        assert_eq!(
            s.battery,
            [dc_core::PartReading {
                part: Part::Single,
                reading: Reading::Value {
                    value: battery(percent, charging),
                    freshness: snapshot_at(140)
                }
            }],
            "{}",
            model.name
        );
        assert_eq!(s.firmware.value().map(String::as_str), Some(firmware));
        let r = s.soundcore.as_ref().unwrap();
        let shown = r.equalizer.value().map(|w| *w.shown());
        assert_eq!(shown, Some(EqState::Preset(preset)), "{}", model.name);
        assert!(unsupported(&r.hosts).is_some(), "{}", model.name);
    }
}

// observed, second hand: captures/d1402_01.59.txt, the values OpenSCQ30 d1402.rs:152-180 asserts; and a3028_04.33.txt and
// a3004_05.08.txt for what those models do not give (our rule A1: the reason, not a value).
#[tokio::test(start_paused = true)]
async fn headphones_show_what_their_row_reads() {
    let at = snapshot_at(140);
    let space_2 = include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_01.59.txt");
    let s = read_session(row([0x14, 0x02]), space_2).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(300), at)
    );
    let limit = r.volume_limit.value().unwrap();
    assert_eq!((limit.enabled, limit.db), (true, 90));
    assert_eq!(r.ldac.value(), Some(&false));
    assert_eq!(r.multipoint.value(), Some(&true));
    assert!(unsupported(low_battery(&s)).is_some());
    let q30 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_04.33.txt");
    let s = read_session(row([0x30, 0x28]), q30).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(60), at)
    );
    assert_eq!(
        unsupported(&r.multipoint),
        Some("not available on Life Q30 / Q30")
    );
    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let s = read_session(row([0x30, 0x04]), q20i).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        unsupported(&r.auto_power_off),
        Some("not available on Q20i")
    );
    assert!(r.flags.iter().all(|f| f.reading.value().is_none()));
}

// observed, second hand: the captures named here, from dc-protocol; the values its `the_noise_control_of_each_model` has
// with their sources. Our rule A1: a field the model's block does not have gives a reason, never off or a default.
#[tokio::test(start_paused = true)]
async fn the_noise_control_is_shown_as_the_model_has_it() {
    let at = snapshot_at(140);
    let a40 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
    let s = read_session(row([0x39, 0x36]), a40).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.ambient, confirmed(AmbientMode::Transparency, at));
    assert_eq!(r.nc_mode, confirmed(NcMode::Manual, at));
    assert_eq!(r.manual_level, confirmed(3, at));
    assert_eq!(r.manual_level_max, Some(3));
    assert_eq!(r.wind_noise, confirmed(false, at));
    let none = Some("not available on Space A40");
    assert_eq!(unsupported(&r.transport), none);
    assert_eq!(unsupported(&r.environment_detection), none);

    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let s = read_session(row([0x30, 0x04]), q20i).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.ambient, confirmed(AmbientMode::Transparency, at));
    assert_eq!(r.wind_noise, confirmed(true, at));
    let unread = Some("this app cannot read this part of the noise control of this model yet");
    assert_eq!(unsupported(&r.nc_mode), unread);
    assert_eq!(unsupported(&r.manual_level), unread);
    assert_eq!(r.manual_level_max, None);

    let aeroclip = row([0x33, 0x88]);
    let s = read_session(aeroclip, AEROCLIP).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(unsupported(&r.ambient), Some("not available on AeroClip"));
}

// our rule A1: a push that does not decode spoils what the model's block has, and not the reasons of the rest.
#[test]
fn a_bad_push_keeps_the_reasons() {
    let model = row([0x30, 0x04]);
    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let mut s = applied_body(model, capture_body(q20i));
    super::super::values::apply_undecodable(&mut s, model, 0x0601);
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(r.ambient, Reading::Error(_)));
    assert!(unsupported(&r.nc_mode).is_some());
}

/// What each touch control does, as the snapshot has it.
fn actions(s: &DeviceSnapshot) -> Vec<Option<GestureAction>> {
    let r = s.soundcore.as_ref().unwrap();
    let action = |g: &crate::soundcore::GestureReading| g.reading.value().map(|w| w.shown().action);
    r.gestures.iter().map(action).collect()
}

// observed, second hand: the captures named here, from dc-protocol; the values its `the_touch_controls_of_each_model` has
// with their sources. Our rule A1: a link flag with no known meaning picks neither action.
#[tokio::test(start_paused = true)]
async fn the_touch_controls_are_shown_for_the_link_state() {
    use GestureAction::{Next, NoAction, NoiseControl, PlayPause};
    let a40 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
    let s = read_session(row([0x39, 0x36]), a40).await;
    let shown = [
        NoAction,
        NoAction,
        Next,
        PlayPause,
        NoiseControl,
        NoiseControl,
    ];
    assert_eq!(actions(&s), shown.map(Some));

    let p40i = row([0x39, 0x55]);
    let alone = one_earbud(p40i, 1, 0);
    assert_eq!(actions(&alone).get(2), Some(&Some(PlayPause)));
    let both = one_earbud(p40i, 1, 1);
    assert_eq!(actions(&both).get(2), Some(&Some(Next)));
    let unknown = one_earbud(p40i, 1, 7);
    let r = unknown.soundcore.as_ref().unwrap();
    for g in &r.gestures {
        assert_eq!(g.reading, bad("earbud connection", 7));
    }
}

// Our rule A1: a HearID switch that is neither on nor off leaves the equalizer unknown, with the byte.
#[test]
fn an_unknown_hearing_switch_is_not_a_preset() {
    let a40 = row([0x39, 0x36]);
    let mut body = vec![0; a40.layout.body_len];
    // the model code that its serial number starts with (a3936_05.33.txt)
    body[16..20].copy_from_slice(b"3936");
    body[55] = 7;
    let s = applied_body(a40, body);
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.equalizer, bad("HearID", 7));
}
