//! The desktop thread: every call that can block runs here, never on the app's UI thread.
//!
//! The app sends [`Command`]s and reads [`Event`]s; both channels are bounded. The app's `wake`
//! is called after every event, so a window, or the loop that runs while no window is open, looks
//! at once.

use std::sync::Arc;
use std::sync::mpsc::{
    Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError, sync_channel,
};
use std::time::Duration;

use dc_core::DeviceId;

use crate::DesktopError;
use crate::codec::{CodecReading, Codecs, Offer};
use crate::login::{LoginItem, LoginState};
use crate::mic::{MicReading, Microphones};
use crate::notify::{Notice, Notifier};
use crate::output::{Output, Outputs};
use crate::player::{PauseReport, PlayerToken, Players, ResumeReport, Touched};
use crate::shortcuts::{
    ShortcutBackend, ShortcutError, ShortcutEvent, ShortcutRequest, ShortcutSink,
};
use crate::soundfix::service::{Answer, Ask, SoundFix};
use crate::tray::{EventSink, TrayBackend, TrayEvent, TrayModel};

/// How many commands may wait for the desktop thread.
pub const COMMANDS: usize = 32;
/// How many events may wait for the app.
pub const EVENTS: usize = 64;
/// At most this many events are taken in one [`Desktop::poll`].
const EVENTS_PER_POLL: usize = EVENTS;
/// While players paused for the app are watched, the thread looks at what they report this often.
const PLAYERS_EVERY: Duration = Duration::from_millis(250);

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
    /// Something of the media players.
    Players(PlayerCommand),
    /// Something of the headset microphone.
    Mic(MicCommand),
    /// Change the global shortcuts. Answered with [`Event::Shortcuts`].
    Shortcuts(ShortcutRequest),
    /// Read what this computer plays sound to. Answered with [`Event::Output`].
    Output {
        /// The app's number for this request, given back with the answer.
        request: u64,
    },
    /// Something of the headset codecs.
    Codec(CodecCommand),
    /// Sound correction: read it, turn it on or off, choose a profile. Answered with
    /// [`Event::SoundFix`].
    SoundFix(Ask),
}

/// What the app asks of the headset codecs. Each is answered with [`Event::Codec`]: the sound
/// system's reading, after the switch read back for a switch. A switch that fails is followed by
/// a fresh reading (`request: None`), so the app shows the codec the headset is on after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecCommand {
    /// Read the codecs.
    Read,
    /// Switch the music of a headset to a codec.
    Switch {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The headset.
        device: DeviceId,
        /// The codec.
        to: Offer,
    },
}

/// What the app asks of the headset microphone. Each is answered with [`Event::Mic`]: the
/// sound system's reading, after the change read back for a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicCommand {
    /// Read the microphones.
    Read,
    /// Mute or unmute the microphone of a headset.
    SetMute {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The headset.
        device: DeviceId,
        /// Muted or not.
        mute: bool,
    },
    /// Turn Keep music quality on or off.
    SetKeep {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// On or off.
        keep: bool,
    },
}

/// What the app asks of the media players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerCommand {
    /// Ask whether players can be paused on this system. Answered with [`Event::Players`].
    Probe,
    /// Pause every player that plays. Answered with [`Event::Paused`]; each player it paused is
    /// then watched, and reported with [`Event::PlayerTouched`] once someone uses it.
    Pause {
        /// The app's number for this request, given back with the answer.
        request: u64,
    },
    /// Play these again, each only if it is still paused and nobody used it since. Answered with
    /// [`Event::Resumed`].
    Resume {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The players, from an [`Event::Paused`].
        players: Vec<PlayerToken>,
    },
    /// Stop watching these players: the app will not resume them.
    Forget(Vec<PlayerToken>),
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
    /// Whether players can be paused here, after a [`PlayerCommand::Probe`].
    Players(Result<(), DesktopError>),
    /// How a [`PlayerCommand::Pause`] went.
    Paused {
        /// The request's number.
        request: u64,
        /// The players paused (read back) and how many stayed playing, or why none could be.
        result: Result<PauseReport, DesktopError>,
    },
    /// How a [`PlayerCommand::Resume`] went.
    Resumed {
        /// The request's number.
        request: u64,
        /// How many played again.
        result: Result<ResumeReport, DesktopError>,
    },
    /// Someone used a player paused for the app (played, stopped or quit it): do not resume it.
    PlayerTouched(PlayerToken),
    /// The headset microphone, after a [`Command::Mic`].
    Mic {
        /// The write's number; `None` for a [`MicCommand::Read`].
        request: Option<u64>,
        /// The reading (confirming the change, for a write), or why there is none.
        result: Result<MicReading, DesktopError>,
    },
    /// The global shortcuts: started, a change answered, or a press. A [`ShortcutEvent::Ready`]
    /// comes once, when the thread starts.
    Shortcuts(ShortcutEvent),
    /// What this computer plays sound to, after a [`Command::Output`].
    Output {
        /// The request's number.
        request: u64,
        /// The output, or why it could not be read.
        result: Result<Output, DesktopError>,
    },
    /// Sound correction, after a [`Command::SoundFix`].
    SoundFix(Box<Answer>),
    /// The headset codecs, after a [`Command::Codec`].
    Codec {
        /// The switch's number; `None` for a reading.
        request: Option<u64>,
        /// The reading (confirming the switch, for a switch), or why there is none.
        result: Result<CodecReading, DesktopError>,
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
    /// The media players.
    pub players: Option<Box<dyn Players>>,
    /// The headset microphone.
    pub mics: Option<Box<dyn Microphones>>,
    /// The global shortcuts.
    pub shortcuts: Option<Box<dyn ShortcutBackend>>,
    /// What this computer plays sound to.
    pub outputs: Option<Box<dyn Outputs>>,
    /// The headset codecs.
    pub codecs: Option<Box<dyn Codecs>>,
    /// Sound correction. It runs on a thread of its own: starting a filter takes seconds.
    pub soundfix: Option<SoundFix>,
}

impl Backends {
    /// This system's backends, with the `login` item and `tray` the caller built (so nothing here
    /// reads the environment, and the tray of Windows and macOS can be a [`TrayProxy`] to the
    /// app's main thread). Notifications: the session bus's service on Linux, toasts on Windows,
    /// `osascript` on macOS. Players: MPRIS on Linux, the media sessions on Windows, none on
    /// macOS. The headset microphone: `mics`, from [`crate::mic::for_this_system`]; the headset
    /// codecs: `codecs`, from [`crate::codec::for_this_system`]. Connecting to
    /// the bus may take a moment: give this to [`Desktop::start`], which calls it on the desktop
    /// thread.
    ///
    /// [`TrayProxy`]: crate::tray::TrayProxy
    #[must_use]
    pub fn system(
        login: Option<Box<dyn LoginItem>>,
        tray: Box<dyn TrayBackend>,
        mics: Option<Box<dyn Microphones>>,
        codecs: Option<Box<dyn Codecs>>,
    ) -> Self {
        Self {
            notifier: Some(system_notifier()),
            login,
            tray: Some(tray),
            players: crate::player::for_this_system(),
            mics,
            shortcuts: None,
            outputs: None,
            codecs,
            soundfix: None,
        }
    }

    /// With sound correction (from [`crate::soundfix::service::for_this_system`]).
    #[must_use]
    pub fn with_soundfix(mut self, soundfix: Option<SoundFix>) -> Self {
        self.soundfix = soundfix;
        self
    }

    /// With these global shortcuts (from [`crate::shortcuts::for_this_system`]).
    #[must_use]
    pub fn with_shortcuts(mut self, shortcuts: Option<Box<dyn ShortcutBackend>>) -> Self {
        self.shortcuts = shortcuts;
        self
    }

    /// With this way to read the default output (from [`crate::output::for_this_system`]).
    #[must_use]
    pub fn with_outputs(mut self, outputs: Option<Box<dyn Outputs>>) -> Self {
        self.outputs = outputs;
        self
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
    let icon = std::env::current_exe()
        .ok()
        .map(|program| program.with_file_name(crate::notify::app_id::ICON_FILE))
        .filter(|icon| icon.is_file());
    Box::new(crate::notify::ToastNotifier::new(icon))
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
    start(&mut backends, outbox, wake, &emit);
    let soundfix = backends
        .soundfix
        .take()
        .and_then(|s| s.spawn(soundfix_sink(outbox.clone(), Arc::clone(wake))));
    let sink = tray_sink(outbox.clone(), Arc::clone(wake));
    let mut tray_started = false;
    let mut touched = Touched::default();
    loop {
        // Watched players are looked at between commands; otherwise the thread sleeps until one.
        let next = if touched.watching() {
            inbox.recv_timeout(PLAYERS_EVERY)
        } else {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        if let Some(players) = backends.players.as_mut() {
            for player in touched.observe(&players.observe()) {
                emit(Event::PlayerTouched(player));
            }
        }
        let command = match next {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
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
            Command::Players(command) => {
                player_command(
                    backends.players.as_deref_mut(),
                    &mut touched,
                    command,
                    &emit,
                );
            }
            Command::Mic(command) => emit(mic_command(backends.mics.as_deref_mut(), command)),
            Command::Shortcuts(request) => shortcut_command(&mut backends, request, &emit),
            Command::Output { request } => emit(Event::Output {
                request,
                result: read_output(&mut backends),
            }),
            Command::Codec(command) => {
                codec_command(backends.codecs.as_deref_mut(), command, &emit);
            }
            Command::SoundFix(ask) => soundfix_command(soundfix.as_ref(), ask, &emit),
        }
    }
    stop(&mut backends);
}

/// What the thread reports as it starts: the notifier and open at login; and the shortcuts start,
/// reporting on their own.
fn start(backends: &mut Backends, outbox: &SyncSender<Event>, wake: &Wake, emit: &impl Fn(Event)) {
    emit(Event::Notifier(
        backends
            .notifier
            .as_ref()
            .map_or(Err(DesktopError::NotOnThisSystem), |n| n.probe()),
    ));
    emit(login_event(backends.login.as_deref(), None));
    // Without a backend nothing is reported here; a request is answered "not on this system".
    if let Some(shortcuts) = backends.shortcuts.as_mut() {
        shortcuts.start(shortcut_sink(outbox.clone(), Arc::clone(wake)));
    }
}

/// What the app quitting takes away: the tray icon and the shortcuts.
fn stop(backends: &mut Backends) {
    if let Some(tray) = backends.tray.as_mut() {
        tray.stop();
    }
    if let Some(shortcuts) = backends.shortcuts.as_mut() {
        shortcuts.stop();
    }
}

/// What this computer plays sound to (none: "not on this system").
fn read_output(backends: &mut Backends) -> Result<Output, DesktopError> {
    backends
        .outputs
        .as_mut()
        .map_or(Err(DesktopError::NotOnThisSystem), |o| o.read())
}

/// Runs a [`PlayerCommand`] on `players` (none: "not on this system").
fn player_command(
    players: Option<&mut (dyn Players + 'static)>,
    touched: &mut Touched,
    command: PlayerCommand,
    emit: &impl Fn(Event),
) {
    let Some(players) = players else {
        let none = DesktopError::NotOnThisSystem;
        match command {
            PlayerCommand::Probe => emit(Event::Players(Err(none))),
            PlayerCommand::Pause { request } => emit(Event::Paused {
                request,
                result: Err(none),
            }),
            PlayerCommand::Resume { request, .. } => emit(Event::Resumed {
                request,
                result: Err(none),
            }),
            PlayerCommand::Forget(_) => {}
        }
        return;
    };
    match command {
        PlayerCommand::Probe => emit(Event::Players(players.probe())),
        PlayerCommand::Pause { request } => {
            let result = players.pause_playing();
            if let Ok(report) = &result {
                touched.paused(&report.paused);
            }
            emit(Event::Paused { request, result });
        }
        PlayerCommand::Resume {
            request,
            players: asked,
        } => {
            // Only players nobody used since (what they reported was looked at just before this
            // command): one reported used meanwhile is left alone.
            let untouched: Vec<PlayerToken> = asked
                .iter()
                .copied()
                .filter(|p| touched.is_watched(*p))
                .collect();
            touched.forget(&asked);
            let left_alone = asked.len().saturating_sub(untouched.len());
            let result = players.resume(&untouched).map(|mut report| {
                report.skipped = report.skipped.saturating_add(left_alone);
                report
            });
            emit(Event::Resumed { request, result });
        }
        PlayerCommand::Forget(asked) => touched.forget(&asked),
    }
}

/// Hands a [`ShortcutRequest`] to the backend (none: answered "not on this system").
fn shortcut_command(backends: &mut Backends, request: ShortcutRequest, emit: &impl Fn(Event)) {
    match backends.shortcuts.as_mut() {
        Some(shortcuts) => shortcuts.ask(request),
        None => emit(Event::Shortcuts(ShortcutEvent::Answer {
            request: request.request(),
            result: Err(ShortcutError::Desktop(DesktopError::NotOnThisSystem)),
        })),
    }
}

/// Runs a [`MicCommand`] on `mics` (none: "not on this system").
fn mic_command(mics: Option<&mut (dyn Microphones + 'static)>, command: MicCommand) -> Event {
    let (request, result) = match (mics, command) {
        (None, MicCommand::Read) => (None, Err(DesktopError::NotOnThisSystem)),
        (None, MicCommand::SetMute { request, .. } | MicCommand::SetKeep { request, .. }) => {
            (Some(request), Err(DesktopError::NotOnThisSystem))
        }
        (Some(mics), MicCommand::Read) => (None, mics.read()),
        (
            Some(mics),
            MicCommand::SetMute {
                request,
                device,
                mute,
            },
        ) => (Some(request), mics.set_mute(device, mute)),
        (Some(mics), MicCommand::SetKeep { request, keep }) => (Some(request), mics.set_keep(keep)),
    };
    if let Err(error) = &result {
        tracing::debug!(%error, "the headset microphone was not read or changed");
    }
    Event::Mic { request, result }
}

/// Runs a [`CodecCommand`] on `codecs` (none: "not on this system"). A failed switch is followed
/// by a fresh reading.
fn codec_command(
    codecs: Option<&mut (dyn Codecs + 'static)>,
    command: CodecCommand,
    emit: &impl Fn(Event),
) {
    let Some(codecs) = codecs else {
        let request = match command {
            CodecCommand::Read => None,
            CodecCommand::Switch { request, .. } => Some(request),
        };
        emit(Event::Codec {
            request,
            result: Err(DesktopError::NotOnThisSystem),
        });
        return;
    };
    match command {
        CodecCommand::Read => emit(Event::Codec {
            request: None,
            result: codecs.read(),
        }),
        CodecCommand::Switch {
            request,
            device,
            to,
        } => {
            let result = codecs.switch(device, &to);
            let failed = result.is_err();
            if let Err(error) = &result {
                tracing::debug!(%error, "the headset codec was not switched");
            }
            emit(Event::Codec {
                request: Some(request),
                result,
            });
            if failed {
                emit(Event::Codec {
                    request: None,
                    result: codecs.read(),
                });
            }
        }
    }
}

/// Hands an [`Ask`] to sound correction's thread. With none, or one that is full or gone, the
/// answer says so at once.
fn soundfix_command(soundfix: Option<&SyncSender<Ask>>, ask: Ask, emit: &impl Fn(Event)) {
    let (ask, error) = match soundfix.map(|s| s.try_send(ask.clone())) {
        Some(Ok(())) => return,
        Some(Err(_)) => (ask, DesktopError::Refused("busy".to_owned())),
        None => (ask, DesktopError::NotOnThisSystem),
    };
    emit(Event::SoundFix(Box::new(Answer::unread(&ask, error))));
}

/// Sound correction answers from its own thread.
fn soundfix_sink(outbox: SyncSender<Event>, wake: Wake) -> crate::soundfix::service::Sink {
    Arc::new(move |answer| {
        if outbox.send(Event::SoundFix(Box::new(answer))).is_ok() {
            wake();
        }
    })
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

/// Shortcut events arrive on the backend's threads. A press that finds the queue full is
/// dropped rather than blocking (it may come from the main thread); an answer waits for room, so
/// the app always hears it.
fn shortcut_sink(outbox: SyncSender<Event>, wake: Wake) -> ShortcutSink {
    Arc::new(move |event| {
        let sent = match event {
            ShortcutEvent::Pressed(_) | ShortcutEvent::ActionPressed(_) => {
                match outbox.try_send(Event::Shortcuts(event)) {
                    Ok(()) => true,
                    Err(TrySendError::Full(_)) => {
                        tracing::warn!("a shortcut press was dropped: the app is behind");
                        false
                    }
                    Err(TrySendError::Disconnected(_)) => false,
                }
            }
            ShortcutEvent::Ready(_) | ShortcutEvent::Answer { .. } | ShortcutEvent::Changed(_) => {
                outbox.send(Event::Shortcuts(event)).is_ok()
            }
        };
        if sent {
            wake();
        }
    })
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
