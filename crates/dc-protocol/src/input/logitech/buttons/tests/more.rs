//! The second layer, the functions of a button, the steps, the lift-off distance and the lights; and format 7, on a mouse
//! that is made up of the layout two sources describe (`docs/popular-mice.md`, note 8).

use dc_core::input::{Colour, LiftOff, Light, LightEffect, LightZone};

use super::*;

/// A profile of format 7. Synthetic: its places are those of libratbag's pull request 1676 (30ffb475, `src/hidpp20.c` lines
/// 2370 to 2406) and Solaar's 3345 (e924b993, `hidpp20.py` lines 1562 to 1620), its values are made up.
fn wide_profile() -> Vec<u8> {
    let mut sector = vec![0xFF; 255];
    // 1000 Hz by the receiver, 500 Hz by cable; it begins with the second step and shifts to the first.
    sector.splice(..4, [3, 2, 1, 0]);
    let stages = [800_u16, 1600, 3200, 0, 0].map(|dpi| {
        let [low, high] = dpi.to_le_bytes();
        [low, high, low, high, 2]
    });
    sector.splice(4..29, stages.concat());
    let buttons = [1, 2, 4, 8, 0x10].map(|bit| [0x80, 1, 0, bit]);
    sector.splice(48..68, buttons.concat());
    sector::seal(&mut sector);
    sector
}

/// derived-upstream: Ad1FPS/Featherweight 7c006c14, `docs/ONBOARD_PROFILES.md`: what a real `PRO X SUPERLIGHT 2` says of its
/// memory (format 7, five buttons, 255 bytes).
const WIDE: [u8; 11] = [1, 7, 1, 5, 1, 5, 16, 0, 255, 0x0A, 4];

fn wide_mouse() -> Mouse {
    let mut mouse = Mouse {
        name: "PRO X 2",
        says: WIDE,
        step: 1,
        ..Mouse::default()
    };
    for sector in &mut mouse.memory[1..] {
        *sector = wide_profile();
    }
    mouse
}

fn hero() -> Mouse {
    Mouse {
        name: "G502 HERO Gaming Mouse",
        ..Mouse::default()
    }
}

/// The places in the profile in use that are not as in `before`, without the checksum.
fn differ(before: &[u8], mouse: &Mouse) -> Vec<usize> {
    let pairs = before.iter().zip(mouse.profile()).enumerate();
    let other = pairs.filter(|(at, (a, b))| a != b && *at < 253);
    other.map(|(at, _)| at).collect()
}

fn function(function: MouseFunction) -> KeyChange {
    KeyChange::Function(function)
}

const RED: Colour = Colour { r: 255, g: 0, b: 0 };

fn one_colour(zone: LightZone) -> InputSetting {
    let light = Light {
        effect: LightEffect::Static,
        colour: Some(RED),
        second: None,
        speed: None,
    };
    InputSetting::Light(zone, light)
}

#[test]
fn every_function_is_stored_in_either_layer_and_the_original_comes_back() {
    for (mut mouse, first, second) in [(Mouse::default(), 32, 96), (wide_mouse(), 48, 112)] {
        let before = mouse.memory.clone();
        let mut copy = copy_of(&mut mouse);
        let all = read_of(&mut mouse).functions;
        // Eight of the mouse itself, and five keys of the computer.
        assert_eq!(all.len(), 13, "{all:?}");
        for (place, at) in [(4, first), (0x104, second)] {
            for f in all.clone() {
                let done = change(&mut mouse, &mut copy, place, function(f));
                let KeyOutcome::Confirmed(now) = done else {
                    panic!("{f:?}: {done:?}");
                };
                assert_eq!(action(&now, place), KeyAction::Function(f));
                let changed = keys::changed(&copy, &now).unwrap();
                assert_eq!(changed.len(), 1);
                assert_eq!(changed[0].position, KeyPosition(place));
                let own = at + 12..at + 16;
                let places = differ(&before[1], &mouse);
                assert!(places.iter().all(|p| own.contains(p)), "{places:?}");
            }
            let done = change(&mut mouse, &mut copy, place, KeyChange::Original);
            assert!(matches!(done, KeyOutcome::Confirmed(_)));
            assert_eq!(mouse.memory, before);
        }
    }
}

#[test]
fn a_mouse_offers_only_what_it_says_it_can() {
    let mut mouse = Mouse::default();
    // Neither a second layer nor another resolution while held, and one profile.
    mouse.says[9] = 0;
    mouse.memory[0][6] = 0;
    sector::seal(&mut mouse.memory[0]);
    let reading = read_of(&mut mouse);
    assert!(reading.offers.iter().all(|o| o.position.0 < 0x100));
    for none in [
        MouseFunction::DpiShift,
        MouseFunction::ProfileNext,
        MouseFunction::LayerHeld,
    ] {
        assert!(!reading.functions.contains(&none), "{none:?}");
    }
    let settings = settings_of(&mut mouse);
    let has = |field| settings.offers.iter().any(|o| o.field == field);
    assert!(!has(InputField::DpiShift) && has(InputField::DpiStart));
    // A place of the second layer that the copy has is still not one that can be changed.
    let mut copy = copy_of(&mut mouse);
    let end = change(&mut mouse, &mut copy, 0x104, KeyChange::Off);
    assert_eq!(end, KeyOutcome::Refused(NotChanged::NoSuchKey));
    assert_eq!(mouse.stored, 0);
}

#[test]
fn main_buttons_and_macros_of_the_second_layer_stay() {
    let mut mouse = Mouse::default();
    mouse.put(|s| shape().set_binding(s, 1, 9, [0, 6, 0, 0]));
    let mut copy = copy_of(&mut mouse);
    for (place, why) in [(0x101, MAIN), (0x102, MAIN), (0x109, MACRO)] {
        let place = KeyPosition(place);
        let refused = keys::change(model(), 1, &mut copy, place, KeyChange::Off, at(0));
        assert_eq!(refused.err(), Some(NotChanged::ReadOnly(why)));
    }
    let held = function(MouseFunction::DpiHeld(400));
    let refused = keys::change(model(), 1, &mut copy, KeyPosition(4), held, at(0));
    assert_eq!(refused.err(), Some(NotChanged::NotPossible));
}

#[test]
fn a_model_whose_second_layer_nobody_changed_says_so() {
    let says = |name| {
        let mut mouse = Mouse {
            name,
            ..Mouse::default()
        };
        let reading = read_of(&mut mouse);
        (reading.not_tried, reading.layer_not_tried)
    };
    assert_eq!(says("G502 X LIGHTSPEED"), (false, false));
    assert_eq!(says("G502 HERO Gaming Mouse"), (false, false));
    assert_eq!(says("PRO X Wireless"), (true, false));
}

#[test]
fn each_setting_of_a_profile_changes_its_own_bytes_and_goes_back() {
    let steps = [
        (InputSetting::DpiShift(2), vec![2]),
        (InputSetting::DpiStart(0), vec![1]),
    ];
    let logo = (one_colour(LightZone::Logo), vec![208, 209, 216]);
    let stages = (one_colour(LightZone::Stages), vec![219, 220, 227]);
    let wide = [
        (InputSetting::DpiShift(2), vec![3]),
        (InputSetting::DpiStart(0), vec![2]),
        (InputSetting::LiftOff(LiftOff::Low), vec![8, 13, 18]),
        (InputSetting::PollingRate(4000), vec![0]),
        (InputSetting::Dpi(dpi(1500)), vec![9, 10, 11, 12]),
    ];
    let x_plus = Mouse {
        name: "G502 X PLUS",
        ..Mouse::default()
    };
    let light = one_colour(LightZone::Whole);
    let own = vec![219, 220, 227, 241, 242, 249, 252];
    for (mouse, changes) in [
        (Mouse::default(), steps.to_vec()),
        (hero(), [steps.to_vec(), vec![logo, stages]].concat()),
        (x_plus, vec![(light, own)]),
        (wide_mouse(), wide.to_vec()),
    ] {
        for (to, places) in changes {
            let mut mouse = mouse.clone();
            let before = mouse.memory.clone();
            let mut copy = copy_of(&mut mouse);
            let said = set(&mut mouse, &mut copy, &to);
            assert_eq!(value(&said, to.field()), to);
            assert_eq!(differ(&before[1], &mouse), places, "{to:?}");
            assert_eq!(value(&settings_of(&mut mouse), to.field()), to);
            // The step in use is the one from before.
            assert_eq!(mouse.step, if mouse.shape().is_wide() { 1 } else { 3 });
            let now = read_of(&mut mouse);
            let changed = keys::changed_settings(&copy, &now).unwrap();
            // One step is told as the list it is in.
            let one = to.field() == InputField::Dpi;
            let field = if one {
                InputField::DpiStages
            } else {
                to.field()
            };
            assert_eq!(changed, [field]);
            let end = restore(&mut mouse, &mut copy);
            assert!(matches!(end, KeyOutcome::Confirmed(_)));
            assert_eq!(mouse.memory, before, "{to:?}");
        }
    }
}

#[test]
fn the_lights_of_another_mouse_are_not_offered() {
    for name in ["G Pro Wireless Gaming Mouse", "G502 X LIGHTSPEED", "PRO X"] {
        let mut mouse = Mouse {
            name,
            ..Mouse::default()
        };
        let settings = settings_of(&mut mouse);
        let lights = |o: &dc_core::input::Offer| matches!(o.field, InputField::Light(_));
        assert!(!settings.offers.iter().any(lights), "{name}");
    }
}

#[test]
fn steps_of_format_7_are_read_and_a_new_one_lifts_off_as_the_first() {
    let mut mouse = wide_mouse();
    let known = settings_of(&mut mouse);
    assert_eq!(known.stored, Some(1));
    assert_eq!(
        value(&known, InputField::PollingRate),
        InputSetting::PollingRate(1000)
    );
    assert_eq!(value(&known, InputField::Dpi), InputSetting::Dpi(dpi(1600)));
    assert_eq!(
        value(&known, InputField::LiftOff),
        InputSetting::LiftOff(LiftOff::Medium)
    );
    assert_eq!(
        value(&known, InputField::DpiShift),
        InputSetting::DpiShift(0)
    );
    // Only the resolution and the rate were changed on a real one.
    let untried = [
        InputField::Profile,
        InputField::DpiShift,
        InputField::DpiStart,
        InputField::LiftOff,
    ];
    assert_eq!(known.not_tried, untried);
    mouse.put(|s| s[23] = 0xFF);
    let mut copy = copy_of(&mut mouse);
    let to = InputSetting::DpiStages(DpiStages {
        stages: [400, 800, 1600, 3200].map(dpi).to_vec(),
        active: 2,
    });
    let said = set(&mut mouse, &mut copy, &to);
    assert_eq!(value(&said, InputField::DpiStages), to);
    assert_eq!(mouse.profile()[19..24], [0x80, 0x0C, 0x80, 0x0C, 2]);
    assert_eq!(mouse.step, 2);
}

#[test]
fn steps_that_differ_by_direction_are_only_read() {
    let mut mouse = wide_mouse();
    mouse.put(|s| s[11] = 1);
    let settings = settings_of(&mut mouse);
    assert!(
        why(&settings, InputField::DpiStages)
            .unwrap()
            .contains("two directions")
    );
    assert!(why(&settings, InputField::Dpi).is_some());
    let now = value(&settings, InputField::Dpi);
    assert_eq!(now, InputSetting::Dpi(Dpi { x: 1600, y: 0x0601 }));
    // Three distances that are not the same are none.
    let mut mouse = wide_mouse();
    mouse.put(|s| s[13] = 3);
    let settings = settings_of(&mut mouse);
    assert!(
        !settings
            .offers
            .iter()
            .any(|o| o.field == InputField::LiftOff)
    );
}

// The older firmware of the same mouse: only one source says what its memory is like.
#[test]
fn format_6_is_only_read() {
    let mut mouse = wide_mouse();
    mouse.says[1] = 6;
    let settings = settings_of(&mut mouse);
    assert_eq!(settings.stored, None);
    assert!(settings.offers.iter().all(|o| o.read_only.is_some()));
    assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
}

/// Each kind of mouse with a change of a setting that its profile keeps.
fn changes() -> Vec<(Mouse, InputSetting)> {
    vec![
        (Mouse::default(), InputSetting::DpiShift(2)),
        (hero(), one_colour(LightZone::Logo)),
        (wide_mouse(), InputSetting::LiftOff(LiftOff::High)),
        (wide_mouse(), InputSetting::PollingRate(4000)),
    ]
}

#[test]
fn what_is_written_wrongly_is_put_back_at_once() {
    for fault in [Fault::Garbles, Fault::LosesAPart, Fault::Keeps] {
        for (mut mouse, to) in changes() {
            mouse.fault = fault;
            let before = mouse.memory.clone();
            let mut copy = copy_of(&mut mouse);
            let said = set(&mut mouse, &mut copy, &to);
            assert_ne!(value(&said, to.field()), to, "{fault:?} {to:?}");
            assert_eq!(mouse.memory, before, "{fault:?} {to:?}");
        }
    }
}

#[test]
fn a_mouse_that_goes_in_between_confirms_nothing_and_gets_its_copy_back() {
    for fault in [Fault::Gone, Fault::Sleeps] {
        for (mut mouse, to) in changes() {
            mouse.fault = fault;
            let before = mouse.memory.clone();
            let mut copy = copy_of(&mut mouse);
            let known = settings_of(&mut mouse);
            let talk = settings::change_stored(model(), 1, &known, &to, &mut copy, rested());
            let said = run!(talk.unwrap(), mouse).settings();
            let now = said.values.iter().find(|v| v.0 == to.field());
            assert!(now.is_none_or(|v| v.1.is_err()), "{fault:?}: {now:?}");
            assert_eq!(mouse.stored, 0, "it was written to again");
            // What it had written so far is lost, or a half of it is there.
            let half = mouse.writing.take().map_or_default(|(_, _, data)| data);
            mouse.memory[1][..half.len()].copy_from_slice(&half);
            mouse.memory[1][40] ^= 1;
            (mouse.away, mouse.asleep, mouse.fault) = (false, false, Fault::None);
            let end = restore(&mut mouse, &mut copy);
            assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
            assert_eq!(mouse.memory, before);
        }
    }
}

#[test]
fn a_mouse_that_sleeps_from_the_start_is_not_written_to() {
    for (mut mouse, to) in changes() {
        let mut copy = copy_of(&mut mouse);
        let known = settings_of(&mut mouse);
        mouse.asleep = true;
        let talk = settings::change_stored(model(), 1, &known, &to, &mut copy, rested());
        let said = run!(talk.unwrap(), mouse).settings();
        assert_eq!(said.values, []);
        let end = change(&mut mouse, &mut copy, 0x104, KeyChange::Off);
        assert!(matches!(end, KeyOutcome::NotRead(_)));
        assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
    }
}

#[test]
fn a_profile_with_a_wrong_checksum_is_not_changed() {
    for (mut mouse, to) in changes() {
        let mut copy = copy_of(&mut mouse);
        let known = settings_of(&mut mouse);
        let before = mouse.memory.clone();
        mouse.memory[1][150] ^= 1;
        let talk = settings::change_stored(model(), 1, &known, &to, &mut copy, rested());
        run!(talk.unwrap(), mouse);
        assert_eq!(mouse.stored, 0);
        let end = change(&mut mouse, &mut copy, 0x104, KeyChange::Off);
        assert_eq!(end, KeyOutcome::Refused(NotChanged::ReadOnly(DAMAGED)));
        let end = restore(&mut mouse, &mut copy);
        assert!(matches!(end, KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.memory, before);
    }
}

#[test]
fn a_copy_of_format_7_is_whole_and_of_no_other_format() {
    let copy = copy_of(&mut wide_mouse());
    let text = serde_json::to_string(&copy).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), copy);
    let other = text.replace("\"format\":7", "\"format\":5");
    assert_ne!(other, text);
    assert!(serde_json::from_str::<KeyBackup>(&other).is_err());
}

#[test]
fn the_buttons_of_a_g502_have_their_names() {
    let mut mouse = hero();
    let reading = read_of(&mut mouse);
    assert_eq!(reading.offers[5].name, "DPI shift button");
    assert_eq!(reading.offers[9].name, "Wheel tilt right");
    assert_eq!(reading.offers[14].name, "Layer 2, Back button");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    // The same as for the other format: the left button stays, and the copy comes back.
    #[test]
    fn any_changes_of_format_7_go_back(
        bytes in prop::collection::vec(any::<u8>(), 253),
        changes in prop::collection::vec((0_u8..7, 0_u8..2, 0_usize..5), 1..6),
    ) {
        let mut mouse = wide_mouse();
        let shape = mouse.shape();
        mouse.put(|s| {
            s[..253].copy_from_slice(&bytes);
            shape.set_binding(s, 0, 1, [0x80, 1, 0, 1]);
        });
        let before = mouse.profile().to_vec();
        let mut copy = copy_of(&mut mouse);
        let kinds = [KeyChange::Off, key_a(), function(MouseFunction::LayerHeld),
            KeyChange::Media(MediaKey::Mute), KeyChange::Original];
        for (button, layer, kind) in changes {
            let place = KeyPosition::in_layer(layer, button);
            if let Ok(talk) = keys::change(model(), 1, &mut copy, place, kinds[kind], rested()) {
                let _ = run!(talk, mouse).outcome();
            }
            prop_assert!(sector::is_whole(mouse.profile()));
            prop_assert_eq!(shape.binding(mouse.profile(), 0, 1), Some([0x80, 1, 0, 1]));
        }
        let _ = restore(&mut mouse, &mut copy);
        prop_assert_eq!(mouse.profile(), before.as_slice());
    }
}
