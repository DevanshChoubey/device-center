//! An open page follows what is changed on the device itself. The mouse is the made-up one of `tests_razer.rs`, whose
//! buttons are pressed by the test.

use dc_core::{Freshness, ReadError, Timestamp};

use super::tests_razer::{Mood, Mouse};
use super::*;

const PROFILE: u16 = 0x0584;
const DPI: u16 = 0x0485;
const BUTTON: u16 = 0x028C;
const BACK: KeyPosition = KeyPosition(4);
/// 2, 10 and 30 seconds, a hundred times as fast.
const PACE: [Duration; 3] = [
    Duration::from_millis(20),
    Duration::from_millis(100),
    Duration::from_millis(300),
];

impl Mouse {
    /// Its profile button: every value it uses is then the one of that profile, whose resolution is 1600.
    fn press_profile(&self, profile: u8) {
        self.with(|m| {
            m.profile = profile;
            let dpi = [profile, 6, 0x40, 6, 0x40];
            m.says.insert((DPI, profile, 0), dpi.to_vec());
            let of = m.says.iter().filter(|(at, _)| at.1 == profile);
            let of: Vec<_> = of.map(|(at, says)| (*at, says.clone())).collect();
            for (at, mut says) in of {
                says[0] = 0;
                m.says.insert((at.0, 0, at.2), says);
            }
        });
    }

    /// Its DPI button: from its first stage to the second.
    fn press_dpi(&self) {
        self.with(|m| {
            m.says.insert((DPI, 0, 0), vec![0, 6, 0x40, 6, 0x40]);
            m.says.get_mut(&(0x0486, 0, 0)).unwrap()[1] = 2;
        });
    }

    fn got(&self) -> Vec<u16> {
        self.with(|m| std::mem::take(&mut m.got))
    }
}

struct Rig {
    mouse: Mouse,
    service: InputDevices,
    id: DeviceId,
    drawn: Arc<Mutex<Vec<InputSnapshot>>>,
}

/// The page is open, and its settings and keys were read.
fn rig() -> Rig {
    let mouse = Mouse::new();
    let drawn: Arc<Mutex<Vec<InputSnapshot>>> = Arc::default();
    let shared: Arc<std::sync::OnceLock<Arc<Shared>>> = Arc::default();
    let (into, from) = (Arc::clone(&drawn), Arc::clone(&shared));
    let repaint: Repaint = Arc::new(move || {
        if let Some(shared) = from.get() {
            let now = shared.snapshots.lock().unwrap().clone().into_values();
            into.lock().unwrap().extend(now);
        }
    });
    let dialogs = Dialogs {
        pace: PACE,
        ..Dialogs::REAL
    };
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(mouse.clone());
    let service = InputDevices::with(bus, [7; 32], clock, repaint, true, dialogs).unwrap();
    assert!(shared.set(Arc::clone(&service.shared)).is_ok());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    service.follow(Some(id));
    service.read_settings(id).wait().unwrap();
    service.read_keys(id).wait().unwrap();
    Rig {
        mouse,
        service,
        id,
        drawn,
    }
}

impl Rig {
    /// From here on, all that is drawn is news. An answer wakes who waits for it a moment before it is drawn, so the
    /// last one of [`rig`] can still be drawn then; the next question to the mouse comes after that.
    fn settled(&self) {
        self.mouse.got();
        until("a look", || self.mouse.with(|m| m.got.contains(&PROFILE)));
        self.drawn.lock().unwrap().clear();
    }

    fn snapshot(&self) -> InputSnapshot {
        self.service.snapshots().remove(0)
    }

    fn value(&self, field: InputField) -> Option<InputSetting> {
        let settings = self.snapshot().settings?;
        match settings.values.get(&field)? {
            Reading::Value {
                value,
                freshness: Freshness::Snapshot { .. },
            } => Some(value.shown().clone()),
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    fn back_does(&self) -> Option<KeyAction> {
        match self.snapshot().keys?.map {
            Reading::Value {
                value,
                freshness: Freshness::Snapshot { .. },
            } => value.action(BACK),
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }
}

fn dpi(v: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: v, y: v })
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn count(got: &[u16], command: u16) -> usize {
    got.iter().filter(|c| **c == command).count()
}

#[test]
fn another_profile_chosen_on_the_mouse_shows_by_itself() {
    let r = rig();
    assert_eq!(r.value(InputField::Dpi), Some(dpi(800)));
    assert_eq!(r.back_does(), Some(KeyAction::Mouse(MouseButton::Back)));
    r.settled();
    r.mouse.press_profile(2);
    until("the DPI of profile 2", || {
        r.value(InputField::Dpi) == Some(dpi(1600))
    });
    until("the keys of profile 2", || {
        r.back_does() == Some(KeyAction::Off)
    });
    let second = InputSetting::Profile(1);
    assert_eq!(r.value(InputField::Profile), Some(second));
    // What was shown first is the profile alone: the values of the one before are not even shown as old (rule A2).
    let drawn = r.drawn.lock().unwrap();
    let first = &drawn[0].settings.as_ref().unwrap().values;
    for (field, reading) in first {
        if *field == InputField::Profile {
            let used = reading.value().map(|v| v.shown().clone());
            assert_eq!(used, Some(InputSetting::Profile(1)));
        } else {
            assert_eq!(*reading, Reading::Error(ReadError::NotReadYet), "{field:?}");
        }
    }
    for s in drawn.iter() {
        if let Reading::Value {
            value,
            freshness: Freshness::Snapshot { .. },
        } = &s.keys.as_ref().unwrap().map
        {
            assert_eq!(
                value.profile, 2,
                "the keys of the other profile are not current"
            );
        }
    }
}

#[test]
fn only_the_dpi_is_read_when_only_the_dpi_changed() {
    let r = rig();
    r.mouse.got();
    r.mouse.press_dpi();
    until("the new DPI", || {
        r.value(InputField::Dpi) == Some(dpi(1600))
    });
    let active = || match r.value(InputField::DpiStages) {
        Some(InputSetting::DpiStages(s)) => s.active,
        other => panic!("{other:?}"),
    };
    assert_eq!(active(), 1, "the stage that is on goes with it");
    let mut got = r.mouse.got();
    got.sort_unstable();
    got.dedup();
    assert_eq!(got, [DPI, 0x0486, PROFILE]);
}

#[test]
fn when_nothing_changes_two_small_questions_are_asked_and_nothing_is_drawn() {
    let r = rig();
    r.settled();
    r.mouse.got();
    // However long they take on a busy machine.
    until("more looks", || {
        count(&r.mouse.with(|m| m.got.clone()), PROFILE) >= 3
    });
    let got = r.mouse.got();
    let (looks, all) = (count(&got, PROFILE), got.len());
    // One can be under way.
    assert!(all.abs_diff(looks * 2) <= 1, "{got:?}");
    assert_eq!(r.drawn.lock().unwrap().len(), 0);
}

#[test]
fn it_stops_when_the_page_is_closed() {
    let r = rig();
    r.service.follow(None);
    r.service.listed().wait().unwrap();
    r.mouse.got();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(r.mouse.got(), Vec::<u16>::new());
}

#[test]
fn a_mouse_that_sleeps_is_asked_less_and_less_and_noticed_when_it_is_back() {
    let r = rig();
    r.mouse.with(|m| m.mood = Mood::Asleep);
    until("that it sleeps", || r.snapshot().state == InputState::Off);
    r.mouse.got();
    std::thread::sleep(Duration::from_millis(900));
    let asked = count(&r.mouse.got(), PROFILE);
    // Every 300 ms, and a question is asked twice when nothing comes.
    assert!(asked <= 8, "{asked}");
    // A busy machine can be late, but it goes on asking.
    until("two more questions", || {
        count(&r.mouse.with(|m| m.got.clone()), PROFILE) >= 2
    });
    r.mouse.with(|m| m.mood = Mood::Well);
    until("that it is back", || r.snapshot().state == InputState::On);
}

#[test]
fn a_change_goes_before_what_is_only_looked_at() {
    let r = rig();
    // The whole map of the keys is being read again when the change comes.
    r.mouse.got();
    r.mouse.press_profile(2);
    until("the keys", || r.mouse.with(|m| m.got.contains(&BUTTON)));
    let rate = InputSetting::PollingRate(500);
    let answer = r.service.set(r.id, rate.clone());
    assert_eq!(answer.wait(), Ok(WriteOutcome::Confirmed));
    let got = r.mouse.with(|m| m.got.clone());
    let sent = got.iter().position(|c| *c == 0x0005).unwrap();
    assert!(
        count(&got[..sent], BUTTON) < 26,
        "it waited for the whole map"
    );
    // What was put off is read afterwards.
    until("the keys of profile 2", || {
        r.back_does() == Some(KeyAction::Off)
    });
    assert_eq!(r.value(InputField::PollingRate), Some(rate));
}

#[test]
fn a_refused_change_has_everything_read_again() {
    let r = rig();
    r.service.follow(None);
    // Without this a look that is under way can still find the new profile by itself, and then the change is right.
    r.service.listed().wait().unwrap();
    // The wheel was only seen to be kept in profile 1, on the model as it is listed: `dc_protocol::input::razer::has`.
    r.mouse.press_profile(4);
    r.mouse.with(|m| m.says.insert((0x0296, 4, 0), vec![4, 1]));
    let outcome = r.service.set(r.id, InputSetting::SmartReel(false)).wait();
    if matches!(outcome, Err(ApiError::Refused { .. })) {
        let faster = Some(InputSetting::WheelAcceleration(true));
        assert_eq!(r.value(InputField::WheelAcceleration), faster);
        assert_eq!(r.value(InputField::Dpi), Some(dpi(1600)));
    } else {
        panic!("{outcome:?}");
    }
}

#[test]
fn each_profile_has_the_colour_of_its_light() {
    let r = rig();
    let lights = r.snapshot().settings.unwrap().profile_lights;
    let expected = BTreeMap::from([(0, "white"), (1, "red"), (2, "green")]);
    assert_eq!(lights, expected);
    let json: serde_json::Value = serde_json::from_str(&json_device(&r.snapshot())).unwrap();
    let settings = json["device"]["settings"].as_array().unwrap();
    let profile = settings.iter().find(|s| s["setting"] == "profile").unwrap();
    assert_eq!(profile["lights"]["2"], "red");
}
