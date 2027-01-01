//! Lights that follow (design/mock/live-lights.js, proposed 2027-01-01). The service is a fake one; nothing is tried on
//! hardware, and no screen or sound is read: only the person's own colours are chosen.

mod rig;

use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, Light, LightEffect, LightZone, Limits, Offer,
};
use dc_api::peripherals::Kind;
use rig::Rig;
use rig::inputs::*;

const ROW: &str = "Lights that follow";

/// A mouse whose light changes are, or are not, stored in it.
fn mouse(volatile: bool) -> InputSnapshot {
    let mut s = charged(device(7, "Razer Basilisk V3 Pro", Kind::Mouse, false), 60);
    s.ids = (0x1532, 0x00AB);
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
        kept: !volatile,
    };
    let light = Light {
        effect: LightEffect::Spectrum,
        colour: None,
        second: None,
        speed: None,
    };
    s.settings = Some(settings(&[(
        offer,
        InputSetting::Light(LightZone::Whole, light),
    )]));
    s
}

fn blue() -> Light {
    Light {
        effect: LightEffect::Static,
        colour: Some(Colour { r: 0, g: 0, b: 255 }),
        second: None,
        speed: None,
    }
}

fn opened() -> (Rig, Fake) {
    let (mut rig, fake) = page(mouse(true));
    rig.click(ROW);
    rig.advance_ms(100);
    (rig, fake)
}

#[test]
fn only_a_light_that_is_not_stored_can_follow() {
    let (rig, _) = page(mouse(true));
    assert!(painted(&rig).iter().any(|t| t == ROW));
    let (rig, _) = page(mouse(false));
    assert!(!painted(&rig).iter().any(|t| t == ROW));
}

#[test]
fn nothing_is_sent_until_the_person_switches_it_on_and_then_only_for_now() {
    let (mut rig, fake) = opened();
    shows(
        "the page",
        &rig,
        &["Off", "The screen", "The sound", "Can follow"],
    );
    rig.advance_ms(2000);
    assert_eq!(fake.0.lock().unwrap().for_now, []);

    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    rig.advance_ms(600);
    let sent = fake.0.lock().unwrap().for_now.clone();
    assert_eq!(
        sent.first(),
        Some(&InputSetting::Light(LightZone::Whole, blue()))
    );
    // The fake keeps every change in `sets`; each of them came as one that is not stored.
    let state = fake.0.lock().unwrap();
    assert_eq!(state.sets, state.for_now, "never a stored change");
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let (mut rig, _) = opened();
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Red");
    rig.click("Colours, in the order you choose them: Blue");
    rig.advance_ms(100);
    rig.snapshot("live_lights_own_on_dark");
}
