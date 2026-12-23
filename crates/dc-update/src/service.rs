//! The engine on its own thread, and the handle a front end holds. No call here blocks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::{Changed, Engine, Status, Version};

/// The longest the thread sleeps, so a computer that slept still checks within the hour.
const NAP: Duration = Duration::from_secs(3600);
const QUEUE: usize = 16;

/// What a front end asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// "Check now".
    CheckNow,
    /// Download the newer version ("Update").
    Download,
    /// "Install and restart".
    Install,
    /// Open the release's page.
    OpenPage,
    /// The switch.
    SetAutomatic(bool),
    /// The notification for this version was shown.
    Told(Version),
}

/// The front end's handle.
pub struct Updater {
    commands: SyncSender<Command>,
    shared: Arc<Mutex<Status>>,
    cancel: Arc<AtomicBool>,
    seen: Status,
}

impl Updater {
    fn handle() -> (Self, Receiver<Command>) {
        let (commands, receiver) = sync_channel(QUEUE);
        let updater = Self {
            commands,
            shared: Arc::default(),
            cancel: Arc::default(),
            seen: Status::default(),
        };
        (updater, receiver)
    }

    /// Runs the engine `build` makes, on a new thread; `changed` is told after every change.
    ///
    /// # Errors
    /// When the thread cannot be started.
    pub fn start(
        build: impl FnOnce() -> Engine + Send + 'static,
        changed: Changed,
    ) -> std::io::Result<Self> {
        let (updater, commands) = Self::handle();
        let (shared, cancel) = (updater.shared.clone(), updater.cancel.clone());
        std::thread::Builder::new()
            .name("dc-update".to_owned())
            .spawn(move || {
                let mut engine = build();
                engine.attach(shared, cancel, changed);
                run(&mut engine, &commands);
            })?;
        Ok(updater)
    }

    /// Takes in the newest status. Returns whether it changed.
    pub fn poll(&mut self) -> bool {
        let now = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if *now == self.seen {
            return false;
        }
        self.seen.clone_from(&now);
        true
    }

    /// The status of the last [`poll`](Self::poll).
    #[must_use]
    pub fn status(&self) -> &Status {
        &self.seen
    }

    /// Asks the thread for `command`. Turning the switch off also stops a running download.
    pub fn send(&self, command: Command) {
        if command == Command::SetAutomatic(false) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        if self.commands.try_send(command).is_err() {
            tracing::warn!("an update request was dropped: the update thread is behind");
        }
    }
}

fn run(engine: &mut Engine, commands: &Receiver<Command>) {
    loop {
        let wait = engine.due_in().map_or(NAP, |due| due.min(NAP));
        match commands.recv_timeout(wait) {
            Ok(Command::CheckNow) => engine.check(),
            Ok(Command::Download) => engine.download(),
            Ok(Command::Install) => engine.install(),
            Ok(Command::OpenPage) => engine.open_page(),
            Ok(Command::SetAutomatic(on)) => engine.set_automatic(on),
            Ok(Command::Told(version)) => engine.told(version),
            Err(RecvTimeoutError::Timeout) => engine.tick(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// An updater with no thread, for front-end tests: the test sets the status and reads what was
/// asked.
#[cfg(feature = "fake")]
pub mod fake {
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Mutex, PoisonError};

    use super::{Command, Status, Updater};

    /// The test's end of a fake updater.
    pub struct Remote {
        shared: Arc<Mutex<Status>>,
        commands: Receiver<Command>,
    }

    impl Remote {
        /// What the front end reads at its next poll.
        pub fn set(&self, status: Status) {
            *self.shared.lock().unwrap_or_else(PoisonError::into_inner) = status;
        }

        /// What was asked since the last call.
        #[must_use]
        pub fn commands(&self) -> Vec<Command> {
            self.commands.try_iter().collect()
        }
    }

    /// An updater and its remote end.
    #[must_use]
    pub fn updater() -> (Updater, Remote) {
        let (updater, commands) = Updater::handle();
        let remote = Remote {
            shared: updater.shared.clone(),
            commands,
        };
        (updater, remote)
    }
}
