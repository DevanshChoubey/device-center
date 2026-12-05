use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::tray::{ActionId, TrayItem};

#[derive(Default)]
struct Log(Mutex<Vec<String>>);

impl Log {
    fn push(&self, s: impl Into<String>) {
        self.0.lock().unwrap().push(s.into());
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct FakeNotifier(Arc<Log>, Result<(), DesktopError>);

impl Notifier for FakeNotifier {
    fn probe(&self) -> Result<(), DesktopError> {
        self.1.clone()
    }
    fn notify(&self, notice: &Notice) -> Result<(), DesktopError> {
        self.0.push(format!("notify {}", notice.summary));
        self.1.clone()
    }
}

struct FakeLogin(Arc<Mutex<LoginState>>, bool);

impl LoginItem for FakeLogin {
    fn read(&self) -> Result<LoginState, DesktopError> {
        Ok(*self.0.lock().unwrap())
    }
    fn set(&self, on: bool) -> Result<(), DesktopError> {
        // `false`: the system takes the call and changes nothing.
        if self.1 {
            *self.0.lock().unwrap() = if on { LoginState::On } else { LoginState::Off };
        }
        Ok(())
    }
}

struct FakeTray {
    log: Arc<Log>,
    starts: Arc<AtomicUsize>,
    /// Starts that fail before one works.
    fail_first: usize,
    sink: Arc<Mutex<Option<EventSink>>>,
}

impl TrayBackend for FakeTray {
    fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError> {
        let n = self.starts.fetch_add(1, Ordering::SeqCst);
        if n < self.fail_first {
            return Err(DesktopError::NoService);
        }
        *self.sink.lock().unwrap() = Some(sink);
        self.log.push(format!("start {}", model.title));
        Ok(())
    }
    fn show(&mut self, model: TrayModel) {
        self.log.push(format!("show {}", model.title));
    }
    fn stop(&mut self) {
        self.log.push("stop");
    }
}

fn model(title: &str) -> TrayModel {
    TrayModel {
        title: title.to_owned(),
        items: vec![TrayItem::Action {
            label: "Quit".to_owned(),
            action: ActionId(1),
            enabled: true,
        }],
        icons: Vec::new(),
    }
}

/// Waits (at most 5 s) until `n` events came, and returns them.
fn events(desktop: &Desktop, n: usize) -> Vec<Event> {
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    let mut out = Vec::new();
    while out.len() < n && Instant::now() < until {
        out.extend(desktop.poll());
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(out.len(), n, "{out:?}");
    out
}

fn wake_counter() -> (Wake, Arc<AtomicUsize>) {
    let n = Arc::new(AtomicUsize::new(0));
    let m = Arc::clone(&n);
    (Arc::new(move || _ = m.fetch_add(1, Ordering::SeqCst)), n)
}

#[test]
fn with_no_backends_every_part_is_not_on_this_system() {
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(Backends::default, wake);
    let first = events(&desktop, 2);
    assert_eq!(
        first[0],
        Event::Notifier(Err(DesktopError::NotOnThisSystem))
    );
    assert_eq!(
        first[1],
        Event::Login {
            asked: None,
            change: Ok(()),
            read: Err(DesktopError::NotOnThisSystem)
        }
    );
    assert!(desktop.send(Command::ShowTray(model("a"))));
    assert!(desktop.send(Command::SetLogin(true)));
    assert!(desktop.send(Command::Notify(Notice {
        summary: "s".into(),
        body: "b".into()
    })));
    assert_eq!(
        events(&desktop, 3),
        [
            Event::Tray(TrayStatus::Failed(DesktopError::NotOnThisSystem)),
            Event::Login {
                asked: Some(true),
                change: Err(DesktopError::NotOnThisSystem),
                read: Err(DesktopError::NotOnThisSystem)
            },
            Event::Notified(Err(DesktopError::NotOnThisSystem)),
        ]
    );
}

#[test]
fn none_sends_nothing_and_hears_nothing() {
    let desktop = Desktop::none();
    assert!(!desktop.present());
    assert!(!desktop.send(Command::HideTray));
    assert_eq!(desktop.poll(), []);
}

#[test]
fn it_reports_the_service_and_login_at_start_and_notifies_on_request() {
    let log = Arc::new(Log::default());
    let state = Arc::new(Mutex::new(LoginState::Blocked));
    let backends = Backends {
        notifier: Some(Box::new(FakeNotifier(Arc::clone(&log), Ok(())))),
        login: Some(Box::new(FakeLogin(Arc::clone(&state), true))),
        tray: None,
    };
    let (wake, woken) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    let first = events(&desktop, 2);
    assert_eq!(first[0], Event::Notifier(Ok(())));
    assert_eq!(
        first[1],
        Event::Login {
            asked: None,
            change: Ok(()),
            read: Ok(LoginState::Blocked)
        }
    );
    desktop.send(Command::Notify(Notice {
        summary: "low".into(),
        body: "10% left".into(),
    }));
    assert_eq!(events(&desktop, 1), [Event::Notified(Ok(()))]);
    assert_eq!(log.take(), ["notify low"]);
    assert!(woken.load(Ordering::SeqCst) >= 3);
}

#[test]
fn a_login_change_is_reported_as_read_back_not_as_asked() {
    let state = Arc::new(Mutex::new(LoginState::Off));
    // The system takes the call and changes nothing.
    let backends = Backends {
        login: Some(Box::new(FakeLogin(Arc::clone(&state), false))),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::SetLogin(true));
    assert_eq!(
        events(&desktop, 1),
        [Event::Login {
            asked: Some(true),
            change: Ok(()),
            read: Ok(LoginState::Off)
        }]
    );
}

#[test]
fn the_tray_starts_once_then_updates_and_a_failed_start_is_tried_again() {
    let log = Arc::new(Log::default());
    let sink = Arc::new(Mutex::new(None));
    let tray = FakeTray {
        log: Arc::clone(&log),
        starts: Arc::new(AtomicUsize::new(0)),
        fail_first: 1,
        sink: Arc::clone(&sink),
    };
    let backends = Backends {
        tray: Some(Box::new(tray)),
        ..Backends::default()
    };
    let (wake, _) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::ShowTray(model("a")));
    assert_eq!(
        events(&desktop, 1),
        [Event::Tray(TrayStatus::Failed(DesktopError::NoService))]
    );
    desktop.send(Command::ShowTray(model("b")));
    assert_eq!(events(&desktop, 1), [Event::Tray(TrayStatus::Shown)]);
    desktop.send(Command::ShowTray(model("c")));
    desktop.send(Command::HideTray);
    assert_eq!(events(&desktop, 1), [Event::Tray(TrayStatus::Hidden)]);
    assert_eq!(log.take(), ["start b", "show c", "stop"]);
}

#[test]
fn a_tray_click_reaches_the_app_and_wakes_it() {
    let sink = Arc::new(Mutex::new(None));
    let tray = FakeTray {
        log: Arc::new(Log::default()),
        starts: Arc::new(AtomicUsize::new(0)),
        fail_first: 0,
        sink: Arc::clone(&sink),
    };
    let backends = Backends {
        tray: Some(Box::new(tray)),
        ..Backends::default()
    };
    let (wake, woken) = wake_counter();
    let desktop = Desktop::start(move || backends, wake);
    events(&desktop, 2);
    desktop.send(Command::ShowTray(model("a")));
    events(&desktop, 1);
    let before = woken.load(Ordering::SeqCst);
    let click = sink.lock().unwrap().clone().unwrap();
    click(TrayEvent::Choose(ActionId(7), 2));
    assert_eq!(
        events(&desktop, 1),
        [Event::TrayEvent(TrayEvent::Choose(ActionId(7), 2))]
    );
    assert_eq!(woken.load(Ordering::SeqCst), before + 1);
}
