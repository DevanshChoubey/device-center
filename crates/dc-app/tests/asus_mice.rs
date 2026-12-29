//! The page of an ASUS mouse. It has only rows that other mice have. The reasons are those of `input/asus/values.rs`. The
//! values are made up. The service is a fake one that keeps what it was asked. Not tested on hardware.

mod rig;

use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, Light, LightEffect, LightZone, Limits,
};
use dc_api::peripherals::Kind;
use rig::inputs::*;

fn keris() -> InputSnapshot {
    let dpi = Limits::Dpi {
        min: 100,
        max: 42_000,
        step: 50,
        stages: 4,
        fewest: 2,
    };
    let red = Colour { r: 255, g: 0, b: 0 };
    let light = Limits::Light {
        timed: Vec::new(),
        effects: vec![
            LightEffect::Off,
            LightEffect::Static,
            LightEffect::Breathing,
            LightEffect::Spectrum,
            LightEffect::Reactive,
        ],
        speeds: 0,
        colours: true,
    };
    let percent = Limits::Range {
        min: 0,
        max: 100,
        step: 1,
    };
    let all = [
        (
            can(InputField::Profile, Limits::Choices(vec![0, 1, 2, 3, 4])),
            InputSetting::Profile(0),
        ),
        (
            can(InputField::DpiStages, dpi),
            stages(&[800, 1600, 2000, 3200], 2),
        ),
        (
            can(InputField::StageColours, Limits::Fixed),
            InputSetting::StageColours(vec![red; 4]),
        ),
        (
            can(
                InputField::PollingRate,
                Limits::Choices(vec![125, 250, 500, 1000]),
            ),
            InputSetting::PollingRate(1000),
        ),
        (
            can(
                InputField::SleepAfter,
                Limits::Choices(vec![0, 60, 120, 180, 300, 600]),
            ),
            InputSetting::SleepAfter(180),
        ),
        (
            can(InputField::Light(LightZone::Logo), light),
            InputSetting::Light(
                LightZone::Logo,
                Light {
                    second: None,
                    effect: LightEffect::Static,
                    colour: Some(red),
                    speed: None,
                },
            ),
        ),
        (
            can(InputField::Brightness(LightZone::Logo), percent),
            InputSetting::Brightness(LightZone::Logo, 80),
        ),
    ];
    let mut s = charged(
        device(9, "ASUS ROG Keris II Origin", Kind::Mouse, false),
        80,
    );
    s.settings = Some(settings(&all));
    s
}

#[test]
fn a_mouse_has_the_rows_that_others_have() {
    let (rig, _) = page(keris());
    let texts = ["Polling rate", "Sleep when not used", "Lighting"];
    shows("keris", &rig, &texts);
}

#[test]
fn a_rate_is_asked_for_and_there_is_no_distance() {
    let (mut rig, fake) = page(keris());
    rig.click("Polling rate: 500");
    assert_eq!(fake.sets(), [InputSetting::PollingRate(500)]);
    // The command that sets it also calibrates.
    let lift = |t: &String| t.contains("Lift-off");
    assert!(!painted(&rig).iter().any(lift));
}
