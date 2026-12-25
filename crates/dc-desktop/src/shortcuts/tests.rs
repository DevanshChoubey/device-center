use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

fn keys(text: &str) -> Keys {
    Keys::from_text(text).unwrap_or_else(|| panic!("keys {text}"))
}

#[test]
fn only_these_actions_can_be_bound_and_none_is_sensitive() {
    assert_eq!(
        Action::ALL.map(Action::id),
        [
            "next-mode",
            "mute",
            "connect",
            "scene-1",
            "scene-2",
            "scene-3"
        ]
    );
    for action in Action::ALL {
        assert_eq!(Action::from_id(action.id()), Some(action));
        assert_eq!(Action::from_number(action.number()), Some(action));
    }
    for sensitive in ["ring", "find", "forget", "unpair", "reset", "firmware"] {
        assert_eq!(Action::from_id(sensitive), None);
    }
    assert_eq!(Action::from_number(0), None);
    assert_eq!(Action::from_number(7), None);
}

#[test]
fn keys_need_ctrl_alt_or_the_logo_key_and_a_key_offered() {
    let plain = Mods::default();
    let shift = Mods {
        shift: true,
        ..plain
    };
    let ctrl = Mods {
        ctrl: true,
        ..plain
    };
    assert_eq!(Keys::new(plain, Key::Letter(b'N')), None);
    assert_eq!(Keys::new(shift, Key::Letter(b'N')), None);
    assert!(Keys::new(ctrl, Key::Letter(b'N')).is_some());
    assert_eq!(Keys::new(ctrl, Key::Letter(b'n')), None);
    assert_eq!(Keys::new(ctrl, Key::Function(13)), None);
    assert_eq!(Keys::new(ctrl, Key::Function(0)), None);
    assert!(Keys::new(ctrl, Key::Function(12)).is_some());
}

#[test]
fn keys_are_kept_as_text_and_read_back() {
    for text in [
        "ctrl+alt+n",
        "ctrl+shift+m",
        "logo+f5",
        "alt+7",
        "ctrl+alt+shift+logo+z",
    ] {
        assert_eq!(keys(text).to_text(), text);
    }
    for bad in [
        "",
        "n",
        "shift+n",
        "ctrl+ctrl+n",
        "ctrl+",
        "ctrl+f13",
        "ctrl+nn",
        "hyper+n",
        "ctrl+é",
    ] {
        assert_eq!(Keys::from_text(bad), None, "{bad}");
    }
}

#[test]
fn keys_are_drawn_one_label_per_key_as_the_mock_does() {
    // design/mock/index.html `fSettings`: Ctrl Alt N.
    assert_eq!(
        Action::NextMode.suggested().labels(),
        [String::from("Ctrl"), String::from(ALT), String::from("N")]
    );
    assert_eq!(keys("ctrl+f10").labels(), ["Ctrl", "F10"]);
}

/// What a fake system did, and how it answers.
#[derive(Default)]
struct Log {
    calls: Vec<String>,
    refuse: Option<ShortcutError>,
    press: Option<PressFn>,
    start_fails: bool,
}

#[derive(Clone, Default)]
struct FakeNative(Arc<Mutex<Log>>);

impl FakeNative {
    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl NativeHotKeys for FakeNative {
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError> {
        let mut log = self.log();
        log.calls.push("start".to_owned());
        if log.start_fails {
            return Err(DesktopError::Refused("no".to_owned()).into());
        }
        log.press = Some(on_press);
        Ok(())
    }

    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError> {
        let mut log = self.log();
        log.calls
            .push(format!("register {number} {}", keys.to_text()));
        log.refuse.take().map_or(Ok(()), Err)
    }

    fn unregister(&mut self, number: u32) {
        self.log().calls.push(format!("unregister {number}"));
    }

    fn stop(&mut self) {
        self.log().calls.push("stop".to_owned());
    }
}

impl MainHotKeys for FakeNative {
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError> {
        NativeHotKeys::start(self, on_press)
    }

    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError> {
        NativeHotKeys::register(self, number, keys)
    }

    fn unregister(&mut self, number: u32) {
        NativeHotKeys::unregister(self, number);
    }

    fn stop(&mut self) {
        NativeHotKeys::stop(self);
    }
}

fn sink() -> (ShortcutSink, Arc<Mutex<Vec<ShortcutEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let theirs = Arc::clone(&events);
    (
        Arc::new(move |e| {
            theirs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(e);
        }),
        events,
    )
}

fn taken(events: &Mutex<Vec<ShortcutEvent>>) -> Vec<ShortcutEvent> {
    std::mem::take(
        &mut *events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

fn set(request: u64, action: Action, text: Option<&str>) -> ShortcutRequest {
    ShortcutRequest::Set {
        request,
        action,
        keys: text.map(keys),
    }
}

fn bound(pairs: &[(Action, &str)]) -> Bound {
    Bound {
        style: Style::Own,
        triggers: pairs
            .iter()
            .map(|(a, t)| (*a, Trigger::Keys(keys(t))))
            .collect(),
        action_keys: BTreeSet::new(),
        may_forget: false,
    }
}

#[test]
fn own_keys_start_with_none_and_report_what_the_system_registered() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    assert_eq!(
        taken(&events),
        [ShortcutEvent::Ready(Ok(Bound::none(Style::Own)))]
    );
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    assert_eq!(
        taken(&events),
        [ShortcutEvent::Answer {
            request: 1,
            result: Ok(bound(&[(Action::Mute, "ctrl+alt+m")])),
        }]
    );
    own.ask(set(2, Action::Mute, Some("ctrl+alt+u")));
    own.ask(set(3, Action::Mute, None));
    assert_eq!(
        native.log().calls,
        [
            "start",
            "register 2 ctrl+alt+m",
            "unregister 2",
            "register 2 ctrl+alt+u",
            "unregister 2"
        ]
    );
    assert_eq!(
        taken(&events).last(),
        Some(&ShortcutEvent::Answer {
            request: 3,
            result: Ok(bound(&[])),
        })
    );
}

#[test]
fn keys_the_system_refuses_leave_the_old_ones_and_say_why() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    native.log().refuse = Some(ShortcutError::Used);
    own.ask(set(2, Action::Mute, Some("ctrl+alt+u")));
    assert_eq!(
        taken(&events).last(),
        Some(&ShortcutEvent::Answer {
            request: 2,
            result: Err(ShortcutError::Used),
        })
    );
    // The old keys were put back, and the next answer shows them.
    own.ask(set(3, Action::NextMode, None));
    assert_eq!(
        taken(&events).last(),
        Some(&ShortcutEvent::Answer {
            request: 3,
            result: Ok(bound(&[(Action::Mute, "ctrl+alt+m")])),
        })
    );
}

#[test]
fn the_same_keys_for_two_actions_are_refused_before_the_system_is_asked() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    own.ask(set(2, Action::Connect, Some("ctrl+alt+m")));
    assert_eq!(
        taken(&events).last(),
        Some(&ShortcutEvent::Answer {
            request: 2,
            result: Err(ShortcutError::Twice),
        })
    );
    assert_eq!(native.log().calls, ["start", "register 2 ctrl+alt+m"]);
}

#[test]
fn presses_become_actions_and_unknown_numbers_nothing() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    taken(&events);
    let press = native.log().press.clone();
    let press = press.unwrap_or_else(|| panic!("started"));
    press(3);
    press(9);
    press(1);
    assert_eq!(
        taken(&events),
        [
            ShortcutEvent::Pressed(Action::Connect),
            ShortcutEvent::Pressed(Action::NextMode)
        ]
    );
}

#[test]
fn without_the_system_nothing_is_set_and_the_desktop_does_not_choose() {
    let native = FakeNative::default();
    native.log().start_fails = true;
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    own.ask(ShortcutRequest::Choose { request: 2 });
    let events = taken(&events);
    assert!(matches!(events.first(), Some(ShortcutEvent::Ready(Err(_)))));
    assert_eq!(
        events.get(1..),
        Some(
            &[
                ShortcutEvent::Answer {
                    request: 1,
                    result: Err(DesktopError::NotOnThisSystem.into()),
                },
                ShortcutEvent::Answer {
                    request: 2,
                    result: Err(DesktopError::NotOnThisSystem.into()),
                },
            ][..]
        )
    );
    assert_eq!(native.log().calls, ["start"]);
}

#[test]
fn stopping_takes_every_key_away() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, _events) = sink();
    own.start(sink);
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    own.ask(set(2, Action::NextMode, Some("ctrl+alt+n")));
    own.stop();
    let calls = native.log().calls.clone();
    assert_eq!(
        calls.get(3..),
        Some(&["unregister 1", "unregister 2", "stop"].map(String::from)[..])
    );
}

fn no_wake() -> crate::service::Wake {
    Arc::new(|| {})
}

#[test]
fn the_main_thread_proxy_registers_on_the_thread_that_pumps() {
    let native = FakeNative::default();
    let theirs = native.clone();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let (give, proxy) = std::sync::mpsc::channel();
    // The hot keys are made and pumped on the "main" thread; only the proxy leaves it.
    let main = std::thread::spawn(move || {
        let (proxy, mut host) = main_thread_keys(
            Box::new(move || Box::new(theirs.clone()) as Box<dyn MainHotKeys>),
            no_wake(),
            Duration::from_secs(5),
        );
        give.send(proxy).unwrap();
        while !stopping.load(std::sync::atomic::Ordering::Relaxed) {
            host.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
        host.pump();
    });
    let mut proxy = proxy.recv().unwrap();
    let pressed = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&pressed);
    let on_press: PressFn = Arc::new(move |n| {
        log.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(n);
    });
    assert_eq!(NativeHotKeys::start(&mut proxy, on_press), Ok(()));
    assert_eq!(
        NativeHotKeys::register(&mut proxy, 2, keys("ctrl+alt+m")),
        Ok(())
    );
    native.log().refuse = Some(ShortcutError::NotAccepted);
    assert_eq!(
        NativeHotKeys::register(&mut proxy, 1, keys("ctrl+alt+n")),
        Err(ShortcutError::NotAccepted)
    );
    NativeHotKeys::stop(&mut proxy);
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(main.join().is_ok());
    assert_eq!(
        native.log().calls,
        [
            "start",
            "register 2 ctrl+alt+m",
            "register 1 ctrl+alt+n",
            "stop"
        ]
    );
}

#[test]
fn a_main_thread_that_does_not_pump_is_an_error_and_a_late_success_is_undone() {
    let native = FakeNative::default();
    let theirs = native.clone();
    let (mut proxy, mut host) = main_thread_keys(
        Box::new(move || Box::new(theirs.clone()) as Box<dyn MainHotKeys>),
        no_wake(),
        Duration::from_millis(20),
    );
    let on_press: PressFn = Arc::new(|_| {});
    assert!(matches!(
        NativeHotKeys::start(&mut proxy, on_press),
        Err(ShortcutError::Desktop(DesktopError::Refused(_)))
    ));
    assert!(NativeHotKeys::register(&mut proxy, 2, keys("ctrl+alt+m")).is_err());
    // The main thread catches up after the proxy gave up: the register nobody heard is undone.
    host.pump();
    assert_eq!(
        native.log().calls,
        ["start", "register 2 ctrl+alt+m", "unregister 2"]
    );
}

#[test]
fn the_keys_of_actions_are_registered_and_given_back_beside_the_shortcuts() {
    let native = FakeNative::default();
    let mut own = OwnKeys::new(native.clone());
    let (sink, events) = sink();
    own.start(sink);
    own.ask(set(1, Action::Mute, Some("ctrl+alt+m")));
    let key = |text: &str| ActionKey::from_text(text).unwrap();
    let wanted = |texts: &[&str]| {
        let keys = texts.iter().map(|t| (key(t), "Open Files".to_owned()));
        keys.collect::<Vec<_>>()
    };
    let keys = wanted(&["f16", "shift+f17"]);
    own.ask(ShortcutRequest::Restore {
        request: 2,
        actions: Vec::new(),
        keys,
    });
    // Another app holds the next one: it is left out, and those there are stay.
    native.log().refuse = Some(ShortcutError::Used);
    let keys = wanted(&["shift+f17", "f18"]);
    own.ask(ShortcutRequest::Actions { request: 3, keys });
    let Some(ShortcutEvent::Answer {
        result: Ok(bound), ..
    }) = taken(&events).pop()
    else {
        panic!("no answer")
    };
    let has: Vec<_> = bound.action_keys.iter().map(|k| k.to_text()).collect();
    assert_eq!(has, ["shift+f17"]);
    assert!(bound.triggers.contains_key(&Action::Mute));
    let press = native.log().press.clone().unwrap();
    press(key("shift+f17").hot_key());
    press(Action::Mute.number());
    press(999);
    assert_eq!(
        taken(&events),
        [
            ShortcutEvent::ActionPressed(key("shift+f17")),
            ShortcutEvent::Pressed(Action::Mute)
        ]
    );
    own.stop();
    let calls = native.log().calls.clone();
    let given_back = calls.iter().filter(|c| c.starts_with("unregister"));
    assert_eq!(given_back.count(), 3, "{calls:?}");
}
