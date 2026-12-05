//! The desktop thread: every call that can block runs here, never on the app's UI thread.
//!
//! The app sends [`Command`]s and reads [`Event`]s; both channels are bounded. The app's `wake`
//! is called after every event, so a window, or the loop that runs while no window is open, looks
//! at once.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};

use crate::DesktopError;
use crate::login::{LoginItem, LoginState};
use crate::notify::{Notice, Notifier};
use crate::tray::{EventSink, TrayBackend, TrayEvent, TrayModel};

/// How many commands may wait for the desktop thread.
pub const COMMANDS: usize = 32;
/// How many events may wait for the app.
pub const EVENTS: usize = 64;
/// At most this many events are taken in one [`Desktop::poll`].
const EVENTS_PER_POLL: usize = EVENTS;

/// Called after every event, from the desktop thread or the tray's: must not block.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What the app asks of the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Show a notification. Answered with [`Event::Notified`].
    Notify(Notice),
    /// Show the tray icon with this menu, or replace what it shows. The first one starts it,
    /// answered with [`Event::Tray`].
    ShowTray(TrayModel),
    /// Take the tray icon away.
    HideTray,
    /// Turn opening at login on or off. Answered with [`Event::Login`], read back after the change.
    SetLogin(bool),
}

/// Whether the tray icon is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayStatus {
    /// It is shown.
    Shown,
    /// It could not be shown.
    Failed(DesktopError),
    /// It was taken away.
    Hidden,
}

/// What the desktop answers, or reports by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Whether the desktop has a notification service; sent once, when the thread starts.
    Notifier(Result<(), DesktopError>),
    /// How a [`Command::Notify`] went.
    Notified(Result<(), DesktopError>),
    /// Whether the tray icon is shown, after a [`Command::ShowTray`] that started it or a
    /// [`Command::HideTray`].
    Tray(TrayStatus),
    /// Something happened at the tray icon.
    TrayEvent(TrayEvent),
    /// Opening at login, read back: once when the thread starts (`asked: None`), and after each
    /// [`Command::SetLogin`] (`asked: Some(on)`, with the error of the change if it failed).
    Login {
        /// What was asked for, if anything.
        asked: Option<bool>,
        /// The change's own error, if it failed.
        change: Result<(), DesktopError>,
        /// What the system reports now.
        read: Result<LoginState, DesktopError>,
    },
}

/// The backends of one desktop. `None` is "not on this system".
#[derive(Default)]
pub struct Backends {
    /// Notifications.
    pub notifier: Option<Box<dyn Notifier>>,
    /// Open at login.
    pub login: Option<Box<dyn LoginItem>>,
    /// The tray icon.
    pub tray: Option<Box<dyn TrayBackend>>,
}

impl Backends {
    /// This system's backends, with the `login` item and `tray` the caller built (so nothing here
    /// reads the environment, and the tray of Windows and macOS can be a [`TrayProxy`] to the
    /// app's main thread). Notifications: the session bus's service on Linux, toasts on Windows,
    /// `osascript` on macOS. Connecting to the bus may take a moment: give this to
    /// [`Desktop::start`], which calls it on the desktop thread.
    ///
    /// [`TrayProxy`]: crate::tray::TrayProxy
    #[must_use]
    pub fn system(login: Option<Box<dyn LoginItem>>, tray: Box<dyn TrayBackend>) -> Self {
        Self {
            notifier: Some(system_notifier()),
            login,
            tray: Some(tray),
        }
    }
}

#[cfg(target_os = "linux")]
fn system_notifier() -> Box<dyn Notifier> {
    match crate::notify::DbusNotifier::connect() {
        Ok(notifier) => Box::new(notifier),
        Err(error) => Box::new(crate::notify::Unavailable(error)),
    }
}

#[cfg(windows)]
fn system_notifier() -> Box<dyn Notifier> {
    Box::new(crate::notify::ToastNotifier)
}

#[cfg(target_os = "macos")]
fn system_notifier() -> Box<dyn Notifier> {
    Box::new(crate::notify::ScriptNotifier)
}

/// The app's end of the desktop thread.
pub struct Desktop {
    commands: Option<SyncSender<Command>>,
    events: Option<Receiver<Event>>,
}

impl Desktop {
    /// No desktop: nothing is sent, nothing comes back. Every part is "not on this system".
    #[must_use]
    pub fn none() -> Self {
        Self {
            commands: None,
            events: None,
        }
    }

    /// Starts the desktop thread over the backends `build` makes there (connecting to the bus
    /// can take a moment, so it is not done on the caller's thread). Returns at once; the thread
    /// first reports whether there is a notification service and whether the app opens at login.
    #[must_use]
    pub fn start(build: impl FnOnce() -> Backends + Send + 'static, wake: Wake) -> Self {
        let (commands, inbox) = sync_channel(COMMANDS);
        let (outbox, events) = sync_channel(EVENTS);
        let spawned = std::thread::Builder::new()
            .name("dc-desktop".to_owned())
            .spawn(move || run(build(), &inbox, &outbox, &wake));
        match spawned {
            Ok(_) => Self {
                commands: Some(commands),
                events: Some(events),
            },
            Err(error) => {
                tracing::warn!(%error, "the desktop thread did not start");
                Self::none()
            }
        }
    }

    /// The two ends a test holds instead of a thread.
    #[cfg(feature = "fake")]
    pub(crate) fn from_channels(commands: SyncSender<Command>, events: Receiver<Event>) -> Self {
        Self {
            commands: Some(commands),
            events: Some(events),
        }
    }

    /// Whether there is a desktop thread at all.
    #[must_use]
    pub fn present(&self) -> bool {
        self.commands.is_some()
    }

    /// Sends `command` without waiting. `false` when there is no desktop, or its queue is full.
    pub fn send(&self, command: Command) -> bool {
        let Some(commands) = &self.commands else {
            return false;
        };
        match commands.try_send(command) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                tracing::warn!("the desktop thread is behind; a command waits for the next tick");
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// The events since the last call, oldest first. Never blocks.
    pub fn poll(&self) -> Vec<Event> {
        let Some(events) = &self.events else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while out.len() < EVENTS_PER_POLL {
            match events.try_recv() {
                Ok(event) => out.push(event),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        out
    }
}

fn run(mut backends: Backends, inbox: &Receiver<Command>, outbox: &SyncSender<Event>, wake: &Wake) {
    let emit = |event: Event| {
        // Blocking is fine here, on the desktop thread: the app drains on every wake. It fails
        // only once the app has gone.
        if outbox.send(event).is_ok() {
            wake();
        }
    };
    emit(Event::Notifier(
        backends
            .notifier
            .as_ref()
            .map_or(Err(DesktopError::NotOnThisSystem), |n| n.probe()),
    ));
    emit(login_event(backends.login.as_deref(), None));
    let sink = tray_sink(outbox.clone(), Arc::clone(wake));
    let mut tray_started = false;
    while let Ok(command) = inbox.recv() {
        match command {
            Command::Notify(notice) => emit(Event::Notified(
                backends
                    .notifier
                    .as_ref()
                    .map_or(Err(DesktopError::NotOnThisSystem), |n| n.notify(&notice)),
            )),
            Command::ShowTray(model) => match backends.tray.as_mut() {
                None => emit(Event::Tray(TrayStatus::Failed(
                    DesktopError::NotOnThisSystem,
                ))),
                Some(tray) if tray_started => tray.show(model),
                Some(tray) => {
                    let status = match tray.start(model, Arc::clone(&sink)) {
                        Ok(()) => TrayStatus::Shown,
                        Err(error) => TrayStatus::Failed(error),
                    };
                    tray_started = status == TrayStatus::Shown;
                    emit(Event::Tray(status));
                }
            },
            Command::HideTray => {
                if let Some(tray) = backends.tray.as_mut() {
                    tray.stop();
                }
                tray_started = false;
                emit(Event::Tray(TrayStatus::Hidden));
            }
            Command::SetLogin(on) => emit(login_event(backends.login.as_deref(), Some(on))),
        }
    }
    if let Some(tray) = backends.tray.as_mut() {
        tray.stop();
    }
}

/// Makes the change, if one was asked for, then reads the state back.
fn login_event(login: Option<&dyn LoginItem>, asked: Option<bool>) -> Event {
    let Some(login) = login else {
        return Event::Login {
            asked,
            change: asked.map_or(Ok(()), |_| Err(DesktopError::NotOnThisSystem)),
            read: Err(DesktopError::NotOnThisSystem),
        };
    };
    let change = asked.map_or(Ok(()), |on| login.set(on));
    Event::Login {
        asked,
        change,
        read: login.read(),
    }
}

/// Tray clicks arrive on the tray's own thread. A click that finds the queue full is dropped
/// rather than blocking that thread.
fn tray_sink(outbox: SyncSender<Event>, wake: Wake) -> EventSink {
    Arc::new(
        move |event| match outbox.try_send(Event::TrayEvent(event)) {
            Ok(()) => wake(),
            Err(TrySendError::Full(_)) => {
                tracing::warn!("a tray click was dropped: the app is behind");
            }
            Err(TrySendError::Disconnected(_)) => {}
        },
    )
}

#[cfg(test)]
mod tests;
