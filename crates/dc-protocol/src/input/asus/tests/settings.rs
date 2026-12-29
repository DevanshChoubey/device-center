use dc_core::ReadError;
use dc_core::input::{Colour, LiftOff, Light, LightEffect, LightZone, Limits};

use super::*;

const OMNI: u16 = 0x1ACE;
const KERIS: u16 = 0x1C0C;

fn colour(r: u8, g: u8, b: u8) -> Colour {
    Colour { r, g, b }
}

fn light(zone: LightZone, effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    let speed = None;
    InputSetting::Light(
        zone,
        Light {
            effect,
            colour,
            second: None,
            speed,
        },
    )
}

fn offered(settings: &Settings) -> Vec<InputField> {
    settings.offers.iter().map(|o| o.field).collect()
}

#[test]
fn a_keris_ii_origin_says_what_it_was_seen_to_have() {
    let said = Mouse::keris().read(OMNI);
    let has = |field| value(&said, field).unwrap();
    assert_eq!(
        has(InputField::DpiStages),
        stages(&[800, 1600, 2000, 3200], 2)
    );
    assert_eq!(has(InputField::PollingRate), InputSetting::PollingRate(500));
    assert_eq!(
        has(InputField::StraightLines),
        InputSetting::StraightLines(true)
    );
    assert_eq!(has(InputField::SleepAfter), InputSetting::SleepAfter(180));
    assert_eq!(has(InputField::Profile), InputSetting::Profile(0));
    let red = colour(0xFF, 0, 0);
    let logo = light(LightZone::Logo, LightEffect::Static, Some(red));
    assert_eq!(has(InputField::Light(LightZone::Logo)), logo);
    let strip = InputSetting::Brightness(LightZone::Strip, 72);
    assert_eq!(has(InputField::Brightness(LightZone::Strip)), strip);
    let InputSetting::StageColours(colours) = has(InputField::StageColours) else {
        panic!("it has colours");
    };
    assert_eq!(colours[1], colour(0xC1, 0, 0xFF));
    // Somebody changed each of them on a real one, and it takes no delay from the maker's app.
    assert_eq!(said.not_tried, []);
    assert!(!offered(&said).contains(&InputField::Debounce));
}

#[test]
fn a_changed_stage_keeps_its_colour_and_is_stored_after_the_mouse_said_so() {
    let mut mouse = Mouse::keris();
    let wanted = stages(&[800, 1600, 1650, 3200], 2);
    assert_eq!(mouse.set(OMNI, &wanted), Some(wanted));
    // As Armoury Crate sends one stage and then stores.
    let sent = [bytes("51 31 02 00 20 00 00 3d ff"), bytes("50 03")];
    assert_eq!(mouse.changes, sent);
}

#[test]
fn stages_are_added_removed_and_chosen() {
    let mut mouse = Mouse::keris();
    let three = stages(&[800, 1600, 2000], 0);
    assert_eq!(mouse.set(OMNI, &three), Some(three.clone()));
    let sent = [
        bytes("51 31 0a 00 03"),
        bytes("51 31 09 00 01"),
        bytes("50 03"),
    ];
    assert_eq!(mouse.changes, sent);
    let four = stages(&[800, 1600, 2000, 400], 0);
    assert_eq!(mouse.set(OMNI, &four), Some(four));
    // The fourth has the colour that it had.
    assert_eq!(mouse.changes[1], bytes("51 31 03 00 07 00 31 ff"));
    // One is too few.
    assert_eq!(mouse.set(OMNI, &stages(&[800], 0)), None);
}

#[test]
fn each_setting_is_one_report_with_the_rest_as_it_was_read() {
    let changes = [
        (InputSetting::PollingRate(1000), "51 31 04 00 03"),
        (InputSetting::StraightLines(false), "51 31 06"),
        // The warning at 20 % and the two behind it stay. The mouse said 0 and 1 for them.
        (InputSetting::SleepAfter(300), "51 37 00 00 03 00 14 00 01"),
        (InputSetting::SleepAfter(0), "51 37 00 00 ff 00 14 00 01"),
        (
            InputSetting::Brightness(LightZone::Wheel, 100),
            "51 28 01 00 01 64 00 00 ff",
        ),
        (
            light(LightZone::Logo, LightEffect::Spectrum, None),
            "51 28 00 00 02 50 ff",
        ),
        (
            light(LightZone::Strip, LightEffect::Static, Some(colour(1, 2, 3))),
            "51 28 02 00 00 48 01 02 03",
        ),
    ];
    for (wanted, sent) in changes {
        let mut mouse = Mouse::keris();
        assert_eq!(mouse.set(OMNI, &wanted), Some(wanted.clone()));
        let mut without_zeros = bytes(sent);
        while without_zeros.last() == Some(&0) {
            without_zeros.pop();
        }
        assert_eq!(mouse.changes, [without_zeros, bytes("50 03")], "{sent}");
    }
}

#[test]
fn by_cable_the_same_goes_without_a_number() {
    let mut mouse = Mouse::keris();
    mouse.number = 0;
    let wanted = InputSetting::PollingRate(250);
    assert_eq!(mouse.set(KERIS, &wanted), Some(wanted));
    // Nothing is asked that only a receiver has.
    assert!(!mouse.asked.contains(&bytes("7d 20 02")));
}

#[test]
fn a_change_the_mouse_does_not_keep_is_sent_once_and_not_stored() {
    let mut mouse = Mouse::keris();
    mouse.forgetful = true;
    let after = mouse.set(OMNI, &InputSetting::PollingRate(1000));
    assert_eq!(after, Some(InputSetting::PollingRate(500)));
    assert_eq!(mouse.changes, [bytes("51 31 04 00 03")]);
}

#[test]
fn what_it_has_already_is_not_sent() {
    let mut mouse = Mouse::keris();
    let same = stages(&[800, 1600, 2000, 3200], 2);
    assert_eq!(mouse.set(OMNI, &same), Some(same));
    assert_eq!(mouse.changes, NOTHING);
}

#[test]
fn a_sleeping_mouse_takes_nothing_and_is_away() {
    let mut mouse = Mouse::keris();
    let known = mouse.read(OMNI);
    mouse.asleep = true;
    let wanted = InputSetting::PollingRate(1000);
    let after = mouse.talk(change(model(OMNI), 0, &known, &wanted).unwrap());
    let away = Err(ReadError::NotConnected);
    assert_eq!(after.values, [(InputField::PollingRate, away)]);
    assert_eq!(mouse.changes, NOTHING);
}

#[test]
fn an_unplugged_receiver_ends_the_change() {
    let known = Mouse::keris().read(OMNI);
    let mut dialog = change(model(OMNI), 0, &known, &InputSetting::StraightLines(false)).unwrap();
    let mut sent = 0;
    while let Some(next) = dialog.next() {
        sent += u32::from(next.frame.is_some());
        assert!(sent < 5);
        if next.read {
            dialog.answer(&[]);
        }
    }
    let silent = Err(ReadError::NoReply);
    assert_eq!(
        dialog.settings().values,
        [(InputField::StraightLines, silent)]
    );
}

#[test]
fn another_mouse_behind_the_receiver_takes_nothing_it_does_not_have() {
    let mut mouse = Mouse::keris();
    let known = mouse.read(OMNI);
    // A Strix Impact III Wireless: no source agrees on its light.
    mouse
        .says
        .insert([0xA0, 0, 0], bytes("a0 00 01 00 d7 1a 03 05"));
    let wanted = InputSetting::Brightness(LightZone::Logo, 10);
    let after = mouse.talk(change(model(OMNI), 0, &known, &wanted).unwrap());
    assert_eq!(after, Settings::default());
    assert_eq!(mouse.changes, NOTHING);
}

// `51 35` sets it, and the same command calibrates: ASUS Gear Link calls it `setCalibration`.
#[test]
fn the_height_is_neither_asked_for_nor_offered_nor_changed() {
    for (product, number) in [(OMNI, 3), (KERIS, 0), (0x1A92, 0)] {
        let mut mouse = Mouse::keris();
        mouse.number = number;
        let said = mouse.read(product);
        assert!(!offered(&said).contains(&InputField::LiftOff));
        assert!(mouse.asked.iter().all(|a| a[..2] != [0x12, 6]));
        let wanted = InputSetting::LiftOff(LiftOff::Low);
        assert_eq!(mouse.set(product, &wanted), None);
        assert_eq!(mouse.changes, NOTHING);
    }
}

#[test]
fn a_change_whose_answer_the_helper_program_does_not_read_is_read_back_and_stored() {
    let mut mouse = Mouse::keris();
    mouse.listener = Listener::QuestionsOnly;
    let three = stages(&[800, 1600, 2050], 0);
    assert_eq!(mouse.set(OMNI, &three), Some(three.clone()));
    assert_eq!(mouse.changes.len(), 4);
    assert_eq!(mouse.changes[3], bytes("50 03"));
    // Each goes out once, also when the mouse does not keep it, and then nothing is stored.
    mouse.forgetful = true;
    let after = mouse.set(OMNI, &InputSetting::PollingRate(1000));
    assert_eq!(after, Some(InputSetting::PollingRate(500)));
    assert_eq!(mouse.changes, [bytes("51 31 04 00 03")]);
    // By cable somebody listens: the first one without an answer is the last.
    let mut mouse = Mouse::keris();
    (mouse.number, mouse.listener) = (0, Listener::QuestionsOnly);
    assert_ne!(mouse.set(KERIS, &three), Some(three));
    assert_eq!(mouse.changes.len(), 1);
}

#[test]
fn stages_whose_directions_differ_are_only_shown() {
    let mut mouse = Mouse::keris();
    *mouse.at([0x12, 4, 2], 6) = 0x1F;
    let said = mouse.read(OMNI);
    let offer = said
        .offers
        .iter()
        .find(|o| o.field == InputField::DpiStages);
    assert!(
        offer
            .unwrap()
            .read_only
            .as_ref()
            .unwrap()
            .contains("differ")
    );
    assert!(value(&said, InputField::DpiStages).is_some());
}

#[test]
fn a_booster_has_the_rate_elsewhere_and_only_two_models_are_changed_with_it() {
    let mut mouse = Mouse::keris();
    mouse.says.insert([0x7D, 0x20, 2], bytes("7d 20 02 00 01"));
    let rate = |said: &Settings| {
        let offer = said
            .offers
            .iter()
            .find(|o| o.field == InputField::PollingRate);
        let offer = offer.unwrap().clone();
        (
            value(said, InputField::PollingRate),
            offer.read_only.is_some(),
        )
    };
    let shown = Some(InputSetting::PollingRate(8000));
    assert_eq!(rate(&mouse.read(OMNI)), (shown.clone(), true));
    // A Harpe Ace Aim Lab Edition behind the same receiver.
    mouse
        .says
        .insert([0xA0, 0, 0], bytes("a0 00 01 00 94 1a 03 05"));
    assert_eq!(rate(&mouse.read(OMNI)), (shown, false));
}

/// A Harpe II Ace by its cable: as its user reported it, with the light that G-Helper asks for as zone 0.
#[test]
fn a_harpe_ii_ace_has_one_light_with_the_number_that_it_took() {
    let mut mouse = Mouse::new(
        0,
        &[
            "12 00 00 00 17 00 08 00 05 07 00 03 ff ff 00 00 00 00 04",
            "12 07 00 00 64 02 14 01 11 00 00 01",
            "12 04 00 00 ff ff ff ff ff ff ff ff 63 06 02",
            "12 04 02 00 07 00 07 00 0f 00 0f 00 1f 00 1f 00 3f 00 3f",
            "12 04 03 00 ff 00 00 ff 00 ff 00 00 ff 00 ff",
            "12 03 00 00 02 32",
        ],
    );
    let said = mouse.read(0x1C69);
    let dpi = stages(&[400, 800, 1600, 3200], 2);
    assert_eq!(value(&said, InputField::DpiStages), Some(dpi));
    let red = light(
        LightZone::Wheel,
        LightEffect::Static,
        Some(colour(255, 0, 0)),
    );
    assert_eq!(mouse.set(0x1C69, &red), Some(red));
    assert_eq!(mouse.changes[0], bytes("51 28 00 00 00 32 ff"));
    let fast = InputSetting::PollingRate(8000);
    assert_eq!(mouse.set(0x1C69, &fast), Some(fast));
    assert_eq!(mouse.changes[0], bytes("51 31 04 00 06"));
}

/// A Gladius II Origin: two stages, so the rate, the delay and the straight lines are fields 2, 3 and 4.
#[test]
fn a_mouse_with_two_stages_has_its_settings_two_fields_earlier() {
    let mut mouse = Mouse::new(
        0,
        &[
            "12 00 00 00 00 00 00 00 00 00 00 02",
            "12 04 00 00 07 00 0f 00 03 00 02 00 01",
            "12 03 00 00 00 04 ff 00 00 01 02 00 ff 00 02 03 00 00 ff",
        ],
    );
    mouse.two = true;
    let said = mouse.read(0x1877);
    let has = |field| value(&said, field);
    assert_eq!(has(InputField::DpiStages), Some(stages(&[800, 1600], 1)));
    assert_eq!(
        has(InputField::PollingRate),
        Some(InputSetting::PollingRate(1000))
    );
    assert_eq!(has(InputField::Debounce), Some(InputSetting::Debounce(12)));
    assert_eq!(
        has(InputField::StraightLines),
        Some(InputSetting::StraightLines(true))
    );
    let wheel = InputField::Brightness(LightZone::Wheel);
    assert_eq!(
        has(wheel),
        Some(InputSetting::Brightness(LightZone::Wheel, 50))
    );
    for (wanted, sent) in [
        (InputSetting::PollingRate(500), "51 31 02 00 02"),
        (InputSetting::Debounce(32), "51 31 03 00 07"),
        (stages(&[800, 12000], 1), "51 31 01 00 77"),
    ] {
        assert_eq!(mouse.set(0x1877, &wanted), Some(wanted));
        assert_eq!(mouse.changes[0], bytes(sent));
    }
    // Nobody is known to have tried any of it, and the profiles are counted differently.
    assert_eq!(said.not_tried, offered(&said));
    assert!(!offered(&said).contains(&InputField::Profile));
}

#[test]
fn a_mouse_whose_stage_only_its_button_chooses_takes_no_other() {
    let mut mouse = Mouse::new(
        0,
        &[
            "12 00 00 00 00 00 00 00 00 00 00 01",
            "12 04 00 00 07 00 0f 00 1f 00 27 00 03 00 02 00 00",
        ],
    );
    // The lights of a Keris Wireless are left out here: it does not answer for them.
    let known = mouse.read(0x1960);
    assert!(known.stage_by_button);
    let other = stages(&[800, 1600, 3200, 4000], 2);
    assert!(known.moves_stage(&other));
    assert!(change(model(0x1960), 0, &known, &other).is_none());
    let same = stages(&[900, 1600, 3200, 4000], 0);
    assert_eq!(mouse.set(0x1960, &same), Some(same));
    assert_eq!(mouse.changes, [bytes("51 31 00 00 08"), bytes("50 03")]);
}

#[test]
fn where_the_sources_disagree_nothing_is_offered() {
    let fields = |product: u16, answers: &[&str]| offered(&Mouse::new(0, answers).read(product));
    // A Pugio II: its resolutions are counted in steps of 50 by one source and of 100 by the other.
    let four = "12 04 00 00 07 00 0f 00 1f 00 27 00 03 00 02 00 00";
    let profile = "12 00 00 00 00 00 00 00 00 00 00 01";
    let all = fields(0x1906, &[profile, four]);
    assert!(!all.contains(&InputField::DpiStages) && all.contains(&InputField::PollingRate));
    // A Pugio: the rate of one is the straight lines of the other.
    let all = fields(0x1846, &[profile, four]);
    assert!(!all.contains(&InputField::PollingRate) && all.contains(&InputField::DpiStages));
    // Mice that one source alone has say only their battery.
    for product in [0x1D4C, 0x19F4, 0x1AF5, 0x1B67] {
        assert!(read(model(product), 0).is_none(), "{product:04x}");
    }
}

#[test]
fn an_effect_without_a_name_is_shown_as_such_and_not_written_back() {
    let mut mouse = Mouse::keris();
    // A comet, which G-Helper and OpenRGB have for all zones together.
    *mouse.at([0x12, 3, 0], 4) = 5;
    let said = mouse.read(OMNI);
    let logo = InputField::Light(LightZone::Logo);
    assert_eq!(
        value(&said, logo),
        Some(light(LightZone::Logo, LightEffect::Other, None))
    );
    assert_eq!(
        mouse.set(OMNI, &InputSetting::Brightness(LightZone::Logo, 10)),
        None
    );
    assert_eq!(mouse.changes, NOTHING);
}

#[test]
fn a_chakram_x_says_zone_0_for_each_of_its_lights() {
    // `RhoninSeiei/ChakramXControl` `fccef07f`, `lighting.py` 120-127, seen there on a real one.
    let mut mouse = Mouse::keris();
    mouse.number = 0;
    for zone in [1, 2] {
        *mouse.at([0x12, 3, zone], 2) = 0;
    }
    let said = mouse.read(0x1A18);
    let strip = InputField::Brightness(LightZone::Strip);
    assert_eq!(
        value(&said, strip),
        Some(InputSetting::Brightness(LightZone::Strip, 72))
    );
    let rates = said
        .offers
        .iter()
        .find(|o| o.field == InputField::PollingRate);
    assert_eq!(rates.unwrap().limits, Limits::Choices(vec![250, 500, 1000]));
}

#[test]
fn a_profile_is_used_and_not_stored() {
    let mut mouse = Mouse::keris();
    let second = InputSetting::Profile(1);
    assert_eq!(mouse.set(OMNI, &second), Some(second));
    assert_eq!(mouse.changes, [bytes("50 02 01")]);
    assert_eq!(mouse.set(OMNI, &InputSetting::Profile(5)), None);
}
