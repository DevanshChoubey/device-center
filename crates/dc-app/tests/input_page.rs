//! The page, sidebar row and Home card of a mouse or keyboard on USB.
//!
//! derived-doc: the texts and the made-up values are the mock's (design/mock/inputs.js, approved by the owner
//! 2026-12-23). The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use dc_api::connected_inputs::{ConnectedInput, Control, Way};
use dc_api::input_devices::{
    Colour, Dpi, DpiStages, InputDevices, InputField, InputSetting, InputSettings, InputSnapshot,
    InputState, Light, LightEffect, LightZone, Limits, NO_ACCESS, Offer, WheelMode,
};
use dc_api::peripherals::{Charge, Kind, Peripheral, PeripheralBattery, SystemStatus};
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, WriteOutcome};
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::route::Route;
use dc_app::view::input::Ask;
use dc_core::input::SleepTimer;
use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Percent, ReadError, Reading, Timestamp, WriteState,
};
use rig::{Rig, Screen, ThemeMode};

const MOUSE: &str = "Razer Basilisk V3 Pro";
const KEYBOARD: &str = "MonsGeek M1 V5 HE";

fn at(time: &str) -> Timestamp {
    let t: jiff::Timestamp = format!("2026-11-25T{time}:00Z").parse().unwrap();
    Timestamp::from_millis(t.as_millisecond())
}

fn read<T>(value: T) -> Reading<T> {
    let read_at = at("14:32");
    Reading::Value {
        value,
        freshness: Freshness::Snapshot { read_at },
    }
}

fn can(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
    }
}

fn settings(all: &[(Offer, InputSetting)]) -> InputSettings {
    let values = all.iter().map(|(offer, value)| {
        assert_eq!(offer.field, value.field());
        (offer.field, read(WriteState::Confirmed(value.clone())))
    });
    InputSettings {
        values: values.collect(),
        offers: all.iter().map(|(offer, _)| offer.clone()).collect(),
    }
}

fn device(id: u8, name: &str, kind: Kind, by_cable: bool) -> InputSnapshot {
    // A device as the service makes it, then given a name and an id of its own.
    let clock = Clock::fixed(at("14:32"));
    let real = InputDevices::replay("device 1532 00ab\n", [0; 32], clock, Arc::new(|| {})).unwrap();
    real.listed().wait().unwrap();
    let mut s = real.snapshots().remove(0);
    s.peripheral.id = DeviceId::from_bytes([id; 16]);
    s.peripheral.name = Some(name.to_owned());
    s.peripheral.kind = kind;
    s.peripheral.link = LinkState::Connected { since: at("14:00") };
    s.state = InputState::On;
    s.by_cable = by_cable;
    s
}

fn charged(mut s: InputSnapshot, percent: u8) -> InputSnapshot {
    s.peripheral.batteries[0].reading = read(PeripheralBattery {
        charge: Charge::Percent(Percent::new(percent).unwrap()),
        charging: Some(false),
    });
    s
}

const GREEN: Colour = Colour {
    r: 0x34,
    g: 0xD0,
    b: 0x58,
};
const BLUE: Colour = Colour {
    r: 0x2F,
    g: 0x6B,
    b: 0xFF,
};

fn light(effect: LightEffect, colour: Option<Colour>, speed: Option<u8>) -> Light {
    Light {
        effect,
        colour,
        speed,
    }
}

fn stages(list: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: list.iter().map(|v| Dpi { x: *v, y: *v }).collect(),
        active,
    })
}

fn percent_offer(zone: LightZone, step: u16) -> Offer {
    let limits = Limits::Range {
        min: 0,
        max: 100,
        step,
    };
    can(InputField::Brightness(zone), limits)
}

fn mouse() -> InputSnapshot {
    let mut s = charged(device(1, MOUSE, Kind::Mouse, false), 56);
    let dpi = |stages| Limits::Dpi {
        min: 100,
        max: 30_000,
        step: 1,
        stages,
    };
    let lights = |zone| {
        use LightEffect::{Breathing, Off, Reactive, Spectrum, Static};
        let effects = vec![Off, Static, Breathing, Spectrum, Reactive];
        can(
            InputField::Light(zone),
            Limits::Light {
                effects,
                speeds: 4,
                colours: true,
            },
        )
    };
    let (logo, wheel, strip) = (LightZone::Logo, LightZone::Wheel, LightZone::Strip);
    s.settings = Some(settings(&[
        (
            can(InputField::Dpi, dpi(1)),
            InputSetting::Dpi(Dpi { x: 1600, y: 1600 }),
        ),
        (
            can(InputField::DpiStages, dpi(5)),
            stages(&[400, 800, 1600, 3200], 2),
        ),
        (
            can(
                InputField::PollingRate,
                Limits::Choices(vec![125, 500, 1000]),
            ),
            InputSetting::PollingRate(1000),
        ),
        (
            can(
                InputField::SleepAfter,
                Limits::Range {
                    min: 60,
                    max: 900,
                    step: 60,
                },
            ),
            InputSetting::SleepAfter(300),
        ),
        (
            can(InputField::Wheel, Limits::Fixed),
            InputSetting::Wheel(WheelMode::Steps),
        ),
        (
            can(InputField::WheelAcceleration, Limits::Fixed),
            InputSetting::WheelAcceleration(false),
        ),
        (
            can(InputField::SmartReel, Limits::Fixed),
            InputSetting::SmartReel(true),
        ),
        (
            lights(logo),
            InputSetting::Light(logo, light(LightEffect::Static, Some(GREEN), None)),
        ),
        (
            lights(wheel),
            InputSetting::Light(wheel, light(LightEffect::Spectrum, None, Some(2))),
        ),
        (
            lights(strip),
            InputSetting::Light(strip, light(LightEffect::Reactive, Some(BLUE), Some(2))),
        ),
        (percent_offer(logo, 1), InputSetting::Brightness(logo, 80)),
        (percent_offer(wheel, 1), InputSetting::Brightness(wheel, 60)),
        (percent_offer(strip, 1), InputSetting::Brightness(strip, 80)),
    ]));
    s
}

fn keyboard() -> InputSnapshot {
    use LightEffect::{Breathing, Reactive, Spectrum, Static, Wave};
    let mut s = device(2, KEYBOARD, Kind::Keyboard, true);
    s.peripheral.batteries[0].reading = Reading::Unsupported {
        reason: "not by cable".to_owned(),
    };
    let keys = LightZone::Keys;
    let effects = vec![Static, Breathing, Spectrum, Wave, Reactive];
    let timer = |timer, times: &[u16], now| {
        (
            can(InputField::Sleep(timer), Limits::Choices(times.to_vec())),
            InputSetting::Sleep(timer, now),
        )
    };
    let shown = |field, why: &str| Offer {
        field,
        limits: Limits::Choices(Vec::new()),
        read_only: Some(why.to_owned()),
    };
    s.settings = Some(settings(&[
        (
            can(
                InputField::Light(keys),
                Limits::Light {
                    effects,
                    speeds: 4,
                    colours: true,
                },
            ),
            InputSetting::Light(keys, light(Breathing, Some(GREEN), Some(2))),
        ),
        (percent_offer(keys, 25), InputSetting::Brightness(keys, 75)),
        (
            can(InputField::Profile, Limits::Choices(vec![0, 1, 2, 3])),
            InputSetting::Profile(0),
        ),
        timer(SleepTimer::LightsReceiver, &[120, 180, 600], 120),
        timer(SleepTimer::DeepReceiver, &[600, 1200, 1680, 1800], 1680),
        (
            shown(InputField::Debounce, "which values are safe is not known"),
            InputSetting::Debounce(5),
        ),
        (
            can(InputField::ArrowSwap, Limits::Fixed),
            InputSetting::ArrowSwap(false),
        ),
        (
            shown(
                InputField::PollingRate,
                "This is the rate stored in the keyboard. Some keyboards do not use it",
            ),
            InputSetting::PollingRate(1000),
        ),
    ]));
    s
}

/// With another reading of one setting.
fn with(
    mut s: InputSnapshot,
    field: InputField,
    r: Reading<WriteState<InputSetting>>,
) -> InputSnapshot {
    s.settings.as_mut().unwrap().values.insert(field, r);
    s
}

fn now_of(s: &InputSnapshot, field: InputField) -> InputSetting {
    let value = s.settings.as_ref().unwrap().values[&field].value();
    value.unwrap().shown().clone()
}

fn pending(s: InputSnapshot, requested: InputSetting) -> InputSnapshot {
    let field = requested.field();
    let last_confirmed = now_of(&s, field);
    let since = at("14:32");
    with(
        s,
        field,
        read(WriteState::Pending {
            requested,
            last_confirmed,
            since,
        }),
    )
}

fn failed(s: InputSnapshot, requested: InputSetting) -> InputSnapshot {
    let field = requested.field();
    let last_confirmed = now_of(&s, field);
    with(
        s,
        field,
        read(WriteState::NotConfirmed {
            requested,
            last_confirmed,
        }),
    )
}

/// Away since 14:29, with what was read before.
fn away(mut s: InputSnapshot, state: InputState) -> InputSnapshot {
    let since = at("14:29");
    s.state = state;
    s.peripheral = s.peripheral.gone(since);
    let values = std::mem::take(&mut s.settings.as_mut().unwrap().values);
    let old = values.into_iter().map(|(f, r)| (f, r.make_stale(since)));
    s.settings.as_mut().unwrap().values = old.collect::<BTreeMap<_, _>>();
    s
}

/// Never read, because of `state`.
fn unread(mut s: InputSnapshot, state: InputState) -> InputSnapshot {
    s.peripheral.link = LinkState::NotConnected { last_seen: None };
    s.peripheral.batteries[0].reading = match state {
        InputState::NoAccess => Reading::Unsupported {
            reason: NO_ACCESS.to_owned(),
        },
        InputState::NotReadYet => Reading::Error(ReadError::NotReadYet),
        InputState::NoAnswer => Reading::Error(ReadError::NoReply),
        InputState::On | InputState::Off | InputState::Unplugged | InputState::Failed(_) => {
            Reading::Error(ReadError::NotConnected)
        }
    };
    s.state = state;
    s.settings = None;
    s
}

#[derive(Default)]
struct State {
    list: Vec<InputSnapshot>,
    connected: Vec<ConnectedInput>,
    reads: Vec<DeviceId>,
    read_ends: Option<Result<(), ApiError>>,
    sets: Vec<InputSetting>,
    set_ends: Option<Result<WriteOutcome, ApiError>>,
}

/// A service that keeps what it was asked and answers when the test says so.
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

impl InputService for Fake {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.0.lock().unwrap().list.clone()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        self.0.lock().unwrap().connected.clone()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().reads.push(id);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().read_ends.clone())
    }

    fn set(&self, _id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().sets.push(setting);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }
}

impl Fake {
    fn with(list: Vec<InputSnapshot>) -> Self {
        let fake = Self::default();
        fake.0.lock().unwrap().list = list;
        fake
    }

    fn sets(&self) -> Vec<InputSetting> {
        self.0.lock().unwrap().sets.clone()
    }
}

/// The app at 14:32 on Home with these devices.
fn home(fake: &Fake, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new("xm4_mock_base_derived.txt", ReplayOptions::default(), theme);
    rig.at("14:32:00");
    rig.use_inputs(InputHub::on(fake.clone()));
    rig.advance_ms(100);
    rig.show(Screen::Home);
    rig
}

/// The app with the page of the first device open, in a window tall enough for all of it.
fn page_in(fake: &Fake, theme: ThemeMode) -> Rig {
    let mut rig = home(fake, theme);
    rig.resize(1140.0, 1800.0, 1.0);
    let id = fake.0.lock().unwrap().list[0].peripheral.id;
    rig.go(Route::Device(id));
    rig.advance_ms(100);
    rig
}

fn page(s: InputSnapshot) -> (Rig, Fake) {
    let fake = Fake::with(vec![s]);
    (page_in(&fake, ThemeMode::Dark), fake)
}

fn painted(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

fn shows(name: &str, rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(
            shown.iter().any(|t| t == text),
            "{name}: {text}: {shown:#?}"
        );
    }
}

fn hides(name: &str, rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(!shown.iter().any(|t| t == text), "{name}: {text}");
    }
}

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

// Rule A5: a change that waits or failed keeps the confirmed value, and one change waits at a time.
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
    let Limits::Light { colours, .. } = &mut offer.unwrap().limits else {
        panic!("the limits of a light are of another kind");
    };
    *colours = false;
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

fn without_settings(mut s: InputSnapshot) -> InputSnapshot {
    s.settings = None;
    s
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
    let rig = home(&Fake::with(vec![s]), ThemeMode::Dark);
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
    let rig = home(&Fake::with(vec![asleep]), ThemeMode::Dark);
    assert!(!rig.has("Needs attention"));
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
    let scenes: [(&str, InputSnapshot, f32); 8] = [
        ("input_mouse", mouse(), 1640.0),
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
    ];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, height) in &scenes {
            let fake = Fake::with(vec![s.clone()]);
            let reason = "no settings";
            fake.0.lock().unwrap().read_ends = Some(if *name == "input_other" {
                Err(ApiError::NotSupported { reason })
            } else {
                Ok(())
            });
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
        let fake = Fake::with(vec![mouse(), keyboard()]);
        let mut rig = home(&fake, mode);
        rig.snapshot(&format!("input_home_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
