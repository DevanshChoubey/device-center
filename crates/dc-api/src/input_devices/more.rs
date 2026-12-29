//! Orders about what not every device has: settings of a kind of their own ([`super::extras`]) and what can only be sent
//! ([`super::unread`]).

use dc_core::{DeviceId, Timestamp};

use super::extras::Wish;
use super::key_colours::Paint;
use super::{Extra, Lights, Painted, Sending, SentNote, Shared, Worker};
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
    Preview(Box<super::screen::Request>),
    Release {
        id: DeviceId,
        done: Completer<()>,
    },
    /// Its lights are to show this.
    Tell {
        id: DeviceId,
        lights: Lights,
        done: Completer<Timestamp>,
    },
    ReadKeyColours {
        id: DeviceId,
        done: Completer<()>,
    },
    /// The colours of its keys, or whether it shows them.
    Paint {
        id: DeviceId,
        paint: Paint,
        done: Completer<Painted>,
    },
}

impl More {
    /// It could not be handed to the thread.
    pub(super) fn refuse(self, shared: &Shared) {
        let error = ApiError::TooManyRequests;
        match self {
            Self::ReadExtras { done, .. } | Self::ReadKeyColours { done, .. } => {
                done.complete(Err(error));
            }
            Self::Paint { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::SetExtra { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Preview(request) => request.refuse(shared, error),
            Self::Release { id, done } | Self::Leave { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Send { id, done, .. } => {
                shared.changing().remove(&id);
                done.complete(Err(error));
            }
            Self::Tell { id, done, .. } => {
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
            More::ReadKeyColours { id, done } => done.complete(self.read_key_colours(id)),
            More::Paint { id, paint, done } => {
                let end = self.paint(id, paint);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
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
            More::Preview(request) => self.show_picture(*request),
            More::Release { id, done } => {
                let result = self.release_screen(id);
                self.shared.changing().remove(&id);
                done.complete(result);
            }
            More::Tell { id, lights, done } => {
                let end = self.tell_lights(id, lights);
                self.shared.changing().remove(&id);
                done.complete(end);
            }
        }
    }
}
