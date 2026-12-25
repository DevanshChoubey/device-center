//! The other earbuds of `OpenSCQ30`: recognition of every one, and the state of those with a published
//! capture. The expected values are the ones `OpenSCQ30` asserts for the same packet, unless a test says
//! otherwise.

use super::super::messages::{FieldError, Message, SoundcoreAutoPowerOff, decode};
use super::super::models::{Feature, Flag, Press, Side, SoundcoreModel};
use super::states::{model_of, state, state_frame};

const A3388: &str = include_str!("a3388_01.49.txt");
const A3388_OUT: &str = include_str!("a3388_01.49_out_of_case.txt");
const A3909: &str = include_str!("a3909_01.28.txt");
const A3953: &str = include_str!("a3953_03.23.txt");
const A3954: &str = include_str!("a3954_04.29.txt");
const A3957: &str = include_str!("a3957_03.90.txt");
const A3959: &str = include_str!("a3959_01.64.txt");
const A3968: &str = include_str!("a3968_01.65.txt");

/// The vendor UUID that ends in these five hex digits.
fn earbuds(suffix: u128) -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e70_0000 | suffix).expect("recognised")
}

/// What a row says about a model with a capture: its UUID digits, the capture, the state length, its
/// auto power off times and its touches in order.
struct Captured {
    suffix: u128,
    capture: &'static str,
    len: usize,
    minutes: &'static [u16],
    presses: &'static [Press],
}

const CAPTURED: &[Captured] = &[
    Captured {
        suffix: 0xb_3388,
        capture: A3388,
        len: 66,
        minutes: &[],
        presses: &[Press::Double, Press::Triple],
    },
    Captured {
        suffix: 0xb_3953,
        capture: A3953,
        len: 158,
        minutes: &[10, 20, 30, 60],
        presses: &[Press::Single, Press::Double, Press::Triple],
    },
    Captured {
        suffix: 0xb_3954,
        capture: A3954,
        len: 165,
        minutes: &[10, 20, 30, 60],
        presses: &[Press::Single, Press::Double, Press::Triple, Press::Long],
    },
    Captured {
        suffix: 0xb_3957,
        capture: A3957,
        len: 154,
        minutes: &[10, 20, 30, 60],
        presses: &[Press::Single, Press::Double, Press::Triple, Press::Long],
    },
    Captured {
        suffix: 0xb_3959,
        capture: A3959,
        len: 91,
        minutes: &[10, 20, 30, 60],
        presses: &[Press::Single, Press::Double, Press::Triple, Press::Long],
    },
    Captured {
        suffix: 0xb_3968,
        capture: A3968,
        len: 143,
        minutes: &[10, 20, 30, 60],
        presses: &[Press::Single, Press::Double, Press::Long],
    },
];

/// Every model here with a capture: the wire guard lists the state request for each, and nothing else.
pub(super) fn captured_models() -> impl Iterator<Item = &'static SoundcoreModel> {
    CAPTURED
        .iter()
        .map(|c| c.suffix)
        .chain([0xb_3909])
        .map(earbuds)
}

// derived-upstream: the model codes and names of OpenSCQ30's README and lib/i18n/en/openscq30-lib.ftl,
// b9d2bab; derived-private: PN-SC-1 (the last five hex digits are the model).
#[test]
fn every_code_is_recognised() {
    for (suffix, name) in [
        (0xb_3330, "C30i"),
        (0xb_3388, "AeroClip"),
        (0xb_3876, "V20i"),
        (0xb_3909, "Liberty 2 Pro"),
        (0xb_3926, "Life Dot 2S"),
        (0xb_3930, "Liberty 2 Pro+"),
        (0xb_3931, "Life Dot 2 NC"),
        (0xb_3933, "Life Note 3"),
        (0xb_3935, "Life A2 NC"),
        (0xb_3939, "Life P3"),
        (0xb_3944, "Life P2 Mini"),
        (0xb_3945, "Life Note 3S"),
        (0xb_3948, "A20i"),
        (0xb_3949, "P20i / P25i / R50i"),
        (0xb_3951, "Liberty Air 2 Pro"),
        (0xb_3953, "Liberty 4"),
        (0xb_3954, "Liberty 4 Pro"),
        (0xb_3957, "Liberty 5"),
        (0xb_3959, "P30i / R50i NC"),
        (0xb_3968, "Sport X20"),
        (0xd_1101, "C50i"),
    ] {
        let model = earbuds(suffix);
        assert_eq!(model.name, name);
        assert_eq!(model.upstream_name, format!("Soundcore {name}"));
    }
}

// derived-upstream: the packet, AutoPowerOffDuration and BUTTON_CONFIGURATION_SETTINGS of each model's
// file, b9d2bab. Our rule A1: the state is read only at the length of the capture.
#[test]
fn what_each_row_says() {
    for c in CAPTURED {
        let model = earbuds(c.suffix);
        assert_eq!(model.auto_power_off_minutes, c.minutes, "{}", model.name);
        let order: Vec<_> = model
            .button_order
            .iter()
            .map(|b| (b.press, b.side))
            .collect();
        let expected: Vec<_> = c
            .presses
            .iter()
            .flat_map(|p| [(*p, Side::Left), (*p, Side::Right)])
            .collect();
        assert_eq!(order, expected, "{}", model.name);
        let mut frame = state_frame(c.capture);
        assert_eq!(frame.body.len(), c.len, "{}", model.name);
        let s = state(model, c.capture);
        let read: Vec<_> = s.gestures.iter().map(|(b, _)| *b).collect();
        assert_eq!(read, model.button_order, "{}", model.name);
        assert_eq!(model.unported(Feature::Gestures), None, "{}", model.name);
        assert_eq!(model.unported(Feature::Equalizer), None, "{}", model.name);
        frame.body.push(0);
        assert_eq!(
            decode(&frame, model),
            Ok(Message::StateLayoutNotPorted { len: c.len + 1 }),
            "{}",
            model.name
        );
        // rule H6: no source shows that these models answer the probe at any time
        assert!(!model.silence_check, "{}", model.name);
    }
}

// observed, second hand: captures/a3959_01.64.txt. OpenSCQ30 a3959.rs:167-184 asserts the batteries (of 10);
// the rest are the user's bytes in the order of a3959/packets/inbound/state_update.rs:69-90, b9d2bab.
#[test]
fn the_p30i_state() {
    let model = earbuds(0xb_3959);
    let s = state(model, A3959);
    assert_eq!(s.earbud_link, Some((1, 1)));
    assert_eq!((s.left, s.right, s.case), (5, Some(6), None));
    assert_eq!((model.battery_max, s.left_charging), (10, Some(0xff)));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.64"));
    assert_eq!(s.firmware_right.as_deref(), Ok("01.64"));
    assert_eq!(s.cycle, Some(0x33));
    assert_eq!(
        s.flags,
        [
            (Flag::TouchTone, 1),
            (Flag::SurroundSound, 0),
            (Flag::LowBatteryPrompt, 1),
            (Flag::GamingMode, 0)
        ]
    );
    assert_eq!(s.dual_enabled, Some(1));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(10)));
    assert_eq!((s.ldac, s.volume_limit), (None, None));
}

// observed, second hand: captures/a3953_03.23.txt; the values OpenSCQ30 a3953.rs:178-205 asserts, b9d2bab. It
// takes 5 as the highest level but says that it only ever saw 5 (a3953.rs:109-119), so no scale is
// claimed here.
#[test]
fn the_liberty_4_state() {
    let model = earbuds(0xb_3953);
    let s = state(model, A3953);
    assert_eq!(s.earbud_link, Some((1, 1)));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("03.23"));
    assert_eq!(s.firmware_right.as_deref(), Ok("03.23"));
    assert_eq!(s.cycle, Some(3));
    assert_eq!(
        s.flags,
        [
            (Flag::AutoPlayPause, 1),
            (Flag::WearingTone, 1),
            (Flag::LowBatteryPrompt, 1)
        ]
    );
    assert_eq!((s.ldac, s.dual_enabled), (Some(0), Some(0)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!((s.case, s.volume_limit), (None, None));
    for feature in [Feature::EarbudBattery, Feature::CaseBattery] {
        assert!(model.unported(feature).is_some(), "{feature:?}");
    }
}

// derived-upstream: OpenSCQ30 a3953/packets/state_update.rs:106-128 (byte 103 says how long the block after
// it is, and every later field moves with it), b9d2bab. Our rule A1: another value is another layout,
// whatever the length.
#[test]
fn a_liberty_4_state_arranged_otherwise_is_not_read() {
    let mut frame = state_frame(A3953);
    assert_eq!(frame.body.get(103), Some(&18));
    frame.body[103] = 20;
    assert_eq!(
        decode(&frame, earbuds(0xb_3953)),
        Ok(Message::StateLayoutNotPorted { len: 158 })
    );
}

// observed, second hand: captures/a3957_03.90.txt. OpenSCQ30 a3957.rs:190-230 asserts the batteries (9/10, 9/10
// and case 3/10, from 8, 8 and 2), the firmware and gaming mode; the rest are the user's bytes in the order
// of a3957/packets/inbound/state_update.rs:89-123, b9d2bab.
#[test]
fn the_liberty_5_state() {
    let model = earbuds(0xb_3957);
    let s = state(model, A3957);
    assert_eq!(s.earbud_link, Some((0, 1)));
    assert_eq!((s.left, s.right, s.case), (8, Some(8), Some(2)));
    assert_eq!((model.battery_max, model.case_battery_max), (10, 10));
    assert_eq!(model.battery_offset, 1);
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("03.90"));
    assert_eq!(s.firmware_right.as_deref(), Ok("03.90"));
    assert_eq!(s.cycle, Some(0x33));
    assert_eq!(
        s.flags,
        [
            (Flag::WearingTone, 1),
            (Flag::LowBatteryPrompt, 1),
            (Flag::SoundLeakCompensation, 0),
            (Flag::AutoPlayPause, 1),
            (Flag::TouchTone, 1),
            (Flag::GamingMode, 0)
        ]
    );
    assert_eq!((s.ldac, s.dual_enabled), (Some(0), Some(1)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!(s.volume_limit, Some((0, 90, 0)));
}

// observed, second hand: captures/a3954_04.29.txt, with the values that SoundcoreNext's core/data/a3954-state.json expects of it, c1bf3e6. The
// same layout, read in the vendor's app: PairFree docs/soundcore/PROTOCOL.md:709-711, 629c134. The gap between two commands:
// SoundcoreNext .scratch/a3954-settings/issues/04-live-acceptance.md:73-81 (250 ms is the least, 350 worked).
#[test]
fn the_liberty_4_pro_state() {
    let model = earbuds(0xb_3954);
    let s = state(model, A3954);
    assert_eq!(s.earbud_link, Some((1, 1)));
    assert_eq!((s.left, s.right, s.case), (96, Some(98), Some(9)));
    assert_eq!((model.battery_offset, model.battery_max), (0, 100));
    assert_eq!(model.case_battery_max, 10);
    assert_eq!(model.layout.case_battery_offset, Some(1));
    assert_eq!(model.layout.case_battery_none, Some(0xff));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("04.29"));
    assert_eq!(s.firmware_right.as_deref(), Ok("04.29"));
    assert_eq!(s.cycle, Some(0x33));
    assert_eq!(
        s.flags,
        [
            (Flag::LowBatteryPrompt, 1),
            (Flag::SoundLeakCompensation, 0),
            (Flag::AutoPlayPause, 0)
        ]
    );
    assert_eq!((s.ldac, s.dual_enabled), (Some(1), Some(1)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!(s.volume_limit, Some((0, 90, 0)));
    assert_eq!(model.timing.tx_gap_ms, 350);
}

// observed, second hand: captures/a3968_01.65.txt; the values OpenSCQ30 a3968.rs:155-195 asserts, b9d2bab.
#[test]
fn the_sport_x20_state() {
    let model = earbuds(0xb_3968);
    let s = state(model, A3968);
    assert_eq!(s.earbud_link, Some((0, 1)));
    assert_eq!((s.left, s.right, s.case), (5, Some(5), Some(2)));
    assert_eq!((model.battery_max, model.case_battery_max), (5, 5));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.65"));
    assert_eq!(s.firmware_right.as_deref(), Ok("01.65"));
    assert_eq!(s.cycle, Some(0x37));
    assert_eq!(s.flags, [(Flag::SurroundSound, 1), (Flag::TouchTone, 0)]);
    assert_eq!((s.ldac, s.dual_enabled), (None, Some(1)));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(30)));
    assert_eq!(s.volume_limit, None);
}

// derived-private: PN-SC-1 (the UUID); derived-upstream: OpenSCQ30 README.md:54 (the code and the name), b9d2bab. The
// C50i is the one model here whose UUID has `d` before its code; `b` there is another model.
#[test]
fn the_c50i_is_recognised_by_its_own_digit() {
    assert_eq!(
        model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_1101).map(|m| m.name),
        None
    );
    assert_eq!(
        model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7d_3947).map(|m| m.name),
        None
    );
    // The P31i (D1202) and the Sleep A30 (D1301) have a UUID of their own with `d`, from OpenSCQ30's simulator files
    // (docs/soundcore-id-audit.md); with `b` nothing is guessed. Changed on 2026-12-18, when the two were
    // recognised: before, this loop asserted that neither letter gave a model.
    for (code, name) in [(0x1202, "P31i"), (0x1301, "Sleep A30")] {
        let vendor = 0x0cf1_2d31_fac3_4553_bd80_d683_2e70_0000 | code;
        assert_eq!(model_of(vendor | 0xb_0000), None, "{vendor:x}");
        assert_eq!(model_of(vendor | 0xd_0000).map(|m| m.name), Some(name));
    }
}

// observed, second hand: captures/a3388_01.49.txt and a3388_01.49_out_of_case.txt. OpenSCQ30 a3388.rs:232-236 and
// :263-276 assert 10/10, 8/10, the firmware and that 0xff is no case level; the rest are the users' bytes in
// the order of a3388/packets/inbound/state_update.rs:78-99, b9d2bab.
#[test]
fn the_aeroclip_states() {
    let model = earbuds(0xb_3388);
    let s = state(model, A3388);
    assert_eq!(s.earbud_link, Some((0, 1)));
    assert_eq!((s.left, s.right, s.case), (9, Some(9), Some(5)));
    assert_eq!((model.battery_offset, model.battery_max), (1, 10));
    assert_eq!((s.left_charging, s.right_charging), (None, None));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.49"));
    assert_eq!(s.firmware_right.as_deref(), Ok("01.49"));
    assert_eq!(s.flags, [(Flag::TouchTone, 1), (Flag::LowBatteryPrompt, 1)]);
    assert_eq!(s.dual_enabled, Some(1));
    assert_eq!((s.cycle, s.auto_power_off, s.ldac), (None, None, None));
    let out = state(model, A3388_OUT);
    assert_eq!(out.earbud_link, Some((1, 1)));
    assert_eq!((out.left, out.right, out.case), (7, Some(7), Some(0xff)));
    assert_eq!(model.layout.case_battery_none, Some(0xff));
}

// observed, second hand: captures/a3909_01.28.txt. OpenSCQ30 a3909.rs:174-205 asserts 5/5 and not charging for the
// right earbud and nothing for the left (its level is 0xff), and the touches in the order of
// BUTTON_CONFIGURATION_SETTINGS (one side after the other), b9d2bab. The firmware and the serial number are
// in another reply (01 05), which this app does not ask for.
#[test]
fn the_liberty_2_pro_state() {
    let model = earbuds(0xb_3909);
    let s = state(model, A3909);
    assert_eq!(s.earbud_link, Some((1, 0)));
    assert_eq!((s.left, s.right, s.case), (0xff, Some(5), None));
    assert_eq!((model.battery_offset, model.battery_max), (0, 5));
    assert_eq!((s.left_charging, s.right_charging), (Some(0), Some(0)));
    assert_eq!(
        (model.layout.firmware_left, model.layout.serial),
        (None, None)
    );
    assert_eq!(s.firmware_left, Err(FieldError::Empty));
    assert_eq!(s.firmware_right, Err(FieldError::Empty));
    assert_eq!((s.flags, s.gestures.len()), (vec![], 4));
    assert_eq!(model.unported(Feature::Gestures), None);
    assert_eq!((s.cycle, s.auto_power_off, s.ldac), (None, None, None));
    assert_eq!((s.dual_enabled, s.volume_limit), (None, None));
    for feature in [Feature::Firmware, Feature::Equalizer] {
        assert!(model.unported(feature).is_some(), "{feature:?}");
    }
    let order: Vec<_> = model
        .button_order
        .iter()
        .map(|b| (b.side, b.press))
        .collect();
    assert_eq!(
        order,
        [
            (Side::Left, Press::Double),
            (Side::Left, Press::Long),
            (Side::Right, Press::Double),
            (Side::Right, Press::Long)
        ]
    );
    let mut longer = state_frame(A3909);
    longer.body.push(0);
    assert_eq!(
        decode(&longer, model),
        Ok(Message::StateLayoutNotPorted { len: 37 })
    );
    assert!(!model.silence_check);
}
