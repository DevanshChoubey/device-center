//! Orders about what not every device has: settings of a kind of their own ([`super::extras`]) and what can only be sent
//! ([`super::unread`]).

use dc_core::{DeviceId, Timestamp};

use super::extras::Wish;
use super::{Extra, Lights, Picture, Sending, SentNote, Shared, Worker};
use crate::ticket::Completer;
use crate::{ApiError, WriteOutcome};

pub(super) enum More {
    ReadExtras {
        id: DeviceId,
        done: Completer<()>,
    },
    SetExtra {
        id: DeviceId,
        which: Extra,
        wish: Wish,
        done: Completer<WriteOutcome>,
    },
    /// To the computer at this place.
    Leave {
        id: DeviceId,
        to: u8,
        done: Completer<()>,
    },
    Send {
        id: DeviceId,
        what: Sending,
        done: Completer<SentNote>,
    },
    /// Its screen is to show this for so many minutes; `None`: its own again.
    Screen {
        id: DeviceId,
        picture: Option<(Picture, u16)>,
        done: Completer<Timestamp>,
    },
    /// Its lights are to show this.
    Tell {
        id: DeviceId,
        lights: Lights,
        done: Completer<Timestamp>,
    },
}

impl More {
    /// It could not be handed to the thread.
    pub(super) fn refuse(self, shared: &Shared) {
        let error = ApiError::TooManyRequests;
        match self {
            Self::ReadExtras { done, .. } => done.complete(Err(error)),
            Self::SetExtra { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Leave { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Send { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Screen { id, done, .. } | Self::Tell { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
        }
    }
}

impl Worker {
    pub(super) fn serve_more(&mut self, more: More) {
        match more {
            More::ReadExtras { id, done } => done.complete(self.read_extras(id)),
            More::SetExtra {
                id,
                which,
                wish,
                done,
            } => {
                let end = self.set_extra(id, which, wish);
                // Before the answer, which may bring the next change at once.
                self.shared.changing().remove(&id);
                done.complete(end);
            }
            More::Leave { id, to, done } => {
                let end = self.leave(id, to);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
            More::Send { id, what, done } => {
                let end = self.send_unread(id, what);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
            More::Screen { id, picture, done } => {
                let end = self.serve_screen(id, picture);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
            More::Tell { id, lights, done } => {
                let end = self.tell_lights(id, lights);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
        }
    }
}
