//! The app across windows (feature 2, `dc_app::run_loop`): closing the window to the tray keeps
//! the manager, the alerts and the tray; the tray opens a window again; Quit closes the links.
//!
//! Real time, a replayed device (`xm4_mock_batt_low_derived.txt`: battery 12%) and a fake
//! desktop driven by a script thread, as a desktop's tray would be. `open` stands in for eframe's
//! window: nothing here opens a window, reaches the session bus or shows a notification.

#![allow(
    clippy::unwrap_used,
    reason = "test support: a script or a menu that is not as expected must fail the test"
)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_api::desktop::fake::{self, Remote};
use dc_api::desktop::login::LoginState;
use dc_api::desktop::player::{PauseReport, PlayerToken};
use dc_api::desktop::service::{Command, Event, PlayerCommand, TrayStatus};
use dc_api::desktop::tray::{TrayEvent, TrayItem};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{DeviceManager, ManagerConfig};
use dc_app::boot::{Boot, REPLAY_ID_KEY, Source};
use dc_app::core::{AppCore, CloseStep, WindowAsk};
use dc_app::desktop::DesktopHub;
use dc_app::run_loop::{self, Waker};
use dc_app::single::Front;
use dc_core::{Clock, LinkState};

// derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (the fixture's header).
const BATT_LOW: &str = include_str!("fixtures/xm4_mock_batt_low_derived.txt");
/// Never reached: only turns a hang into a failure.
const LIMIT: Duration = Duration::from_secs(20);

const LOW: &str = "Studio Cans battery is low";
const STILL_RUNNING: &str = "Device Center is still running";

/// What the desktop saw, and a way to ask it to click Quit.
struct Script {
    log: Arc<Mutex<Vec<Command>>>,
    quit: mpsc::Sender<()>,
    stop: Arc<AtomicBool>,
}

impl Script {
    fn notices(&self, summary: &str) -> usize {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter(|c| matches!(c, Command::Notify(n) if n.summary == summary))
            .count()
    }

    fn hidden(&self) -> bool {
        self.log
            .lock()
            .unwrap()
            .iter()
            .any(|c| matches!(c, Command::HideTray))
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// A desktop with a tray host and a notification service: it shows the icon when asked, clicks
/// the icon after each notification (so the window opens again), and clicks Quit when told.
fn script(remote: Remote) -> Script {
    let log = Arc::new(Mutex::new(Vec::new()));
    let (quit, quit_asked) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let (log2, stop2) = (Arc::clone(&log), Arc::clone(&stop));
    std::thread::spawn(move || {
        remote.emit(Event::Notifier(Ok(())));
        remote.emit(Event::Login {
            asked: None,
            change: Ok(()),
            read: Ok(LoginState::Off),
        });
        let mut shown = false;
        while !stop2.load(Ordering::SeqCst) {
            for command in remote.commands() {
                // Recorded before the desktop answers it: the answer can open the window, whose
                // checks read this log.
                log2.lock().unwrap().push(command.clone());
                match &command {
                    Command::ShowTray(_) if !shown => {
                        shown = true;
                        remote.emit(Event::Tray(TrayStatus::Shown));
                    }
                    Command::Notify(_) => {
                        remote.emit(Event::TrayEvent(TrayEvent::Activate));
                    }
                    Command::ShowTray(_)
                    | Command::HideTray
                    | Command::SetLogin(_)
                    | Command::Players(_)
                    | Command::Mic(_)
                    | Command::Codec(_)
                    | Command::Shortcuts(_)
                    | Command::Output { .. }
                    | Command::SoundFix(_) => {}
                }
            }
            if quit_asked.try_recv().is_ok() {
                let quit = log2.lock().unwrap().iter().rev().find_map(|c| match c {
                    Command::ShowTray(m) => m.items.iter().find_map(|i| match i {
                        TrayItem::Action { label, action, .. } if label == "Quit" => Some(*action),
                        TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => {
                            None
                        }
                    }),
                    Command::Notify(_)
                    | Command::HideTray
                    | Command::SetLogin(_)
                    | Command::Players(_)
                    | Command::Mic(_)
                    | Command::Codec(_)
                    | Command::Shortcuts(_)
                    | Command::Output { .. }
                    | Command::SoundFix(_) => None,
                });
                remote.emit(Event::TrayEvent(TrayEvent::Action(quit.unwrap())));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    Script { log, quit, stop }
}

fn connected(core: &AppCore) -> bool {
    core.devices()
        .iter()
        .any(|d| matches!(d.link, LinkState::Connected { .. }) && !d.battery.is_empty())
}

/// Ticks the core, as a window's frames do, until `done` or the limit.
fn frames_until(core: &mut AppCore, mut done: impl FnMut(&mut AppCore) -> bool) {
    let until = Instant::now().checked_add(LIMIT).unwrap();
    loop {
        core.tick();
        if done(core) {
            return;
        }
        assert!(Instant::now() < until, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn closing_to_the_tray_keeps_the_manager_alerts_and_tray_and_quit_closes_the_links() {
    let (waker, sleeper) = Waker::new();
    let repaint = waker.repaint();
    let manager_repaint = waker.repaint();
    let source = Source::Built(Box::new(move || {
        let transport =
            testing::recorded(BATT_LOW, ReplayOptions::default()).map_err(|e| e.to_string())?;
        DeviceManager::start(
            transport,
            Clock::system(),
            manager_repaint,
            ManagerConfig::new(REPLAY_ID_KEY),
        )
        .map_err(|e| e.to_string())
    }));
    let boot = Boot::start(source, Clock::system(), repaint);
    let (desktop, remote) = fake::desktop();
    let script = script(remote.with_wake(waker.repaint()));
    let mut core = AppCore::new(boot, Clock::system(), jiff::tz::TimeZone::UTC)
        .with_desktop(DesktopHub::new(desktop, Instant::now()));
    let front = Front::default();
    let mut windows = 0;
    // Started at login: no window first.
    let result = run_loop::run(
        &mut core,
        &sleeper,
        &front,
        false,
        |core| -> Result<(), ()> {
            windows += 1;
            frames_until(core, |core| connected(core));
            if windows == 1 {
                // The 20% alert fired with no window open; its notice is what opened this one.
                assert_eq!(script.notices(LOW), 1);
                assert!(core.close_keeps_running());
                // The window closes to the tray (what `Window::handle_close` does).
                core.closed_to_tray();
                return Ok(());
            }
            // Reopened after the "still running" notice: the same manager, still connected, the
            // threshold already used, and the tray never taken away.
            assert_eq!(windows, 2);
            assert_eq!(script.notices(STILL_RUNNING), 1);
            assert_eq!(script.notices(LOW), 1, "no second alert after reopening");
            assert!(!script.hidden());
            // Quit from the tray: the window closes the links first (rule D4), then closes.
            script.quit.send(()).unwrap();
            frames_until(core, |core| {
                core.take_window_asks().contains(&WindowAsk::Quit)
            });
            assert!(!core.close_keeps_running(), "quitting ends the app");
            frames_until(core, |core| core.begin_close() == CloseStep::Close);
            Ok(())
        },
    );
    assert_eq!(result, Ok(()));
    assert_eq!(windows, 2);
    // A shutdown began: no device is shown as connected any more.
    assert!(!connected(&core));
}

/// A core with no manager (its boot fails) and a desktop whose tray is shown.
fn windowless() -> (AppCore, Remote, run_loop::Wakes, Waker) {
    let (waker, sleeper) = Waker::new();
    let boot = Boot::start(
        Source::Built(Box::new(|| Err("no manager in this test".to_owned()))),
        Clock::system(),
        waker.repaint(),
    );
    let (desktop, remote) = fake::desktop();
    let remote = remote.with_wake(waker.repaint());
    let mut core = AppCore::new(boot, Clock::system(), jiff::tz::TimeZone::UTC)
        .with_desktop(DesktopHub::new(desktop, Instant::now()));
    remote.emit(Event::Tray(TrayStatus::Shown));
    core.tick();
    (core, remote, sleeper, waker)
}

#[test]
fn the_tray_going_away_with_no_window_opens_one() {
    // Gap G111: with its tray gone the app would be out of reach, so the window comes back.
    let (mut core, remote, sleeper, _waker) = windowless();
    assert!(!core.needs_window(), "the tray is there");
    remote.emit(Event::TrayEvent(TrayEvent::HostGone));
    let front = Front::default();
    assert_eq!(
        run_loop::between_windows(&mut core, &sleeper, &front),
        run_loop::After::Window
    );
}

#[test]
fn a_second_start_with_no_window_opens_one() {
    let (mut core, _remote, sleeper, waker) = windowless();
    let front = Front::default();
    let (shown, _answer) = tokio::sync::oneshot::channel();
    front.show(waker.repaint())(shown);
    assert_eq!(
        run_loop::between_windows(&mut core, &sleeper, &front),
        run_loop::After::Window
    );
}

#[test]
fn quit_from_the_tray_with_no_window_ends_the_stretch() {
    let (mut core, remote, sleeper, _waker) = windowless();
    let front = Front::default();
    // The menu the core sent holds Quit.
    core.tick();
    let quit = remote
        .commands()
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::ShowTray(m) => m.items.iter().find_map(|i| match i {
                TrayItem::Action { label, action, .. } if label == "Quit" => Some(*action),
                TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
            }),
            Command::Notify(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .unwrap();
    remote.emit(Event::TrayEvent(TrayEvent::Action(quit)));
    assert_eq!(
        run_loop::between_windows(&mut core, &sleeper, &front),
        run_loop::After::Quit
    );
}

// derived-doc: design/mock/index.html TOASTS `paused` (approved 2026-12-05): the earbud comes out
// with no window open; the music is paused, the notification is shown, and back in resumes it.
#[test]
fn an_earbud_coming_out_with_no_window_pauses_notifies_and_resumes() {
    // derived-upstream: BudsLink galaxyBudsSocket.js, commit c7d169b (the fixture's header).
    const EAR_RIGHT: &str = include_str!("fixtures/galaxy_mock_ear_right_derived.txt");
    let (waker, _sleeper) = Waker::new();
    let manager_repaint = waker.repaint();
    let source = Source::Built(Box::new(move || {
        let transport =
            testing::recorded(EAR_RIGHT, ReplayOptions::default()).map_err(|e| e.to_string())?;
        DeviceManager::start(
            transport,
            Clock::system(),
            manager_repaint,
            ManagerConfig::new(REPLAY_ID_KEY),
        )
        .map_err(|e| e.to_string())
    }));
    let boot = Boot::start(source, Clock::system(), waker.repaint());
    let (desktop, remote) = fake::desktop();
    let mut core = AppCore::new(boot, Clock::system(), jiff::tz::TimeZone::UTC)
        .with_desktop(DesktopHub::new(desktop, Instant::now()));
    remote.emit(Event::Notifier(Ok(())));
    // No window: only the core's ticks, as `run_loop::between_windows` makes them.
    wait_for(&mut core, &remote, |c| {
        matches!(c, Command::Players(PlayerCommand::Probe))
    });
    remote.emit(Event::Players(Ok(())));
    let pause = wait_for(&mut core, &remote, |c| {
        matches!(c, Command::Players(PlayerCommand::Pause { .. }))
    });
    let request = match pause {
        Command::Players(PlayerCommand::Pause { request }) => Some(request),
        Command::Players(_)
        | Command::Notify(_)
        | Command::ShowTray(_)
        | Command::HideTray
        | Command::SetLogin(_)
        | Command::Mic(_)
        | Command::Codec(_)
        | Command::Shortcuts(_)
        | Command::Output { .. }
        | Command::SoundFix(_) => None,
    }
    .unwrap();
    let player = PlayerToken::from_number(1);
    remote.emit(Event::Paused {
        request,
        result: Ok(PauseReport {
            paused: vec![player],
            still_playing: 0,
        }),
    });
    wait_for(&mut core, &remote, |c| {
        matches!(c, Command::Notify(n) if n.summary == "Music paused"
            && n.body == "The right earbud of Galaxy Buds Pro came out.")
    });
    wait_for(
        &mut core,
        &remote,
        |c| matches!(c, Command::Players(PlayerCommand::Resume { players, .. }) if players == &[player]),
    );
    assert!(!core.needs_window(), "a pause never opens a window");
}

/// Ticks the core until the desktop is sent a command that `find` matches, and returns it.
fn wait_for(core: &mut AppCore, remote: &Remote, find: impl Fn(&Command) -> bool) -> Command {
    let mut found = None;
    frames_until(core, |_| {
        found = found
            .take()
            .or_else(|| remote.commands().into_iter().find(|c| find(c)));
        found.is_some()
    });
    found.unwrap()
}

// G118(c), coordinator ruling 2026-12-06: with no window on screen a page does not read the
// microphone; the tray does, every 4 s, while it is shown, and nothing does once it is gone.
#[test]
fn with_no_window_only_the_shown_tray_reads_the_microphone() {
    use dc_app::desktop::mic::TRAY_READ_EVERY;
    // derived-upstream: BudsLink galaxyBudsSocket.js, commit c7d169b (the fixture's header).
    const EAR_RIGHT: &str = include_str!("fixtures/galaxy_mock_ear_right_derived.txt");
    let (waker, _sleeper) = Waker::new();
    let manager_repaint = waker.repaint();
    let source = Source::Built(Box::new(move || {
        let transport =
            testing::recorded(EAR_RIGHT, ReplayOptions::default()).map_err(|e| e.to_string())?;
        DeviceManager::start(
            transport,
            Clock::system(),
            manager_repaint,
            ManagerConfig::new(REPLAY_ID_KEY),
        )
        .map_err(|e| e.to_string())
    }));
    let boot = Boot::start(source, Clock::system(), waker.repaint());
    let (desktop, remote) = fake::desktop();
    let mut core = AppCore::new(boot, Clock::system(), jiff::tz::TimeZone::UTC)
        .with_desktop(DesktopHub::new(desktop, Instant::now()));
    remote.emit(Event::Tray(TrayStatus::Shown));
    frames_until(&mut core, |c| connected(c));
    let id = core.devices().first().map(|d| d.id).unwrap();
    core.go(dc_app::route::Route::Device(id));
    core.set_window_shown(false);
    core.tick();
    assert_eq!(
        core.mic_read_every(),
        Some(TRAY_READ_EVERY),
        "the tray's pace, not the page's"
    );
    remote.emit(Event::TrayEvent(TrayEvent::HostGone));
    core.tick();
    assert_eq!(core.mic_read_every(), None);
}
