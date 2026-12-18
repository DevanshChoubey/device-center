//! The other earbuds of `OpenSCQ30`: recognition of every one, and the state of those with a published
//! capture. The expected values are the ones `OpenSCQ30` asserts for the same packet, unless a test says
//! otherwise.

use super::super::messages::{Message, SoundcoreAutoPowerOff, decode};
use super::super::models::{Feature, Flag, Press, Side, SoundcoreModel};
use super::states::{model_of, state, state_frame};

const A3959: &str = include_str!("a3959_01.64.txt");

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

const CAPTURED: &[Captured] = &[Captured {
    suffix: 0xb_3959,
    capture: A3959,
    len: 91,
    minutes: &[10, 20, 30, 60],
    presses: &[Press::Single, Press::Double, Press::Triple, Press::Long],
}];

// derived-upstream: the model codes and names of OpenSCQ30's README and lib/i18n/en/openscq30-lib.ftl,
// b9d2bab; derived-private: PN-SC-1 (the last five hex digits are the model).
#[test]
fn every_code_is_recognised() {
    for (suffix, name) in [
        (0xb_3944, "Life P2 Mini"),
        (0xb_3945, "Life Note 3S"),
        (0xb_3948, "A20i"),
        (0xb_3949, "P20i / P25i / R50i"),
        (0xb_3959, "P30i / R50i NC"),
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
        assert_eq!(s.gestures, [], "{}", model.name);
        for feature in [Feature::Gestures, Feature::Equalizer] {
            assert!(
                model.unported(feature).is_some(),
                "{} {feature:?}",
                model.name
            );
        }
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
    assert_eq!((s.left, s.right, s.case), (5, 6, None));
    assert_eq!((model.battery_max, s.left_charging), (10, 0xff));
    assert_eq!(s.firmware_left.as_deref(), Ok("01.64"));
    assert_eq!(s.firmware_right.as_deref(), Ok("01.64"));
    assert_eq!(s.cycle, Some(0x33));
    assert_eq!(
        s.flags,
        [
            (Flag::TouchTone, 1),
            (Flag::SurroundSound, 0),
            (Flag::LowBatteryPrompt, 1)
        ]
    );
    assert_eq!(s.dual_enabled, Some(1));
    assert_eq!(s.auto_power_off, Some(SoundcoreAutoPowerOff::Minutes(10)));
    assert_eq!((s.ldac, s.volume_limit), (None, None));
}
