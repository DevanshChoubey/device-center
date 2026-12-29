//! Every report here is synthetic, laid out as `docs/research/input/logitech.md` describes (derived-doc,
//! 2026-12-23: Solaar e7304c4c, libratbag f77322f9, logiops d3a6685e). None was captured from a device.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;
use crate::input::logitech::stored::{NOT_A_MOUSE, UNKNOWN};
use crate::input::logitech::{RESOURCE_ERROR, ROOT};
use crate::input::{Family, find, guard, settings, unstored};

const BOLT: u16 = 0xC548;

/// A device with every feature, and what it holds. A write changes it.
#[derive(Debug, Clone)]
struct Fake {
    features: Vec<u16>,
    dpi_list: Vec<u16>,
    dpi: u16,
    rate_ms: u8,
    wheel: u8,
    /// 1: the onboard profiles decide, 2: the computer.
    mode: u8,
    light: Vec<u8>,
    /// Of every feature.
    version: u8,
    /// What it says it can do with the brightness.
    bright: u8,
    /// Effect ids by index.
    effects: Vec<u16>,
    /// Whether it takes what is written.
    obeys: bool,
    written: Vec<Vec<u8>>,
}

/// The list of a PRO X 2 (derived-upstream: hex-dump/perihub b1e940cd, `logitech-pro-x-2-receiver.json`).
const PRO_X_2: [u16; 18] = [
    100, 0xE001, 200, 0xE002, 500, 0xE005, 1000, 0xE00A, 2000, 0xE014, 5000, 0xE032, 10000, 0xE064,
    20000, 0xE07D, 32000, 0,
];

impl Default for Fake {
    fn default() -> Self {
        Self {
            features: vec![ADJUSTABLE_DPI, REPORT_RATE, SMART_SHIFT, COLOR_LED_EFFECTS],
            dpi_list: vec![200, 0xE000 + 50, 4000, 0],
            dpi: 800,
            rate_ms: 1,
            wheel: 2,
            mode: 2,
            light: vec![1, 10, 20, 30],
            version: 0,
            bright: 0,
            effects: vec![0, 1, 10, 3],
            obeys: true,
            written: Vec::new(),
        }
    }
}

impl Fake {
    /// The index of a feature: its place in the list, from 1.
    fn index_of(&self, feature: u16) -> u8 {
        let at = self.features.iter().position(|f| *f == feature);
        at.map_or(0, |i| u8::try_from(i.saturating_add(1)).unwrap())
    }

    fn params(&mut self, q: &[u8]) -> Vec<u8> {
        let (index, function, p) = (q[2], q[3] >> 4, &q[4..]);
        if index == ROOT {
            return match function {
                1 => vec![4, 5, p[2]],
                _ => vec![
                    self.index_of(u16::from_be_bytes([p[0], p[1]])),
                    0,
                    self.version,
                ],
            };
        }
        let feature = self.features[usize::from(index.saturating_sub(1))];
        match (feature, function) {
            (ONBOARD_PROFILES, 2) => vec![self.mode],
            (ADJUSTABLE_DPI, 1) => {
                let mut list = vec![0];
                list.extend(self.dpi_list.iter().flat_map(|v| v.to_be_bytes()));
                list
            }
            (ADJUSTABLE_DPI, 2) => {
                let [h, l] = self.dpi.to_be_bytes();
                vec![0, h, l, 3, 0x20]
            }
            // Two axes and the distance it is lifted, in two parts.
            (EXTENDED_DPI, 1) => vec![0, 5, 3],
            (EXTENDED_DPI, 2) => {
                let list = PRO_X_2.iter().flat_map(|v| v.to_be_bytes());
                let page = usize::from(p[2]).saturating_mul(13);
                p[..3]
                    .iter()
                    .copied()
                    .chain(list.skip(page).take(13))
                    .collect()
            }
            (EXTENDED_DPI, 5) => {
                let [h, l] = self.dpi.to_be_bytes();
                vec![0, h, l, 3, 0x20, h, l, 3, 0x20, 2]
            }
            (EXTENDED_RATE, 1) => vec![0, 0b111_1111],
            // By cable 1000, by the receiver what is set.
            (EXTENDED_RATE, 2) => vec![if p[0] == 1 { self.rate_ms } else { 3 }],
            (BRIGHTNESS, 0) => vec![0, 100, 5, 3 | self.bright, 0, 0],
            (BRIGHTNESS, 1) => vec![0, self.wheel],
            (REPORT_RATE, 0) => vec![0b1000_1011],
            (REPORT_RATE, 1) => vec![self.rate_ms],
            // Its force cannot be chosen.
            (SMART_SHIFT_ENHANCED, 0) => vec![0; 4],
            (SMART_SHIFT, 0) | (SMART_SHIFT_ENHANCED, 1) => vec![self.wheel, 10, 0],
            (COLOR_LED_EFFECTS, 0) => vec![2, 0, 0, 0, 1],
            (COLOR_LED_EFFECTS, 1) => vec![p[0], 0, p[0].saturating_add(1), 4, 0],
            (COLOR_LED_EFFECTS, 2) => {
                let [h, l] = self.effects[usize::from(p[1])].to_be_bytes();
                vec![p[0], p[1], h, l, 0, 0, 0x13, 0x88]
            }
            (COLOR_LED_EFFECTS, 0xE) => {
                let mut now = vec![p[0]];
                now.extend(&self.light);
                now
            }
            _ => {
                self.written.push(q.to_vec());
                if self.obeys {
                    self.write(feature, p);
                }
                p.to_vec()
            }
        }
    }

    fn write(&mut self, feature: u16, p: &[u8]) {
        match feature {
            ADJUSTABLE_DPI => self.dpi = u16::from_be_bytes([p[1], p[2]]),
            // The second axis and the distance as they were.
            EXTENDED_DPI => {
                assert_eq!((p[1..3].to_vec(), p[5]), (p[3..5].to_vec(), 2));
                self.dpi = u16::from_be_bytes([p[1], p[2]]);
            }
            BRIGHTNESS => self.wheel = p[1],
            REPORT_RATE | EXTENDED_RATE => self.rate_ms = p[0],
            SMART_SHIFT | SMART_SHIFT_ENHANCED => self.wheel = p[0],
            COLOR_LED_EFFECTS => self.light = p[1..12].to_vec(),
            other => panic!("{other:#06x} was written"),
        }
    }

    fn answer(&mut self, q: &[u8]) -> Vec<u8> {
        let mut params = self.params(q);
        params.resize(16, 0);
        let mut report = vec![0x11, q[1], q[2], q[3]];
        report.extend(params);
        report
    }
}

fn model(product: u16) -> &'static Model {
    find(0x046D, product).unwrap()
}

/// Runs a whole conversation; `answer` says what each question is answered with.
fn run(mut talk: Box<dyn Dialog>, mut answer: impl FnMut(&[u8]) -> Vec<u8>) -> Settings {
    let mut last = Vec::new();
    let mut exchanges = 0_u32;
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 500, "never ends");
        if let Some(frame) = next.frame {
            assert!(guard::allowed(Family::Logitech, frame.bytes()));
            last = frame.bytes().to_vec();
        }
        talk.answer(&answer(&last));
    }
    talk.settings()
}

fn read_of(fake: &mut Fake) -> Settings {
    run(settings::read(model(BOLT), 1).unwrap(), |q| fake.answer(q))
}

fn set(fake: &mut Fake, setting: &InputSetting) -> Option<Settings> {
    let known = read_of(fake);
    let talk = settings::change(model(BOLT), 1, &known, setting)?;
    Some(run(talk, |q| fake.answer(q)))
}

fn values(settings: &Settings) -> BTreeMap<InputField, InputSetting> {
    let value = |(f, v): &(InputField, Result<InputSetting, ReadError>)| (*f, v.clone().unwrap());
    settings.values.iter().map(value).collect()
}

fn offer(settings: &Settings, field: InputField) -> &Offer {
    settings.offers.iter().find(|o| o.field == field).unwrap()
}

fn light(effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    let light = Light {
        effect,
        colour,
        second: None,
        speed: None,
    };
    InputSetting::Light(LightZone::Logo, light)
}

const RED: Colour = Colour { r: 255, g: 0, b: 0 };

#[test]
fn the_offers_are_what_the_device_says_it_has() {
    let settings = read_of(&mut Fake::default());
    assert_eq!(
        offer(&settings, InputField::Dpi).limits,
        Limits::Dpi {
            fewest: 1,
            min: 200,
            max: 4000,
            step: 50,
            stages: 1
        }
    );
    assert_eq!(
        offer(&settings, InputField::PollingRate).limits,
        Limits::Choices(vec![125, 250, 500, 1000])
    );
    assert_eq!(
        offer(&settings, InputField::Light(LightZone::Logo)).limits,
        Limits::Light {
            // Every effect of the fake sits at its own id but breathing (10, at index 2).
            effects: vec![LightEffect::Off, LightEffect::Static, LightEffect::Spectrum],
            speeds: 0,
            timed: Vec::new(),
            colours: true,
        }
    );
    let values = values(&settings);
    assert_eq!(
        values[&InputField::Dpi],
        InputSetting::Dpi(Dpi { x: 800, y: 800 })
    );
    assert_eq!(
        values[&InputField::PollingRate],
        InputSetting::PollingRate(1000)
    );
    assert_eq!(
        values[&InputField::Wheel],
        InputSetting::Wheel(WheelMode::Steps)
    );
    let colour = Some(Colour {
        r: 10,
        g: 20,
        b: 30,
    });
    assert_eq!(
        values[&InputField::Light(LightZone::Logo)],
        light(LightEffect::Static, colour)
    );
    assert!(settings.offers.iter().all(|o| o.read_only.is_none()));
    // Two zones: the main one and the logo. The wheel has two: how it turns, and what frees it.
    assert_eq!(settings.offers.len(), 6);
}

#[test]
fn an_effect_is_offered_only_where_its_index_is_its_id() {
    let mut fake = Fake {
        effects: vec![1, 0, 10, 4],
        ..Fake::default()
    };
    let settings = read_of(&mut fake);
    // Indices 2 and 3 hold effects 10 and 3: neither source can be followed for them.
    assert!(
        settings
            .offers
            .iter()
            .all(|o| !matches!(o.field, InputField::Light(_)))
    );
}

#[test]
fn each_change_is_written_once_and_read_back() {
    for setting in [
        InputSetting::Dpi(Dpi { x: 1600, y: 1600 }),
        InputSetting::PollingRate(125),
        InputSetting::Wheel(WheelMode::Free),
        light(LightEffect::Static, Some(RED)),
    ] {
        let mut fake = Fake::default();
        let settings = set(&mut fake, &setting).unwrap();
        assert_eq!(fake.written.len(), 1, "{setting:?}");
        assert_eq!(
            values(&settings),
            BTreeMap::from([(setting.field(), setting)])
        );
    }
}

#[test]
fn the_extended_features_are_asked_their_own_way() {
    let new = || Fake {
        features: vec![EXTENDED_DPI, EXTENDED_RATE, BRIGHTNESS],
        wheel: 50,
        ..Fake::default()
    };
    let known = read_of(&mut new());
    let dpi = Limits::Dpi {
        fewest: 1,
        min: 100,
        max: 20000,
        step: 100,
        stages: 1,
    };
    assert_eq!(offer(&known, InputField::Dpi).limits, dpi);
    assert_eq!(
        offer(&known, InputField::PollingRate).limits,
        Limits::Choices(vec![125, 250, 500, 1000, 2000, 4000, 8000])
    );
    let brightness = InputField::Brightness(LightZone::Keys);
    assert_eq!(
        offer(&known, brightness).limits,
        Limits::Choices(vec![0, 13, 25, 50, 100])
    );
    assert_eq!(
        values(&known)[&brightness],
        InputSetting::Brightness(LightZone::Keys, 50)
    );
    let all = [InputField::Dpi, InputField::PollingRate, brightness];
    assert!(all.iter().all(|f| known.not_tried.contains(f)));
    for setting in [
        InputSetting::Dpi(Dpi { x: 1600, y: 1600 }),
        InputSetting::PollingRate(8000),
        InputSetting::Brightness(LightZone::Keys, 13),
    ] {
        let mut fake = new();
        let said = set(&mut fake, &setting).unwrap();
        assert_eq!(fake.written.len(), 1, "{setting:?}");
        assert_eq!(values(&said), BTreeMap::from([(setting.field(), setting)]));
    }
}

// While the device's own profiles decide, what is asked for would not count.
#[test]
fn the_extended_features_are_read_only_with_profiles() {
    let mut fake = Fake {
        features: vec![EXTENDED_DPI, EXTENDED_RATE, ONBOARD_PROFILES],
        mode: 1,
        ..Fake::default()
    };
    let known = read_of(&mut fake);
    for field in [InputField::Dpi, InputField::PollingRate] {
        assert!(offer(&known, field).read_only.is_some());
    }
}

#[test]
fn steps_that_get_wider_have_a_grid_that_fits_all_of_them() {
    let bytes = |list: &[u16]| -> Vec<u8> { list.iter().flat_map(|v| v.to_be_bytes()).collect() };
    // A G309 (derived-upstream, the same source): its last part has steps of 100.
    let g309 = [100, 0xE032, 12800, 0xE064, 25600, 0];
    assert_eq!(resolutions(&bytes(&g309)), Some((100, 25600, 100, true)));
    assert_eq!(resolutions(&bytes(&PRO_X_2)), Some((100, 20000, 100, true)));
    let g502 = [100, 0xE032, 25600, 0];
    assert_eq!(resolutions(&bytes(&g502)), Some((100, 25600, 50, true)));
}

#[test]
fn a_device_that_keeps_its_value_says_so() {
    let mut fake = Fake {
        obeys: false,
        ..Fake::default()
    };
    let settings = set(&mut fake, &InputSetting::Dpi(Dpi { x: 1600, y: 1600 })).unwrap();
    assert_eq!(
        values(&settings)[&InputField::Dpi],
        InputSetting::Dpi(Dpi { x: 800, y: 800 })
    );
}

#[test]
fn nothing_is_sent_for_a_value_that_is_not_offered() {
    for setting in [
        InputSetting::Dpi(Dpi { x: 1625, y: 1625 }),
        InputSetting::Dpi(Dpi { x: 800, y: 1600 }),
        InputSetting::PollingRate(333),
        light(LightEffect::Static, None),
        light(LightEffect::Wave, Some(RED)),
        InputSetting::SmartReel(true),
    ] {
        assert_eq!(set(&mut Fake::default(), &setting), None, "{setting:?}");
    }
}

#[test]
fn onboard_profiles_make_resolution_and_rate_read_only() {
    let with_profiles = |mode| {
        let mut fake = Fake {
            mode,
            ..Fake::default()
        };
        fake.features.push(ONBOARD_PROFILES);
        fake
    };
    for (mode, reason) in [(1, Some(NOT_A_MOUSE)), (2, None), (0, Some(UNKNOWN))] {
        let settings = read_of(&mut with_profiles(mode));
        for field in [InputField::Dpi, InputField::PollingRate] {
            let why = offer(&settings, field).read_only.as_deref();
            assert_eq!(why, reason, "mode {mode}");
        }
        assert_eq!(offer(&settings, InputField::Wheel).read_only, None);
        let lights = offer(&settings, InputField::Light(LightZone::Logo));
        assert_eq!(lights.read_only.as_deref(), Some(PROFILE_LIGHTS));
    }
}

// The profiles were switched on after the settings were read: the write is not sent.
#[test]
fn the_profiles_are_asked_again_before_a_change() {
    let mut fake = Fake::default();
    fake.features.push(ONBOARD_PROFILES);
    let known = read_of(&mut fake);
    fake.mode = 1;
    let wanted = InputSetting::PollingRate(125);
    let talk = settings::change(model(BOLT), 1, &known, &wanted).unwrap();
    let settings = run(talk, |q| fake.answer(q));
    assert_eq!(fake.written, Vec::<Vec<u8>>::new());
    assert_eq!(
        values(&settings)[&InputField::PollingRate],
        InputSetting::PollingRate(1000)
    );
}

#[test]
fn the_enhanced_wheel_feature_is_asked_its_own_way() {
    let mut fake = Fake {
        features: vec![SMART_SHIFT_ENHANCED],
        ..Fake::default()
    };
    let settings = set(&mut fake, &InputSetting::Wheel(WheelMode::Free)).unwrap();
    assert_eq!(fake.written[0][3] >> 4, 2);
    assert_eq!(
        values(&settings)[&InputField::Wheel],
        InputSetting::Wheel(WheelMode::Free)
    );
}

#[test]
fn an_uneven_list_of_resolutions_can_only_be_read() {
    let mut fake = Fake {
        dpi_list: vec![400, 800, 3200, 0],
        ..Fake::default()
    };
    let settings = read_of(&mut fake);
    assert_eq!(
        offer(&settings, InputField::Dpi).read_only.as_deref(),
        Some(UNEVEN)
    );
    // A list that does not end in the answer says nothing.
    assert_eq!(resolutions(&[1, 0x90, 3, 0x20]), None);
    assert_eq!(resolutions(&[0, 0]), None);
}

#[test]
fn a_device_that_is_asleep_is_asked_once() {
    let mut asked = 0;
    let settings = run(settings::read(model(BOLT), 1).unwrap(), |q| {
        asked = u32::saturating_add(asked, 1);
        vec![0x10, q[1], 0x8F, q[2], q[3], RESOURCE_ERROR, 0]
    });
    assert_eq!((asked, settings), (1, Settings::default()));
}

// A change that gets no answer is not confirmed, and nothing more is sent.
#[test]
fn a_device_that_falls_silent_on_a_write_has_no_value() {
    let mut fake = Fake::default();
    let known = read_of(&mut fake);
    let wanted = InputSetting::PollingRate(125);
    let talk = settings::change(model(BOLT), 1, &known, &wanted).unwrap();
    let mut silent = false;
    let settings = run(talk, |q| {
        assert!(!silent, "asked after it fell silent");
        let written = fake.written.len();
        let answer = fake.answer(q);
        silent = fake.written.len() > written;
        if silent { Vec::new() } else { answer }
    });
    assert_eq!(
        settings.values,
        [(InputField::PollingRate, Err(ReadError::NoReply))]
    );
}

#[test]
fn another_programs_answers_are_not_taken() {
    let mut fake = Fake::default();
    let mut other = true;
    let settings = run(settings::read(model(BOLT), 1).unwrap(), |q| {
        other = !other;
        let mut answer = fake.answer(q);
        if !other {
            answer[3] = (answer[3] & 0xF0) | 0x01;
        }
        answer
    });
    assert_eq!(settings.offers.len(), 6);
}

#[test]
fn a_slot_the_model_does_not_have_has_no_conversation() {
    assert!(settings::read(model(BOLT), 0).is_none());
    assert!(settings::read(model(BOLT), 7).is_none());
    assert!(settings::read(model(0xC082), 1).is_none());
    assert!(settings::read(model(0xC082), 0).is_some());
}

proptest! {
    #[test]
    fn any_parameters_end_the_conversation_and_give_no_wrong_value(
        params in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..16), 1..24),
    ) {
        let mut at = 0_usize;
        let settings = run(settings::read(model(BOLT), 2).unwrap(), |q| {
            at = at.wrapping_add(1);
            let mut p = params.iter().cycle().nth(at).cloned().unwrap_or_default();
            p.resize(16, 0);
            if q[2] == ROOT && q[3] >> 4 == 1 {
                (p[0], p[2]) = (4, q[6]);
            }
            let mut report = vec![0x11, q[1], q[2], q[3]];
            report.extend(p);
            report
        });
        for (field, value) in &settings.values {
            if let Ok(value) = value {
                prop_assert_eq!(value.field(), *field);
                if let InputSetting::Dpi(dpi) = value {
                    prop_assert_ne!(dpi.x, 0);
                }
            }
        }
    }

    #[test]
    fn any_list_of_resolutions_gives_usable_limits(list in prop::collection::vec(any::<u8>(), 0..20)) {
        if let Some((min, max, step, _)) = resolutions(&list) {
            prop_assert!(min <= max && step > 0);
        }
    }
}

/// What a game can change.
fn for_games(fake: &mut Fake) -> Vec<(InputField, Unstored)> {
    unstored::of(model(BOLT), &read_of(fake))
}

#[test]
fn a_light_is_open_to_games_only_when_its_last_byte_says_where_it_is_kept() {
    let logo = InputField::Light(LightZone::Logo);
    let mut old = Fake::default();
    assert_eq!(for_games(&mut old), []);
    let mut new = Fake {
        version: 2,
        ..Fake::default()
    };
    let open = for_games(&mut new);
    assert!(open.contains(&(logo, Unstored::Any)), "{open:?}");
    // Nothing says it of the resolution and the rate that the computer decides.
    assert!(open.iter().all(|(f, _)| matches!(f, InputField::Light(_))));

    let blue = Colour { r: 0, g: 0, b: 255 };
    let to = light(LightEffect::Static, Some(blue));
    let known = read_of(&mut new);
    let talk = unstored::change(model(BOLT), 1, &known, &to).unwrap();
    let said = run(talk, |q| new.answer(q));
    assert_eq!(values(&said)[&logo], to);
    // The last of its thirteen parameters: 0, volatile.
    assert_eq!(new.written.len(), 1);
    let report = &new.written[0];
    assert_eq!(report[16], 0);
    let frame = |bytes: Vec<u8>| crate::input::Frame::logitech(COLOR_LED_EFFECTS, bytes);
    assert!(frame(report.clone()).unwrap().keeps_nothing());
    // 1 and 2 would store it. The guard makes no frame of them at all.
    for keep in [1, 2] {
        let mut stored = report.clone();
        stored[16] = keep;
        assert!(frame(stored).is_err());
    }
    let dpi = InputSetting::Dpi(Dpi { x: 400, y: 400 });
    assert!(unstored::change(model(BOLT), 1, &known, &dpi).is_none());
}

#[test]
fn a_brightness_is_open_to_games_only_when_the_device_says_that_it_does_not_store_it() {
    let field = InputField::Brightness(LightZone::Keys);
    let mut fake = Fake {
        features: vec![BRIGHTNESS],
        wheel: 25,
        ..Fake::default()
    };
    assert_eq!(for_games(&mut fake), []);
    fake.bright = 0x10;
    assert_eq!(for_games(&mut fake), [(field, Unstored::Any)]);
    let known = read_of(&mut fake);
    let to = InputSetting::Brightness(LightZone::Keys, 50);
    let talk = unstored::change(model(BOLT), 1, &known, &to).unwrap();
    assert_eq!(values(&run(talk, |q| fake.answer(q)))[&field], to);
}
