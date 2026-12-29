//! The page, sidebar row and Home card of a mouse or keyboard on USB.
//!
//! derived-doc: the texts and the made-up values are the mock's (design/mock/inputs.js, approved by the owner
//! 2026-12-23). The service is a fake one that keeps what it was asked. Not tested on hardware.

mod rig;

use dc_api::connected_inputs::{ConnectedInput, Control, Way};
use dc_api::input_devices::{
    Colour, Dpi, InputField, InputSetting, InputSnapshot, InputState, LiftOff, Light, LightEffect,
    LightZone, Limits, NO_ACCESS,
};
use dc_api::peripherals::{Kind, SystemStatus};
use dc_api::{ApiError, WriteOutcome};
use dc_app::route::{InputSub, Route};
use dc_app::view::input::Ask;
use dc_core::{DeviceId, ReadError, Reading, WriteState};
use rig::inputs::*;
use rig::{Rig, Screen, ThemeMode};

#[test]
fn the_page_of_a_mouse_has_a_control_for_each_offer() {
    let (rig, fake) = page(mouse());
    shows(
        "mouse",
        &rig,
        &[
            MOUSE,
            "Mouse \u{b7} USB receiver",
            "On \u{b7} read 14:32",
            "56",
            "DPI now",
            "100",
            "30000",
            "Stage 1",
            "\u{2713} Stage 3",
            "3200",
            "Wheel",
            "In steps",
            "Smart reel",
            "Acceleration",
            "Lighting",
            "Logo",
            "Strip",
            "One colour",
            "Green",
            "80%",
            "Connection and power",
            "Polling rate",
            "5 minutes",
            "Every setting shows what the mouse last confirmed.",
        ],
    );
    // The effect that is on uses no speed, and there is no setting that is not offered.
    hides(
        "mouse",
        &rig,
        &["Speed", "Debounce", "Profile in use", "Sleep"],
    );
    // Its settings were asked for, once.
    assert_eq!(fake.0.lock().unwrap().reads.len(), 1);
    // Every control has a name.
    for name in [
        "DPI now, less",
        "DPI now, more",
        "DPI now",
        "Stage 4, 3200 DPI",
        "How the wheel turns: Freely",
        "Strip: When pressed",
        "Effect: Breathing",
        "Colour: Pink",
        "Polling rate: 500",
    ] {
        assert!(rig.count(name) >= 1, "{name}");
    }
}

// Synthetic readings, with the separate active-stage control from design/mock/inputs.js (in-ironclaw).
#[test]
fn the_active_stage_changes_without_a_dpi_edit() {
    let mut s = device(3, "Corsair Ironclaw RGB Wireless", Kind::Mouse, true);
    s.ids = (0x1B1C, 0x1B4C);
    let mut dpi = can(InputField::Dpi, Limits::Fixed);
    dpi.read_only = Some("The current DPI depends on the profile and stage in use.".to_owned());
    s.settings = Some(settings(&[
        (dpi, InputSetting::Dpi(Dpi { x: 800, y: 800 })),
        (
            can(InputField::DpiActive, Limits::Choices(vec![0, 1, 2])),
            InputSetting::DpiActive(0),
        ),
    ]));
    let notice = format!(
        "Changes use software mode {}",
        s.settings_change_notice().unwrap()
    );
    let (mut rig, fake) = page(s);
    shows("active stage", &rig, &[&notice]);
    assert!(rig.selected("Profile 1 DPI stage: stage 1").unwrap());
    hides("active stage", &rig, &["DPI now, more", "DPI stages"]);
    rig.click("Profile 1 DPI stage: stage 3");
    assert_eq!(fake.sets(), [InputSetting::DpiActive(2)]);
}

// derived-doc: the texts are the mock's (design/mock/unblock.js, scenes unb-move and unb-below, approved
// 2026-12-24 by the coordinator, under the owner's delegation).
#[test]
fn how_a_mouse_moves_has_a_group_of_its_own() {
    let mut s = mouse();
    let heights = [LiftOff::Low, LiftOff::High].map(LiftOff::number);
    s.settings = Some(settings(&[
        (
            can(InputField::LiftOff, Limits::Choices(heights.to_vec())),
            InputSetting::LiftOff(LiftOff::Low),
        ),
        (
            can(InputField::StraightLines, Limits::Fixed),
            InputSetting::StraightLines(false),
        ),
    ]));
    let (mut rig, fake) = page(s);
    let texts = [
        "Movement",
        "Lift-off distance",
        "Low",
        "High",
        "Straight lines",
    ];
    shows("movement", &rig, &texts);
    hides("movement", &rig, &["Medium", "Ripple"]);
    rig.click("Lift-off distance: High");
    assert_eq!(fake.sets(), [InputSetting::LiftOff(LiftOff::High)]);
}

/// A Naga V2 Pro, whose wheel has numbered stages.
fn staged_wheel() -> InputSnapshot {
    let mut s = mouse();
    s.settings = Some(settings(&[(
        can(InputField::WheelStage, Limits::Choices((1..=6).collect())),
        InputSetting::WheelStage(2),
    )]));
    s
}

// derived-doc: the texts are the mock's (design/mock/unblock.js, scene unb-wheel, approved as above).
#[test]
fn a_wheel_with_stages_has_their_numbers() {
    let (mut rig, fake) = page(staged_wheel());
    let texts = [
        "Wheel",
        "Wheel stage",
        "How the wheel feels when it turns. Which feel a number has, and how many there are, is set in the maker's app: a higher number may do nothing.",
        "1",
        "6",
    ];
    shows("wheel stage", &rig, &texts);
    hides("wheel stage", &rig, &["How the wheel turns", "7"]);
    rig.click("Wheel stage: 4");
    assert_eq!(fake.sets(), [InputSetting::WheelStage(4)]);

    let (rig, _) = page(failed(staged_wheel(), InputSetting::WheelStage(6)));
    let shown = painted(&rig);
    assert!(
        shown.iter().any(|t| t.contains("Still stage 2")),
        "{shown:?}"
    );
}

#[test]
fn a_light_below_the_keys_is_named_so() {
    let mut s = keyboard();
    // A light is named where there is more than one.
    s.settings = Some(settings(&[
        (
            percent_offer(LightZone::Keys, 1),
            InputSetting::Brightness(LightZone::Keys, 80),
        ),
        (
            percent_offer(LightZone::Below, 1),
            InputSetting::Brightness(LightZone::Below, 40),
        ),
    ]));
    let (rig, _) = page(s);
    shows(
        "below",
        &rig,
        &["Lighting", "Keys", "80%", "Below the keys", "40%"],
    );
}

#[test]
fn a_change_nobody_has_tried_on_this_model_says_so() {
    let mut s = mouse();
    let (rig, _) = page(s.clone());
    assert!(!painted(&rig).iter().any(|t| t.contains("nobody has tried")));
    s.settings.as_mut().unwrap().not_tried = vec![InputField::DpiStages, InputField::SleepAfter];
    let (rig, _) = page(s);
    shows(
        "not tried",
        &rig,
        &[
            "Every setting shows what the mouse last confirmed. As far as we know, nobody has tried these changes on \
             this model yet: DPI stages, sleep. A change counts only when the mouse confirms it.",
        ],
    );
}

#[test]
fn the_page_of_a_keyboard_says_what_can_only_be_read() {
    let (rig, _) = page(keyboard());
    shows(
        "keyboard",
        &rig,
        &[
            "Keyboard \u{b7} USB cable",
            "The battery can't be read by cable.",
            "Profile in use",
            "Which values are safe is not known.",
            "5 ms",
            "Swap W A S D and the arrow keys",
            "Speed",
            "2 of 4",
            "Lights go off, with the receiver",
            "Sleeps, with the receiver",
            "28",
            "In minutes without use.",
            "Connection",
            "This is the rate stored in the keyboard. Some keyboards do not use it.",
            "1000 a second",
        ],
    );
    hides("keyboard", &rig, &["DPI", "Wheel", "Logo", "0%"]);
    assert!(rig.selected("Profile in use: 1").unwrap());
}

const BUTTON: &str = "The button under the mouse changes it too.";

#[test]
fn a_profile_has_the_colour_of_its_light_and_is_chosen_at_once() {
    let (mut rig, fake) = page(mouse_on(1));
    let about = "Each profile has its own settings, such as DPI and lights. This page shows the one in \
                 use.";
    let names = ["white", "red", "green"].map(String::from);
    shows("profiles", &rig, &["Profile", "Profile in use", BUTTON]);
    assert!(painted(&rig).iter().any(|t| t.replace('\n', " ") == about));
    for (n, colour) in (1..).zip(names) {
        let name = format!("Profile in use: Profile {n} \u{b7} {colour} light");
        assert_eq!(rig.selected(&name), Some(n == 1), "{name}");
    }
    // It stands first.
    assert!(
        rig.rect_of("Profile in use: Profile 1 \u{b7} white light")
            .top()
            < rig.rect_of("DPI now, less").top()
    );
    rig.click("Profile in use: Profile 2 \u{b7} red light");
    assert_eq!(fake.sets(), [InputSetting::Profile(1)]);
    // Nothing moves before the mouse says so.
    let red = "Profile in use: Profile 2 \u{b7} red light";
    assert_eq!(rig.selected(red), Some(false));
    shows(
        "waits",
        &rig,
        &[
            "Waiting for Razer Basilisk V3 Pro to confirm\u{2026}",
            "1600",
        ],
    );
    assert!(rig.disabled("Polling rate: 500"));
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    rig.advance_ms(100);
    // Then everything is read again, and the page is about that profile.
    let reads = fake.0.lock().unwrap().reads.len();
    let mut state = fake.0.lock().unwrap();
    state.set_ends = Some(Ok(WriteOutcome::Confirmed));
    state.list = vec![mouse_on(2)];
    drop(state);
    rig.advance_ms(100);
    rig.advance_ms(100);
    assert_eq!(rig.selected(red), Some(true));
    shows("second", &rig, &["1200", "\u{2713} Stage 2"]);
    // The service had read everything with it.
    assert_eq!(fake.0.lock().unwrap().reads.len(), reads);
    // When that failed, the settings are asked for at once.
    fake.0.lock().unwrap().set_ends = None;
    rig.click("Profile in use: Profile 3 \u{b7} green light");
    let mut state = fake.0.lock().unwrap();
    state.set_ends = Some(Ok(WriteOutcome::Confirmed));
    state.list = vec![mouse_on_unread_profile()];
    drop(state);
    rig.advance_ms(100);
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().reads.len(), reads + 1);
}

#[test]
fn a_profile_that_was_not_confirmed_says_so() {
    let (rig, _) = page(failed(mouse_on(1), InputSetting::Profile(1)));
    shows(
        "failed",
        &rig,
        &["Razer Basilisk V3 Pro did not confirm the change. Still profile 1."],
    );
    let first = "Profile in use: Profile 1 \u{b7} white light";
    assert_eq!(rig.selected(first), Some(true));
}

// Rule A2: nothing of the profile before stands under the new one.
#[test]
fn a_profile_whose_settings_are_not_read_shows_none() {
    let s = mouse_on_unread_profile();
    let fake = Fake::with(vec![s.clone()]);
    let mut rig = page_in(&fake, ThemeMode::Dark);
    let red = "Profile in use: Profile 2 \u{b7} red light";
    assert_eq!(rig.selected(red), Some(true));
    let reading = ["Settings of profile 2", "Reading\u{2026}"];
    shows("reading", &rig, &reading);
    let groups = ["DPI", "Lighting", "DPI now", "Polling rate", "\u{2013}"];
    hides("reading", &rig, &groups);
    let reason = "it said nothing";
    fake.0.lock().unwrap().read_ends = Some(Err(ApiError::Refused { reason }));
    rig.advance_ms(100);
    let why = "Device Center could not read the settings of this mouse.";
    shows("not read", &rig, &["Profile in use"]);
    assert!(painted(&rig).iter().any(|t| t.starts_with(why)));
    hides("not read", &rig, &reading);
    // It fell asleep: the banner of the page says so, and no control is left.
    let (rig, _) = page(away(s, InputState::Off));
    hides("asleep", &rig, &reading);
    hides("asleep", &rig, &groups);
    assert!(rig.disabled("Profile in use: Profile 1 \u{b7} white light"));
}

#[test]
fn without_a_choice_of_profiles_there_is_the_reason() {
    let one: (_, &[u16], _) = (
        "It has only this profile. The maker's app can add more.",
        &[0],
        "Profile 1 \u{b7} white light",
    );
    let unsaid: (_, &[u16], _) = ("It did not say which profiles it has.", &[], "Profile 1");
    for (why, known, value) in [one, unsaid] {
        let (rig, _) = page(mouse_with_one_profile(why, known));
        shows(why, &rig, &["Profile in use", why, value]);
        hides(why, &rig, &[BUTTON]);
    }
}

#[test]
fn a_mouse_whose_lights_are_not_known_has_only_the_numbers() {
    let mut s = mouse_on(2);
    s.settings.as_mut().unwrap().profile_lights.clear();
    let (rig, _) = page(s);
    assert_eq!(rig.selected("Profile in use: Profile 2"), Some(true));
    shows("numbers", &rig, &[BUTTON]);
}

#[test]
fn the_other_profiles_always_have_five_stages() {
    let (mut rig, fake) = page(mouse_on(2));
    hides("shut", &rig, &["Add or change\u{2026}"]);
    rig.click("Change\u{2026}");
    let all = painted(&rig).join(" ").replace('\n', " ");
    let says = "Profile 2 always has five: their values can be changed, and none added or removed.";
    assert!(all.contains(says), "{all}");
    for name in ["Add a stage", "Remove stage 1", "Remove stage 5"] {
        assert!(rig.disabled(name), "{name}");
    }
    rig.click("Stage 1, more");
    rig.click("Save");
    assert_eq!(fake.sets(), [stages(&[850, 1200, 1600, 2400, 3200], 1)]);
}

// Rule A5: a change that waits or failed keeps the confirmed value, and one change waits at a time.
// Two older mice take a change of the DPI and do not store it.
#[test]
fn a_mouse_with_stored_profiles_has_a_control_for_each_setting() {
    let (rig, _) = page(g502x());
    shows(
        "stored",
        &rig,
        &[
            "Profile in use",
            "A button of the mouse can change it too.",
            "DPI stages",
            "Polling rate",
            "1 changed",
        ],
    );
    hides("stored", &rig, &["Onboard profiles", BUTTON]);
}

// It is never switched by itself, and says what stops working.
#[test]
fn onboard_profiles_are_switched_only_by_a_click() {
    let (mut rig, fake) = page(g502x_blank(true));
    let on = "The mouse uses the profile of its factory. Switch this off to change the DPI and the polling rate here. \
              Until the mouse is switched off, its buttons for DPI and profile then do nothing.";
    shows("on", &rig, &["Onboard profiles", on]);
    assert_eq!(fake.sets(), []);
    rig.click("Onboard profiles");
    let off = InputSetting::OnboardProfiles(false);
    assert_eq!(fake.sets(), [off]);
    let (rig, _) = page(g502x_blank(false));
    let off = "Off: what is chosen here counts, until the mouse is switched off. The buttons of the mouse that change its \
               DPI or profile do nothing meanwhile. Switch this on to go back.";
    shows("off", &rig, &[off]);
}

// VIA up to version 10: nobody showed that the light is still so after the keyboard was unplugged.
#[test]
fn a_keyboard_whose_light_may_be_forgotten_says_so() {
    let mut s = keyboard();
    let mut offer = percent_offer(LightZone::Whole, 1);
    offer.kept = false;
    s.by_cable = true;
    s.peripheral.batteries.clear();
    let light = InputSetting::Brightness(LightZone::Whole, 40);
    s.settings = Some(settings(&[(offer, light)]));
    let (rig, _) = page(s);
    shows(
        "light",
        &rig,
        &["A change here can be lost when it is unplugged."],
    );
}

#[test]
fn a_mouse_that_forgets_its_dpi_says_so() {
    let note = "A change of the DPI is lost when this mouse is unplugged.";
    let mut older = mouse();
    let forgets = |s: &mut InputSnapshot, of: fn(InputField) -> bool| {
        let offers = s.settings.as_mut().unwrap().offers.iter_mut();
        for offer in offers.filter(|o| of(o.field)) {
            offer.kept = false;
        }
    };
    forgets(&mut older, |f| f == InputField::DpiStages);
    let mut wired = older.clone();
    wired.by_cable = true;
    wired.peripheral.batteries.clear();
    shows("older", &page(wired).0, &[note]);
    let off = "A change of the DPI can be lost when this mouse is switched off.";
    shows("with a battery", &page(older).0, &[off]);
    let more = "A change here can be lost when it is switched off.";
    hides("another", &page(mouse()).0, &[note, off, more]);
    let mut rate = mouse();
    forgets(&mut rate, |f| f == InputField::PollingRate);
    shows("another setting", &page(rate.clone()).0, &[more]);
    hides("another setting", &page(rate).0, &[note, off]);
}

#[test]
fn a_change_that_waits_or_failed_keeps_the_confirmed_value() {
    let next = stages(&[400, 800, 1600, 3200], 3);
    let (rig, _) = page(pending(mouse(), next.clone()));
    shows(
        "waits",
        &rig,
        &["Waiting for Razer Basilisk V3 Pro to confirm stage 4 (3200 DPI)\u{2026}"],
    );
    assert_eq!(rig.selected("Stage 3, 1600 DPI"), Some(true));
    assert_eq!(rig.selected("Stage 4, 3200 DPI"), Some(false));
    assert!(rig.disabled("Polling rate: 500"));
    assert!(rig.disabled("Effect: Breathing"));

    let (mut rig, fake) = page(failed(mouse(), next.clone()));
    shows(
        "failed",
        &rig,
        &["Razer Basilisk V3 Pro did not confirm stage 4 (3200 DPI). Still stage 3 (1600 DPI)."],
    );
    assert!(!rig.disabled("Polling rate: 500"));
    rig.click("Try again");
    assert_eq!(fake.sets(), [next]);

    let table = [
        (
            InputSetting::PollingRate(500),
            "the change. Still 1000 a second.",
        ),
        (
            InputSetting::Dpi(Dpi { x: 800, y: 800 }),
            "800 DPI. Still 1600 DPI.",
        ),
        (
            InputSetting::Light(LightZone::Logo, light(LightEffect::Off, None, None)),
            "Off. Still One colour.",
        ),
        (
            InputSetting::Light(
                LightZone::Logo,
                light(LightEffect::Static, Some(BLUE), None),
            ),
            "Blue. Still Green.",
        ),
        (
            stages(&[400, 800], 1),
            "the stages 400, 800. Still the stages 400, 800, 1600, 3200.",
        ),
    ];
    for (asked, text) in table {
        let (rig, _) = page(failed(mouse(), asked));
        shows(text, &rig, &[&format!("{MOUSE} did not confirm {text}")]);
    }
}

#[test]
fn a_click_asks_once_and_the_answer_moves_the_choice() {
    let (mut rig, fake) = page(mouse());
    rig.click("Polling rate: 500");
    rig.click("Polling rate: 125");
    assert_eq!(
        fake.sets(),
        [InputSetting::PollingRate(500)],
        "one at a time"
    );
    shows(
        "asked",
        &rig,
        &["Waiting for Razer Basilisk V3 Pro to confirm\u{2026}"],
    );
    assert_eq!(rig.selected("Polling rate: 1000"), Some(true));
    {
        let mut state = fake.0.lock().unwrap();
        let s = with(
            mouse(),
            InputField::PollingRate,
            read(WriteState::Confirmed(InputSetting::PollingRate(500))),
        );
        state.list = vec![s];
        state.set_ends = Some(Ok(WriteOutcome::Confirmed));
    }
    rig.advance_ms(100);
    assert_eq!(rig.selected("Polling rate: 500"), Some(true));
    assert!(!rig.has("Try again"));
}

// Rule A3: a refusal is the service's own sentence, and the value stays.
#[test]
fn a_refused_change_says_why() {
    let (mut rig, fake) = page(mouse());
    let reason = "the device gave no answer; it may be asleep or out of reach";
    fake.0.lock().unwrap().set_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Polling rate: 500");
    rig.advance_ms(100);
    let id = DeviceId::from_bytes([1; 16]);
    assert!(matches!(
        rig.core().input_devices.ask(id),
        Ask::Ended(InputSetting::PollingRate(500), Err(_))
    ));
    assert_eq!(rig.selected("Polling rate: 1000"), Some(true));
    let shown = painted(&rig);
    assert!(
        shown.iter().any(|t| t.contains("may be asleep")),
        "{shown:?}"
    );
    assert!(!rig.has("Try again"));
}

#[test]
fn the_resolution_is_set_by_its_buttons_by_typing_and_by_the_slider() {
    let dpi = |v| InputSetting::Dpi(Dpi { x: v, y: v });
    let asked = |act: &dyn Fn(&mut Rig)| {
        let (mut rig, fake) = page(mouse());
        act(&mut rig);
        fake.sets()
    };
    assert_eq!(asked(&|r| r.click("DPI now, more")), [dpi(1650)]);
    assert_eq!(asked(&|r| r.click("DPI now, less")), [dpi(1550)]);
    assert_eq!(
        asked(&|r| {
            let held = r.drag_nth_slider_to_max(0);
            r.release_at(held);
        }),
        [dpi(30_000)]
    );

    // Two directions that differ are set apart, and neither changes the other.
    let split = with(
        mouse(),
        InputField::Dpi,
        read(WriteState::Confirmed(InputSetting::Dpi(Dpi {
            x: 1600,
            y: 800,
        }))),
    );
    let (mut rig, fake) = page(split);
    shows(
        "split",
        &rig,
        &[
            "1600 \u{d7} 800",
            "This mouse is set to two different values.",
        ],
    );
    rig.click("Forward and back, more");
    assert_eq!(fake.sets(), [InputSetting::Dpi(Dpi { x: 1600, y: 850 })]);
}

#[test]
fn an_edited_list_of_stages_is_one_change_and_only_when_saved() {
    let (mut rig, fake) = page(mouse());
    rig.click("Stage 1, 400 DPI");
    assert_eq!(fake.sets(), [stages(&[400, 800, 1600, 3200], 0)]);

    let (mut rig, fake) = page(mouse());
    rig.click("Add or change\u{2026}");
    assert!(rig.disabled("Save"), "nothing is changed yet");
    rig.click("Add a stage");
    assert!(rig.disabled("Add a stage"), "five are the most");
    rig.click("Remove stage 1");
    rig.click("Stage 1, more");
    shows(
        "edited",
        &rig,
        &["Not sent yet. The mouse gets the whole list when you save."],
    );
    assert_eq!(fake.sets(), []);
    rig.click("Save");
    // The stage in use is the same one, now the second.
    assert_eq!(fake.sets(), [stages(&[850, 1600, 3200, 6400], 1)]);

    let (mut rig, fake) = page(mouse());
    rig.click("Add or change\u{2026}");
    rig.click("Remove stage 4");
    rig.click("Cancel");
    assert_eq!(fake.sets(), []);
    shows("cancelled", &rig, &["Stage 4"]);
}

#[test]
fn the_last_stage_cannot_be_removed() {
    let one = with(
        mouse(),
        InputField::DpiStages,
        read(WriteState::Confirmed(stages(&[800], 0))),
    );
    let (mut rig, _) = page(one);
    rig.click("Add or change\u{2026}");
    assert!(rig.disabled("Remove stage 1"));
}

#[test]
fn a_light_keeps_what_the_next_effect_uses() {
    let logo = |l| InputSetting::Light(LightZone::Logo, l);
    let (mut rig, fake) = page(mouse());
    rig.click("Effect: Breathing");
    let breathing = light(LightEffect::Breathing, Some(GREEN), Some(2));
    assert_eq!(fake.sets(), [logo(breathing)]);

    let (mut rig, fake) = page(mouse());
    rig.click("Effect: Off");
    assert_eq!(fake.sets(), [logo(light(LightEffect::Off, None, None))]);

    // The settings under the parts are those of the one that is open.
    let (mut rig, fake) = page(mouse());
    rig.click("Strip: When pressed");
    shows("strip", &rig, &["Speed", "2 of 4", "Blue"]);
    rig.click("Colour: Green");
    let strip = light(LightEffect::Reactive, Some(GREEN), Some(2));
    assert_eq!(fake.sets(), [InputSetting::Light(LightZone::Strip, strip)]);

    // Another colour is sent only by "Use it".
    let (mut rig, fake) = page(mouse());
    rig.click("Other colour\u{2026}");
    assert_eq!(rig.count("Colour as a code"), 1);
    assert_eq!(fake.sets(), []);
    rig.click("Other colour\u{2026}");
    assert_eq!(rig.count("Colour as a code"), 0);
}

// The owner of a MonsGeek M1 V5 TMR chose Breathing, and the page asked for white as well, which nobody can choose
// there. Nothing was sent, and the page said that the keyboard did not confirm it.
#[test]
fn a_keyboard_whose_colour_cannot_be_chosen_is_not_asked_for_one() {
    let keys = LightZone::Keys;
    let field = InputField::Light(keys);
    let mut s = keyboard();
    let settings = s.settings.as_mut().unwrap();
    let offer = settings.offers.iter_mut().find(|o| o.field == field);
    let mut limits = offer.map(|o| &mut o.limits);
    assert!(matches!(limits, Some(Limits::Light { .. })));
    if let Some(Limits::Light { colours, .. }) = &mut limits {
        *colours = false;
    }
    let has = |effect, speed| {
        let now = InputSetting::Light(keys, light(effect, None, speed));
        with(s.clone(), field, read(WriteState::Confirmed(now)))
    };
    for (name, effect, speed) in [
        ("One colour", LightEffect::Static, None),
        ("Breathing", LightEffect::Breathing, Some(2)),
        ("When pressed", LightEffect::Reactive, Some(2)),
    ] {
        let (mut rig, fake) = page(has(LightEffect::Spectrum, Some(2)));
        rig.click(&format!("Effect: {name}"));
        let wanted = InputSetting::Light(keys, light(effect, None, speed));
        assert_eq!(fake.sets(), [wanted], "{name}");
        let (rig, _) = page(has(effect, speed));
        assert_eq!(rig.count("Colour: Green"), 0, "{name}");
        shows(
            name,
            &rig,
            &["Colour", "It cannot be chosen on this keyboard yet."],
        );
    }
}

// derived-doc: design/mock/inputs.js, scenes in-lights-two and in-lights-stars.
#[test]
fn two_colours_have_a_row_each_and_only_some_effects_a_speed() {
    use LightEffect::{BreathingTwo, Spectrum, Starlight, Static, Wave};
    let (mut rig, fake) = page(many_effects(light(Static, Some(GREEN), None)));
    hides("one", &rig, &["Second colour", "Speed"]);
    rig.click("Effect: Breathing, two colours");
    let two = |colour, second| Light {
        second: Some(second),
        ..light(BreathingTwo, Some(colour), None)
    };
    let keys = |light| InputSetting::Light(LightZone::Keys, light);
    let blue = Colour {
        r: 0x2F,
        g: 0x6B,
        b: 0xFF,
    };
    assert_eq!(fake.sets(), [keys(two(GREEN, blue))]);

    let (mut rig, fake) = page(many_effects(two(GREEN, blue)));
    shows("two", &rig, &["Colour", "Green", "Second colour", "Blue"]);
    hides("two", &rig, &["Speed"]);
    rig.click("Second colour: Red");
    let red = Colour {
        r: 0xFF,
        g: 0x3B,
        b: 0x30,
    };
    assert_eq!(fake.sets(), [keys(two(GREEN, red))]);

    let (mut rig, fake) = page(many_effects(light(Starlight, None, Some(2))));
    shows("stars", &rig, &["Speed"]);
    hides("stars", &rig, &["Colour"]);
    // One without a speed gets none.
    rig.click("Effect: All colours");
    assert_eq!(fake.sets(), [keys(light(Spectrum, None, None))]);
    let (mut rig, fake) = page(many_effects(light(Spectrum, None, None)));
    rig.click("Effect: Wave");
    assert_eq!(fake.sets(), [keys(light(Wave, None, Some(1)))]);
}

#[test]
fn an_effect_without_a_name_is_shown_and_not_offered() {
    let keys = LightZone::Keys;
    let other = InputSetting::Light(keys, light(LightEffect::Other, None, Some(2)));
    let field = InputField::Light(keys);
    let (rig, _) = page(with(keyboard(), field, read(WriteState::Confirmed(other))));
    shows(
        "other",
        &rig,
        &["Effect: another effect. No option is selected."],
    );
    assert_eq!(rig.count("Effect: Another effect"), 0);
    assert!(!rig.disabled("Effect: Breathing"));
    hides("other", &rig, &["Speed", "Colour"]);

    // One the device describes in a way nobody here can read can still be replaced.
    let error = ReadError::InvalidValue {
        what: "light effect",
        raw: 8,
    };
    let (rig, _) = page(with(keyboard(), field, Reading::Error(error)));
    assert!(!rig.disabled("Effect: Breathing"));
    assert_eq!(rig.selected("Effect: Breathing"), Some(false));
}

#[test]
fn a_setting_without_a_value_is_a_dash_and_never_a_default() {
    let mut s = mouse();
    for field in [
        InputField::Dpi,
        InputField::SleepAfter,
        InputField::SmartReel,
    ] {
        s = with(s, field, Reading::Error(ReadError::NotReported));
    }
    let (rig, _) = page(s);
    let dashes = painted(&rig).iter().filter(|t| *t == "\u{2014}").count();
    assert_eq!(dashes, 3);
    assert_eq!(rig.count("DPI now, more"), 0);
    hides("dash", &rig, &["Never", "0 DPI"]);
}

#[test]
fn old_values_are_dated_and_cannot_be_changed() {
    for (s, title, foot) in [
        (
            away(mouse(), InputState::Off),
            "The mouse is asleep, off or out of reach.",
            "Values from 14:29. Changes are off until the mouse answers.",
        ),
        (
            away(mouse(), InputState::Unplugged),
            "The receiver of the mouse is unplugged.",
            "Values from 14:29. Changes are off until the receiver is plugged in.",
        ),
    ] {
        let (rig, fake) = page(s);
        assert!(rig.has(title), "{title}");
        shows(title, &rig, &[foot]);
        for control in [
            "Polling rate: 500",
            "Effect: Off",
            "Add or change\u{2026}",
            "DPI now, more",
        ] {
            assert!(rig.disabled(control), "{title}: {control}");
        }
        // Nobody asks a device that is away.
        assert_eq!(fake.0.lock().unwrap().reads.len(), 0);
    }
    let (rig, _) = page(away(keyboard(), InputState::Unplugged));
    assert!(rig.has("The keyboard is unplugged."));
}

#[test]
fn a_device_that_was_never_read_names_no_setting() {
    for (state, title) in [
        (
            InputState::NoAccess,
            // Elsewhere these are the service's own words.
            if cfg!(target_os = "linux") {
                "Linux does not let Device Center open this mouse."
            } else {
                NO_ACCESS.split_inclusive('.').next().unwrap()
            },
        ),
        (InputState::NoAnswer, "The mouse does not answer."),
        (
            InputState::Failed("input/output error".to_owned()),
            "Device Center could not read this mouse.",
        ),
        (InputState::Off, "The mouse is asleep, off or out of reach."),
    ] {
        let (rig, _) = page(unread(mouse(), state));
        assert!(rig.has(title), "{title}");
        hides(title, &rig, &["DPI now", "Settings", "Lighting", "0"]);
    }
    let (rig, _) = page(unread(mouse(), InputState::NotReadYet));
    shows(
        "reading",
        &rig,
        &[
            "Settings",
            "Waiting for the mouse to say which settings it has.",
        ],
    );
}

// An ATK, VXE or VGN mouse on Linux and macOS. No rule file or permission would help, so none is named.
#[cfg(not(windows))]
#[test]
fn a_mouse_that_is_left_alone_says_why_and_nothing_to_do() {
    use dc_api::input_devices::SENDS_KEYS_TOO;

    let mut s = unread(mouse(), InputState::NoAccess);
    s.ids = (0x373B, 0x101B);
    s.peripheral.batteries[0].reading = Reading::Unsupported {
        reason: SENDS_KEYS_TOO.to_owned(),
    };
    let (rig, _) = page(s);
    let (title, _) = SENDS_KEYS_TOO.split_once(". ").unwrap();
    assert!(rig.has(&format!("{title}.")));
    let told = |what: &str| painted(&rig).iter().any(|t| t.contains(what));
    assert!(told("no access"), "{:#?}", painted(&rig));
    // Not softer than it is: what happens to the keys on Linux, and that nothing is opened on macOS.
    #[cfg(target_os = "linux")]
    for said in [
        "with the keys that its buttons press",
        "Such keys can reach the helper",
        "they never reach Device Center.",
    ] {
        assert!(told(said), "{said}");
    }
    #[cfg(not(target_os = "linux"))]
    assert!(told("what is typed is never read."));
    assert!(!told("60-device-center-input.rules") && !told("Unplug"));
}

fn without_settings(mut s: InputSnapshot) -> InputSnapshot {
    s.settings = None;
    s
}

// `in-keys-only`: the Apex Pro TKL (2023), of which only the keys are known.
#[test]
fn a_keyboard_of_which_only_the_keys_are_known_has_their_row() {
    let mut s = without_settings(rig::inputs::fun60());
    let name = "SteelSeries Apex Pro TKL (2023)";
    s.peripheral.name = Some(name.to_owned());
    let keys = s.keys.as_mut().unwrap();
    keys.depths.clear();
    keys.limits = None;
    let not_yet = "This keyboard can't be controlled yet.";
    let fake = Fake::with(vec![s.clone()]);
    let reason = "Device Center knows no settings of this model yet";
    fake.0.lock().unwrap().read_ends = Some(Err(ApiError::NotSupported { reason }));
    let mut rig = page_in(&fake, ThemeMode::Dark);
    let foot = "Device Center knows no other settings of this keyboard yet.";
    shows(
        "keys",
        &rig,
        &["Keys", "What each key does", "2 changed", foot],
    );
    assert!(!rig.has(not_yet));
    rig.click("What each key does");
    let id = s.peripheral.id;
    assert_eq!(rig.route(), Route::Input(id, InputSub::Keys));
}

#[test]
fn a_device_without_known_settings_cannot_be_controlled_yet() {
    let fake = Fake::with(vec![without_settings(mouse())]);
    let reason = "Device Center knows no settings of this model yet";
    fake.0.lock().unwrap().read_ends = Some(Err(ApiError::NotSupported { reason }));
    let mut rig = page_in(&fake, ThemeMode::Dark);
    assert!(rig.has("This mouse can't be controlled yet."));
    hides("none", &rig, &["Settings", "DPI now"]);
    rig.show(Screen::Home);
    shows(
        "home",
        &rig,
        &["Mouse \u{b7} can't be controlled yet", "56%"],
    );

    // Any other end is an error that is tried again, not a verdict about the model.
    let fake = Fake::with(vec![without_settings(mouse())]);
    let reason = "the system reported an error while the device was asked; try again";
    fake.0.lock().unwrap().read_ends = Some(Err(ApiError::Refused { reason }));
    let rig = page_in(&fake, ThemeMode::Dark);
    assert!(rig.has("Device Center could not read the settings of this mouse."));
    assert!(!rig.has("This mouse can't be controlled yet."));
}

#[test]
fn they_are_in_the_sidebar_on_home_and_on_the_batteries_page() {
    let fake = Fake::with(vec![mouse(), keyboard(), {
        let mut s = away(mouse(), InputState::Off);
        s.peripheral.id = DeviceId::from_bytes([3; 16]);
        s.peripheral.name = Some("Travel Mouse".to_owned());
        s
    }]);
    let mut rig = home(&fake, ThemeMode::Dark);
    assert!(rig.has("3 connected \u{b7} 1 not connected"));
    for row in [
        "Razer Basilisk V3 Pro, 56%",
        "MonsGeek M1 V5 HE, Keyboard \u{b7} by cable",
        "Travel Mouse, Asleep",
    ] {
        assert!(rig.has(row), "{row}");
    }
    shows(
        "home",
        &rig,
        &["Keyboard \u{b7} battery can't be read by cable", "Asleep"],
    );
    hides("home", &rig, &["Connect"]);
    rig.click("Batteries");
    rig.click(MOUSE);
    assert_eq!(rig.route(), Route::Device(DeviceId::from_bytes([1; 16])));
    rig.click("Back to Home");
    assert_eq!(rig.route(), Route::Home);
}

#[test]
fn a_low_battery_and_a_failed_change_need_attention() {
    let s = failed(charged(mouse(), 9), InputSetting::PollingRate(500));
    let mut rig = home(&Fake::with(vec![s]), ThemeMode::Dark);
    assert_eq!(rig.bell_name(), "Notifications: 2 need attention");
    assert!(
        !rig.has("Razer Basilisk V3 Pro battery is low"),
        "not on Home"
    );
    rig.open_notices();
    shows(
        "attention",
        &rig,
        &[
            "Razer Basilisk V3 Pro battery is low (9%)",
            "Read at 14:32",
            "Razer Basilisk V3 Pro did not confirm a change",
            "Polling rate: still 1000 a second",
        ],
    );
    let asleep = away(charged(mouse(), 9), InputState::Off);
    let mut rig = home(&Fake::with(vec![asleep]), ThemeMode::Dark);
    assert_eq!(rig.bell_name(), "Notifications");
    rig.open_notices();
    assert!(!rig.has("Needs attention"));
    assert!(rig.has("Nothing needs attention"));
}

fn listed(id: u8, name: &str, kind: Kind, way: Way) -> ConnectedInput {
    ConnectedInput {
        id: DeviceId::from_bytes([id; 16]),
        name: Some(name.to_owned()),
        kind,
        way,
        ids: (0x046D, 0xC098),
        control: Control::NotYet,
        shown_as: Vec::new(),
    }
}

#[test]
fn a_device_that_is_only_listed_has_its_name_its_kind_and_no_setting() {
    let fake = Fake::with(vec![mouse()]);
    let entry = rig::batteries::other(
        9,
        "Travel Keyboard",
        Kind::Keyboard,
        rig::batteries::pct(62),
    );
    {
        let mut state = fake.0.lock().unwrap();
        let mut bluetooth = listed(5, "Travel Keyboard", Kind::Keyboard, Way::Bluetooth);
        bluetooth.shown_as = vec![entry.id];
        // One that Device Center reads itself is not shown twice, nor one it is about to read.
        let mut ours = listed(6, MOUSE, Kind::Mouse, Way::Usb);
        ours.shown_as = vec![DeviceId::from_bytes([1; 16])];
        ours.control = Control::Ours;
        let mut soon = listed(7, "Soon", Kind::Mouse, Way::Usb);
        soon.control = Control::Ours;
        let other = listed(4, "Logitech G502 X", Kind::Mouse, Way::Usb);
        state.connected = vec![other, bluetooth, ours, soon];
    }
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.use_batteries(rig::batteries::system(SystemStatus::Listed, vec![entry]));
    rig.advance_ms(100);
    assert!(rig.has("4 connected"));
    assert!(rig.has("Logitech G502 X, Can't be controlled yet"));
    assert!(rig.has("Travel Keyboard, 62%"));
    shows(
        "home",
        &rig,
        &[
            "Mouse \u{b7} can't be controlled yet",
            "Keyboard \u{b7} can't be controlled yet",
        ],
    );

    rig.click("Batteries");
    let groups = rig.core().batteries_page().groups;
    let rows: Vec<_> = groups.iter().flat_map(|g| &g.rows).collect();
    let row = |name: &str| rows.iter().find(|r| r.name == name).unwrap();
    // One without a battery has no place among the batteries.
    assert!(rows.iter().all(|r| r.name != "Logitech G502 X"));

    assert_eq!(
        row("Travel Keyboard").page,
        Some(DeviceId::from_bytes([5; 16]))
    );
    rig.click("Back to Home");
    rig.click("Logitech G502 X card, Mouse \u{b7} can't be controlled yet");
    assert_eq!(rig.route(), Route::Device(DeviceId::from_bytes([4; 16])));
    shows("page", &rig, &["Mouse \u{b7} USB", "Connected"]);
    assert!(rig.has("This mouse can't be controlled yet."));
    hides("page", &rig, &["Settings", "0", "Battery"]);
    assert_eq!(
        fake.0.lock().unwrap().reads.len(),
        0,
        "nothing is asked of it"
    );

    rig.go(Route::Device(DeviceId::from_bytes([5; 16])));
    shows("page", &rig, &["Keyboard \u{b7} Bluetooth", "62"]);
}

#[test]
fn a_listed_device_that_may_not_be_opened_says_what_to_do() {
    let fake = Fake::with(Vec::new());
    let mut keyboard = listed(4, "Den Keyboard", Kind::Keyboard, Way::Usb);
    let why = "This keyboard may speak VIA, and Linux does not let Device Center ask it. Its \
               documentation says how to allow it";
    keyboard.control = Control::NoAccess(why);
    fake.0.lock().unwrap().connected = vec![keyboard];
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.go(Route::Device(DeviceId::from_bytes([4; 16])));
    assert!(rig.has("This keyboard may speak VIA, and Linux does not let Device Center ask it."));
    assert!(!rig.has("This keyboard can't be controlled yet."));
}

// Where the kernel reads the battery, its level is the one that is shown.
#[test]
fn a_battery_the_system_reads_is_shown_as_the_mouses() {
    let mut s = mouse();
    s.battery_from_system = true;
    s.peripheral.batteries[0].reading = Reading::Unsupported {
        reason: "the system reads it".to_owned(),
    };
    let fake = Fake::with(vec![s]);
    let mut rig = home(&fake, ThemeMode::Dark);
    let entry = rig::batteries::other(9, MOUSE, Kind::Mouse, rig::batteries::pct(41));
    rig.use_batteries(rig::batteries::system(SystemStatus::Listed, vec![entry]));
    rig.advance_ms(100);
    assert!(rig.has("Razer Basilisk V3 Pro, 41%"));
    rig.click("Batteries");
    assert_eq!(rig.count(MOUSE), 1, "listed once");
    rig.click(MOUSE);
    assert_eq!(rig.route(), Route::Device(DeviceId::from_bytes([1; 16])));
    shows("page", &rig, &["41", "DPI now"]);
}

// The cable is put in: the page follows the mouse to it.
#[test]
fn the_page_follows_a_mouse_from_its_receiver_to_its_cable() {
    let (mut rig, fake) = page(mouse());
    let mut cable = mouse();
    cable.peripheral.id = DeviceId::from_bytes([9; 16]);
    cable.by_cable = true;
    fake.0.lock().unwrap().list = vec![away(mouse(), InputState::Off), cable];
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Device(DeviceId::from_bytes([9; 16])));
    assert_eq!(rig.core().input_devices.each().len(), 1);
    fake.0.lock().unwrap().list.clear();
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Home);
}

// Every page but Home has the way back at its top left (the owner, 2026-12-23).
#[test]
fn every_page_leads_home() {
    let (mut rig, _) = page(mouse());
    for route in [Route::Batteries, Route::Settings] {
        rig.go(route);
        let back = rig.rect_of("Back to Home");
        assert!(back.top() < 60.0, "{route:?}");
        rig.click("Back to Home");
        assert_eq!(rig.route(), Route::Home, "{route:?}");
    }
    assert_eq!(rig.count("Back to Home"), 0);
    // Its scan turns a spinner, so it is drawn once.
    rig.go_one_frame(Route::AddDevice);
    assert!(rig.rect_of("Back to Home").top() < 60.0);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let failing = InputSetting::PollingRate(500);
    // Two lists, because one would be large for the stack.
    let mut scenes: Vec<(&str, InputSnapshot, f32)> = Vec::from([
        ("input_stored", g502x(), 1100.0),
        ("input_onboard_on", g502x_blank(true), 900.0),
        ("input_onboard_off", g502x_blank(false), 900.0),
        ("input_profile", mouse_on(2), 1000.0),
        (
            "input_profile_wait",
            pending(mouse_on(1), InputSetting::Profile(1)),
            780.0,
        ),
        ("input_profile_reading", mouse_on_unread_profile(), 780.0),
        (
            "input_profile_one",
            mouse_with_one_profile(
                "It has only this profile. The maker's app can add more.",
                &[0],
            ),
            780.0,
        ),
    ]);
    scenes.extend([
        ("input_mouse", mouse(), 1640.0),
        ("input_wheel_stage", staged_wheel(), 780.0),
        (
            "input_mouse_wait",
            pending(mouse(), stages(&[400, 800, 1600, 3200], 3)),
            780.0,
        ),
        ("input_mouse_failed", failed(mouse(), failing), 1640.0),
        ("input_mouse_asleep", away(mouse(), InputState::Off), 780.0),
        (
            "input_mouse_noaccess",
            unread(mouse(), InputState::NoAccess),
            780.0,
        ),
        (
            "input_mouse_reading",
            unread(mouse(), InputState::NotReadYet),
            780.0,
        ),
        ("input_keyboard", keyboard(), 1640.0),
        ("input_other", without_settings(mouse()), 780.0),
    ]);
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, height) in &scenes {
            let fake = Fake::with(vec![s.clone()]);
            let reason = "no settings";
            fake.0.lock().unwrap().read_ends = match *name {
                "input_other" => Some(Err(ApiError::NotSupported { reason })),
                "input_profile_reading" => None,
                _ => Some(Ok(())),
            };
            let mut rig = page_in(&fake, mode);
            rig.resize(1140.0, *height, 1.0);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        let fake = Fake::with(vec![mouse()]);
        let mut rig = page_in(&fake, mode);
        rig.click("Add or change\u{2026}");
        rig.click("Add a stage");
        rig.click("Strip: When pressed");
        rig.click("Other colour\u{2026}");
        rig.snapshot(&format!("input_mouse_editing_{theme}"));
        results.extend(rig.take_snapshot_results());
        rig.resize(760.0, 1900.0, 1.0);
        rig.snapshot(&format!("input_mouse_narrow_{theme}"));
        results.extend(rig.take_snapshot_results());
        let mut rig = page_in(&Fake::with(vec![mouse_on(2)]), mode);
        rig.click("Change\u{2026}");
        rig.resize(1140.0, 1100.0, 1.0);
        rig.snapshot(&format!("input_profile_stages_{theme}"));
        results.extend(rig.take_snapshot_results());
        let fake = Fake::with(vec![mouse(), keyboard()]);
        let mut rig = home(&fake, mode);
        rig.snapshot(&format!("input_home_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
