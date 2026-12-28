//! Settings, on the made-up dialogs of `made_up.rs`. Every answer about a setting is synthetic: these tests are
//! about what the service does with an answer, not about what a device says.

use std::fmt::Write as _;
use std::sync::OnceLock;

use dc_core::{Freshness, ReadError, Timestamp};
use dc_transport::input::RecordedInput;

use super::*;

/// The first question for the battery and its answers, as in `tests.rs`.
const ASK: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const CHARGE: &str = "out 00 1f 00 00 00 02 07 84 00*80 81 00\n";
const AT_85: &str = "in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00\n";
const CHARGING: &str = "in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

type Value = (InputField, Result<InputSetting, ReadError>);

fn battery() -> String {
    format!("{ASK}{AT_85}{CHARGE}{CHARGING}")
}

fn asleep() -> String {
    format!("{ASK}{ASLEEP}").repeat(2)
}

fn offers() -> Vec<Offer> {
    let offer = |field, limits| Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    };
    let dpi = |stages| Limits::Dpi {
        fewest: 1,
        min: 100,
        max: 30_000,
        step: 50,
        stages,
    };
    let mut debounce = offer(InputField::Debounce, Limits::Choices(vec![1, 5]));
    debounce.read_only = Some("its sources disagree".to_owned());
    vec![
        offer(InputField::Dpi, dpi(1)),
        offer(
            InputField::PollingRate,
            Limits::Choices(vec![125, 500, 1000]),
        ),
        offer(InputField::Profile, Limits::Choices(vec![0, 1, 2])),
        debounce,
    ]
}

fn dpi(v: u16) -> InputSetting {
    InputSetting::Dpi(Dpi { x: v, y: v })
}

fn is(setting: InputSetting) -> Value {
    (setting.field(), Ok(setting))
}

/// What the device answers about these.
fn says(values: &[Value]) -> String {
    let mut line = "in".to_owned();
    for byte in serde_json::to_vec(&(offers(), values)).unwrap() {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

/// The same, with the settings nobody has tried to change on this model.
fn says_untried(values: &[Value], not_tried: &[InputField]) -> String {
    let mut line = "in".to_owned();
    for byte in
        serde_json::to_vec(&(offers(), values, not_tried, Vec::<LightEffect>::new())).unwrap()
    {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

fn all(dots: u16, hertz: u16, profile: u8) -> Vec<Value> {
    vec![
        is(dpi(dots)),
        is(InputSetting::PollingRate(hertz)),
        is(InputSetting::Profile(profile)),
        is(InputSetting::Debounce(5)),
    ]
}

/// The device is asked for all settings.
fn reads(dots: u16, hertz: u16, profile: u8) -> String {
    ASK.to_owned() + &says(&all(dots, hertz, profile))
}

/// The device is sent a change and asked for it again.
fn changes(value: Value) -> String {
    format!("{ASK}{ASK}{}", says(&[value]))
}

struct Rig {
    bus: RecordedInput,
    service: InputDevices,
    clock: Clock,
    /// Every state the front end could have drawn.
    drawn: Arc<Mutex<Vec<InputSnapshot>>>,
}

fn rig_with(steps: &str, open: bool, fresh: Duration) -> Rig {
    let bus = RecordedInput::parse(&format!("device 1532 00ab\n{steps}")).unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(1000));
    let drawn: Arc<Mutex<Vec<InputSnapshot>>> = Arc::default();
    let shared: Arc<OnceLock<Arc<Shared>>> = Arc::default();
    let (into, from) = (Arc::clone(&drawn), Arc::clone(&shared));
    let repaint: Repaint = Arc::new(move || {
        if let Some(shared) = from.get() {
            let now = shared.snapshots.lock().unwrap().clone().into_values();
            into.lock().unwrap().extend(now);
        }
    });
    let dialogs = Dialogs {
        fresh,
        ..made_up::DIALOGS
    };
    let service = InputDevices::with(
        Box::new(bus.clone()),
        [7; 32],
        clock.clone(),
        repaint,
        open,
        dialogs,
    )
    .unwrap();
    assert!(shared.set(Arc::clone(&service.shared)).is_ok());
    service.listed().wait().unwrap();
    Rig {
        bus,
        service,
        clock,
        drawn,
    }
}

fn rig(steps: &str) -> Rig {
    rig_with(&(battery() + steps), true, Duration::from_mins(5))
}

impl Rig {
    fn mouse(&self) -> InputSnapshot {
        let mut all = self.service.snapshots();
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    fn read(&self) -> Result<(), ApiError> {
        self.service
            .read_settings(self.mouse().peripheral.id)
            .wait()
    }

    fn set(&self, setting: InputSetting) -> Result<WriteOutcome, ApiError> {
        self.service.set(self.mouse().peripheral.id, setting).wait()
    }

    fn reading(&self, field: InputField) -> Reading<WriteState<InputSetting>> {
        self.mouse().settings.unwrap().values[&field].clone()
    }

    fn all_stale(&self) -> bool {
        let settings = self.mouse().settings.unwrap();
        !settings.values.is_empty()
            && settings.values.values().all(|r| {
                matches!(
                    r,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            })
    }
}

fn read_at<T>(value: T, ms: i64) -> Reading<T> {
    Reading::Value {
        value,
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(ms),
        },
    }
}

fn not_confirmed(
    requested: InputSetting,
    last_confirmed: InputSetting,
) -> WriteState<InputSetting> {
    WriteState::NotConfirmed {
        requested,
        last_confirmed,
    }
}

#[test]
fn settings_are_read_only_when_asked_for() {
    let r = rig(&(battery() + &reads(800, 500, 0)));
    assert_eq!(r.mouse().settings, None);
    r.service.refresh();
    r.service.listed().wait().unwrap();
    assert_eq!(r.mouse().settings, None);
    assert!(!r.bus.finished());
    r.clock.advance(5);
    assert_eq!(r.read(), Ok(()));
    assert!(r.bus.finished());
    assert_eq!(r.mouse().settings.unwrap().offers, offers());
    assert_eq!(
        r.reading(InputField::Dpi),
        read_at(WriteState::Confirmed(dpi(800)), 1005)
    );
}

#[test]
fn a_change_is_pending_with_the_last_value_and_then_confirmed() {
    let r = rig(&(reads(800, 500, 0) + &changes(is(InputSetting::PollingRate(1000)))));
    r.read().unwrap();
    let wanted = InputSetting::PollingRate(1000);
    assert_eq!(r.set(wanted.clone()), Ok(WriteOutcome::Confirmed));
    // The polling rate alters nothing else, so nothing else was read again.
    assert!(r.bus.finished());
    assert_eq!(
        r.reading(InputField::PollingRate),
        read_at(WriteState::Confirmed(wanted.clone()), 1000)
    );
    let pending = WriteState::Pending {
        requested: wanted,
        last_confirmed: InputSetting::PollingRate(500),
        since: Timestamp::from_millis(1000),
    };
    let drawn = r.drawn.lock().unwrap();
    let was_drawn = drawn.iter().filter_map(|s| s.settings.as_ref());
    assert!(
        was_drawn
            .map(|s| &s.values[&InputField::PollingRate])
            .any(|v| *v == read_at(pending.clone(), 1000))
    );
}

#[test]
fn another_value_or_none_is_not_confirmed() {
    let wanted = InputSetting::PollingRate(1000);
    let was = InputSetting::PollingRate(500);
    let raw = ReadError::InvalidValue {
        what: "polling rate",
        raw: 9,
    };
    for (answer, now) in [
        (
            is(InputSetting::PollingRate(125)),
            InputSetting::PollingRate(125),
        ),
        (is(was.clone()), was.clone()),
        ((InputField::PollingRate, Err(raw)), was),
        // An answer about something else is no answer.
        (
            (InputField::PollingRate, Ok(dpi(1000))),
            InputSetting::PollingRate(500),
        ),
    ] {
        let r = rig(&(reads(800, 500, 0) + &changes(answer)));
        r.read().unwrap();
        assert_eq!(r.set(wanted.clone()), Ok(WriteOutcome::NotConfirmed));
        assert_eq!(
            r.reading(InputField::PollingRate).value(),
            Some(&not_confirmed(wanted.clone(), now))
        );
    }
}

#[test]
fn a_change_without_an_answer_is_not_confirmed_and_nothing_is_current() {
    let r = rig(&format!("{}{ASK}{ASK}silent\n", reads(800, 500, 0)));
    r.read().unwrap();
    let wanted = InputSetting::PollingRate(1000);
    assert_eq!(r.set(wanted.clone()), Ok(WriteOutcome::NotConfirmed));
    assert!(r.bus.finished(), "it is not sent a second time");
    assert!(r.all_stale());
    assert_eq!(
        r.reading(InputField::PollingRate).value(),
        Some(&not_confirmed(wanted, InputSetting::PollingRate(500)))
    );
}

#[test]
fn a_profile_changes_everything_so_everything_is_read_again() {
    let steps = reads(800, 500, 0) + &changes(is(InputSetting::Profile(1))) + &reads(1600, 1000, 1);
    let r = rig(&steps);
    r.read().unwrap();
    assert_eq!(r.set(InputSetting::Profile(1)), Ok(WriteOutcome::Confirmed));
    assert!(r.bus.finished());
    let value = |field| r.reading(field).value().cloned();
    assert_eq!(
        value(InputField::Dpi),
        Some(WriteState::Confirmed(dpi(1600)))
    );
    assert_eq!(
        value(InputField::PollingRate),
        Some(WriteState::Confirmed(InputSetting::PollingRate(1000)))
    );
}

#[test]
fn a_change_that_did_not_last_is_not_confirmed() {
    let r = rig(&(reads(800, 500, 0) + &changes(is(dpi(1600))) + &reads(800, 500, 0)));
    r.read().unwrap();
    assert_eq!(r.set(dpi(1600)), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        r.reading(InputField::Dpi).value(),
        Some(&not_confirmed(dpi(1600), dpi(800)))
    );
}

#[test]
fn a_confirmed_change_whose_second_look_fails_leaves_the_rest_stale() {
    let steps = format!(
        "{}{}{ASK}silent\n",
        reads(800, 500, 0),
        changes(is(dpi(1600)))
    );
    let r = rig(&steps);
    r.read().unwrap();
    assert_eq!(r.set(dpi(1600)), Ok(WriteOutcome::Confirmed));
    assert!(r.all_stale());
}

#[test]
fn old_settings_are_read_again_before_a_change() {
    let steps = battery()
        + &reads(800, 500, 0)
        + &reads(800, 125, 0)
        + &changes(is(InputSetting::PollingRate(1000)));
    let r = rig_with(&steps, true, Duration::ZERO);
    r.read().unwrap();
    assert_eq!(
        r.set(InputSetting::PollingRate(1000)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(r.bus.finished());
    let drawn = r.drawn.lock().unwrap();
    // The value it was changed from is the one of the second look.
    assert!(drawn.iter().filter_map(|s| s.settings.as_ref()).any(|s| {
        matches!(
            s.values[&InputField::PollingRate].value(),
            Some(WriteState::Pending {
                last_confirmed: InputSetting::PollingRate(125),
                ..
            })
        )
    }));
}

#[test]
fn a_change_before_any_look_reads_first() {
    let r = rig(&(reads(800, 500, 0) + &changes(is(InputSetting::PollingRate(125)))));
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(r.bus.finished());
}

#[test]
fn what_is_not_offered_sends_nothing() {
    // What is left in the recording is what a report would have taken.
    for fresh in [Duration::ZERO, Duration::from_mins(5)] {
        let r = rig_with(&(battery() + &reads(800, 500, 0) + ASK), true, fresh);
        r.read().unwrap();
        for (setting, error) in [
            (
                InputSetting::SleepAfter(60),
                ApiError::FeatureNotOnModel {
                    feature: "sleep time",
                    model: "Basilisk V3 Pro",
                },
            ),
            (dpi(99), ApiError::InvalidValue { what: "DPI" }),
            (
                InputSetting::PollingRate(250),
                ApiError::InvalidValue {
                    what: "polling rate",
                },
            ),
            (
                InputSetting::Debounce(1),
                ApiError::Refused {
                    reason: "its sources disagree",
                },
            ),
        ] {
            assert_eq!(r.set(setting), Err(error));
        }
        assert!(!r.bus.finished());
        assert_eq!(r.mouse().state, InputState::On);
    }
}

#[test]
fn a_mouse_that_falls_asleep_has_no_current_settings() {
    let gone: Vec<Value> = all(0, 0, 0)
        .into_iter()
        .map(|(field, _)| (field, Err(ReadError::NotConnected)))
        .collect();
    let steps = reads(800, 500, 0) + ASK + &says(&gone) + &asleep() + &asleep();
    let r = rig(&steps);
    r.read().unwrap();
    assert_eq!(r.read(), Err(ApiError::NotConnected));
    assert_eq!(r.mouse().state, InputState::Off);
    assert!(!r.mouse().peripheral.has_current_value());
    assert!(r.all_stale());
    // Asked again, only whether it is back: no setting is read or sent.
    assert_eq!(r.read(), Err(ApiError::NotConnected));
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Err(ApiError::NotConnected)
    );
    assert!(r.bus.finished());
}

#[test]
fn one_that_falls_asleep_during_a_change_did_not_confirm_it() {
    let gone = (InputField::PollingRate, Err(ReadError::NotConnected));
    let r = rig(&(reads(800, 500, 0) + &changes(gone)));
    r.read().unwrap();
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(r.mouse().state, InputState::Off);
    assert!(r.all_stale());
}

#[test]
fn a_battery_poll_that_finds_it_asleep_makes_its_settings_stale_and_they_stay_so() {
    let r = rig(&(reads(800, 500, 0) + &asleep() + &battery()));
    r.read().unwrap();
    for state in [InputState::Off, InputState::On] {
        r.service.refresh();
        r.service.listed().wait().unwrap();
        assert_eq!(r.mouse().state, state);
        assert!(r.all_stale());
    }
}

#[test]
fn an_unplugged_mouse_is_not_connected_and_its_settings_are_stale() {
    // Noticed only when it is opened, in the middle of a change, or by a look before it.
    let change = InputSetting::PollingRate(125);
    let r = rig(&reads(800, 500, 0));
    r.read().unwrap();
    r.bus.unplug(0);
    assert_eq!(r.set(change.clone()), Err(ApiError::NotConnected));
    assert_eq!(r.mouse().state, InputState::Unplugged);
    assert!(r.all_stale());

    let r = rig(&format!("{}{ASK}unplug\n", reads(800, 500, 0)));
    r.read().unwrap();
    assert_eq!(r.set(change.clone()), Ok(WriteOutcome::NotConfirmed));
    assert!(r.all_stale());

    let r = rig(&reads(800, 500, 0));
    r.read().unwrap();
    r.bus.unplug(0);
    r.service.refresh();
    r.service.listed().wait().unwrap();
    assert!(r.all_stale());
    assert_eq!(r.set(change), Err(ApiError::NotConnected));
}

#[test]
fn one_plugged_in_again_is_asked_anew() {
    let steps = reads(800, 500, 0)
        + &battery()
        + &reads(800, 500, 0)
        + &changes(is(InputSetting::PollingRate(125)));
    let r = rig(&steps);
    r.read().unwrap();
    r.bus.unplug(0);
    r.service.refresh();
    r.service.listed().wait().unwrap();
    r.bus.plug(0);
    // The change itself notices that it is back.
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(r.bus.finished());
    assert!(!r.all_stale());
}

#[test]
fn a_forbidden_device_says_what_to_do() {
    let r = rig_with("denied\n", true, Duration::ZERO);
    let error = Err(ApiError::Refused {
        reason: NO_ACCESS_SETTINGS,
    });
    assert_eq!(r.read(), error);
    assert_eq!(r.set(dpi(800)), error.map(|()| WriteOutcome::Confirmed));
    assert_eq!(r.mouse().state, InputState::NoAccess);
}

#[test]
fn beside_the_app_no_device_is_opened_for_its_settings() {
    let steps = battery() + &reads(800, 500, 0) + ASK;
    let r = rig_with(&steps, false, Duration::ZERO);
    let error = ApiError::Refused {
        reason: crate::json::APP_NOT_RUNNING,
    };
    assert_eq!(r.read(), Err(error.clone()));
    assert_eq!(r.set(dpi(800)), Err(error.clone()));
    // What was read while it was allowed is not current once it is not.
    r.service.open_devices(true);
    r.read().unwrap();
    r.service.open_devices(false);
    r.service.listed().wait().unwrap();
    assert!(r.all_stale());
    assert_eq!(r.set(dpi(800)), Err(error));
    assert!(!r.bus.finished());
}

#[test]
fn one_change_at_a_time() {
    let r = rig(&(reads(800, 500, 0) + &changes(is(InputSetting::PollingRate(125)))));
    let id = r.mouse().peripheral.id;
    // As while a change is on its way.
    r.service.shared.changing().insert(id);
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Err(ApiError::WritePending)
    );
    r.service.shared.changing().remove(&id);
    assert_eq!(
        r.set(InputSetting::PollingRate(125)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(r.service.shared.changing().is_empty());
}

#[test]
fn an_unknown_device_and_one_without_settings_say_so() {
    let r = rig("");
    let other = DeviceId::from_bytes([1; 16]);
    assert_eq!(
        r.service.read_settings(other).wait(),
        Err(ApiError::DeviceUnknown)
    );
    assert_eq!(
        r.service.set(other, dpi(800)).wait(),
        Err(ApiError::DeviceUnknown)
    );
    // No dialog, as for a model whose settings are not known.
    let bus = RecordedInput::parse(&format!("device 1532 00ab\n{}", battery())).unwrap();
    let none = Dialogs {
        read: |_, _| None,
        change: |_, _, _, _| None,
        fresh: Duration::ZERO,
        ..made_up::DIALOGS
    };
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let service =
        InputDevices::with(Box::new(bus), [7; 32], clock, Arc::new(|| {}), true, none).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    assert!(matches!(
        service.read_settings(id).wait(),
        Err(ApiError::NotSupported { .. })
    ));
    assert!(matches!(
        service.set(id, dpi(800)).wait(),
        Err(ApiError::NotSupported { .. })
    ));
    assert_eq!(service.snapshots()[0].settings, None);
}

#[test]
fn a_setting_the_device_does_not_tell_has_no_value() {
    let mut values = all(800, 500, 0);
    values.truncate(1);
    values.push((InputField::PollingRate, Err(ReadError::NoReply)));
    let r = rig(&format!("{ASK}{}", says(&values)));
    r.read().unwrap();
    assert_eq!(
        r.reading(InputField::PollingRate),
        Reading::Error(ReadError::NoReply)
    );
    assert_eq!(
        r.reading(InputField::Profile),
        Reading::Error(ReadError::NotReported)
    );
}

#[test]
fn json_has_the_words_and_what_a_setting_takes() {
    let r = rig(&(reads(800, 500, 1) + &changes(is(InputSetting::PollingRate(500)))));
    r.read().unwrap();
    r.set(InputSetting::PollingRate(1000)).unwrap();
    let text = json::outcome(&r.mouse(), WriteOutcome::NotConfirmed);
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["outcome"], "not-confirmed");
    let settings = &json["device"]["settings"];
    assert_eq!(settings[0]["setting"], "dpi");
    assert_eq!(settings[0]["reading"]["value"]["x"], 800);
    assert_eq!(settings[1]["reading"]["value"], 500);
    assert_eq!(settings[1]["reading"]["change"]["requested"], 1000);
    assert_eq!(settings[1]["takes"]["one_of"][2], 1000);
    // Counted from 1.
    assert_eq!(settings[2]["reading"]["value"], 2);
    assert_eq!(settings[2]["takes"]["one_of"][0], 1);
    assert_eq!(settings[3]["read_only"], "its sources disagree");
}

/// What a device answers about one change, when it says why it did not take it.
fn refuses(value: InputSetting, why: &str) -> String {
    let mut offer = offers().remove(1);
    assert_eq!(offer.field, value.field());
    offer.read_only = Some(why.to_owned());
    let mut line = format!("{ASK}{ASK}in");
    for byte in serde_json::to_vec(&(vec![offer], vec![is(value)])).unwrap() {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

// As a Razer mouse that was switched to its second stored profile: nothing is written then
// (`dc_protocol::input::razer::dialog`).
#[test]
fn a_change_the_device_cannot_take_now_says_why_and_keeps_the_other_offers() {
    let why = "The mouse uses its stored profile 2.";
    let r = rig(&(reads(800, 500, 0) + &refuses(InputSetting::PollingRate(500), why)));
    r.read().unwrap();
    let refused = Err(ApiError::Refused { reason: why });
    assert_eq!(r.set(InputSetting::PollingRate(1000)), refused);
    let settings = r.mouse().settings.unwrap();
    assert_eq!(settings.offers.len(), offers().len());
    assert_eq!(settings.offers[1].read_only.as_deref(), Some(why));
    // Nothing was sent, so nothing is waiting to be confirmed.
    assert_eq!(
        r.reading(InputField::PollingRate).value(),
        Some(&WriteState::Confirmed(InputSetting::PollingRate(500)))
    );
    // From here on it is known without asking.
    assert_eq!(r.set(InputSetting::PollingRate(1000)), refused);
    assert!(r.bus.finished());
}

// What the limits cannot say, the dialog does: it then gives no conversation.
#[test]
fn a_light_the_device_does_not_take_says_what_is_wrong() {
    let light = |effect, colour, speed| {
        InputSetting::Light(
            LightZone::Logo,
            Light {
                effect,
                colour,
                second: None,
                speed,
            },
        )
    };
    let red = Some(Colour { r: 255, g: 0, b: 0 });
    for (setting, reason) in [
        (
            light(LightEffect::Breathing, None, None),
            settings::NO_COLOUR,
        ),
        (light(LightEffect::Off, red, None), settings::A_COLOUR),
        (light(LightEffect::Off, None, Some(0)), settings::A_SPEED),
        (InputSetting::PollingRate(500), settings::NOT_NOW),
    ] {
        assert_eq!(
            settings::not_taken(&setting),
            ApiError::Refused { reason },
            "{setting:?}"
        );
    }
    let dialogs = Dialogs {
        change: |_, _, _, _| None,
        fresh: Duration::from_mins(5),
        ..made_up::DIALOGS
    };
    let steps = format!("device 1532 00ab\n{}{}{ASK}", battery(), reads(800, 500, 0));
    let bus = RecordedInput::parse(&steps).unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let repaint: Repaint = Arc::new(|| {});
    let service = InputDevices::with(
        Box::new(bus.clone()),
        [7; 32],
        clock,
        repaint,
        true,
        dialogs,
    )
    .unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    assert_eq!(
        service.set(id, InputSetting::PollingRate(1000)).wait(),
        Err(ApiError::Refused {
            reason: settings::NOT_NOW
        })
    );
    assert!(!bus.finished(), "nothing was sent");
}

/// The version question of VIA and its answer: `tests.rs`. The answers after it do not come.
const VIA: &str = "via feed 0001 Hobby Board\nout 00 01 00*31\nin 00 01 00 0c 00*29\n";

#[test]
fn a_device_without_a_battery_is_listed_for_its_settings_only() {
    let bus = RecordedInput::parse(VIA).unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let service = InputDevices::on(Box::new(bus), [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let all = service.snapshots();
    assert_eq!(once_each(&all).len(), 1);
    assert_eq!(beside(&all, Vec::new()), []);
    // The real conversation is used: its first question finds nothing in the recording.
    let id = all[0].peripheral.id;
    assert!(service.read_settings(id).wait().is_err());
    assert_eq!(service.snapshots()[0].settings, None);
}

#[test]
fn a_keyboard_that_may_speak_via_says_what_opens_that_one() {
    let bus = RecordedInput::parse("via feed 0001 Hobby Board\ndenied").unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let service = InputDevices::on(Box::new(bus), [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    assert_eq!(
        service.read_settings(id).wait(),
        Err(ApiError::Refused {
            reason: VIA_NO_ACCESS
        })
    );
}

/// A conversation that names no setting, as a Logitech device's does when it has none we know, and also when it
/// sleeps.
struct NamesNothing;

impl dc_protocol::input::settings::Dialog for NamesNothing {
    fn next(&mut self) -> Option<dc_protocol::input::Exchange> {
        None
    }

    fn answer(&mut self, _: &[u8]) {}

    fn settings(&self) -> dc_protocol::input::settings::Settings {
        dc_protocol::input::settings::Settings::default()
    }
}

#[test]
fn nothing_to_set_is_said_only_of_a_logitech_device_that_is_there() {
    use super::tests::{empty_from, mouse_in_slot_1, refused};

    let logitech = |then: &str| {
        let on = mouse_in_slot_1() + &empty_from(2);
        format!("device 046d c539\n{on}{then}{}", empty_from(2))
    };
    let there = logitech(&mouse_in_slot_1());
    let asleep = logitech(&refused(1, 9));
    let razer = format!("device 1532 00ab\n{}", battery());
    for (recording, nothing) in [(there, true), (asleep, false), (razer, false)] {
        let bus = RecordedInput::parse(&recording).unwrap();
        let clock = Clock::fixed(Timestamp::from_millis(0));
        let dialogs = Dialogs {
            read: |_, _| Some(Box::new(NamesNothing)),
            ..made_up::DIALOGS
        };
        let repaint: Repaint = Arc::new(|| {});
        let bus_of = Box::new(bus.clone());
        let service = InputDevices::with(bus_of, [7; 32], clock, repaint, true, dialogs).unwrap();
        service.listed().wait().unwrap();
        let id = service.snapshots()[0].peripheral.id;
        assert_eq!(service.read_settings(id).wait().is_ok(), nothing);
        assert!(bus.finished(), "{recording}");
        let settings = service.snapshots().remove(0).settings;
        assert_eq!(settings.map(|s| s.offers), nothing.then(Vec::new));
    }
}

#[test]
fn a_change_nobody_has_tried_on_this_model_says_so() {
    let told = |not_tried: &[InputField]| {
        let r = rig(&(ASK.to_owned() + &says_untried(&all(800, 500, 1), not_tried)));
        r.read().unwrap();
        r.mouse()
    };
    // A setting that cannot be changed is not one to try.
    let none = [&[][..], &[InputField::Debounce]].map(told);
    assert!(none.iter().all(|m| m.settings_not_tried().is_none()));
    assert!(!json::device(&none[1]).contains("not_tried"));

    let one = told(&[InputField::PollingRate, InputField::Debounce]);
    assert_eq!(
        one.settings_not_tried().unwrap(),
        "As far as we know, nobody has tried these changes on this model yet: polling rate. A change counts only when \
         the mouse confirms it."
    );
    let text: serde_json::Value = serde_json::from_str(&json::device(&one)).unwrap();
    let settings = &text["device"]["settings"];
    assert_eq!(settings[0].get("not_tried"), None);
    assert_eq!(settings[1]["not_tried"], true);
    assert_eq!(settings[3].get("not_tried"), None);

    let every = told(&[
        InputField::Dpi,
        InputField::PollingRate,
        InputField::Profile,
    ]);
    assert_eq!(
        every.settings_not_tried().unwrap(),
        "As far as we know, nobody has tried these changes on this model yet. A change counts only when the mouse \
         confirms it."
    );
}

#[test]
fn an_effect_nobody_has_tried_is_named_where_the_light_was_changed() {
    let light = InputField::Light(LightZone::Keys);
    let offered = |field| Offer {
        field,
        limits: Limits::Fixed,
        read_only: None,
        kept: true,
    };
    let told = |not_tried: &[InputField], effects: &[LightEffect]| {
        let said = (
            [offered(light), offered(InputField::PollingRate)],
            [is(InputSetting::PollingRate(1000))],
            not_tried,
            effects,
        );
        let mut line = "in".to_owned();
        for byte in serde_json::to_vec(&said).unwrap() {
            write!(line, " {byte:02x}").unwrap();
        }
        let r = rig(&(ASK.to_owned() + &line + "\n"));
        r.read().unwrap();
        r.mouse()
    };
    let new = [LightEffect::Wave, LightEffect::Reactive];
    let one = told(&[], &new);
    assert_eq!(
        one.settings_not_tried().unwrap(),
        "As far as we know, nobody has tried these changes on this model yet: light as a wave, light when a key is \
         pressed. A change counts only when the mouse confirms it."
    );
    // The whole light is named already.
    let whole = told(&[light], &new).settings_not_tried().unwrap();
    assert!(whole.contains("yet: lights."), "{whole}");
    assert_eq!(told(&[], &[]).settings_not_tried(), None);
    let text = json::device(&one);
    let text: serde_json::Value = serde_json::from_str(&text).unwrap();
    let light = &text["device"]["settings"][0];
    assert_eq!(
        light["effects_not_tried"],
        serde_json::json!(["wave", "reactive"])
    );
    assert_eq!(light.get("not_tried"), None);
}

// derived-upstream: mouseforge 049f45a0, docs/PROTOCOL.md 23: the report rate of an Aerox 9 Wireless starts its sensor
// anew, and the DPI too.
#[test]
fn a_report_rate_that_can_change_the_dpi_has_everything_read_again() {
    use dc_protocol::input::Family;
    let again = |family| super::settings::alters_others(family, InputField::PollingRate);
    assert!(again(Family::SteelSeries));
    assert!(!again(Family::Razer) && !again(Family::CorsairNxp));
}

/// A keyboard with VIA that the system does not open, with what its interfaces say.
#[cfg(target_os = "linux")]
struct Denied(Vec<Vec<(u16, u16)>>);

#[cfg(target_os = "linux")]
impl InputBus for Denied {
    fn interfaces(&self) -> Result<Vec<Interface>, dc_transport::input::HidError> {
        let one = |(at, collections): (usize, &Vec<(u16, u16)>)| Interface {
            model: &dc_protocol::input::via::MODEL,
            ids: (0x3434, 0x0230),
            name: Some("Keychron K3 Pro".to_owned()),
            identity: b"made-up".to_vec(),
            node: format!("hidraw{at}"),
            layout: Some(dc_transport::input::Layout {
                number: u8::try_from(at).unwrap().saturating_add(1),
                collections: collections.clone(),
            }),
        };
        Ok(self.0.iter().enumerate().map(one).collect())
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, dc_transport::input::HidError> {
        Err(dc_transport::input::HidError::PermissionDenied)
    }
}

#[test]
#[cfg(target_os = "linux")]
fn a_keyboard_that_is_not_opened_has_its_own_rule_or_a_reason() {
    const RAW: (u16, u16) = (0xFF60, 0x61);
    let access = |interfaces: Vec<Vec<(u16, u16)>>| {
        let clock = Clock::fixed(Timestamp::from_millis(0));
        let bus = Box::new(Denied(interfaces));
        let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
        service.listed().wait().unwrap();
        service.snapshots().remove(0).access().cloned()
    };
    let Some(Access::Rule(rule)) = access(vec![vec![RAW]]) else {
        panic!("there is a rule");
    };
    assert!(
        rule.text()
            .unwrap()
            .contains("ATTRS{bInterfaceNumber}==\"01\"")
    );
    let keys = access(vec![vec![RAW, (1, 6)]]);
    assert_eq!(keys, Some(Access::No(NoRule::TypedKeys)));
    let twins = access(vec![vec![RAW], vec![RAW]]);
    assert_eq!(twins, Some(Access::No(NoRule::NotCertain)));
}
