//! Made-up devices and colours; nothing was sent to a device.

use std::collections::BTreeMap;
use std::sync::Arc;

use dc_core::input::{InputField, Limits, Offer};
use dc_core::{Clock, DeviceId, Freshness, Reading, Timestamp};

use super::*;
use crate::input_devices::{InputDevices, InputSettings};

const RED: Colour = Colour { r: 255, g: 0, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };

fn light(effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    InputSetting::Light(
        LightZone::Whole,
        Light {
            effect,
            colour,
            second: None,
            speed: None,
        },
    )
}

fn read(value: WriteState<InputSetting>) -> Reading<WriteState<InputSetting>> {
    Reading::Value {
        value,
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(0),
        },
    }
}

/// A device that is on, whose light is `now` and is not stored when `volatile`.
fn device(volatile: bool, now: WriteState<InputSetting>) -> InputSnapshot {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let real = InputDevices::replay("device 1532 00ab\n", [0; 32], clock, Arc::new(|| {})).unwrap();
    real.listed().wait().unwrap();
    let mut s = real.snapshots().remove(0);
    s.peripheral.id = DeviceId::from_bytes([1; 16]);
    s.state = InputState::On;
    let field = InputField::Light(LightZone::Whole);
    let offer = Offer {
        field,
        limits: Limits::Light {
            effects: vec![LightEffect::Off, LightEffect::Static],
            speeds: 0,
            timed: Vec::new(),
            colours: true,
        },
        read_only: None,
        kept: false,
    };
    s.settings = Some(InputSettings {
        offers: vec![offer],
        values: BTreeMap::from([(field, read(now))]),
        profile_lights: BTreeMap::new(),
        not_tried: Vec::new(),
        new_effects: Vec::new(),
        unstored: if volatile {
            vec![(field, Unstored::Any)]
        } else {
            Vec::new()
        },
        unstored_tried: Vec::new(),
        light_traits: crate::input_devices::LightTraits::default(),
        left_out: None,
    });
    s
}

fn confirmed(effect: LightEffect, colour: Option<Colour>) -> WriteState<InputSetting> {
    WriteState::Confirmed(light(effect, colour))
}

#[test]
fn a_light_that_the_device_stores_is_left_alone() {
    let stored = device(false, confirmed(LightEffect::Static, Some(RED)));
    assert!(!can_follow(&stored));
    assert_eq!(Follower::default().step(&[stored], BLUE, 0), []);
}

#[test]
fn a_colour_is_sent_one_at_a_time_and_not_again_while_it_is_the_same() {
    let mut follower = Follower::default();
    let now = [device(true, confirmed(LightEffect::Spectrum, None))];
    let sent = follower.step(&now, BLUE, 1000);
    assert_eq!(
        sent,
        [(
            DeviceId::from_bytes([1; 16]),
            light(LightEffect::Static, Some(BLUE))
        )]
    );
    // Too soon after the last one.
    assert_eq!(follower.step(&now, RED, 1200), []);
    // It shows it: nothing more, also for a colour that differs a little.
    let shows = [device(true, confirmed(LightEffect::Static, Some(BLUE)))];
    assert_eq!(follower.step(&shows, BLUE, 5000), []);
    let close = Colour { r: 2, g: 2, b: 250 };
    assert_eq!(follower.step(&shows, close, 9000), []);
    assert_eq!(follower.step(&shows, RED, 9500).len(), 1);
    // While it waits, nothing more is sent.
    let waits = [device(
        true,
        WriteState::Pending {
            requested: light(LightEffect::Static, Some(RED)),
            last_confirmed: light(LightEffect::Static, Some(BLUE)),
            since: Timestamp::from_millis(0),
        },
    )];
    assert_eq!(follower.step(&waits, BLUE, 20_000), []);
}

#[test]
fn a_light_that_did_not_take_a_colour_is_left_and_said() {
    let mut follower = Follower::default();
    let before = [device(true, confirmed(LightEffect::Spectrum, None))];
    assert_eq!(follower.step(&before, RED, 0).len(), 1);
    let refused = [device(
        true,
        WriteState::NotConfirmed {
            requested: light(LightEffect::Static, Some(RED)),
            last_confirmed: light(LightEffect::Spectrum, None),
        },
    )];
    assert_eq!(follower.step(&refused, BLUE, 10_000), []);
    assert_eq!(follower.failed().len(), 1);
    assert_eq!(follower.step(&before, BLUE, 20_000), [], "not tried again");
}

#[test]
fn stopping_puts_back_what_was_there() {
    let mut follower = Follower::default();
    let before = [device(true, confirmed(LightEffect::Spectrum, None))];
    follower.step(&before, RED, 0);
    let shows = [device(true, confirmed(LightEffect::Static, Some(RED)))];
    let back = follower.restore(&shows);
    assert_eq!(
        back,
        [(
            DeviceId::from_bytes([1; 16]),
            light(LightEffect::Spectrum, None)
        )]
    );
    assert!(follower.is_empty());
    // A device that nothing was sent to is not touched.
    let mut idle = Follower::default();
    idle.step(&shows, RED, 0);
    assert_eq!(idle.restore(&shows), []);
}

#[test]
fn a_sequence_steps_and_fades() {
    let mut sequence = Sequence {
        colours: vec![RED, BLUE],
        pace: Pace::Fast,
        fade: false,
    };
    assert_eq!(sequence.at(0), Some(RED));
    assert_eq!(sequence.at(999), Some(RED));
    assert_eq!(sequence.at(1000), Some(BLUE));
    assert_eq!(sequence.at(2000), Some(RED));
    sequence.fade = true;
    assert_eq!(
        sequence.at(500),
        Some(Colour {
            r: 127,
            g: 0,
            b: 127
        })
    );
    // Back to the first after the last.
    assert_eq!(
        sequence.at(1500),
        Some(Colour {
            r: 127,
            g: 0,
            b: 127
        })
    );
    sequence.colours.clear();
    assert_eq!(sequence.at(5), None);
}

#[test]
fn loudness_keeps_a_faint_glow() {
    assert_eq!(loudness(RED, 100), RED);
    assert_eq!(loudness(RED, 50), Colour { r: 127, g: 0, b: 0 });
    assert_eq!(loudness(RED, 0), Colour { r: 20, g: 0, b: 0 });
}
