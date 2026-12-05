//! A desktop with no thread and no D-Bus, for front-end tests: the test sees every command and
//! makes up every event. Never shows anything on the machine running the tests.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

use crate::service::{COMMANDS, Command, Desktop, EVENTS, Event};

/// The test's end of a fake [`Desktop`].
pub struct Remote {
    commands: Receiver<Command>,
    events: SyncSender<Event>,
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
        },
    )
}

impl Remote {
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
        self.events.try_send(event).is_ok()
    }
}
