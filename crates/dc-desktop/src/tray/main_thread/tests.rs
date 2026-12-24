#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Made,
    Show(String),
    Hide,
}

struct Fake {
    log: Arc<Mutex<Vec<Call>>>,
    fail: bool,
}

impl NativeTray for Fake {
    fn show(&mut self, model: &TrayModel, sink: &EventSink) -> Result<(), DesktopError> {
        self.log
            .lock()
            .unwrap()
            .push(Call::Show(model.title.clone()));
        sink(TrayEvent::Activate);
        if self.fail {
            Err(DesktopError::Refused("no".to_owned()))
        } else {
            Ok(())
        }
    }

    fn hide(&mut self) {
        self.log.lock().unwrap().push(Call::Hide);
    }
}

fn model(title: &str) -> TrayModel {
    TrayModel {
        title: title.to_owned(),
        ..TrayModel::default()
    }
}

fn pair(fail: bool, wait: Duration) -> (TrayProxy, MainTray, Arc<Mutex<Vec<Call>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let made = Arc::clone(&log);
    let (proxy, host) = main_thread_tray(
        Box::new(move || {
            made.lock().unwrap().push(Call::Made);
            Box::new(Fake {
                log: Arc::clone(&made),
                fail,
            })
        }),
        Arc::new(|| {}),
        wait,
    );
    (proxy, host, log)
}

/// Starts `proxy` on another thread while this one pumps `host`, as the app's main thread does.
fn start(
    mut proxy: TrayProxy,
    host: &mut MainTray,
) -> (TrayProxy, Result<(), DesktopError>, Vec<TrayEvent>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&events);
    let sink: EventSink = Arc::new(move |e| seen.lock().unwrap().push(e));
    let worker = std::thread::spawn(move || {
        let result = proxy.start(model("Device Center"), sink);
        (proxy, result)
    });
    let deadline = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
    while !worker.is_finished() && Instant::now() < deadline {
        host.pump();
        std::thread::yield_now();
    }
    let (proxy, result) = worker.join().unwrap();
    let events = events.lock().unwrap().clone();
    (proxy, result, events)
}

#[test]
fn a_start_is_answered_by_the_main_thread_and_its_clicks_reach_the_sink() {
    let (proxy, mut host, log) = pair(false, START_WAIT);
    let (mut proxy, result, events) = start(proxy, &mut host);
    assert_eq!(result, Ok(()));
    assert_eq!(events, [TrayEvent::Activate]);
    proxy.show(model("Again"));
    proxy.stop();
    host.pump();
    assert_eq!(
        *log.lock().unwrap(),
        [
            Call::Made,
            Call::Show("Device Center".to_owned()),
            Call::Show("Again".to_owned()),
            Call::Hide,
        ]
    );
}

#[test]
fn a_refused_icon_is_reported_to_the_start() {
    let (proxy, mut host, _) = pair(true, START_WAIT);
    let (_, result, _) = start(proxy, &mut host);
    assert_eq!(result, Err(DesktopError::Refused("no".to_owned())));
}

#[test]
fn a_main_thread_that_does_not_pump_fails_the_start_in_time() {
    let (mut proxy, host, log) = pair(false, Duration::from_millis(50));
    let result = proxy.start(model("x"), Arc::new(|_| {}));
    assert!(
        matches!(result, Err(DesktopError::Refused(_))),
        "{result:?}"
    );
    drop(host);
    assert_eq!(
        proxy.start(model("x"), Arc::new(|_| {})),
        Err(DesktopError::NoService)
    );
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn updates_before_a_start_show_nothing() {
    let (mut proxy, mut host, log) = pair(false, START_WAIT);
    proxy.show(model("early"));
    host.pump();
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn a_choice_becomes_check_lines_and_each_id_reads_back() {
    let m = TrayModel {
        title: String::new(),
        items: vec![
            TrayItem::Action {
                label: "Open".to_owned(),
                action: ActionId(7),
                enabled: true,
            },
            TrayItem::Separator,
            TrayItem::Choice {
                options: vec!["Cancel".to_owned(), "Off".to_owned()],
                selected: Some(1),
                enabled: false,
                action: ActionId(3),
            },
        ],
        icons: Vec::new(),
        ..TrayModel::default()
    };
    let lines = menu_lines(&m);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[1], MenuLine::Separator);
    assert_eq!(
        lines[3],
        MenuLine::Check {
            id: "c3.1".to_owned(),
            label: "Off".to_owned(),
            enabled: false,
            checked: true,
        }
    );
    let events: Vec<_> = lines
        .iter()
        .filter_map(|l| match l {
            MenuLine::Item { id, .. } | MenuLine::Check { id, .. } => event_for(id),
            MenuLine::Separator => None,
        })
        .collect();
    assert_eq!(
        events,
        [
            TrayEvent::Action(ActionId(7)),
            TrayEvent::Choose(ActionId(3), 0),
            TrayEvent::Choose(ActionId(3), 1),
        ]
    );
    for stray in ["", "a", "c3", "c.1", "x1", "a-1", "c3.x"] {
        assert_eq!(event_for(stray), None, "{stray}");
    }
}

#[test]
fn a_picture_turns_to_rgba_only_when_its_size_matches() {
    let icon = TrayIcon {
        width: 1,
        height: 2,
        argb: vec![255, 1, 2, 3, 128, 4, 5, 6],
    };
    assert_eq!(
        rgba_of(&icon),
        Some((vec![1, 2, 3, 255, 4, 5, 6, 128], 1, 2))
    );
    assert_eq!(
        rgba_of(&TrayIcon {
            width: 2,
            ..icon.clone()
        }),
        None
    );
    assert_eq!(rgba_of(&TrayIcon { width: -1, ..icon }), None);
}

fn hover(lines: &[&str]) -> TrayModel {
    TrayModel {
        hover: lines.iter().map(|l| (*l).to_owned()).collect(),
        ..model("Device Center")
    }
}

// derived-doc: `NOTIFYICONDATAW.szTip`, 128 characters with the closing zero
// (learn.microsoft.com, shellapi.h NOTIFYICONDATAW).
#[test]
fn the_hover_text_is_whole_lines_that_fit() {
    assert_eq!(tooltip(&hover(&[])), "Device Center");
    let short = ["Desk Mouse: 9%", "Studio Cans: 72%"];
    assert_eq!(tooltip(&hover(&short)), "Desk Mouse: 9%\nStudio Cans: 72%");
    let long = format!("{}: 62%", "M".repeat(110));
    assert_eq!(
        tooltip(&hover(&["Desk Mouse: 9%", &long])),
        "Desk Mouse: 9%"
    );
    // One name fills it: the level is still there.
    let name = format!("{}: right 9%, charging", "\u{1f3a7}".repeat(100));
    let text = tooltip(&hover(&[&name]));
    assert!(text.encode_utf16().count() <= 127, "{text}");
    assert!(text.ends_with(": right 9%, charging"), "{text}");
}

#[test]
fn the_icons_place_is_whole_pixels() {
    let place = icon_place((-1919.6, 1040.0), (24, 40));
    assert_eq!((place.x, place.y), (-1919, 1040));
    assert_eq!((place.width, place.height), (24, 40));
    assert_eq!(icon_place((f64::NAN, 0.0), (0, u32::MAX)).x, 0);
}
