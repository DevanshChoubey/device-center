//! The headphones of `OpenSCQ30`: recognition of every one, and the state of those with a published capture.

use super::super::messages::{Message, SoundcoreAutoPowerOff, State, decode};
use super::super::models::{Body, Feature, Flag, SoundcoreModel};
use super::states::{model_of, state, state_frame};

const A3004: &str = include_str!("a3004_05.08.txt");
const A3028: &str = include_str!("a3028_04.33.txt");
const A3028_LONGER: &str = include_str!("a3028_05.19.txt");
const A3028_NEWER: &str = include_str!("a3028_05.24.txt");
const A3028_SHORTER: &str = include_str!("a3028_03.50.txt");
const A3029: &str = include_str!("a3029_03.50.txt");
const A3062: &str = include_str!("a3062_03.37.txt");
const D1402: &str = include_str!("d1402_02.59.txt");
const D1402_OLDER: &str = include_str!("d1402_01.59.txt");

/// The vendor UUID that ends in these five hex digits.
fn headphones(suffix: u128) -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e70_0000 | suffix).expect("recognised")
}

// derived-upstream: the model codes and names of OpenSCQ30's README.md:18-28 and :58, b9d2bab; derived-private: PN-SC-1
// (the last five hex digits are the model).
#[test]
fn every_code_is_recognised_as_headphones() {
    for (suffix, name) in [
        (0xb_3027, "Life Q35"),
        (0xb_3028, "Life Q30 / Q30"),
        (0xb_3029, "Life Tune"),
        (0xb_3030, "Life Tune Pro"),
        (0xb_3033, "Life 2 Neo"),
        (0xb_3031, "Vortex"),
        (0xb_3004, "Q20i"),
        (0xb_3005, "Q11i"),
        (0xb_3035, "Space One"),
        (0xb_3040, "Space Q45"),
        (0xb_3062, "Space One Pro"),
        (0xd_1402, "Space 2"),
    ] {
        let model = headphones(suffix);
        assert_eq!(model.name, name);
        assert_eq!(model.upstream_name, format!("Soundcore {name}"));
        assert_eq!(model.body, Body::Headband, "{name}");
    }
}

/// The headphones with a published capture.
pub(super) fn captured_headphones() -> Vec<&'static SoundcoreModel> {
    [0xb_3028, 0xb_3029, 0xb_3004, 0xb_3062, 0xd_1402]
        .map(headphones)
        .to_vec()
}

/// What no headphones have: a second battery, a case, a second firmware version and the link bytes.
fn assert_one_part(s: &State) {
    assert_eq!((s.right, s.right_charging, s.case), (None, None, None));
    assert_eq!(s.earbud_link, None);
    assert!(s.firmware_right.is_err());
}

/// A state one byte longer than this capture is not read.
fn assert_exact_length(model: &SoundcoreModel, capture: &str) {
    let mut frame = state_frame(capture);
    frame.body.push(0);
    let len = frame.body.len();
    assert_eq!(
        decode(&frame, model),
        Ok(Message::StateLayoutNotPorted { len }),
        "{}",
        model.name
    );
}

// observed, second hand: captures/a3028_04.33.txt and a3028_05.19.txt, the users' bytes in the order of OpenSCQ30
// a3028/packets/state_update_packet.rs:56-67 and :136-148; a3028.rs:38-42 has the times and the 5 steps, b9d2bab.
#[test]
fn the_life_q30_states() {
    let model = headphones(0xb_3028);
    assert_eq!((model.battery_offset, model.battery_max), (0, 5));
    assert_eq!(model.auto_power_off_minutes, [30, 60, 90, 120]);
    for (capture, len, firmware, off) in [
        (A3028, 67, "04.33", SoundcoreAutoPowerOff::Minutes(60)),
        (
            A3028_LONGER,
            70,
            "05.19",
            SoundcoreAutoPowerOff::Minutes(30),
        ),
    ] {
        assert_eq!(state_frame(capture).body.len(), len);
        let s = state(model, capture);
        assert_one_part(&s);
        assert_eq!((s.left, s.left_charging), (5, Some(0)));
        assert_eq!(s.firmware_left.as_deref(), Ok(firmware));
        assert_eq!(s.auto_power_off, Some(off));
        assert_eq!((s.cycle, s.ldac, s.dual_enabled), (None, None, None));
        assert_eq!((s.flags, s.volume_limit), (vec![], None));
        assert_exact_length(model, capture);
    }
    assert_eq!(model.unported, []);
}

// observed, second hand: captures/a3028_05.24.txt: a level of 1 while BlueZ showed 20 %, so 5 steps; bytes 63 and 64 are those of firmware 05.19.
// The write there changes the mode alone: the answer to `06 01` after it has the three bytes next to it as they were.
#[test]
fn a_life_q30_with_firmware_05_24() {
    let model = headphones(0xb_302a);
    assert_eq!(model.name, "Life Q30 / Q30");
    assert_eq!(state_frame(A3028_NEWER).body.len(), 70);
    let s = state(model, A3028_NEWER);
    assert_one_part(&s);
    assert_eq!(
        (s.left, s.left_charging, model.battery_max),
        (1, Some(0), 5)
    );
    assert_eq!(s.firmware_left.as_deref(), Ok("05.24"));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_exact_length(model, A3028_NEWER);
}

// provenance: not observed: captures/a3028_03.50.txt, rebuilt from a summary of a user's log: 4 of 5, not charging, and no automatic power off, as the
// state ends after the serial number.
#[test]
fn the_life_q30_state_of_older_firmware() {
    let model = headphones(0xb_3028);
    assert_eq!(state_frame(A3028_SHORTER).body.len(), 60);
    let s = state(model, A3028_SHORTER);
    assert_one_part(&s);
    assert_eq!((s.left, s.left_charging), (4, Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("03.50"));
    assert_eq!(s.auto_power_off, None);
    assert_exact_length(model, A3028_SHORTER);
}

// observed, second hand: captures/a3029_03.50.txt; the user's bytes in the order of OpenSCQ30 a3028/packets/state_update_packet.rs:56-67, which
// it uses for this model (device_model.rs:98), b9d2bab. The report itself gives the firmware, 03.50. The state ends after the serial number.
#[test]
fn the_life_tune_state() {
    let model = headphones(0xb_3029);
    assert_eq!((model.battery_offset, model.battery_max), (0, 5));
    assert_eq!(state_frame(A3029).body.len(), 60);
    let s = state(model, A3029);
    assert_one_part(&s);
    assert_eq!((s.left, s.left_charging), (5, Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("03.50"));
    assert_eq!((s.cycle, s.ldac, s.dual_enabled), (None, None, None));
    assert_eq!((s.flags, s.volume_limit), (vec![], None));
    assert_eq!(s.auto_power_off, None);
    assert!(model.unported(Feature::AutoPowerOff).is_some());
    assert_exact_length(model, A3029);
    // neither model is read as the other. provenance: a3028_03.50.txt, rebuilt from a summary, so a Life Q30 can send 60 bytes too
    // and the code in the serial number tells them apart
    let q30 = headphones(0xb_3028);
    assert_eq!(
        decode(&state_frame(A3028), model),
        Ok(Message::StateLayoutNotPorted { len: 67 })
    );
    for (row, capture) in [(model, A3028_SHORTER), (q30, A3029)] {
        assert_eq!(
            decode(&state_frame(capture), row),
            Ok(Message::StateOfAnotherModel)
        );
    }
}

// observed, second hand: captures/a3004_05.08.txt; the level, the firmware and the equalizer preset of the report in the
// order of OpenSCQ30 a3004/packets/state_update_packet.rs, b9d2bab (5 steps: a3004.rs). PairFree's PROTOCOL.md
// section 12 (46e760b) says that the rest of the state is read by neither.
#[test]
fn the_q20i_state() {
    let model = headphones(0xb_3004);
    assert_eq!((model.battery_offset, model.battery_max), (0, 5));
    assert_eq!(state_frame(A3004).body.len(), 61);
    let s = state(model, A3004);
    assert_one_part(&s);
    assert_eq!((s.left, s.left_charging), (2, Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("05.08"));
    assert_eq!((s.cycle, s.ldac, s.dual_enabled), (None, None, None));
    assert_eq!((s.auto_power_off, s.volume_limit), (None, None));
    assert_exact_length(model, A3004);
    assert!(model.unported(Feature::SoundModes).is_some());
    assert_eq!(model.unported(Feature::Equalizer), None);
}

// observed, second hand: captures/a3062_03.37.txt; the values OpenSCQ30 a3062.rs:109-132 asserts (5/10, 60 minutes, limit
// off at 90 dB in real time, noise cancelling and transparency in the cycle), b9d2bab. LDAC is not asserted there:
// the byte is the user's, in the order of a3062/packets/inbound/state_update.rs:49-72. The charging byte is
// 0xff, which has no known meaning.
#[test]
fn the_space_one_pro_state() {
    let model = headphones(0xb_3062);
    assert_eq!((model.battery_offset, model.battery_max), (1, 10));
    assert_eq!(model.auto_power_off_minutes, [30, 60, 90, 120]);
    assert_eq!(state_frame(A3062).body.len(), 95);
    let s = state(model, A3062);
    assert_one_part(&s);
    assert_eq!((s.left, s.left_charging), (4, Some(0xff)));
    assert_eq!(s.firmware_left.as_deref(), Ok("03.37"));
    assert_eq!(s.cycle, Some(3));
    assert_eq!(s.flags, [(Flag::LowBatteryPrompt, 1)]);
    assert_eq!((s.ldac, s.dual_enabled), (Some(0), Some(1)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(60)));
    assert_eq!(s.volume_limit, Some((0, 90, 0)));
    assert_exact_length(model, A3062);
}

// observed, second hand: captures/d1402_02.59.txt and d1402_01.59.txt; the values OpenSCQ30 d1402.rs:126-180 asserts (3/10
// and 5/10, the times, the limit, LDAC, dual connection, play and pause), b9d2bab.
#[test]
fn the_space_2_states() {
    let model = headphones(0xd_1402);
    assert_eq!((model.battery_offset, model.battery_max), (1, 10));
    assert_eq!(model.auto_power_off_minutes, [30, 60, 180, 300]);
    for (capture, level, firmware, minutes, limit, ldac, play_pause) in [
        (D1402, 2, "02.59", 30, 0, 1, 1),
        (D1402_OLDER, 4, "01.59", 300, 1, 0, 0),
    ] {
        assert_eq!(state_frame(capture).body.len(), 103);
        let s = state(model, capture);
        assert_one_part(&s);
        assert_eq!((s.left, s.left_charging), (level, Some(0)));
        assert_eq!(s.firmware_left.as_deref(), Ok(firmware));
        assert_eq!(s.cycle, Some(3));
        assert_eq!(
            s.flags,
            [
                (Flag::SurroundSound, 0),
                (Flag::LowBatteryPrompt, 1),
                (Flag::AutoPlayPause, play_pause)
            ]
        );
        assert_eq!((s.ldac, s.dual_enabled), (Some(ldac), Some(1)));
        assert_eq!(
            s.auto_power_off,
            Some(SoundcoreAutoPowerOff::Minutes(minutes))
        );
        assert_eq!(s.volume_limit, Some((limit, 90, 0)));
        assert_exact_length(model, capture);
    }
}

// derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/d1402.toml:3, b9d2bab (the UUID ends in `d1402`). With
// `b` before the code it is another model.
#[test]
fn the_space_2_is_recognised_by_its_own_digit() {
    let other = 0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_1402;
    assert_eq!(model_of(other).map(|m| m.name), None);
}
