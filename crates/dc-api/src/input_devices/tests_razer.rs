//! The service with the real conversations about a Basilisk V3 Pro's settings, and a made-up mouse that keeps what
//! it is told. The mouse is synthetic: it answers a question with what was last set, as `docs/input-id-audit.md`
//! ("Razer settings") says a mouse does.

use dc_core::{Freshness, Timestamp};
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const WHEEL_LIGHT: InputField = InputField::Light(LightZone::Wheel);

/// How the made-up mouse behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mood {
    Well,
    Asleep,
    /// It takes a change and does not keep it.
    Forgetful,
    /// It takes a change of the profile, answers this many questions about that, and then falls asleep.
    AsleepAfter(u8),
    /// What it is to do only now it also stores in the profile it uses.
    StoresAll,
}

pub(super) struct State {
    /// Which mouse it is.
    pub(super) product: u16,
    pub(super) mood: Mood,
    /// The stored profile it uses.
    pub(super) profile: u8,
    /// The arguments of its answers, by question, profile and light.
    pub(super) says: BTreeMap<(u16, u8, u8), Vec<u8>>,
    pub(super) writes: usize,
    /// The commands it got.
    pub(super) got: Vec<u16>,
}

#[derive(Clone)]
pub(super) struct Mouse(Arc<Mutex<State>>);

/// Which value a question or change is about.
fn place(question: u16, a: &[u8]) -> (u16, u8, u8) {
    match question {
        0x0085 | 0x0783 => (question, 0, 0),
        0x0F82 | 0x0F84 => (question, a[0], a[1]),
        _ => (question, a[0], 0),
    }
}

impl Mouse {
    pub(super) fn new() -> Self {
        let mut says = BTreeMap::new();
        says.insert((0x0085, 0, 0), vec![1]);
        says.insert((0x0783, 0, 0), vec![0x01, 0x2C]);
        for p in 0..=5 {
            says.insert((0x0485, p, 0), vec![p, 0x03, 0x20, 0x03, 0x20]);
            let stages = vec![
                p, 1, 2, 1, 3, 0x20, 3, 0x20, 0, 0, 2, 6, 0x40, 6, 0x40, 0, 0,
            ];
            says.insert((0x0486, p, 0), stages);
            for (question, value) in [(0x0294, 0), (0x0296, 0), (0x0297, 1), (0x1580, 2)] {
                says.insert((question, p, 0), vec![p, value]);
            }
            for led in [1, 4, 5, 0x0A] {
                says.insert((0x0F84, p, led), vec![p, led, 0xFF]);
                says.insert((0x0F82, p, led), vec![0, led, 3]);
            }
        }
        Self(Arc::new(Mutex::new(State {
            product: 0x00AB,
            mood: Mood::Well,
            profile: 1,
            says,
            writes: 0,
            got: Vec::new(),
        })))
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([frame[6], frame[7]]);
        self.got.push(command);
        let a = frame[8..88].to_vec();
        let mut answer = frame.to_vec();
        if let Mood::AsleepAfter(left) = self.mood
            && self.profile != 1
        {
            self.mood = left.checked_sub(1).map_or(Mood::Asleep, Mood::AsleepAfter);
        }
        answer[0] = if self.mood == Mood::Asleep { 4 } else { 2 };
        let mut say = |said: &[u8]| {
            answer[8..88].fill(0);
            answer[8..]
                .iter_mut()
                .zip(said)
                .for_each(|(to, from)| *to = *from);
        };
        match command {
            0x0780 => say(&[0, 0xD9]),
            0x0784 => say(&[0, 0]),
            0x0081 => say(&[2, 53]),
            0x0584 => say(&[self.profile]),
            // What a button does: a click with its number, and on every profile but the first the back button nothing.
            0x028C => {
                let (profile, button) = (a[0], a[1]);
                let click = [1, 1, button, 0, 0, 0, 0];
                let off = profile > 1 && button == 4;
                let does = if off { [0; 7] } else { click };
                say(&[&a[..3], &does].concat());
            }
            0x0581 => say(&[5, 1, 2, 3]),
            // It knows no command about macros.
            0x0680..=0x06FF => answer[0] = 5,
            0x0504 => {
                self.writes = self.writes.saturating_add(1);
                self.profile = a[0];
            }
            _ if command & 0x80 == 0 => {
                self.writes = self.writes.saturating_add(1);
                if matches!(self.mood, Mood::Well | Mood::StoresAll) {
                    let at = place(command | 0x80, &a);
                    if self.mood == Mood::StoresAll && at.1 == 0 {
                        let mut stored = a.clone();
                        stored[0] = self.profile;
                        self.says.insert((at.0, self.profile, at.2), stored);
                    }
                    let mut kept = a;
                    if at.0 == 0x0F82 {
                        kept[0] = 0;
                    }
                    self.says.insert(at, kept.clone());
                    if at.1 != 0 {
                        // What the used profile gets is what the mouse does.
                        kept[0] = 0;
                        self.says.insert((at.0, 0, at.2), kept);
                    }
                }
            }
            _ => say(&self.says[&place(command, &a)]),
        }
        answer[88] = answer[2..88].iter().fold(0, |sum, b| sum ^ b);
        answer
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x1532, self.with(|m| m.product)).unwrap(),
            ids: (0x1532, self.with(|m| m.product)),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Rig(Mouse, InputDevices, DeviceId);

fn rig() -> Rig {
    let mouse = Mouse::new();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(mouse.clone());
    talk::QUICK.set(true);
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig(mouse, service, id)
}

impl Rig {
    fn settings(&self) -> InputSettings {
        self.1.snapshots().remove(0).settings.unwrap()
    }

    fn value(&self, field: InputField) -> Option<WriteState<InputSetting>> {
        self.settings().values[&field].value().cloned()
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.1.set(self.2, setting).wait()
    }
}

fn light(effect: LightEffect, colour: Option<Colour>, speed: Option<u8>) -> InputSetting {
    let light = Light {
        effect,
        colour,
        second: None,
        speed,
    };
    InputSetting::Light(LightZone::Wheel, light)
}

const RED: Option<Colour> = Some(Colour { r: 255, g: 0, b: 0 });

#[test]
fn every_kind_of_change_is_confirmed_and_the_list_stays_whole() {
    let r = rig();
    assert_eq!(r.1.read_settings(r.2).wait(), Ok(()));
    let offers = r.settings().offers;
    assert_eq!(offers.len(), 14);
    let two = |a, b| {
        let stages = [a, b].map(|x| Dpi { x, y: x }).to_vec();
        InputSetting::DpiStages(DpiStages { stages, active: 1 })
    };
    let changes = [
        InputSetting::Dpi(Dpi { x: 1200, y: 800 }),
        two(400, 900),
        InputSetting::PollingRate(500),
        InputSetting::SleepAfter(360),
        InputSetting::Wheel(WheelMode::Free),
        InputSetting::WheelAcceleration(true),
        InputSetting::SmartReel(false),
        InputSetting::Brightness(LightZone::Logo, 50),
        light(LightEffect::Off, None, None),
        light(LightEffect::Static, RED, None),
        light(LightEffect::Breathing, RED, None),
    ];
    for (n, setting) in (1..).zip(changes) {
        assert_eq!(
            r.set(setting.clone()),
            Ok(WriteOutcome::Confirmed),
            "{setting:?}"
        );
        let value = r.value(setting.field());
        assert_eq!(value, Some(WriteState::Confirmed(setting)));
        assert_eq!(
            (r.settings().offers, r.0.with(|m| m.writes)),
            (offers.clone(), n)
        );
    }
}

#[test]
fn another_profile_is_chosen_and_its_settings_are_changed() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    r.0.with(|m| m.says.insert((0x0294, 3, 0), vec![3, 1]));
    let steps = InputSetting::Wheel(WheelMode::Steps);
    let wheel = || r.value(InputField::Wheel);
    assert_eq!(wheel(), Some(WriteState::Confirmed(steps.clone())));
    let third = InputSetting::Profile(2);
    assert_eq!(r.set(third.clone()), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        r.value(InputField::Profile),
        Some(WriteState::Confirmed(third))
    );
    // Everything was read again: this is the wheel of that profile.
    let free = InputSetting::Wheel(WheelMode::Free);
    assert_eq!(wheel(), Some(WriteState::Confirmed(free)));
    assert_eq!(r.set(steps.clone()), Ok(WriteOutcome::Confirmed));
    assert_eq!(wheel(), Some(WriteState::Confirmed(steps)));
    r.0.with(|m| {
        assert_eq!((m.profile, m.writes), (3, 2));
        assert_eq!(m.says[&(0x0294, 3, 0)][..2], [3, 0]);
    });
}

// Rule A2: the settings of one profile are never shown as those of another, not even as old ones.
#[test]
fn without_an_answer_the_settings_of_another_profile_are_not_known() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    // It confirms the change, and is gone when its settings are asked for.
    r.0.with(|m| m.mood = Mood::AsleepAfter(1));
    let second = InputSetting::Profile(1);
    assert_eq!(r.set(second.clone()), Ok(WriteOutcome::Confirmed));
    let confirmed = Some(WriteState::Confirmed(second));
    assert_eq!(r.value(InputField::Profile), confirmed);
    let not_shown = |r: &Rig| {
        let values = r.settings().values;
        let mut others = values.iter().filter(|(f, _)| **f != InputField::Profile);
        others.all(|(_, v)| v.value().is_none())
    };
    assert!(not_shown(&r), "{:?}", r.settings());
    // A change that nobody confirmed leaves them as they were.
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    assert_eq!(r.set(InputSetting::Profile(0)), Ok(WriteOutcome::Confirmed));
    assert!(!not_shown(&r));
}

#[test]
fn on_another_profile_nothing_is_written_and_the_reason_is_shown() {
    // One that alters others, and one that does not.
    for setting in [
        InputSetting::Dpi(Dpi { x: 1200, y: 800 }),
        InputSetting::WheelAcceleration(true),
    ] {
        let r = rig();
        r.1.read_settings(r.2).wait().unwrap();
        let before = r.value(setting.field());
        // Its button switches it after it was read.
        r.0.with(|m| m.profile = 3);
        let error = r.set(setting.clone()).unwrap_err().to_string();
        assert!(error.contains("stored profile 3"), "{error}");
        assert_eq!(r.0.with(|m| m.writes), 0);
        assert_eq!(r.value(setting.field()), before);
        let settings = r.settings();
        assert_eq!(settings.offers.len(), 14);
        let offer = settings.offers.iter().find(|o| o.field == setting.field());
        // Read again, whatever was refused: the page is about that profile now, and its settings can be changed.
        assert_eq!(offer.unwrap().read_only, None);
        let third = WriteState::Confirmed(InputSetting::Profile(2));
        assert_eq!(r.value(InputField::Profile), Some(third));
    }
}

#[test]
fn a_light_with_a_wrong_part_is_refused_with_the_reason_and_not_sent() {
    let r = rig();
    for (setting, says) in [
        (light(LightEffect::Static, None, None), "needs a colour"),
        (light(LightEffect::Breathing, None, None), "needs a colour"),
        (light(LightEffect::Off, RED, None), "takes no colour"),
        (light(LightEffect::Spectrum, RED, None), "takes no colour"),
        (light(LightEffect::Static, RED, Some(0)), "takes no speed"),
    ] {
        let error = r.set(setting.clone()).unwrap_err().to_string();
        assert!(error.contains(says), "{setting:?}: {error}");
    }
    assert_eq!(r.0.with(|m| m.writes), 0);
    assert!(matches!(
        r.value(WHEEL_LIGHT),
        Some(WriteState::Confirmed(_))
    ));
}

#[test]
fn a_check_says_that_a_change_was_sent_and_what_was_read_back() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    assert_eq!(
        r.set(InputSetting::PollingRate(500)),
        Ok(WriteOutcome::Confirmed)
    );
    let writes = r.0.with(|m| m.writes);
    let report = r.1.check(r.2).wait().unwrap();
    assert!(report.well, "{}", report.text);
    assert_eq!(r.0.with(|m| m.writes), writes, "a check changes nothing");
    assert!(
        report
            .text
            .contains("Sent to the device: yes, 1 message that changes it")
    );
    assert!(
        report
            .text
            .contains("The device said afterwards: polling rate 500 Hz")
    );
    assert!(report.text.contains("It ended: confirmed by the device"));

    r.0.with(|m| m.mood = Mood::Forgetful);
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Ok(WriteOutcome::NotConfirmed)
    );
    let report = r.1.check(r.2).wait().unwrap();
    assert!(!report.well);
    assert!(
        report
            .first_line
            .contains("was sent, but the device did not say that it took it")
    );
    assert!(
        report
            .text
            .contains("The device said afterwards: polling rate 500 Hz"),
        "{}",
        report.text
    );
}

#[test]
fn one_that_forgets_or_sleeps_is_told() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    r.0.with(|m| m.mood = Mood::Forgetful);
    let wanted = InputSetting::PollingRate(500);
    assert_eq!(r.set(wanted.clone()), Ok(WriteOutcome::NotConfirmed));
    let old = WriteState::NotConfirmed {
        requested: wanted.clone(),
        last_confirmed: InputSetting::PollingRate(1000),
    };
    assert_eq!(r.value(InputField::PollingRate), Some(old));
    r.0.with(|m| m.mood = Mood::Asleep);
    assert!(r.1.read_settings(r.2).wait().is_err());
    let stale = |v: &Reading<WriteState<InputSetting>>| {
        matches!(
            v,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
        )
    };
    assert!(r.settings().values.values().all(stale));
    r.1.refresh();
    r.1.listed().wait().unwrap();
    assert_eq!(r.set(wanted), Err(ApiError::NotConnected));
}

#[test]
fn a_change_that_a_sleeping_mouse_never_got_is_refused_with_the_reason() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    // It falls asleep: the change asks for the profile first, and gets no answer.
    r.0.with(|m| m.mood = Mood::Asleep);
    let before = r.value(InputField::Dpi);
    let ended = r.set(InputSetting::Dpi(Dpi { x: 1600, y: 1600 }));
    assert_eq!(r.0.with(|m| m.writes), 0);
    let reason = "It did not say which of its profiles it uses.";
    assert_eq!(ended, Err(ApiError::Refused { reason }));
    assert!(matches!(before, Some(WriteState::Confirmed(_))));
    assert_eq!(r.value(InputField::Dpi), before);
}

const DPI: InputField = InputField::Dpi;

fn dpi(value: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: value, y: value })
}

/// The resolution that is stored in the first profile.
fn stored_dpi(mouse: &Mouse) -> Vec<u8> {
    mouse.with(|m| m.says[&(0x0485, 1, 0)][1..3].to_vec())
}

#[test]
fn a_change_for_a_game_is_confirmed_and_no_profile_has_it() {
    let r = rig();
    r.1.read_settings(r.2).wait().unwrap();
    let open: Vec<_> = r.settings().unstored.iter().map(|(f, _)| *f).collect();
    assert!(
        open.contains(&DPI) && open.contains(&WHEEL_LIGHT),
        "{open:?}"
    );
    assert!(!open.contains(&InputField::PollingRate));
    let before = stored_dpi(&r.0);
    let set = r.1.set_for_now(r.2, dpi(1600)).wait();
    assert_eq!(set, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.value(DPI), Some(WriteState::Confirmed(dpi(1600))));
    assert_eq!((r.0.with(|m| m.writes), stored_dpi(&r.0)), (1, before));
    // The polling rate is always stored: nothing goes out for it.
    let rate = r.1.set_for_now(r.2, InputSetting::PollingRate(500)).wait();
    assert!(matches!(rate, Err(ApiError::Refused { .. })), "{rate:?}");
    assert_eq!(r.0.with(|m| m.writes), 1);
}

#[test]
fn a_mouse_that_stores_it_all_the_same_is_changed_by_hand_only_from_then_on() {
    let r = rig();
    r.0.with(|m| m.mood = Mood::StoresAll);
    r.1.read_settings(r.2).wait().unwrap();
    let set = r.1.set_for_now(r.2, dpi(1600)).wait();
    let reason = STORED_ALL_THE_SAME;
    assert_eq!(set, Err(ApiError::Refused { reason }));
    // The change, and the old value.
    assert_eq!(r.0.with(|m| m.writes), 2);
    assert_eq!(stored_dpi(&r.0), [0x03, 0x20]);
    r.1.read_settings(r.2).wait().unwrap();
    assert!(r.settings().unstored.iter().all(|(f, _)| *f != DPI));
    let again = r.1.set_for_now(r.2, dpi(1600)).wait();
    assert!(matches!(again, Err(ApiError::Refused { .. })), "{again:?}");
    assert_eq!(r.0.with(|m| m.writes), 2);
    // By hand it goes on as before.
    assert_eq!(r.set(dpi(1600)), Ok(WriteOutcome::Confirmed));
}
