//! Lights that follow (design/mock/live-lights.js, proposed 2027-01-01). The service is a fake one; nothing is tried on
//! hardware, and no screen or sound is read: only the person's own colours are chosen.

mod rig;

use dc_api::WriteOutcome;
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

#[expect(clippy::unwrap_used, reason = "a test that cannot be set up must stop")]
fn light_now(fake: &Fake) -> Option<LightEffect> {
    match fake.0.lock().unwrap().sets.last() {
        Some(InputSetting::Light(_, light)) => Some(light.effect),
        _ => None,
    }
}

#[test]
fn quitting_puts_the_old_light_back() {
    let (mut rig, fake) = opened();
    // The device has what it is asked to have.
    fake.0.lock().unwrap().applies = true;
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    rig.advance_ms(2000);
    assert_eq!(light_now(&fake), Some(LightEffect::Static));
    let _ = rig.core_mut().begin_close();
    rig.advance_ms(2000);
    assert_eq!(light_now(&fake), Some(LightEffect::Spectrum));
}

#[test]
fn the_old_light_is_on_disk_and_goes_back_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let noted = dir.path().join("lights-followed.json");
    let (mut rig, fake) = opened();
    rig.core_mut().keep_lights_in(
        dir.path().to_owned(),
        dir.path().to_owned(),
        std::sync::Arc::new(|| {}),
    );
    fake.0.lock().unwrap().applies = true;
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    wait_for(&mut rig, |_| light_now(&fake) == Some(LightEffect::Static));
    let kept = std::fs::read_to_string(&noted).unwrap();
    assert!(
        kept.contains("spectrum") || kept.contains("Spectrum"),
        "{kept}"
    );

    // The app dies; the next one finds the note.
    let (mut again, next) = page(mouse(true));
    next.0.lock().unwrap().list[0] = fake.0.lock().unwrap().list[0].clone();
    next.0.lock().unwrap().applies = true;
    next.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    again.core_mut().keep_lights_in(
        dir.path().to_owned(),
        dir.path().to_owned(),
        std::sync::Arc::new(|| {}),
    );
    wait_for(&mut again, |_| {
        light_now(&next) == Some(LightEffect::Spectrum)
    });
    wait_for(&mut again, |_| !noted.exists());
}

#[expect(clippy::panic, reason = "a test that waits in vain must stop")]
/// Moves the rig's time until `done`; the note is written on a thread of its own.
fn wait_for(rig: &mut Rig, mut done: impl FnMut(&Rig) -> bool) {
    for _ in 0..200 {
        rig.advance_ms(600);
        if done(rig) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("it never came");
}

#[expect(clippy::expect_used, reason = "a test that cannot be set up must stop")]
fn following_blue() -> (Rig, Fake) {
    let (mut rig, fake) = opened();
    {
        let mut state = fake.0.lock().expect("the fake");
        // The device has what it is asked to have, and can be read.
        state.applies = true;
        state.set_ends = Some(Ok(WriteOutcome::Confirmed));
        state.read_ends = Some(Ok(()));
    }
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    (rig, fake)
}

// From the tray with no window: nothing ticks the app then.
#[test]
fn quitting_with_no_window_puts_the_old_light_back() {
    let (mut rig, fake) = following_blue();
    rig.advance_ms(2000);
    assert_eq!(light_now(&fake), Some(LightEffect::Static));
    let (_waker, wakes) = dc_app::run_loop::Waker::new();
    dc_app::run_loop::shut_down(rig.core_mut(), &wakes);
    assert_eq!(light_now(&fake), Some(LightEffect::Spectrum));
}

#[test]
fn a_followed_light_is_read_again_to_see_what_others_did() {
    let (mut rig, fake) = following_blue();
    rig.advance_ms(2000);
    let before = fake.0.lock().expect("the fake").reads.len();
    rig.advance_ms(25_000);
    let after = fake.0.lock().expect("the fake").reads.len();
    assert!(after >= before + 2, "{before} then {after}");
}

#[test]
fn a_left_over_light_that_could_not_be_read_is_read_again() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut unread = mouse(true);
    unread.settings = None;
    let (mut rig, fake) = page(unread);
    let id = fake.0.lock().expect("the fake").list[0].peripheral.id;
    let kept = dc_api::live_lights::Kept {
        device: id,
        zone: LightZone::Whole,
        before: blue(),
        last: [None; dc_api::live_lights::OURS],
    };
    let here = dir.path().to_owned();
    dc_api::live_lights::Store::new(here.clone(), here)
        .save(&[kept])
        .expect("the note");
    fake.0.lock().expect("the fake").read_ends = Some(Err(dc_api::ApiError::NotConnected));
    rig.core_mut().keep_lights_in(
        dir.path().to_owned(),
        dir.path().to_owned(),
        std::sync::Arc::new(|| {}),
    );
    // Away from the device's page, which reads it by itself.
    rig.click("Home");
    wait_for(&mut rig, |_| {
        !fake.0.lock().expect("the fake").reads.is_empty()
    });
    let first = fake.0.lock().expect("the fake").reads.len();
    wait_for(&mut rig, |_| {
        fake.0.lock().expect("the fake").reads.len() > first
    });
}

#[test]
fn an_old_light_that_cannot_be_written_down_is_said_and_tried_again() {
    let dir = tempfile::tempdir().expect("a folder");
    let blocked = dir.path().join("data");
    // A file where the folder belongs.
    std::fs::write(&blocked, "in the way").expect("a file");
    let (mut rig, fake) = opened();
    rig.core_mut()
        .keep_lights_in(blocked.clone(), blocked.clone(), std::sync::Arc::new(|| {}));
    {
        let mut state = fake.0.lock().expect("the fake");
        state.applies = true;
        state.set_ends = Some(Ok(WriteOutcome::Confirmed));
        state.read_ends = Some(Ok(()));
    }
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    wait_for(&mut rig, |rig| {
        painted_says(rig, "The old light could not be written down.")
    });
    assert_eq!(light_now(&fake), None, "nothing is sent without it");
    std::fs::remove_file(&blocked).expect("out of the way");
    wait_for(&mut rig, |_| light_now(&fake) == Some(LightEffect::Static));
}

fn painted_says(rig: &Rig, words: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(words))
}

#[test]
fn nothing_is_read_again_once_nothing_follows_or_waits() {
    let (mut rig, fake) = following_blue();
    rig.advance_ms(2000);
    // The device does not take the old light back, so it is given up after a few tries.
    fake.0.lock().expect("the fake").applies = false;
    rig.click("Follow: Off");
    rig.click("Home");
    rig.advance_ms(20_000);
    let before = fake.0.lock().expect("the fake").reads.len();
    rig.advance_ms(35_000);
    assert_eq!(fake.0.lock().expect("the fake").reads.len(), before);
}

#[test]
fn a_colour_that_cannot_be_written_down_is_said_as_that() {
    let dir = tempfile::tempdir().expect("a folder");
    let blocked = dir.path().join("runtime");
    std::fs::write(&blocked, "in the way").expect("a file");
    let (mut rig, fake) = opened();
    rig.core_mut()
        .keep_lights_in(dir.path().to_owned(), blocked, std::sync::Arc::new(|| {}));
    {
        let mut state = fake.0.lock().expect("the fake");
        state.applies = true;
        state.set_ends = Some(Ok(WriteOutcome::Confirmed));
        state.read_ends = Some(Ok(()));
    }
    rig.click("Follow: Colours of my own");
    rig.click("Colours, in the order you choose them: Blue");
    wait_for(&mut rig, |rig| {
        painted_says(rig, "The colour could not be written down.")
    });
    assert!(!painted_says(&rig, "No light follows without it."));
    assert_eq!(light_now(&fake), None, "nothing is sent without it");
}
