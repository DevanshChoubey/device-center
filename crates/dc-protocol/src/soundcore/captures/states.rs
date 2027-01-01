//! The models whose only published capture is one state reply: recognition, the state read at the
//! offsets of the row, and what the wire guard lets out. The expected values are the ones
//! `OpenSCQ30` asserts for the same packet, or what the user of the issue reported.

use super::super::guard::{
    MODEL_SENDS, OFF_FLAGS, OTHER_SENT_IDS, Refusal, SENT_IDS, Sends, check_model, read_only,
};
use super::super::messages::{
    Message, MessageError, Request, SoundcoreAutoPowerOff, State, decode,
};
use super::super::models::{
    Feature, Flag, Press, SOUNDCORE_MODELS, Series, Side, SoundcoreModel, SoundcoreModelId,
    match_soundcore,
};
use super::earbuds::captured_models;
use super::headphones::captured_headphones;
use super::issues::models_of_owners;
use super::{CAPTURE as LIBERTY, frames_of};
use crate::model::{DeviceFacts, SPP_UUID, Uuid128};
use crate::soundcore::frame::Frame;
use crate::wire::Source;

const A3936: &str = include_str!("a3936_05.33.txt");
const A3952: &str = include_str!("a3952_04.96.txt");
const A3955: &str = include_str!("a3955_01.61.txt");

/// The model recognised from the serial port and this vendor UUID.
pub(super) fn model_of(vendor: u128) -> Option<&'static SoundcoreModel> {
    let uuids = [SPP_UUID, Uuid128(vendor.to_be_bytes())];
    let facts = DeviceFacts {
        uuids: &uuids,
        modalias: None,
        name: None,
    };
    match_soundcore(&facts).map(|m| m.model)
}

fn space_a40() -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_3936).expect("A3936 is recognised")
}

fn liberty_3_pro() -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_3952).expect("A3952 is recognised")
}

fn p40i() -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_3955).expect("A3955 is recognised")
}

fn new_models() -> [(&'static SoundcoreModel, &'static str); 3] {
    [
        (space_a40(), A3936),
        (liberty_3_pro(), A3952),
        (p40i(), A3955),
    ]
}

pub(super) fn state_frame(capture: &str) -> Frame {
    frames_of(capture, "<").remove(0)
}

pub(super) fn state(model: &SoundcoreModel, capture: &str) -> State {
    let Message::State(state) = decode(&state_frame(capture), model).unwrap() else {
        panic!("not a state");
    };
    *state
}

// derived-upstream: OpenSCQ30 lib/src/devices/soundcore.rs:43-48 (the vendor UUID mask) and the model
// names of its README, b9d2bab; derived-private: PN-SC-1 (the last hex digits are the model code).
#[test]
fn each_code_is_recognised() {
    for (model, id, name) in [
        (space_a40(), SoundcoreModelId::SpaceA40, "Space A40"),
        (
            liberty_3_pro(),
            SoundcoreModelId::Liberty3Pro,
            "Liberty 3 Pro",
        ),
        (p40i(), SoundcoreModelId::P40i, "P40i"),
    ] {
        assert_eq!((model.id, model.name), (id, name));
    }
}

// observed, second hand: captures/a3936_05.33.txt. The bytes are the user's; the fields are read in the order of
// OpenSCQ30 a3936/packets/state_update_packet.rs:86-135, b9d2bab.
#[test]
fn the_space_a40_state() {
    let s = state(space_a40(), A3936);
    assert_eq!(s.earbud_link, Some((1, 1)));
    assert_eq!((s.left, s.right), (5, Some(5)));
    assert_eq!((s.left_charging, s.right_charging), (Some(1), Some(1)));
    assert_eq!(s.firmware_left.as_deref(), Ok("05.33"));
    assert_eq!(s.firmware_right.as_deref(), Ok("05.33"));
    assert_eq!(s.cycle, Some(7));
    assert_eq!(s.flags, [(Flag::TouchTone, 0), (Flag::GamingMode, 0)],);
    assert_eq!(s.ldac, Some(0));
    assert_eq!(s.dual_enabled, Some(1));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!(s.volume_limit, None);
    // a percentage, not the 0 to 10 of a3936.rs:65: PairFree saw 15 here while Google Fast Pair showed the case
    // at 15 % (docs/soundcore/PROTOCOL.md:207, 46e760b), and its recording of firmware 06.43 has that 15
    assert_eq!(s.case, Some(0x55));
    assert_eq!(space_a40().case_battery_max, 100);
    // PairFree: a level outside 0 to the maximum (ff) is a part that is away (PROTOCOL.md:141, 46e760b)
    assert_eq!(space_a40().layout.case_battery_none, Some(0xff));
    let recorded = state(space_a40(), include_str!("a3936_06.43.txt"));
    assert_eq!(recorded.case, Some(15));
    assert!(space_a40().unported(Feature::CaseBattery).is_none());
}

// observed, second hand: captures/a3952_04.96.txt; the values OpenSCQ30 a3952.rs:319-352 asserts, b9d2bab.
#[test]
fn the_liberty_3_pro_state() {
    let s = state(liberty_3_pro(), A3952);
    assert_eq!(s.earbud_link, Some((1, 1)));
    assert_eq!((s.left, s.right, s.case), (4, Some(4), Some(4)));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("04.96"));
    assert_eq!(s.firmware_right.as_deref(), Ok("04.96"));
    assert_eq!(s.cycle, Some(3));
    assert_eq!(
        s.flags,
        [
            (Flag::TouchTone, 1),
            (Flag::AutoPlayPause, 1),
            (Flag::WearingTone, 0)
        ],
    );
    assert_eq!(s.ldac, Some(0));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!((s.dual_enabled, s.volume_limit), (None, None));
}

// observed, second hand: captures/a3955_01.61.txt; the values OpenSCQ30 a3955.rs:181-211 asserts, b9d2bab. Dual
// connection and the cycle are not asserted there: the bytes are the user's, in the order of
// a3955/packets/inbound/state_update.rs:80-116.
#[test]
fn the_p40i_state() {
    let s = state(p40i(), A3955);
    assert_eq!(s.earbud_link, Some((0, 1)));
    assert_eq!((s.left, s.right, s.case), (5, Some(5), Some(3)));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(1)));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.61"));
    assert_eq!(s.firmware_right.as_deref(), Ok("01.61"));
    assert_eq!(s.cycle, Some(0x35));
    assert_eq!(s.flags, [(Flag::TouchTone, 0), (Flag::LowBatteryPrompt, 1)],);
    assert_eq!(s.volume_limit, Some((1, 95, 0)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!((s.ldac, s.dual_enabled), (None, Some(1)));
    // no source says which firmware has the low battery prompt (rule A1)
    assert_eq!(p40i().low_battery_firmware, None);
}

// derived-upstream: AutoPowerOffDuration::half_hour_increments and ten_twenty_thirty_sixty,
// OpenSCQ30 common/modules/auto_power_off.rs:93-109, with the list each model names (a3936.rs:57,
// a3952.rs:58, a3955.rs:57), b9d2bab.
#[test]
fn auto_power_off_times() {
    assert_eq!(space_a40().auto_power_off_minutes, [30, 60, 90, 120]);
    assert_eq!(liberty_3_pro().auto_power_off_minutes, [30, 60, 90, 120]);
    assert_eq!(p40i().auto_power_off_minutes, [10, 20, 30, 60]);
}

// derived-upstream: the button order of a3936.rs, a3952.rs and a3955.rs (BUTTON_CONFIGURATION_SETTINGS),
// b9d2bab: the P40i has its triple taps before its long presses, the other two have no triple tap.
#[test]
fn gestures_are_in_the_order_of_the_model() {
    use Press::{Double, Long, Single, Triple};
    for (model, capture, presses) in [
        (space_a40(), A3936, vec![Single, Double, Long]),
        (liberty_3_pro(), A3952, vec![Single, Double, Long]),
        (p40i(), A3955, vec![Single, Double, Triple, Long]),
    ] {
        let order: Vec<_> = model
            .button_order
            .iter()
            .map(|b| (b.press, b.side))
            .collect();
        let expected: Vec<_> = presses
            .into_iter()
            .flat_map(|p| [(p, Side::Left), (p, Side::Right)])
            .collect();
        assert_eq!(order, expected, "{}", model.name);
        let s = state(model, capture);
        assert_eq!(s.gestures.len(), order.len(), "{}", model.name);
        assert!(s.equalizer.is_some(), "{}", model.name);
        assert!(s.sound_modes.is_some(), "{}", model.name);
        assert_eq!(model.unported(Feature::Equalizer), None);
        assert_eq!(model.unported(Feature::Gestures), None);
    }
}

// our rule A1: a state is read only at the exact length of the capture, so the state of one model is
// never read as another's. The Liberty 3 Pro and the P40i share a length; only the UUID tells them
// apart.
#[test]
fn a_state_of_another_length_is_not_read() {
    for (model, capture) in new_models() {
        let mut longer = state_frame(capture);
        longer.body.push(0);
        let liberty = state_frame(LIBERTY);
        for frame in [longer, liberty] {
            assert_eq!(
                decode(&frame, model),
                Ok(Message::StateLayoutNotPorted {
                    len: frame.body.len()
                }),
                "{}",
                model.name
            );
        }
    }
}

/// The commands each model may be sent, written out here: the state, and what a recording of the vendor's app or two separate sources have.
const LISTED: &[(SoundcoreModelId, &[u16])] = &[
    (
        SoundcoreModelId::SpaceA40,
        &[0x0101, 0x0681, 0x0481, 0x0183, 0x0187, 0x0387],
    ),
    (
        SoundcoreModelId::P30i,
        &[
            0x0101, 0x0681, 0x0481, 0x0682, 0x0183, 0x0286, 0x0186, 0x0283, 0x0187, 0x1082,
        ],
    ),
    (SoundcoreModelId::Q20i, &[0x0101, 0x0681, 0x0283]),
    (SoundcoreModelId::Liberty4, &[0x0101, 0x0681, 0x0481]),
    (SoundcoreModelId::Space2, &[0x0101, 0x0681]),
    (SoundcoreModelId::SpaceQ45, &[0x0101, 0x0681]),
    (SoundcoreModelId::SpaceOne, &[0x0101, 0x0681, 0x0387]),
    (SoundcoreModelId::Liberty5, &[0x0101, 0x0681, 0x1085]),
    (
        SoundcoreModelId::Liberty4Pro,
        &[0x0101, 0x0681, 0x1082, 0x0186, 0x0181, 0x0387],
    ),
    (
        SoundcoreModelId::Liberty3Pro,
        &[0x0101, 0x0681, 0x0481, 0x0183, 0x0181, 0x018C],
    ),
    (
        SoundcoreModelId::SportX20,
        &[0x0101, 0x0481, 0x0186, 0x0286, 0x0183],
    ),
    (SoundcoreModelId::V20i, &[0x0101, 0x0186, 0x0187, 0x0481]),
    (
        SoundcoreModelId::P20i,
        &[0x0101, 0x0283, 0x0187, 0x0183, 0x0481],
    ),
    (SoundcoreModelId::A20i, &[0x0101, 0x0283, 0x0183, 0x0481]),
    // Built by the maker's app with the classes of the A3948 (PairFree `PROTOCOL_RESEARCH_2026_11_13.md:55`, 67877f4, read 2027-01-01).
    (SoundcoreModelId::LifeP2Mini, &[0x0101, 0x0183, 0x0481]),
    // The maker's app has its noise control (PairFree `docs/soundcore/PROTOCOL.md:733-739`, 67877f4, read 2027-01-01).
    (SoundcoreModelId::P31i, &[0x0101, 0x0681]),
    (
        SoundcoreModelId::R60iNc,
        &[0x0101, 0x0681, 0x0481, 0x0186, 0x0183, 0x1082, 0x0387],
    ),
    (SoundcoreModelId::LifeP3, &[0x0101, 0x0681, 0x0283]),
    (SoundcoreModelId::LifeQ30, &[0x0101, 0x0681, 0x0281]),
    (SoundcoreModelId::LifeTune, &[0x0101, 0x0681]),
    (
        SoundcoreModelId::SpaceOnePro,
        &[0x0101, 0x0681, 0x0186, 0x0387],
    ),
];

/// The entry of [`LISTED`], else the state alone.
fn listed(model: &SoundcoreModel) -> &'static [u16] {
    let entry = LISTED.iter().find(|(id, _)| *id == model.id);
    entry.map_or(&[0x0101], |(_, list)| *list)
}

// Rules H1 and H3: the one command with a capture of the model answering it is sent, and no other.
// The flags come from the row, so a flag whose command is listed for another model is covered.
#[test]
fn only_what_two_sources_have_is_sent() {
    let models: Vec<_> = new_models()
        .into_iter()
        .map(|(model, _)| model)
        .chain(captured_models())
        .chain(captured_headphones())
        .chain(models_of_owners())
        .collect();
    assert_eq!(models.len(), 27);
    for model in models {
        let listed = listed(model);
        for s in SENT_IDS.iter().chain(OTHER_SENT_IDS) {
            let allowed = check_model(model, s.id).is_ok();
            assert_eq!(
                allowed,
                listed.contains(&s.id),
                "{} {:#06x}",
                model.name,
                s.id
            );
        }
        assert_eq!(read_only(model).is_some(), listed == [0x0101]);
        assert!(Request::GetState.frame(model).is_ok());
        let mut requests = vec![
            (0x017F, Request::GetLdac),
            (0x0B01, Request::GetHosts),
            (
                0x0186,
                Request::SetAutoPowerOff(
                    model
                        .auto_power_off_minutes
                        .first()
                        .map_or(SoundcoreAutoPowerOff::Off, |m| {
                            SoundcoreAutoPowerOff::Minutes(*m)
                        }),
                ),
            ),
        ];
        requests.extend(
            model
                .layout
                .flags
                .iter()
                .filter(|slot| OFF_FLAGS.iter().all(|off| off.flag != slot.flag))
                .map(|slot| {
                    let id = u16::from_be_bytes(slot.command);
                    (id, Request::SetFlag(slot.flag, true))
                }),
        );
        for (id, request) in requests {
            let result = request.frame(model);
            let refused = matches!(
                result,
                Err(MessageError::Refused(Refusal::NotForModel { .. }))
            );
            assert_eq!(result.is_ok(), listed.contains(&id), "{}", model.name);
            assert_ne!(result.is_ok(), refused, "{} {request:?}", model.name);
        }
        // rule H6: no source shows that these models answer the probe at any time
        assert!(!model.silence_check, "{}", model.name);
    }
}

// Rule H2: a capture named as a source is a committed file of that model.
#[test]
fn every_capture_the_guard_names_is_committed() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    for m in MODEL_SENDS {
        let Sends::Only(list) = m.sends else { continue };
        let row = SOUNDCORE_MODELS.iter().find(|r| r.id == m.model).unwrap();
        for send in list {
            let Source::Observed { capture } = send.second else {
                continue;
            };
            let text = std::fs::read_to_string(format!("{root}{capture}")).unwrap();
            let series = match row.series {
                Series::A => 'A',
                Series::D => 'D',
                // the R60i NC has no letter in its UUID; its code is written with the first digit here
                Series::NoLetter => '1',
            };
            let code = format!("({series}{:02x}{:02x})", row.code[0], row.code[1]);
            assert!(text.contains(&code), "{capture}");
            assert!(frames_of(&text, "<").iter().any(|f| f.command == send.id));
        }
    }
}
