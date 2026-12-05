//! A desktop with no thread and no D-Bus, for front-end tests: the test sees every command and
//! makes up every event. Never shows anything on the machine running the tests.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

use crate::service::{COMMANDS, Command, Desktop, EVENTS, Event, Wake};

/// The test's end of a fake [`Desktop`].
pub struct Remote {
    commands: Receiver<Command>,
    events: SyncSender<Event>,
    wake: Option<Wake>,
}

/// A [`Desktop`] whose other end the test holds.
#[must_use]
pub fn desktop() -> (Desktop, Remote) {
    let (commands, inbox) = sync_channel(COMMANDS);
    let (outbox, events) = sync_channel(EVENTS);
    (
        Desktop::from_channels(commands, events),
        Remote {
            commands: inbox,
            events: outbox,
            wake: None,
        },
    )
}

impl Remote {
    /// Calls `wake` after every event, as the real desktop thread does.
    #[must_use]
    pub fn with_wake(mut self, wake: Wake) -> Self {
        self.wake = Some(wake);
        self
    }

    /// The commands sent since the last call, oldest first.
    pub fn commands(&self) -> Vec<Command> {
        let mut out = Vec::new();
        loop {
            match self.commands.try_recv() {
                Ok(command) => out.push(command),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return out,
            }
        }
    }

    /// Sends `event` to the app. `false` when the queue is full or the app has gone.
    pub fn emit(&self, event: Event) -> bool {
        let sent = self.events.try_send(event).is_ok();
        if sent && let Some(wake) = &self.wake {
            wake();
        }
        sent
    }
}
