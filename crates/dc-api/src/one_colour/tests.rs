//! The plan and the run on made-up devices, without a service. What goes over the wire is in
//! `input_devices/tests_one_colour.rs`. All values are synthetic.

use std::collections::BTreeSet;
use std::sync::Arc;

use dc_core::{Clock, DeviceId, Freshness, Reading, Timestamp, WriteState};

use super::*;
use crate::input_devices::{
    Colour, InputDevices, InputField, InputSetting, InputSettings, InputSnapshot, InputState,
    KeyLight, Light, LightEffect, LightTraits, LightZone, Limits, Offer,
};
use crate::{ApiError, WriteOutcome};

const KEYS: LightZone = LightZone::Keys;
const RED: Colour = Colour { r: 255, g: 0, b: 0 };

fn now() -> Timestamp {
    Timestamp::from_millis(1_000)
}

fn device(id: u8, all: Vec<(Offer, InputSetting)>) -> InputSnapshot {
    let clock = Clock::fixed(now());
    let base = InputDevices::replay("device 1532 00ab\n", [0; 32], clock, Arc::new(|| {})).unwrap();
    base.listed().wait().unwrap();
    let mut device = base.snapshots().remove(0);
    device.peripheral.id = DeviceId::from_bytes([id; 16]);
    device.peripheral.name = Some(format!("Board {id}"));
    device.state = InputState::On;
    let value = |v: InputSetting| Reading::Value {
        value: WriteState::Confirmed(v),
        freshness: Freshness::Snapshot { read_at: now() },
    };
    device.settings = Some(InputSettings {
        offers: all.iter().map(|(o, _)| o.clone()).collect(),
        values: all.into_iter().map(|(o, v)| (o.field, value(v))).collect(),
        profile_lights: std::collections::BTreeMap::new(),
        not_tried: Vec::new(),
        light_traits: LightTraits::default(),
    });
    device
}

fn offer(field: InputField, limits: Limits, read_only: Option<&str>) -> Offer {
    Offer {
        field,
        limits,
        read_only: read_only.map(str::to_owned),
        kept: true,
    }
}

fn lamp(effects: &[LightEffect], colours: bool) -> Offer {
    let limits = Limits::Light {
        effects: effects.to_vec(),
        speeds: 0,
        colours,
    };
    offer(InputField::Light(KEYS), limits, None)
}

fn dimmer() -> Offer {
    let limits = Limits::Range {
        min: 0,
        max: 100,
        step: 25,
    };
    offer(InputField::Brightness(KEYS), limits, None)
}

fn shows(effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    let light = Light {
        effect,
        colour,
        speed: None,
    };
    InputSetting::Light(KEYS, light)
}

fn dims(percent: u8) -> InputSetting {
    InputSetting::Brightness(KEYS, percent)
}

const ALL: [LightEffect; 4] = [
    LightEffect::Off,
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
];

fn set(device: &mut InputSnapshot, to: &InputSetting) {
    let value = Reading::Value {
        value: WriteState::Confirmed(to.clone()),
        freshness: Freshness::Snapshot { read_at: now() },
    };
    let values = &mut device.settings.as_mut().unwrap().values;
    values.insert(to.field(), value);
}

/// Plays a run on devices that answer as `answers` says. What was sent.
fn play(
    run: &mut Run,
    devices: &mut [InputSnapshot],
    answers: &dyn Fn(&InputSetting) -> Result<WriteOutcome, ApiError>,
) -> Vec<InputSetting> {
    let mut sent = Vec::new();
    while let Some(next) = run.due(devices, now()) {
        assert!(!run.done());
        assert_eq!(run.due(devices, now()), None, "one thing at a time");
        match next {
            Do::Read(id) => run.was_read(id, &Ok(()), devices),
            Do::Keep(_) => run.was_kept(&Ok(())),
            Do::Set(id, setting) => {
                sent.push(setting.clone());
                let answer = answers(&setting);
                if answer == Ok(WriteOutcome::Confirmed) {
                    let one = devices.iter_mut().find(|d| d.peripheral.id == id).unwrap();
                    set(one, &setting);
                }
                run.answered(id, &answer, devices, now());
            }
        }
    }
    assert!(run.done());
    sent
}

fn named(devices: &[InputSnapshot]) -> Vec<(DeviceId, String)> {
    let one = |d: &InputSnapshot| (d.peripheral.id, d.peripheral.name.clone().unwrap());
    devices.iter().map(one).collect()
}

fn start(wish: Wish, devices: &[InputSnapshot], kept: Kept) -> Run {
    Run::new(wish, &named(devices), &BTreeSet::new(), kept)
}

fn words(run: &Run) -> Vec<String> {
    let lines = run.lines().iter();
    lines.map(|l| l.outcome(run.goal()).unwrap()).collect()
}

fn said(device: &InputSnapshot, wish: Wish) -> String {
    match plan(device, wish, &Kept::default()) {
        Plan::Does(deed) => deed.line,
        Plan::Nothing { line, .. } => line,
        Plan::LeftOut(why) => format!("- {why}"),
        Plan::NotRead => "?".to_owned(),
    }
}

#[test]
fn black_is_off() {
    assert_eq!(Wish::of(Colour { r: 0, g: 0, b: 0 }), Wish::Off);
    assert_eq!(Wish::of(RED), Wish::Colour(RED));
}

#[test]
fn a_device_without_a_colour_says_what_it_can_do() {
    let red = Wish::Colour(RED);
    let bright = |now| device(1, vec![(dimmer(), dims(now))]);
    assert_eq!(
        said(&bright(50), red),
        "Has only brightness, no colour from here. Stays lit as it is"
    );
    assert_eq!(
        said(&bright(0), red),
        "Has only brightness, no colour from here. Goes on: brightness 100%"
    );
    assert_eq!(said(&bright(50), Wish::Off), "Goes dark: brightness 0%");
    assert_eq!(
        said(&bright(0), Wish::Off),
        "Is dark already. Nothing is sent"
    );
    // One colour is there, and which byte means it is not certain.
    let unsure = lamp(&[LightEffect::Static], false);
    let unsure = device(
        1,
        vec![
            (unsure, shows(LightEffect::Static, None)),
            (dimmer(), dims(50)),
        ],
    );
    assert_eq!(
        said(&unsure, red),
        "- Which value means one colour is not certain on this model. Off works. \"Check my device\" on its page says how you can help to find out"
    );
    assert_eq!(said(&unsure, Wish::Off), "Goes dark: brightness 0%");
    // By its receiver.
    let why = "Connect the keyboard by its cable to change this";
    let mut far = lamp(&ALL, true);
    far.read_only = Some(why.to_owned());
    let far = device(1, vec![(far, shows(LightEffect::Off, None))]);
    assert_eq!(said(&far, red), format!("- {why}"));
    assert_eq!(
        said(&device(1, Vec::new()), red),
        "- Has no light that Device Center can set"
    );
    let mut away = bright(50);
    away.state = InputState::Off;
    assert_eq!(
        said(&away, red),
        "- Asleep, off or out of reach. Move it, then look again"
    );
}

#[test]
fn the_light_of_an_office_keyboard_goes_off_and_on() {
    let level = |l| InputSetting::KeyLight(KeyLight::Level(l));
    let choices = [KeyLight::Automatic, KeyLight::Level(0), KeyLight::Level(7)];
    let choices = choices.iter().filter_map(|l| l.number()).collect();
    let field = InputField::KeyLight;
    let lit = offer(field, Limits::Choices(choices), None);
    let mut all = vec![device(1, vec![(lit.clone(), level(7))])];
    assert_eq!(
        said(&all[0], Wish::Colour(RED)),
        "Has only brightness, no colour from here. Stays lit as it is"
    );
    let mut run = start(Wish::Off, &all, Kept::default());
    assert_eq!(
        play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        [level(0)]
    );
    // A colour brings back the level it had.
    let mut on = start(Wish::Colour(RED), &all, run.kept().clone());
    assert_eq!(
        play(&mut on, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        [level(7)]
    );
    // What its own keys set ends by itself and cannot be chosen.
    let by_hand = InputSetting::KeyLight(KeyLight::ByHand(3));
    let Plan::Does(deed) = plan(
        &device(1, vec![(lit, by_hand)]),
        Wish::Off,
        &Kept::default(),
    ) else {
        panic!("it can go off");
    };
    assert!(deed.no_way_back.is_some());
}

#[test]
fn colour_and_brightness_come_back_and_half_of_it_is_told() {
    let lights = vec![
        (lamp(&ALL, true), shows(LightEffect::Spectrum, None)),
        (dimmer(), dims(0)),
    ];
    let mut all = vec![device(1, lights)];
    let mut run = start(Wish::Colour(RED), &all, Kept::default());
    let sent = play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    assert_eq!(sent, [shows(LightEffect::Static, Some(RED)), dims(100)]);
    assert_eq!(words(&run), ["Keys, and brightness"]);

    let mut back = Run::back(run.kept().clone(), &|_| None);
    let sent = play(&mut back, &mut all, &|s| {
        let dims = matches!(s, InputSetting::Brightness(..));
        Ok(if dims {
            WriteOutcome::NotConfirmed
        } else {
            WriteOutcome::Confirmed
        })
    });
    assert_eq!(sent, [shows(LightEffect::Spectrum, None), dims(0)]);
    assert_eq!(back.count(), (0, 1));
    assert_eq!(
        words(&back),
        ["Sent, and it did not say that it has it. Came back: keys. Not: brightness"]
    );
    // What did not come back is still kept, and only that is sent when it is tried again.
    assert!(!back.kept().is_empty());
    back.again(&all);
    assert_eq!(
        play(&mut back, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        [dims(0)]
    );
    assert_eq!((back.count(), back.kept().is_empty()), ((1, 1), true));
    assert_eq!(words(&back), ["Brightness 0%, as before"]);
}

#[test]
fn a_light_that_refuses_the_colour_is_not_made_brighter() {
    let lights = || {
        vec![
            (lamp(&ALL, true), shows(LightEffect::Spectrum, None)),
            (dimmer(), dims(0)),
        ]
    };
    let mut all = vec![device(1, lights()), device(2, lights())];
    let mut run = start(Wish::Colour(RED), &all, Kept::default());
    let refused = |_: &InputSetting| Err(ApiError::Refused { reason: "not now" });
    assert_eq!(play(&mut run, &mut all, &refused).len(), 2);
    assert_eq!(run.count(), (0, 2));
    let (here, away) = run.failed(&all[..1]);
    assert_eq!((here.len(), away), (1, vec![all[1].peripheral.id]));
}

#[test]
fn nothing_is_sent_when_what_was_there_cannot_be_kept_and_a_stop_spares_the_rest() {
    let one = |id| device(id, vec![(dimmer(), dims(50))]);
    let all = [one(1), one(2), one(3)];
    let mut run = start(Wish::Off, &all, Kept::default());
    let id = |n: usize| all[n].peripheral.id;
    assert_eq!(run.due(&all, now()), Some(Do::Read(id(0))));
    run.was_read(id(0), &Ok(()), &all);
    let Some(Do::Keep(kept)) = run.due(&all, now()) else {
        panic!("it is kept first");
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a file");
    std::fs::write(&file, "").unwrap();
    // A folder that is a file.
    run.was_kept(&kept.save(&file));
    assert!(run.kept_error().is_some());
    assert_eq!(
        run.due(&all, now()),
        Some(Do::Read(id(1))),
        "and nothing was sent"
    );
    run.stop();
    run.was_read(id(1), &Err(ApiError::NotConnected), &all);
    assert_eq!(run.due(&all, now()), None);
    let ends: Vec<_> = run.lines().iter().map(|l| l.state.clone()).collect();
    assert!(matches!(&ends[0], State::Ended(End::Refused(_))));
    assert_eq!(
        ends[1..],
        [State::Ended(End::NoAnswer), State::Ended(End::Stopped)]
    );
}

#[test]
fn the_file_keeps_everything_and_a_strange_one_is_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Kept::load(dir.path()), Ok(Kept::default()));
    let mut all = vec![device(
        7,
        vec![(lamp(&ALL, true), shows(LightEffect::Breathing, Some(RED)))],
    )];
    let mut run = start(Wish::Off, &all, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    run.kept().save(dir.path()).unwrap();
    assert_eq!(Kept::load(dir.path()).as_ref(), Ok(run.kept()));
    let path = dir.path().join(FILE);
    let good = std::fs::read_to_string(&path).unwrap();
    for bad in [
        "{".to_owned(),
        good.replace("\"version\": 1", "\"version\": 2"),
        good.replace("\"model\"", "\"modell\""),
        good.replace("\"Light\"", "\"Lights\""),
    ] {
        assert_ne!(bad, good);
        std::fs::write(&path, &bad).unwrap();
        assert_eq!(Kept::load(dir.path()), Err(KeptError::NotOurs));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }
    Kept::default().save(dir.path()).unwrap();
    assert!(!path.exists());
}

/// Whatever a device offers and has, only what its own offers take is sent, and going back sends only that too.
#[test]
fn every_change_is_one_that_the_offers_take() {
    let effects: [&[LightEffect]; 5] = [
        &ALL,
        &[LightEffect::Static],
        &[LightEffect::Off, LightEffect::Static],
        &[
            LightEffect::Static,
            LightEffect::Wave,
            LightEffect::Reactive,
        ],
        &[],
    ];
    let has = [
        shows(LightEffect::Off, None),
        shows(LightEffect::Static, Some(RED)),
        shows(LightEffect::Static, None),
        shows(LightEffect::Wave, None),
        shows(LightEffect::Other, None),
        shows(LightEffect::Unknown(17), Some(RED)),
    ];
    let mut changes = 0_usize;
    for list in effects {
        for (colours, locked) in [(true, false), (false, false), (true, true)] {
            for light in &has {
                for percent in [0, 1, 25, 60, 100] {
                    let mut lamp = lamp(list, colours);
                    lamp.read_only = locked.then(|| "why".to_owned());
                    let own = vec![(lamp, light.clone()), (dimmer(), dims(percent))];
                    for wish in [Wish::Off, Wish::Colour(RED)] {
                        let mut all = vec![device(1, own.clone())];
                        let offers = all[0].settings.clone().unwrap().offers;
                        let ids = [all[0].peripheral.id].into();
                        let mut run = Run::new(wish, &named(&all), &ids, Kept::default());
                        let mut sent = play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
                        let mut back = Run::back(run.kept().clone(), &|_| None);
                        sent.extend(play(&mut back, &mut all, &|_| Ok(WriteOutcome::Confirmed)));
                        assert!(
                            back.lines()
                                .iter()
                                .all(|l| l.state == State::Ended(End::Confirmed))
                        );
                        changes = changes.saturating_add(sent.len());
                        for one in sent {
                            assert!(offers.iter().any(|o| o.takes(&one)), "{one:?} {offers:?}");
                        }
                    }
                }
            }
        }
    }
    assert!(changes > 100, "{changes}");
}
