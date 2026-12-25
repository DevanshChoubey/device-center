//! Which program is in front, for switching scenes by it (`dc_api::scenes`).
//!
//! Only while the person has turned it on: nothing is asked of the system before [`Front::start`] or after it is
//! dropped. What is reported is the name of the program, never a window's title. Only the newest name is held, until
//! it is taken once; it is never logged or stored.
//!
//! - Linux, X11: `_NET_ACTIVE_WINDOW` and `WM_CLASS` (the EWMH and ICCCM).
//! - Linux, Wayland with `zwlr_foreign_toplevel_manager_v1` (Sway, Hyprland, river, Wayfire, labwc, niri): the
//!   toplevel whose state is `activated`, by its `app_id`.
//! - Linux, Plasma on Wayland: a script of a few lines that `KWin` runs while this does (its `Scripting` interface).
//! - Windows: `EVENT_SYSTEM_FOREGROUND` (`SetWinEventHook`), by the file name of the program.
//! - macOS: `NSWorkspace`'s frontmost application, by the name of its bundle.
//!
//! GNOME on Wayland tells no program which one is in front, and there is no portal for it: [`NotPossible::Gnome`].

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(target_os = "linux")]
mod kwin;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod wlr;
#[cfg(target_os = "linux")]
mod x11;

/// Why this desktop does not say which program is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotPossible {
    /// GNOME on Wayland.
    Gnome,
    /// Another desktop on Wayland without a way that is known here.
    Desktop,
    /// The app is in a Flatpak sandbox, and this would need one more permission.
    Sandbox,
}

/// How the watch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontState {
    /// The system has not answered yet.
    Starting,
    /// It says which program is in front.
    Watching,
    /// It never will.
    NotPossible(NotPossible),
    /// It did not answer, or stopped.
    Failed,
}

/// The longest name that is taken, in bytes: what a window calls itself is up to its program.
const MAX_NAME: usize = 256;

struct Slot {
    state: FrontState,
    newest: Option<String>,
}

/// Where a backend puts what it sees.
#[derive(Clone)]
pub(crate) struct Sink {
    slot: Arc<Mutex<Slot>>,
    changed: Arc<dyn Fn() + Send + Sync>,
}

impl Sink {
    fn state(&self, state: FrontState) {
        self.slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .state = state;
        (self.changed)();
    }

    /// `name` is in front. A window without a name of its own says nothing.
    fn program(&self, name: &str) {
        let name = name.trim();
        if name.is_empty() || name.len() > MAX_NAME {
            return;
        }
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.newest = Some(name.to_owned());
        drop(slot);
        (self.changed)();
    }
}

/// Watches the program in front until it is dropped.
pub struct Front {
    slot: Arc<Mutex<Slot>>,
    /// Ends the watch when it is dropped; none for a test's.
    _watch: Option<Watch>,
}

impl fmt::Debug for Front {
    // Not the name: it could end in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Front")
            .field("state", &self.state())
            .finish_non_exhaustive()
    }
}

#[cfg(target_os = "macos")]
use dc_desktop_macos::front::Watch;
#[cfg(target_os = "linux")]
use linux::Watch;
#[cfg(windows)]
type Watch = dc_desktop_windows::front::Watch;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
type Watch = ();

/// Why this desktop never says which program is in front, where that is known without asking it: GNOME on Wayland.
#[must_use]
pub fn not_possible_here() -> Option<NotPossible> {
    #[cfg(target_os = "linux")]
    return linux::not_possible_here();
    #[cfg(not(target_os = "linux"))]
    None
}

impl Front {
    /// Starts watching; `changed` is called, on another thread or this one, whenever there is something to look at.
    /// It must not block. Call it on the app's main thread (macOS needs that).
    #[must_use]
    pub fn start(changed: Arc<dyn Fn() + Send + Sync>) -> Self {
        let slot = Arc::new(Mutex::new(Slot {
            state: FrontState::Starting,
            newest: None,
        }));
        let sink = Sink {
            slot: Arc::clone(&slot),
            changed,
        };
        Self {
            slot,
            _watch: watch(&sink),
        }
    }

    /// How it stands.
    #[must_use]
    pub fn state(&self) -> FrontState {
        self.slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .state
    }

    /// The program that came to the front since the last call, given out once.
    #[must_use]
    pub fn take(&self) -> Option<String> {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.newest.take()
    }
}

/// A watch whose programs a test names.
#[cfg(feature = "fake")]
#[derive(Clone)]
pub struct FakeFront(Sink);

#[cfg(feature = "fake")]
impl fmt::Debug for FakeFront {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeFront").finish_non_exhaustive()
    }
}

#[cfg(feature = "fake")]
impl FakeFront {
    /// It, and the watch it feeds.
    #[must_use]
    pub fn new() -> (Self, Front) {
        let slot = Arc::new(Mutex::new(Slot {
            state: FrontState::Watching,
            newest: None,
        }));
        let sink = Sink {
            slot: Arc::clone(&slot),
            changed: Arc::new(|| {}),
        };
        (Self(sink), Front { slot, _watch: None })
    }

    /// `name` comes to the front.
    pub fn program(&self, name: &str) {
        self.0.program(name);
    }

    /// The watch stands like this now.
    pub fn state(&self, state: FrontState) {
        self.0.state(state);
    }
}

#[cfg(target_os = "linux")]
fn watch(sink: &Sink) -> Option<Watch> {
    linux::watch(sink)
}

#[cfg(any(windows, target_os = "macos"))]
fn watch(sink: &Sink) -> Option<Watch> {
    let programs = sink.clone();
    let started = Watch::start(Box::new(move |name| programs.program(name)));
    sink.state(if started.is_ok() {
        FrontState::Watching
    } else {
        FrontState::Failed
    });
    started.ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn watch(sink: &Sink) -> Option<Watch> {
    sink.state(FrontState::NotPossible(NotPossible::Desktop));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sink() -> (Sink, Front) {
        let slot = Arc::new(Mutex::new(Slot {
            state: FrontState::Starting,
            newest: None,
        }));
        let sink = Sink {
            slot: Arc::clone(&slot),
            changed: Arc::new(|| {}),
        };
        (sink, Front { slot, _watch: None })
    }

    #[test]
    fn only_the_newest_name_is_held_and_given_out_once() {
        let (sink, front) = sink();
        sink.program("quake");
        sink.program("blender");
        assert_eq!(front.take().as_deref(), Some("blender"));
        assert_eq!(front.take(), None);
    }

    #[test]
    fn a_window_without_a_name_or_with_an_endless_one_says_nothing() {
        let (sink, front) = sink();
        sink.program("quake");
        sink.program("  ");
        sink.program(&"x".repeat(MAX_NAME + 1));
        assert_eq!(front.take().as_deref(), Some("quake"));
    }

    #[test]
    fn a_name_is_never_in_what_is_logged() {
        let (sink, front) = sink();
        sink.program("quake");
        assert!(!format!("{front:?}").contains("quake"));
    }
}
