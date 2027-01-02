//! The app's life across windows (feature 2).
//!
//! Closing the window to the tray really closes it: Wayland lets no app hide a window
//! (winit's `set_visible` does nothing there), so the window is dropped and eframe's
//! `run_native` returns. The core, and with it the manager, the alerts and the tray, stays here on
//! the main thread, which ticks it on every wake until a window is wanted again (the tray, a
//! second start, a tray that went away) or the app quits. Quit closes the links first (rule D4).

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use dc_api::Repaint;
use eframe::egui;

use crate::core::{AppCore, CloseStep, WindowAsk};
use crate::render_health::RenderWatch;
use crate::single::Front;

/// The longest the loop sleeps when nothing asks for a wake sooner.
const IDLE: Duration = Duration::from_secs(60);
/// How often a shutdown looks whether the links are closed.
const CLOSING_POLL: Duration = Duration::from_millis(50);

/// Wakes whatever runs the core: the window, when there is one, and the loop between windows.
/// Every source of change (the manager, the desktop thread, the tray, a second start) calls it.
#[derive(Clone)]
pub struct Waker {
    window: Arc<Mutex<Option<egui::Context>>>,
    loop_wake: SyncSender<()>,
    /// `--log`: told of each repaint asked of an open window.
    watch: Option<RenderWatch>,
}

/// The loop's end of a [`Waker`].
pub struct Wakes(Receiver<()>);

impl Waker {
    /// A waker and the loop's end of it.
    #[must_use]
    pub fn new() -> (Self, Wakes) {
        // One waiting wake is enough: the loop reads everything when it wakes.
        let (loop_wake, wakes) = sync_channel(1);
        (
            Self {
                window: Arc::new(Mutex::new(None)),
                loop_wake,
                watch: None,
            },
            Wakes(wakes),
        )
    }

    /// The waker telling `watch` of each repaint it asks of an open window (`--log`).
    #[must_use]
    pub fn with_watch(mut self, watch: Option<RenderWatch>) -> Self {
        self.watch = watch;
        self
    }

    /// Wakes the window and the loop. Never blocks.
    pub fn wake(&self) {
        if let Some(ctx) = &*self.window.lock().unwrap_or_else(PoisonError::into_inner) {
            ctx.request_repaint();
            if let Some(watch) = &self.watch {
                watch.requested();
            }
        }
        match self.loop_wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(()) | TrySendError::Disconnected(())) => {}
        }
    }

    /// [`Waker::wake`] as the manager's repaint callback.
    #[must_use]
    pub fn repaint(&self) -> Repaint {
        let waker = self.clone();
        Arc::new(move || waker.wake())
    }

    /// The window that is open now.
    pub fn attach(&self, ctx: &egui::Context) {
        *self.window.lock().unwrap_or_else(PoisonError::into_inner) = Some(ctx.clone());
    }

    /// The window closed.
    pub fn detach(&self) {
        *self.window.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Wakes {
    /// Sleeps until a wake, or `at_most`.
    pub fn wait(&self, at_most: Duration) {
        dc_api::ui_guard::may_block("the loop's wait for a wake");
        match self.0.recv_timeout(at_most) {
            Ok(()) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
    }
}

/// What ends a stretch with no window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// A window is wanted.
    Window,
    /// The app is to quit.
    Quit,
}

/// Runs the core with no window until a window is wanted or the app is to quit. Alerts, the
/// tray and its clicks all go on meanwhile.
pub fn between_windows(core: &mut AppCore, wakes: &Wakes, front: &Front) -> After {
    core.set_window_shown(false);
    loop {
        let outcome = core.tick();
        let mut next = None;
        for ask in core.take_window_asks() {
            next = Some(match ask {
                // Nothing can be shown beside the icon without a window's loop.
                WindowAsk::Open | WindowAsk::Batteries(_) => next.unwrap_or(After::Window),
                WindowAsk::Quit => After::Quit,
            });
        }
        if let Some(next) = next {
            return next;
        }
        // A second start waits for a window; with no tray to come back from, one is needed.
        if front.waiting() || core.needs_window() {
            return After::Window;
        }
        wakes.wait(outcome.repaint_after.unwrap_or(IDLE));
    }
}

/// Closes the links (rule D4) and returns once they are closed, or after the core's limit.
pub fn shut_down(core: &mut AppCore, wakes: &Wakes) {
    while core.begin_close() == CloseStep::Wait {
        // What a game, the dark screen or following lights changed goes back by the app's own steps, as it does
        // while a window draws: with none, nothing else takes them.
        core.tick();
        wakes.wait(CLOSING_POLL);
    }
}

/// The app from its start to its end: a window when `window_first`, then, each time a window
/// closes, either the stretch with no window or the end. `open` shows one window over the core
/// and returns when it closes.
///
/// # Errors
/// `open`'s error, after the links are closed.
pub fn run<E>(
    core: &mut AppCore,
    wakes: &Wakes,
    front: &Front,
    window_first: bool,
    mut open: impl FnMut(&mut AppCore) -> Result<(), E>,
) -> Result<(), E> {
    let mut window = window_first;
    loop {
        if window {
            if let Err(error) = open(core) {
                shut_down(core, wakes);
                return Err(error);
            }
            if !core.close_keeps_running() {
                shut_down(core, wakes);
                return Ok(());
            }
        }
        match between_windows(core, wakes, front) {
            After::Window => window = true,
            After::Quit => {
                shut_down(core, wakes);
                return Ok(());
            }
        }
    }
}
