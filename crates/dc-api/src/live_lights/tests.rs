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
        stage_unknown: false,
        by_hand_only: false,
        kept_copy: None,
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
    follower.step(&now, BLUE, 1000);
    follower.saved(&follower.to_keep());
    follower.step(&now, BLUE, 1000);
    follower.saved(&follower.to_keep());
    let sent = follower.step(&now, BLUE, 1000);
    follower.sent(sent[0].0, &sent[0].1, 1000);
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
    follower.step(&shows, RED, 9500);
    follower.saved(&follower.to_keep());
    let again = follower.step(&shows, RED, 9500);
    assert_eq!(again.len(), 1);
    follower.sent(again[0].0, &again[0].1, 9500);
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
    assert_eq!(follow(&mut follower, &before, RED, 0), 1);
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
    follow(&mut follower, &before, RED, 0);
    let shows = [device(true, confirmed(LightEffect::Static, Some(RED)))];
    let back = follower.restore(&shows, 1000);
    assert_eq!(
        back,
        [(
            DeviceId::from_bytes([1; 16]),
            light(LightEffect::Spectrum, None)
        )]
    );
    follower.sent_back(back[0].0, 1000);
    // Gone once the device shows it.
    assert!(!follower.is_empty());
    assert_eq!(follower.restore(&before, 2000), []);
    assert!(follower.is_empty());
    // A device that nothing was sent to is not touched.
    let mut idle = Follower::default();
    idle.step(&shows, RED, 0);
    assert_eq!(idle.restore(&shows, 0), []);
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

const ID: [u8; 16] = [1; 16];

fn showing(colour: Colour) -> [InputSnapshot; 1] {
    [device(true, confirmed(LightEffect::Static, Some(colour)))]
}

fn spectrum() -> [InputSnapshot; 1] {
    [device(true, confirmed(LightEffect::Spectrum, None))]
}

/// One step with what is kept on the disk and what was asked taken by the device's queue, as the app does it.
fn follow(follower: &mut Follower, devices: &[InputSnapshot], colour: Colour, now: u64) -> usize {
    follower.step(devices, colour, now);
    follower.saved(&follower.to_keep());
    let mut out = follower.step(devices, colour, now);
    if out.is_empty() {
        follower.saved(&follower.to_keep());
        out = follower.step(devices, colour, now);
    }
    for (id, setting) in &out {
        follower.sent(*id, setting, now);
    }
    out.len()
}

#[test]
fn nothing_is_sent_before_the_old_light_is_kept() {
    let mut follower = Follower::default();
    assert_eq!(follower.step(&spectrum(), RED, 0), []);
    let kept = follower.to_keep();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].before.effect, LightEffect::Spectrum);
    follower.saved(&kept);
    // The colour is written down first, too.
    assert_eq!(follower.step(&spectrum(), RED, 10), []);
    follower.saved(&follower.to_keep());
    assert_eq!(follower.step(&spectrum(), RED, 20).len(), 1);
}

#[test]
fn the_old_light_is_kept_until_the_device_shows_it_again() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    // The device's queue was full: nothing was sent, so it is asked again.
    assert_eq!(follower.restore(&showing(RED), 10_000).len(), 1);
    assert_eq!(follower.restore(&showing(RED), 10_100).len(), 1);
    let back = follower.restore(&showing(RED), 10_200);
    follower.sent_back(back[0].0, 10_200);
    assert_eq!(follower.to_keep().len(), 1, "not confirmed yet");
    assert_eq!(follower.restore(&showing(RED), 10_300), []);
    assert_eq!(follower.restore(&spectrum(), 11_000), []);
    assert!(follower.is_empty());
}

#[test]
fn a_light_changed_by_hand_is_left_alone_until_the_person_chooses_again() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    follower.leave(DeviceId::from_bytes(ID));
    assert_eq!(follow(&mut follower, &showing(BLUE), RED, 10_000), 0);
    assert_eq!(follower.restore(&showing(BLUE), 20_000), []);
    follower.choose();
    follow(&mut follower, &showing(BLUE), RED, 30_000);
    assert_eq!(follower.to_keep()[0].before.colour, Some(BLUE));
}

#[test]
fn a_followed_colour_is_never_taken_for_the_old_light() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    follower.choose();
    follow(&mut follower, &showing(RED), BLUE, 10_000);
    assert_eq!(follower.to_keep()[0].before.effect, LightEffect::Spectrum);
}

#[test]
fn what_an_earlier_run_left_followed_goes_back() {
    let mut follower = Follower::default();
    let before = Light {
        effect: LightEffect::Spectrum,
        colour: None,
        second: None,
        speed: None,
    };
    follower.recover(vec![Kept {
        device: DeviceId::from_bytes(ID),
        zone: LightZone::Whole,
        before,
        last: [Some(RED), None, None],
    }]);
    // The mouse is away: it stays kept.
    assert_eq!(follower.restore(&[], 0), []);
    assert_eq!(follower.to_keep().len(), 1);
    assert_eq!(follower.restore(&showing(RED), 10).len(), 1);
}

fn left_behind(newest: Option<Colour>) -> Kept {
    Kept {
        device: DeviceId::from_bytes(ID),
        zone: LightZone::Whole,
        before: Light {
            effect: LightEffect::Spectrum,
            colour: None,
            second: None,
            speed: None,
        },
        last: [newest, None, None],
    }
}

#[test]
fn a_choice_made_since_the_last_run_is_not_written_over() {
    let mut follower = Follower::default();
    follower.recover(vec![left_behind(Some(RED))]);
    assert_eq!(follower.restore(&showing(BLUE), 0), []);
    assert_eq!(follower.to_keep(), [], "nothing is left to put back");
    // Nothing was ever sent: whatever it shows now is the person's.
    let mut follower = Follower::default();
    follower.recover(vec![left_behind(None)]);
    assert_eq!(follower.restore(&showing(BLUE), 0), []);
}

#[test]
fn the_last_followed_colour_is_kept_too() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    assert_eq!(follower.to_keep()[0].last, [Some(RED), None, None]);
}

#[test]
fn a_colour_that_another_program_set_ends_following() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    assert_eq!(follower.step(&showing(RED), RED, 1000), []);
    let green = Colour { r: 0, g: 255, b: 0 };
    assert_eq!(follow(&mut follower, &showing(green), BLUE, 10_000), 0);
    assert!(follower.left().contains(&DeviceId::from_bytes(ID)));
}

#[test]
fn a_restore_that_was_not_confirmed_keeps_the_old_light() {
    let mut follower = Follower::default();
    follow(&mut follower, &spectrum(), RED, 0);
    let refused = [device(
        true,
        WriteState::NotConfirmed {
            requested: light(LightEffect::Spectrum, None),
            last_confirmed: light(LightEffect::Static, Some(RED)),
        },
    )];
    let mut now = 10_000;
    for _ in 0..6 {
        for (id, _) in follower.restore(&showing(RED), now) {
            follower.sent_back(id, now);
        }
        follower.restore(&refused, now + 10);
        now += 10_000;
    }
    assert_eq!(follower.to_keep().len(), 1, "still to be put back");
    assert!(
        !follower.restoring(&refused),
        "nobody waits for it any more"
    );
    // Until the person chooses another light.
    follower.leave(DeviceId::from_bytes(ID));
    assert_eq!(follower.to_keep(), []);
}

// An hour of following is thousands of colours: the disk must not be made to sync for each.
#[test]
fn the_old_light_is_synced_once_and_the_colours_go_beside_it_unsynced() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let mut store = Store::new(dir.path().to_owned(), runtime.path().to_owned());
    let mut synced = 0;
    for step in 0..100 {
        let colour = Colour {
            r: step,
            g: 0,
            b: 0,
        };
        synced += u32::from(store.save(&[left_behind(Some(colour))]).unwrap());
    }
    assert_eq!(synced, 1);
    let old = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
    assert!(old.contains("\"last\":[null,null,null]"), "{old}");
    // The next start has both.
    let mut next = Store::new(dir.path().to_owned(), runtime.path().to_owned());
    assert_eq!(
        next.load(),
        [left_behind(Some(Colour { r: 99, g: 0, b: 0 }))]
    );
    // After a power cut the colour can be gone; the old light is not.
    std::fs::remove_file(runtime.path().join(LAST)).unwrap();
    assert_eq!(next.load(), [left_behind(None)]);
    assert!(!next.save(&[]).unwrap());
    assert!(!dir.path().join(FILE).exists());
}

// A program that is killed right after a colour went out must find that colour on the disk.
#[test]
fn a_colour_is_in_what_is_kept_before_it_goes_out() {
    let mut follower = Follower::default();
    let mut kept = Vec::new();
    for (now, colour) in [(0, RED), (1000, RED), (2000, RED), (3000, RED)] {
        if let Some((id, setting)) = follower.step(&spectrum(), colour, now).pop() {
            assert!(
                kept.iter().any(|k: &Kept| k.last.contains(&Some(RED))),
                "sent before it was written: {kept:?}"
            );
            follower.sent(id, &setting, now);
            return;
        }
        kept = follower.to_keep();
        follower.saved(&kept);
    }
    panic!("nothing was sent");
}

#[test]
fn a_colour_reported_a_little_differently_is_still_ours() {
    // Rounded, and read back at full brightness as a keyboard with hue and saturation does.
    let dim = Colour { r: 120, g: 0, b: 0 };
    for reported in [Colour { r: 252, g: 6, b: 3 }, RED, dim] {
        let mut follower = Follower::default();
        let mut now = 0;
        follow(&mut follower, &spectrum(), dim, now);
        for _ in 0..5 {
            now += 1000;
            follow(&mut follower, &showing(reported), dim, now);
        }
        assert!(follower.left().is_empty(), "{reported:?}");
        assert_eq!(follower.failed(), [], "{reported:?}");
        assert_eq!(follower.restore(&showing(reported), now + 10_000).len(), 1);
    }
}
