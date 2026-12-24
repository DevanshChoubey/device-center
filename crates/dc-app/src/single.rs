//! One app per user: a second start brings the first one's window to the front.

use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_api::ApiError;
use dc_api::control::{self, Claim, Client, ControlError, Listener, Show};
use eframe::egui;
use tokio::sync::oneshot;

/// How long a start may show nothing.
const LIMIT: Duration = Duration::from_secs(5);
/// How long to wait before looking again while another app is just starting or just closing.
const PAUSE: Duration = Duration::from_millis(50);

/// What a start leads to.
#[derive(Debug)]
pub enum Start {
    /// Open a window; with the listener, `dcx` can ask this app.
    Open(Option<Listener>),
    /// Another app runs, and its window is in front.
    Shown,
}

/// Looks for another running app. Call it before there is a window: it can take 5 s.
#[must_use]
pub fn start() -> Start {
    start_with(LIMIT, control::claim, || Client::find(Arc::new(|| {})))
}

/// How long the copy that installed an update may take to end.
const OLD_COPY: Duration = Duration::from_secs(10);

/// [`start`] after an update: the copy that installed it is closing, so its window is not asked
/// for until it had time to end.
#[must_use]
pub fn start_after_update() -> Start {
    after_update_with(OLD_COPY, control::claim, start)
}

fn after_update_with(
    limit: Duration,
    claim: impl Fn() -> Claim + Send + 'static,
    otherwise: impl FnOnce() -> Start,
) -> Start {
    // "Nobody answers": it looks again until the lock is free.
    match start_with(limit, claim, || Ok(None)) {
        Start::Open(Some(listener)) => Start::Open(Some(listener)),
        Start::Open(None) | Start::Shown => otherwise(),
    }
}

fn start_with(
    limit: Duration,
    claim: impl Fn() -> Claim + Send + 'static,
    find: impl Fn() -> Result<Option<Client>, ControlError> + Send + 'static,
) -> Start {
    dc_api::ui_guard::may_block("looking for another app");
    let started = Instant::now();
    // On its own thread, so that nothing the other app does can hold this start up. A listener
    // that comes too late is dropped with the channel.
    let (found, answer) = sync_channel(1);
    let search = std::thread::Builder::new()
        .name("dc-single".to_owned())
        .spawn(move || found.send(look((started, limit), &claim, &find)));
    let start = search.ok().and_then(|_| answer.recv_timeout(limit).ok());
    start.unwrap_or_else(|| {
        tracing::warn!("another app runs and does not answer");
        Start::Open(None)
    })
}

fn look(
    (started, limit): (Instant, Duration),
    claim: &impl Fn() -> Claim,
    find: &impl Fn() -> Result<Option<Client>, ControlError>,
) -> Start {
    loop {
        match claim() {
            Claim::Only(listener) => return Start::Open(Some(listener)),
            Claim::NoPlace(why) => {
                tracing::info!(%why, "dcx cannot ask this app");
                return Start::Open(None);
            }
            Claim::AnotherRuns => {}
        }
        let client = match find() {
            Ok(client) => client,
            Err(error) => {
                tracing::warn!(%error, "another app runs");
                return Start::Open(None);
            }
        };
        // Too late: this start has its own window by now, and the other one stays where it is.
        if started.elapsed() >= limit {
            return Start::Open(None);
        }
        match client.map(|c| c.show().wait()) {
            Some(Ok(())) => return Start::Shown,
            // The other app is starting (it has the lock and no socket yet) or closing.
            None | Some(Err(ApiError::Shutdown)) => {
                dc_api::ui_guard::may_block("pausing between looks");
                std::thread::sleep(PAUSE);
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "the other app's window did not come to the front");
                return Start::Open(None);
            }
        }
    }
}

/// Second starts waiting for this window to come to the front.
#[derive(Clone, Default)]
pub struct Front(Arc<Mutex<Vec<Waiting>>>);

struct Waiting {
    shown: oneshot::Sender<()>,
    restored: bool,
}

impl Front {
    /// What the local connection calls for a second start. `wake` reaches the window, or the
    /// loop that runs while there is none (`run_loop::Waker`).
    #[must_use]
    pub fn show(&self, wake: dc_api::Repaint) -> Show {
        let waiting = Arc::clone(&self.0);
        Arc::new(move |shown| {
            let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.retain(|w| !w.shown.is_closed());
            waiting.push(Waiting {
                shown,
                restored: false,
            });
            drop(waiting);
            wake();
        })
    }

    /// Whether a second start waits for a window.
    pub fn waiting(&self) -> bool {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|w| !w.shown.is_closed());
        !waiting.is_empty()
    }

    /// Brings the window to the front if a second start waits for it, and answers once it has the
    /// focus. Having handled the request is not enough: Wayland lets no window raise itself, and
    /// the second start must then open its own. Call it on every frame.
    pub fn frame(&self, ctx: &egui::Context) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|w| !w.shown.is_closed());
        if waiting.is_empty() {
            return;
        }
        if ctx.input(|i| i.viewport().focused == Some(true)) {
            for w in waiting.drain(..) {
                let _ = w.shown.send(());
            }
            return;
        }
        for w in waiting.iter_mut().filter(|w| !w.restored) {
            w.restored = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
        // Asked again on every frame: X11 and macOS ignore it until the window is restored.
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's repaint, as the app's waker reaches it.
    fn repaint_of(ctx: &egui::Context) -> dc_api::Repaint {
        let ctx = ctx.clone();
        Arc::new(move || ctx.request_repaint())
    }

    #[test]
    fn a_second_start_is_seen_waiting_until_it_is_answered_or_gone() {
        let front = Front::default();
        assert!(!front.waiting());
        let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        let (shown, answer) = oneshot::channel();
        front.show(Arc::new(move || {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }))(shown);
        assert_eq!(woken.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(front.waiting());
        drop(answer);
        assert!(!front.waiting());
    }

    /// A frame of a window that has the focus or not: what it asked of the window.
    fn frame(front: &Front, ctx: &egui::Context, focused: bool) -> Vec<egui::ViewportCommand> {
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .focused = Some(focused);
        let mut output = ctx.run_ui(input, |ui| front.frame(ui.ctx()));
        output.textures_delta.clear();
        let mut asked = output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone();
        // egui's own, on the first frame.
        asked.retain(|c| !matches!(c, egui::ViewportCommand::SetTheme(_)));
        asked
    }

    #[test]
    fn a_second_start_is_answered_once_the_window_has_the_focus() {
        let (front, ctx) = (Front::default(), egui::Context::default());
        let (shown, mut answer) = oneshot::channel();
        front.show(repaint_of(&ctx))(shown);
        let asked = frame(&front, &ctx, false);
        assert!(asked.contains(&egui::ViewportCommand::Minimized(false)));
        assert!(asked.contains(&egui::ViewportCommand::Focus));
        assert!(answer.try_recv().is_err(), "the window is not in front yet");
        assert_eq!(frame(&front, &ctx, false), [egui::ViewportCommand::Focus]);
        frame(&front, &ctx, true);
        assert_eq!(answer.try_recv(), Ok(()));
        assert_eq!(frame(&front, &ctx, false), []);
    }

    #[test]
    fn a_window_that_wakes_up_late_stays_where_it_is() {
        let (front, ctx) = (Front::default(), egui::Context::default());
        let (shown, answer) = oneshot::channel();
        front.show(repaint_of(&ctx))(shown);
        drop(answer);
        assert_eq!(frame(&front, &ctx, false), []);
    }

    #[cfg(unix)]
    mod with_a_socket {
        use std::os::unix::fs::PermissionsExt as _;
        use std::path::Path;
        use std::sync::atomic::{AtomicUsize, Ordering};

        use dc_api::testing::{self, ReplayOptions};
        use dc_api::{DeviceManager, ManagerConfig};
        use dc_core::Clock;

        use super::super::*;
        use crate::boot::REPLAY_ID_KEY;

        // derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
        const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");
        /// Never reached: only turns a hang into a failure.
        const LONG: Duration = Duration::from_secs(60);

        fn start_in(base: &Path, limit: Duration) -> Start {
            let (a, b) = (base.to_path_buf(), base.to_path_buf());
            start_with(
                limit,
                move || control::claim_in(&a),
                move || Client::find_in(&b, Arc::new(|| {})),
            )
        }

        fn first(base: &Path) -> Listener {
            match start_in(base, LONG) {
                Start::Open(Some(listener)) => listener,
                other @ (Start::Open(None) | Start::Shown) => panic!("{other:?}"),
            }
        }

        fn app(listener: Listener, show: Show) -> DeviceManager {
            let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
            let config = ManagerConfig::new(REPLAY_ID_KEY);
            let manager =
                DeviceManager::start(transport, Clock::system(), Arc::new(|| {}), config).unwrap();
            manager.serve(listener, show);
            manager
        }

        #[test]
        fn a_second_start_shows_the_first_window() {
            let dir = tempfile::tempdir().unwrap();
            let _app = app(first(dir.path()), Arc::new(|shown| shown.send(()).unwrap()));
            assert!(matches!(start_in(dir.path(), LONG), Start::Shown));
        }

        #[test]
        fn a_second_start_opens_its_own_window_when_the_first_is_stuck() {
            let dir = tempfile::tempdir().unwrap();
            let asked = Arc::new(AtomicUsize::new(0));
            let (count, kept) = (Arc::clone(&asked), Mutex::new(Vec::new()));
            // The request waits for a frame that never comes.
            let stuck: Show = Arc::new(move |shown| {
                count.fetch_add(1, Ordering::SeqCst);
                kept.lock().unwrap().push(shown);
            });
            let _app = app(first(dir.path()), stuck);
            let start = start_in(dir.path(), LONG);
            assert!(matches!(start, Start::Open(None)), "{start:?}");
            assert_eq!(asked.load(Ordering::SeqCst), 1, "asked again");
        }

        #[test]
        fn a_second_start_opens_its_own_window_when_the_first_says_nothing() {
            let dir = tempfile::tempdir().unwrap();
            // It takes connections and never answers one.
            let _silent = first(dir.path());
            let started = Instant::now();
            let start = start_in(dir.path(), Duration::from_millis(200));
            assert!(matches!(start, Start::Open(None)), "{start:?}");
            // `Client::find` alone waits 15 s.
            assert!(started.elapsed() < Duration::from_secs(10));
        }

        #[test]
        fn a_start_while_the_first_app_closes_takes_its_place() {
            let dir = tempfile::tempdir().unwrap();
            let listener = first(dir.path());
            // As an app that is closing: no socket, the lock still held until we looked once.
            std::fs::remove_file(dir.path().join("device-center/control.sock")).unwrap();
            let closing = Mutex::new(Some(listener));
            let (a, b) = (dir.path().to_path_buf(), dir.path().to_path_buf());
            let start = start_with(
                LONG,
                move || control::claim_in(&a),
                move || {
                    let found = Client::find_in(&b, Arc::new(|| {}));
                    drop(closing.lock().unwrap().take());
                    found
                },
            );
            assert!(matches!(start, Start::Open(Some(_))), "{start:?}");
        }

        #[test]
        fn a_start_after_an_update_waits_for_the_old_copy_and_does_not_ask_it() {
            let dir = tempfile::tempdir().unwrap();
            let asked = Arc::new(AtomicUsize::new(0));
            let count = Arc::clone(&asked);
            let show: Show = Arc::new(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
            });
            let old = app(first(dir.path()), show);
            let ends = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                drop(old);
            });
            let base = dir.path().to_path_buf();
            let start = after_update_with(
                LONG,
                move || control::claim_in(&base),
                || panic!("did not wait"),
            );
            ends.join().unwrap();
            assert!(matches!(start, Start::Open(Some(_))), "{start:?}");
            assert_eq!(asked.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn an_old_copy_that_does_not_end_is_asked_for_its_window() {
            let dir = tempfile::tempdir().unwrap();
            let _app = app(first(dir.path()), Arc::new(|shown| shown.send(()).unwrap()));
            let base = dir.path().to_path_buf();
            let start = after_update_with(
                Duration::from_millis(200),
                move || control::claim_in(&base),
                || start_in(dir.path(), LONG),
            );
            assert!(matches!(start, Start::Shown), "{start:?}");
        }

        #[test]
        fn a_start_without_a_safe_place_opens_a_window_anyway() {
            let dir = tempfile::tempdir().unwrap();
            let ours = dir.path().join("device-center");
            std::fs::create_dir(&ours).unwrap();
            std::fs::set_permissions(&ours, std::fs::Permissions::from_mode(0o777)).unwrap();
            assert!(matches!(start_in(dir.path(), LONG), Start::Open(None)));
        }
    }
}
