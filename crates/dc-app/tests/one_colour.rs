//! One colour on all devices: the row on Home and the page, on a made-up desk of several makers whose devices keep what
//! they are told, or do not.
//!
//! derived-doc: the texts are the mock's (design/mock/one-colour.js, approved 2026-12-25 by the coordinator, under the
//! owner's delegation) and the sentences of `dc_api::one_colour`. The devices are synthetic; not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use dc_api::check::Report;
use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, InputState, KeyCopyChoice, KeyPosition,
    KeyRequest, LightEffect, LightZone, Lights, Limits, Macro, MacroEnd, MacroId, Offer,
    ToldLights,
};
use dc_api::one_colour::KeptError;
use dc_api::peripherals::{Kind, Peripheral};
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, WriteOutcome};
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::one_colour::OneColour;
use dc_app::route::Route;
use dc_app::scenes::ScenesPage;
use dc_app::screens::one_colour as words;
use dc_core::{DeviceId, Timestamp, WriteState};
use rig::inputs::{
    BLUE, GREEN, away, can, device, hides, light, painted, percent_offer, read, settings,
};
use rig::{Rig, Screen, ThemeMode};

const MOCK: &str = include_str!("../../../design/mock/one-colour.js");
const KEYS: LightZone = LightZone::Keys;

/// What a device does with a change.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Takes,
    /// It says afterwards what it said before.
    Ignores,
    /// The same, of its brightness alone.
    StaysDim,
    Refuses,
    /// It is pulled out.
    Goes,
    /// It does not answer before the test says so.
    Waits,
}

#[derive(Default)]
struct State {
    list: Vec<InputSnapshot>,
    sets: Vec<(DeviceId, InputSetting)>,
    how: BTreeMap<DeviceId, How>,
    /// It has no answer to a question for its settings before the test says so.
    reads_wait: bool,
    /// What a keyboard was told that never says which colours it has.
    told: Vec<Lights>,
    /// When it says that this went out.
    now: Option<Timestamp>,
}

/// Devices that keep what they are told.
#[derive(Clone, Default)]
struct Desk(Arc<Mutex<State>>);

impl Desk {
    fn of(list: Vec<InputSnapshot>) -> Self {
        let desk = Self::default();
        desk.0.lock().unwrap().list = list;
        desk
    }

    fn how(&self, id: u8, how: How) {
        self.0
            .lock()
            .unwrap()
            .how
            .insert(DeviceId::from_bytes([id; 16]), how);
    }

    fn sets(&self) -> Vec<InputSetting> {
        let sets = self.0.lock().unwrap().sets.clone();
        sets.into_iter().map(|(_, s)| s).collect()
    }

    /// Something else sets this.
    fn elsewhere(&self, id: u8, setting: &InputSetting) {
        self.0
            .lock()
            .unwrap()
            .keep(DeviceId::from_bytes([id; 16]), setting);
    }
}

impl State {
    fn keep(&mut self, id: DeviceId, setting: &InputSetting) {
        let device = self
            .list
            .iter_mut()
            .find(|d| d.peripheral.id == id)
            .unwrap();
        let values = &mut device.settings.as_mut().unwrap().values;
        values.insert(
            setting.field(),
            read(WriteState::Confirmed(setting.clone())),
        );
    }

    fn change(
        &mut self,
        id: DeviceId,
        setting: &InputSetting,
    ) -> Option<Result<WriteOutcome, ApiError>> {
        Some(match self.how.get(&id).copied().unwrap_or(How::Takes) {
            How::Takes => {
                self.keep(id, setting);
                Ok(WriteOutcome::Confirmed)
            }
            How::StaysDim if !matches!(setting, InputSetting::Brightness(..)) => {
                self.keep(id, setting);
                Ok(WriteOutcome::Confirmed)
            }
            How::Ignores | How::StaysDim => Ok(WriteOutcome::NotConfirmed),
            How::Refuses => Err(ApiError::Refused {
                reason: "the device said no",
            }),
            How::Goes => {
                let device = self
                    .list
                    .iter_mut()
                    .find(|d| d.peripheral.id == id)
                    .unwrap();
                *device = away(device.clone(), InputState::Unplugged);
                Ok(WriteOutcome::NotConfirmed)
            }
            How::Waits => return None,
        })
    }
}

impl InputService for Desk {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.0.lock().unwrap().list.clone()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        Vec::new()
    }

    fn read(&self, _id: DeviceId) -> Answer<()> {
        let state = Arc::clone(&self.0);
        Box::new(move || (!state.lock().unwrap().reads_wait).then_some(Ok(())))
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let state = Arc::clone(&self.0);
        state.lock().unwrap().sets.push((id, setting.clone()));
        Box::new(move || state.lock().unwrap().change(id, &setting))
    }

    fn tell_lights(&self, _id: DeviceId, lights: Lights) -> Answer<Timestamp> {
        let mut state = self.0.lock().unwrap();
        state.told.push(lights);
        let at = state.now.unwrap();
        Box::new(move || Some(Ok(at)))
    }

    fn read_keys(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Ok(())))
    }

    fn set_keys(&self, _id: DeviceId, _requested: KeyRequest) -> Answer<WriteOutcome> {
        Box::new(|| None)
    }

    fn read_macros(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Ok(())))
    }

    fn store_macro(
        &self,
        _id: DeviceId,
        _to: KeyPosition,
        _name: &str,
        _new: Macro,
    ) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn give_macro(&self, _id: DeviceId, _to: KeyPosition, _given: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn delete_macro(&self, _id: DeviceId, _which: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn hide_macro(&self, _id: DeviceId, _which: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn choose_copy(&self, _id: DeviceId, _choice: KeyCopyChoice) -> Answer<()> {
        Box::new(|| None)
    }

    fn check(&self, _id: DeviceId) -> Answer<Report> {
        Box::new(|| None)
    }
}

fn lamp(zone: LightZone, effects: &[LightEffect], colours: bool) -> Offer {
    let limits = Limits::Light {
        effects: effects.to_vec(),
        speeds: 0,
        timed: Vec::new(),
        colours,
    };
    can(InputField::Light(zone), limits)
}

const PLAIN: [LightEffect; 4] = [
    LightEffect::Off,
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
];

fn shows(zone: LightZone, effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    InputSetting::Light(zone, light(effect, colour, None))
}

fn lit(id: u8, name: &str, kind: Kind, all: &[(Offer, InputSetting)]) -> InputSnapshot {
    let mut s = device(id, name, kind, true);
    s.settings = Some(settings(all));
    s
}

/// All colours on its logo and its wheel.
fn basilisk() -> InputSnapshot {
    let of = |z| (lamp(z, &PLAIN, true), shows(z, LightEffect::Spectrum, None));
    let all = [of(LightZone::Logo), of(LightZone::Wheel)];
    lit(1, "Razer Basilisk V3 Pro", Kind::Mouse, &all)
}

/// Its light is in its stored profile.
fn hero() -> InputSnapshot {
    let red = Colour {
        r: 0xFF,
        g: 0x3B,
        b: 0x30,
    };
    let of = |z| {
        (
            lamp(z, &PLAIN, true),
            shows(z, LightEffect::Breathing, Some(red)),
        )
    };
    let all = [of(LightZone::Logo), of(LightZone::Stages)];
    let mut s = lit(2, "Logitech G502 HERO", Kind::Mouse, &all);
    s.settings.as_mut().unwrap().light_traits.most_a_day = Some(100);
    s
}

/// It keeps hue and saturation.
fn keychron() -> InputSnapshot {
    let white = Colour {
        r: 255,
        g: 255,
        b: 255,
    };
    let two = [LightEffect::Off, LightEffect::Static];
    let all = [
        (
            lamp(KEYS, &two, true),
            shows(KEYS, LightEffect::Static, Some(white)),
        ),
        (percent_offer(KEYS, 5), InputSetting::Brightness(KEYS, 80)),
    ];
    let mut s = lit(3, "Keychron Q1 HE", Kind::Keyboard, &all);
    s.settings.as_mut().unwrap().light_traits.hue_only = true;
    s
}

/// It is dark by its brightness.
fn shark() -> InputSnapshot {
    let all = [
        (
            lamp(KEYS, &PLAIN[1..], true),
            shows(KEYS, LightEffect::Spectrum, None),
        ),
        (percent_offer(KEYS, 25), InputSetting::Brightness(KEYS, 0)),
    ];
    lit(4, "Attack Shark X85PRO", Kind::Keyboard, &all)
}

fn apex() -> InputSnapshot {
    let all = [(percent_offer(KEYS, 25), InputSetting::Brightness(KEYS, 75))];
    lit(5, "SteelSeries Apex 3 TKL", Kind::Keyboard, &all)
}

/// A wave, which is not one of what it can be set to.
fn naga() -> InputSnapshot {
    let z = LightZone::Wheel;
    let all = [(lamp(z, &PLAIN, true), shows(z, LightEffect::Wave, None))];
    lit(6, "Razer Naga V2 Pro", Kind::Mouse, &all)
}

/// Which byte is one colour is not certain.
fn m1() -> InputSnapshot {
    let all = [
        (
            lamp(KEYS, &PLAIN[1..], false),
            shows(KEYS, LightEffect::Static, None),
        ),
        (percent_offer(KEYS, 25), InputSetting::Brightness(KEYS, 100)),
    ];
    lit(7, "MonsGeek M1 V5 TMR", Kind::Keyboard, &all)
}

/// It never says which colours it has.
fn mute() -> InputSnapshot {
    let mut s = device(10, "Apex Pro Gen 3", Kind::Keyboard, true);
    s.settings = None;
    s.told_lights = ToldLights::Can { own_tried: true };
    s
}

/// It is 14:32, and what is told goes out then.
fn at_two(desk: &Desk, rig: &mut Rig) {
    rig.at("14:32:00");
    desk.0.lock().unwrap().now = Some(rig.now());
}

fn asleep() -> InputSnapshot {
    let mut s = away(basilisk(), InputState::Off);
    s.peripheral.id = DeviceId::from_bytes([8; 16]);
    s.peripheral.name = Some("Razer DeathAdder V2 Pro".to_owned());
    s
}

fn everything() -> Desk {
    Desk::of(vec![
        basilisk(),
        hero(),
        keychron(),
        shark(),
        apex(),
        naga(),
        m1(),
        asleep(),
    ])
}

fn home(desk: &Desk, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new("xm4_mock_base_derived.txt", ReplayOptions::default(), theme);
    rig.at("14:31:00");
    rig.use_inputs(InputHub::on(desk.clone()));
    rig.resize(1140.0, 1700.0, 1.0);
    rig.advance_ms(100);
    rig.show(Screen::Home);
    rig
}

/// The page, with everything read.
fn page(desk: &Desk, theme: ThemeMode) -> Rig {
    let mut rig = home(desk, theme);
    rig.go(Route::OneColour);
    settle(&mut rig, 2);
    rig
}

/// Lets the app take in what comes, a tenth of a second at a time.
fn settle(rig: &mut Rig, times: usize) {
    for _ in 0..times {
        rig.advance_ms(100);
    }
}

fn has(rig: &Rig, text: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(text))
}

/// The line under a device's name.
fn sub(rig: &Rig, name: &str) -> String {
    rig.sub_of(name)
        .unwrap_or_else(|| panic!("{name}: {:#?}", painted(rig)))
}

fn blue(rig: &mut Rig) {
    rig.click("Colour: Blue");
    settle(rig, 1);
}

#[test]
fn every_text_is_the_mocks() {
    for text in [
        words::HEAD,
        words::ROW_SUB,
        words::LEAD,
        words::CHOOSE,
        words::CAN,
        words::WILL,
        words::LEFT,
        words::DEVICES,
        words::PUT_BACK,
        words::NOTE,
        words::BOTH,
        words::ONLY_BRIGHTNESS,
        words::ONLY_OFF,
        words::NONE,
        words::LOOK,
        words::NOTHING,
        words::STOP,
        words::STOPS,
        words::WAITS,
        words::READS,
        words::LATER,
        words::NOT_AGAIN,
        words::KEEP_SCENE,
        words::ELSEWHERE.0,
        words::ELSEWHERE.1,
        words::SAME.0,
        words::SAME.1,
        words::FORGET,
        words::FORGET_ASK.0,
        words::FORGET_ASK.1,
        words::FORGET_NOW,
        words::BACK_TO,
        words::WHEN_BACK,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
}

#[test]
fn home_has_the_row_below_the_devices_from_two_lights_on() {
    let rig = home(&Desk::of(vec![basilisk(), asleep()]), ThemeMode::Dark);
    assert!(!has(&rig, words::HEAD), "its own page is enough for one");
    let mut rig = home(&Desk::of(vec![basilisk(), keychron()]), ThemeMode::Dark);
    let texts = rig.painted_texts();
    let lowest = |text: &str| {
        let of = texts.iter().filter(|t| t.0 == text).map(|t| t.2.y);
        of.fold(0.0, f32::max)
    };
    assert!(lowest(words::HEAD) > lowest("Keychron Q1 HE"));
    rig.click(words::HEAD);
    settle(&mut rig, 1);
    assert_eq!(rig.route(), Route::OneColour);
    rig.click("Home");
    settle(&mut rig, 1);
    assert_eq!(rig.route(), Route::Home);
}

#[test]
fn the_page_says_what_each_device_does_and_sends_nothing() {
    let desk = everything();
    let mut rig = page(&desk, ThemeMode::Dark);
    assert_eq!(sub(&rig, "Razer Basilisk V3 Pro"), words::BOTH);
    assert_eq!(sub(&rig, "SteelSeries Apex 3 TKL"), words::ONLY_BRIGHTNESS);
    assert_eq!(sub(&rig, "MonsGeek M1 V5 TMR"), words::ONLY_OFF);
    blue(&mut rig);
    for (name, line) in [
        ("Razer Basilisk V3 Pro", "Gets this colour: logo and wheel"),
        (
            "Logitech G502 HERO",
            "Gets this colour: logo and DPI lights. Stored in the device: 2 of its 100 changes a day",
        ),
        (
            "Attack Shark X85PRO",
            "Gets this colour: keys. Its brightness goes from 0% to 100%, or it would stay dark",
        ),
        (
            "SteelSeries Apex 3 TKL",
            "Has only brightness, no colour from here. Stays lit as it is",
        ),
        (
            "Razer Naga V2 Pro",
            "Shows a wave now, which Device Center cannot set. It could not be put back, so it is left out unless you turn it on",
        ),
        (
            "MonsGeek M1 V5 TMR",
            "Which value means one colour is not certain on this model. Off works. \"Check my device\" on its page says how you can help to find out",
        ),
        (
            "Razer DeathAdder V2 Pro",
            "Asleep, off or out of reach. Move it, then look again",
        ),
    ] {
        assert_eq!(sub(&rig, name), line);
        // Every sentence is one the mock has.
        for part in line.split(". ").filter(|p| !p.contains("logo and wheel")) {
            assert!(MOCK.contains(part), "{part}");
        }
    }
    assert!(sub(&rig, "Keychron Q1 HE").starts_with("Gets "));
    assert!(has(&rig, "Set on 4 devices"));
    rig.click("Razer Naga V2 Pro");
    settle(&mut rig, 1);
    assert!(has(&rig, "Set on 5 devices"));
    rig.click("Keychron Q1 HE");
    settle(&mut rig, 1);
    assert!(has(&rig, "Set on 4 devices"));
    rig.click("Off");
    settle(&mut rig, 1);
    assert_eq!(sub(&rig, "MonsGeek M1 V5 TMR"), "Goes dark: brightness 0%");
    assert_eq!(
        sub(&rig, "Attack Shark X85PRO"),
        "Is dark already. Nothing is sent"
    );
    assert_eq!(desk.sets(), []);
}

#[test]
fn it_is_sent_confirmed_and_put_back() {
    let desk = Desk::of(vec![basilisk(), hero(), shark(), apex()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 3 devices");
    settle(&mut rig, 60);
    assert!(
        has(&rig, "Blue: 3 of 3 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    assert!(has(&rig, "SteelSeries Apex 3 TKL stayed as it was."));
    assert_eq!(sub(&rig, "Attack Shark X85PRO"), "Keys, and brightness");
    assert_eq!(desk.sets().len(), 6);
    assert!(has(&rig, "before the first colour, read at 14:31."));

    // A second colour does not change where Put back goes.
    rig.click("Colour: Green");
    settle(&mut rig, 1);
    rig.click("Set on 3 devices");
    settle(&mut rig, 60);
    assert!(has(&rig, "Green: 3 of 3 devices confirmed it."));
    rig.click(words::PUT_BACK);
    settle(&mut rig, 60);
    assert!(
        has(&rig, "Put back: 3 of 3 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    assert_eq!(
        sub(&rig, "Logitech G502 HERO"),
        "Breathing, #FF3B30, as before"
    );
    let now = desk.0.lock().unwrap().list.clone();
    let before = [basilisk(), hero(), shark(), apex()];
    let values = |s: &InputSnapshot| s.settings.clone().unwrap().values;
    assert_eq!(
        now.iter().map(values).collect::<Vec<_>>(),
        before.iter().map(values).collect::<Vec<_>>()
    );
    // There is nothing left to put back.
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    settle(&mut rig, 2);
    hides("put back", &rig, &[words::PUT_BACK]);
}

#[test]
fn a_keyboard_that_never_says_its_colours_is_told_and_marked_as_sent() {
    let desk = Desk::of(vec![basilisk(), hero(), keychron(), mute()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    let name = "Apex Pro Gen 3";
    assert_eq!(sub(&rig, name), words::BOTH);
    blue(&mut rig);
    let line = "Gets this colour: all keys, until it is unplugged. It can't say whether it has it";
    assert_eq!(sub(&rig, name), line);
    rig.click("Off");
    settle(&mut rig, 1);
    let dark = "Goes dark: all keys, until it is unplugged. It can't say whether it is dark";
    assert_eq!(sub(&rig, name), dark);
    blue(&mut rig);
    at_two(&desk, &mut rig);
    rig.click("Set on 4 devices");
    settle(&mut rig, 60);
    let shown = painted(&rig);
    let said = "Sent at 14:32. It does not say whether it took it";
    assert_eq!(sub(&rig, name), said, "{shown:#?}");
    for text in [
        "Blue: 3 of 4 devices confirmed it.",
        "Apex Pro Gen 3 can't say which colours it has, so it is only sent to it.",
        "Apex Pro Gen 3 goes back to its own lights.",
        words::KEEP_SCENE,
    ] {
        assert!(has(&rig, text), "{text}: {shown:#?}");
    }
    assert!(!has(&rig, "Try again"));
    rig.click(words::PUT_BACK);
    settle(&mut rig, 60);
    let shown = painted(&rig);
    let back = "Its own lights again. Sent at 14:32";
    assert_eq!(sub(&rig, name), back, "{shown:#?}");
    for text in [
        "Put back: 3 of 4 devices confirmed it.",
        "Apex Pro Gen 3 was told to show its own lights again. It can't say whether it does.",
        words::OWN_IF_NOT,
    ] {
        assert!(has(&rig, text), "{text}: {shown:#?}");
    }
    for part in [line, dark, words::OWN_IF_NOT] {
        assert!(MOCK.contains(part), "{part}");
    }
    let told = desk.0.lock().unwrap().told.clone();
    assert!(
        matches!(told[..], [Lights::One(_), Lights::Own]),
        "{told:?}"
    );
}

#[test]
fn each_failure_has_its_own_word_and_only_those_that_are_here_are_tried_again() {
    let desk = Desk::of(vec![basilisk(), hero(), keychron(), shark()]);
    desk.how(2, How::Goes);
    desk.how(3, How::Ignores);
    desk.how(4, How::Refuses);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 4 devices");
    settle(&mut rig, 60);
    assert!(
        has(&rig, "Blue: 1 of 4 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    for word in ["Confirmed", "Unplugged", "Not confirmed", "Refused"] {
        assert!(has(&rig, word), "{word}");
    }
    // Not confirmed is a warning: the device may have it.
    // The sidebar has such words too, at the left.
    let ink = |word: &str| {
        let texts = rig.painted_texts();
        let of = texts.iter().filter(|t| t.0 == word);
        of.max_by(|a, b| a.2.x.total_cmp(&b.2.x)).unwrap().1
    };
    assert_eq!(ink("Refused"), ink("Unplugged"));
    assert_ne!(ink("Refused"), ink("Not confirmed"));
    assert!(has(&rig, "Try again on 2 devices"));
    assert!(has(
        &rig,
        "Logitech G502 HERO is not plugged in. It can be tried again when it is back."
    ));
    desk.how(3, How::Takes);
    desk.how(4, How::Takes);
    let sent = desk.sets().len();
    rig.click("Try again on 2 devices");
    settle(&mut rig, 20);
    assert!(
        has(&rig, "Blue: 3 of 4 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    // The keyboard's colour, and the other one's colour and brightness.
    assert_eq!(desk.sets().len() - sent, 3);
}

#[test]
fn it_can_be_stopped_and_one_that_waits_holds_nobody_up_for_ever() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    // The list is in the order of the names.
    desk.how(1, How::Waits);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 5);
    assert!(has(&rig, words::WAITS));
    assert_eq!(sub(&rig, "Keychron Q1 HE"), words::LATER);
    // No colour can be chosen meanwhile.
    rig.click(words::STOP);
    desk.how(1, How::Takes);
    settle(&mut rig, 5);
    assert!(
        has(&rig, "Blue: 1 of 2 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    assert_eq!(
        sub(&rig, "Keychron Q1 HE"),
        "Stopped before its turn. Nothing was sent"
    );
}

#[test]
fn a_light_that_something_else_changed_is_told_before_it_is_put_back() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    let green = shows(LightZone::Logo, LightEffect::Breathing, Some(GREEN));
    desk.elsewhere(1, &green);
    let sent = desk.sets().len();
    rig.click(words::PUT_BACK);
    settle(&mut rig, 5);
    assert!(has(&rig, words::ELSEWHERE.0), "{:#?}", painted(&rig));
    assert_eq!(
        sub(&rig, "Razer Basilisk V3 Pro"),
        "Was changed elsewhere since: Breathing, #34D058. Put back goes to what it had before that"
    );
    assert_eq!(
        desk.sets().len(),
        sent,
        "nothing goes out before the person says so"
    );
    rig.click(words::PUT_BACK);
    settle(&mut rig, 10);
    assert!(has(&rig, "Put back: 2 of 2 devices confirmed it."));
}

#[test]
fn half_of_what_came_back_is_told() {
    let desk = Desk::of(vec![shark(), basilisk()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    desk.how(4, How::StaysDim);
    rig.click(words::PUT_BACK);
    settle(&mut rig, 20);
    assert_eq!(
        sub(&rig, "Attack Shark X85PRO"),
        "Sent, and it did not say that it has it. Came back: keys. Not: brightness"
    );
    assert_eq!(sub(&rig, "Razer Basilisk V3 Pro"), "All colours, as before");
    // What did not come back can still be put back later.
    desk.how(4, How::Takes);
    let sent = desk.sets().len();
    rig.click("Try again on 1 device");
    settle(&mut rig, 20);
    assert_eq!(desk.sets()[sent..], [InputSetting::Brightness(KEYS, 0)]);
}

#[test]
fn what_was_set_can_be_kept_as_a_scene() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    rig.click(words::KEEP_SCENE);
    settle(&mut rig, 2);
    assert_eq!(rig.route(), Route::Scenes(ScenesPage::New));
    rig.click("Name of the scene");
    rig.type_text("Blue desk");
    rig.advance_ms(50);
    rig.click("Save scene");
    settle(&mut rig, 1);
    let library = rig.core().scenes.library();
    let scene = library
        .get(dc_api::scenes::Group::Scenes, "Blue desk")
        .unwrap();
    // The two lights of the mouse and the one of the keyboard: not its brightness, which was not touched.
    assert_eq!(scene.len(), 3, "{scene:?}");
}

#[test]
fn a_file_that_cannot_be_read_stops_it_and_a_desk_without_lights_says_so() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    rig.core_mut().one_colour = OneColour::with(Err(KeptError::NotOurs));
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    settle(&mut rig, 2);
    blue(&mut rig);
    assert!(has(&rig, "lights-before.json"));
    rig.click("Set on 2 devices");
    settle(&mut rig, 5);
    assert_eq!(desk.sets(), []);

    let rig = page(&Desk::of(vec![asleep()]), ThemeMode::Dark);
    assert!(has(&rig, words::NONE));
}

#[cfg(feature = "snapshots")]
#[test]
fn it_looks_like_the_mock() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let desk = everything();
        let mut rig = home(&desk, theme);
        rig.snapshot(&format!("one_colour_home_{word}"));
        rig.go(Route::OneColour);
        settle(&mut rig, 2);
        rig.snapshot(&format!("one_colour_choose_{word}"));
        blue(&mut rig);
        rig.snapshot(&format!("one_colour_ready_{word}"));
        rig.resize(720.0, 1700.0, 1.0);
        rig.snapshot(&format!("one_colour_narrow_{word}"));
        rig.resize(2560.0, 1300.0, 1.0);
        rig.snapshot(&format!("one_colour_wide_{word}"));
        rig.resize(1140.0, 1700.0, 1.0);
        rig.click("Other colour\u{2026}");
        settle(&mut rig, 1);
        rig.snapshot(&format!("one_colour_own_{word}"));
        rig.click("Off");
        settle(&mut rig, 1);
        rig.snapshot(&format!("one_colour_off_{word}"));
        results.extend(rig.take_snapshot_results());

        let desk = Desk::of(vec![basilisk(), hero(), keychron(), shark()]);
        desk.how(3, How::Ignores);
        desk.how(4, How::Refuses);
        desk.how(2, How::Goes);
        let mut rig = page(&desk, theme);
        blue(&mut rig);
        rig.click("Set on 4 devices");
        settle(&mut rig, 60);
        rig.snapshot(&format!("one_colour_part_{word}"));
        results.extend(rig.take_snapshot_results());

        let desk = Desk::of(vec![basilisk(), keychron(), shark(), apex()]);
        let mut rig = page(&desk, theme);
        blue(&mut rig);
        rig.click("Set on 3 devices");
        settle(&mut rig, 20);
        rig.snapshot(&format!("one_colour_done_{word}"));
        let green = shows(LightZone::Logo, LightEffect::Breathing, Some(GREEN));
        desk.elsewhere(1, &green);
        rig.click(words::PUT_BACK);
        settle(&mut rig, 5);
        rig.snapshot(&format!("one_colour_ask_{word}"));
        rig.click(words::PUT_BACK);
        settle(&mut rig, 20);
        rig.snapshot(&format!("one_colour_back_{word}"));
        results.extend(rig.take_snapshot_results());

        // What was kept, and a wave that was not; then something else changed one that slept at the question.
        let desk = Desk::of(vec![basilisk(), keychron(), naga()]);
        let mut rig = page(&desk, theme);
        blue(&mut rig);
        rig.click("Razer Naga V2 Pro");
        settle(&mut rig, 1);
        rig.click("Set on 3 devices");
        settle(&mut rig, 20);
        rig.go(Route::Home);
        rig.go(Route::OneColour);
        settle(&mut rig, 3);
        rig.click(words::FORGET);
        settle(&mut rig, 1);
        rig.snapshot(&format!("one_colour_forget_{word}"));
        rig.click(words::CANCEL);
        settle(&mut rig, 1);
        rig.click(words::PUT_BACK);
        settle(&mut rig, 20);
        rig.snapshot(&format!("one_colour_left_{word}"));
        results.extend(rig.take_snapshot_results());

        let desk = Desk::of(vec![basilisk(), keychron()]);
        let mut rig = by_its_cable(&desk, theme);
        rig.click(words::PUT_BACK);
        settle(&mut rig, 3);
        rig.snapshot(&format!("one_colour_same_{word}"));
        results.extend(rig.take_snapshot_results());
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn a_keyboard_that_never_says_its_colours_looks_like_the_mock() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, word) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let desk = Desk::of(vec![basilisk(), hero(), keychron(), mute()]);
        let mut rig = page(&desk, theme);
        blue(&mut rig);
        rig.snapshot(&format!("one_colour_mute_{word}"));
        at_two(&desk, &mut rig);
        rig.click("Set on 4 devices");
        settle(&mut rig, 60);
        rig.snapshot(&format!("one_colour_mute_done_{word}"));
        rig.click(words::PUT_BACK);
        settle(&mut rig, 60);
        rig.snapshot(&format!("one_colour_mute_back_{word}"));
        results.extend(rig.take_snapshot_results());
    }
}

#[test]
fn blue_is_the_blue_of_the_swatches() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    let first = shows(LightZone::Logo, LightEffect::Static, Some(BLUE));
    assert!(desk.sets().contains(&first));
}

/// Sends blue to a desk of two, and has the page there afterwards.
fn sent_blue(desk: &Desk) -> Rig {
    let mut rig = page(desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    assert!(has(&rig, "Blue: 2 of 2 devices confirmed it."));
    rig
}

fn reads_wait(desk: &Desk, wait: bool) {
    desk.0.lock().unwrap().reads_wait = wait;
}

/// V2 of the review of 2026-12-25: "Put back" was clicked, and something else was chosen while the devices were read.
#[test]
fn a_put_back_that_was_only_asked_for_ends_with_the_next_choice() {
    type Choice = fn(&mut Rig);
    let choices: [Choice; 3] = [
        |rig| rig.click("Colour: Green"),
        |rig| rig.go(Route::Home),
        |rig| {
            rig.go(Route::Home);
            rig.go(Route::OneColour);
        },
    ];
    for choose in choices {
        let desk = Desk::of(vec![basilisk(), keychron()]);
        let mut rig = sent_blue(&desk);
        let sent = desk.sets().len();
        reads_wait(&desk, true);
        rig.click(words::PUT_BACK);
        settle(&mut rig, 2);
        choose(&mut rig);
        reads_wait(&desk, false);
        settle(&mut rig, 10);
        assert_eq!(desk.sets().len(), sent, "nothing goes out");
        rig.go(Route::Home);
        rig.go(Route::OneColour);
        settle(&mut rig, 3);
        assert_eq!(desk.sets().len(), sent);
        rig.click(words::PUT_BACK);
        settle(&mut rig, 10);
        assert!(has(&rig, "Put back: 2 of 2 devices confirmed it."));
    }
}

/// V3: the yes for one wave is not one for the next.
#[test]
fn a_later_wave_needs_a_yes_of_its_own() {
    let wave = shows(LightZone::Wheel, LightEffect::Wave, None);
    let desk = Desk::of(vec![basilisk(), naga()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    assert!(has(&rig, "Set on 1 device"));
    rig.click("Razer Naga V2 Pro");
    settle(&mut rig, 1);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    // That it had a wave is said, and its colour of ours is not called what it had.
    rig.click(words::PUT_BACK);
    settle(&mut rig, 10);
    assert_eq!(
        sub(&rig, "Razer Naga V2 Pro"),
        "Does not come back, because it could not be kept: a wave"
    );
    desk.elsewhere(6, &wave);
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    settle(&mut rig, 3);
    blue(&mut rig);
    assert!(sub(&rig, "Razer Naga V2 Pro").ends_with("left out unless you turn it on"));
    // A switch that was only turned off and on again is no yes for a wave that comes later.
    rig.click("Razer Basilisk V3 Pro");
    rig.click("Razer Basilisk V3 Pro");
    desk.elsewhere(1, &shows(LightZone::Logo, LightEffect::Wave, None));
    let sent = desk.sets().len();
    settle(&mut rig, 5);
    assert!(sub(&rig, "Razer Basilisk V3 Pro").ends_with("left out unless you turn it on"));
    assert!(has(&rig, words::NOTHING));
    assert_eq!(desk.sets().len(), sent);
}

/// V6: it slept at the question.
#[test]
fn a_keyboard_that_wakes_with_another_colour_is_asked_about() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = sent_blue(&desk);
    let awake = desk.0.lock().unwrap().list[1].clone();
    desk.0.lock().unwrap().list[1] = away(awake.clone(), InputState::Off);
    settle(&mut rig, 1);
    // The mouse answers late, and the keyboard wakes before its turn.
    desk.how(1, How::Waits);
    rig.click(words::PUT_BACK);
    settle(&mut rig, 1);
    desk.0.lock().unwrap().list[1] = awake;
    desk.elsewhere(3, &shows(KEYS, LightEffect::Static, Some(GREEN)));
    desk.how(1, How::Takes);
    settle(&mut rig, 10);
    assert_eq!(
        sub(&rig, "Keychron Q1 HE"),
        "Was changed elsewhere since: One colour, #34D058. Nothing was sent. Put back asks about it first",
        "{:#?}",
        painted(&rig)
    );
    rig.click(words::PUT_BACK);
    settle(&mut rig, 3);
    assert!(has(&rig, words::ELSEWHERE.0));
    rig.click(words::PUT_BACK);
    settle(&mut rig, 10);
    assert_eq!(
        sub(&rig, "Keychron Q1 HE"),
        "One colour, #FFFFFF, as before"
    );
}

/// V9: it is given up only after a question that names each device and what it had.
#[test]
fn what_was_kept_can_be_forgotten() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = sent_blue(&desk);
    let sent = desk.sets().len();
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    settle(&mut rig, 3);
    rig.click(words::FORGET);
    settle(&mut rig, 1);
    assert!(has(&rig, words::FORGET_ASK.0));
    assert_eq!(sub(&rig, "Razer Basilisk V3 Pro"), "All colours");
    rig.click(words::CANCEL);
    settle(&mut rig, 1);
    assert!(has(&rig, words::PUT_BACK));
    rig.click(words::FORGET);
    settle(&mut rig, 1);
    rig.click(words::FORGET_NOW);
    settle(&mut rig, 3);
    hides("forgotten", &rig, &[words::PUT_BACK, words::FORGET]);
    assert_eq!(desk.sets().len(), sent);
}

/// V10: a scene put on by hand is the newer wish.
#[test]
fn a_scene_put_on_by_hand_ends_the_run() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = sent_blue(&desk);
    rig.click(words::KEEP_SCENE);
    settle(&mut rig, 2);
    rig.click("Name of the scene");
    rig.type_text("Blue desk");
    rig.advance_ms(50);
    rig.click("Save scene");
    settle(&mut rig, 2);
    rig.go(Route::OneColour);
    settle(&mut rig, 3);
    rig.click("Colour: Green");
    settle(&mut rig, 1);
    desk.how(1, How::Waits);
    rig.click("Set on 2 devices");
    settle(&mut rig, 5);
    rig.go(Route::Home);
    settle(&mut rig, 1);
    rig.click("Blue desk");
    settle(&mut rig, 1);
    desk.how(1, How::Takes);
    settle(&mut rig, 30);
    let green =
        |s: &InputSetting| matches!(s, InputSetting::Light(_, l) if l.colour == Some(GREEN));
    assert_eq!(
        desk.sets().iter().filter(|s| green(s)).count(),
        1,
        "the one on its way"
    );
    let values = desk.0.lock().unwrap().list[0]
        .settings
        .clone()
        .unwrap()
        .values;
    assert!(
        values.values().all(|v| !green(v.value().unwrap().shown())),
        "{values:?}"
    );
}

/// The same for one device whose own page the person used meanwhile.
#[test]
fn a_light_the_person_sets_meanwhile_is_left_so() {
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    desk.how(1, How::Waits);
    rig.click("Set on 2 devices");
    settle(&mut rig, 5);
    let id = DeviceId::from_bytes([3; 16]);
    rig.go(Route::Device(id));
    settle(&mut rig, 2);
    rig.click("Effect: Off");
    settle(&mut rig, 3);
    let sent = desk.sets().len();
    desk.how(1, How::Takes);
    settle(&mut rig, 10);
    // The other light of the mouse, and nothing for the keyboard.
    assert_eq!(desk.sets().len(), sent + 1, "{:?}", desk.sets());
}

/// V14: a device that had the colour already is part of what the person sees, so it is in the scene.
#[test]
fn a_scene_has_the_devices_that_had_the_colour_already() {
    let mut had = basilisk();
    had.peripheral.id = DeviceId::from_bytes([9; 16]);
    had.peripheral.name = Some("Razer Cobra".to_owned());
    let desk = Desk::of(vec![basilisk(), keychron(), had]);
    for zone in [LightZone::Logo, LightZone::Wheel] {
        desk.elsewhere(9, &shows(zone, LightEffect::Static, Some(BLUE)));
    }
    let mut rig = page(&desk, ThemeMode::Dark);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    rig.click(words::KEEP_SCENE);
    settle(&mut rig, 2);
    rig.click("Name of the scene");
    rig.type_text("Blue desk");
    rig.advance_ms(50);
    rig.click("Save scene");
    settle(&mut rig, 1);
    let library = rig.core().scenes.library();
    let scene = library.get(dc_api::scenes::Group::Scenes, "Blue desk");
    assert_eq!(scene.unwrap().len(), 5);
}

/// V15: the file is damaged while the page is open.
#[test]
fn a_file_that_fails_during_the_run_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::of(vec![basilisk(), keychron()]);
    let mut rig = page(&desk, ThemeMode::Dark);
    let repaint: dc_api::Repaint = Arc::new(|| {});
    rig.core_mut().one_colour = OneColour::start(dir.path().to_owned(), repaint);
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    disk(&mut rig, 10);
    blue(&mut rig);
    std::fs::write(dir.path().join(dc_api::one_colour::FILE), "{").unwrap();
    rig.click("Set on 2 devices");
    disk(&mut rig, 20);
    assert!(
        has(&rig, "Blue: 0 of 2 devices confirmed it."),
        "{:#?}",
        painted(&rig)
    );
    assert!(has(&rig, "lights-before.json"));
    assert_eq!(desk.sets(), []);
}

/// As [`settle`], with time for the thread that has the file.
fn disk(rig: &mut Rig, times: usize) {
    for _ in 0..times {
        std::thread::sleep(std::time::Duration::from_millis(5));
        settle(rig, 1);
    }
}

/// The mouse got its colour by its receiver, and now it is on its cable: another id and another number.
fn by_its_cable(desk: &Desk, theme: ThemeMode) -> Rig {
    let mut rig = page(desk, theme);
    blue(&mut rig);
    rig.click("Set on 2 devices");
    settle(&mut rig, 10);
    {
        let mut state = desk.0.lock().unwrap();
        let mouse = state.list.first_mut().unwrap();
        mouse.peripheral.id = DeviceId::from_bytes([9; 16]);
        mouse.ids.1 ^= 1;
    }
    rig.go(Route::Home);
    rig.go(Route::OneColour);
    settle(&mut rig, 3);
    rig
}

/// M2 of the second review of 2026-12-25: nobody but the person can say that it is the same mouse.
#[test]
fn one_mouse_by_another_connection_is_asked_about() {
    let name = "Razer Basilisk V3 Pro";
    for same in [false, true] {
        let desk = Desk::of(vec![basilisk(), keychron()]);
        let mut rig = by_its_cable(&desk, ThemeMode::Dark);
        let sent = desk.sets().len();
        rig.click(words::PUT_BACK);
        settle(&mut rig, 3);
        assert!(has(&rig, words::SAME.0), "{:#?}", painted(&rig));
        assert_eq!(desk.sets().len(), sent);
        if same {
            rig.click(name);
            settle(&mut rig, 1);
        }
        rig.click(words::PUT_BACK);
        settle(&mut rig, 10);
        // The two lights of the mouse, and the one of the keyboard.
        assert_eq!(desk.sets().len(), sent + if same { 3 } else { 1 });
        let told = if same {
            "All colours, as before"
        } else {
            "Is not plugged in"
        };
        assert!(has(&rig, told), "{:#?}", painted(&rig));
    }
}
