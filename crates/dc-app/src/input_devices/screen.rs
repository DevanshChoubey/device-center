//! A local preview belongs to one connected keyboard. Only Send hands it to the service.
//! The service keeps the deadline even if this page is no longer being drawn.

use std::path::PathBuf;
use std::sync::Arc;

use dc_api::input_devices::picture::{Picture, PictureError};
use dc_api::input_devices::{
    InputSnapshot, InputState, ScreenPreview, has_screen, screen_may_need_release,
};
use dc_api::{ApiError, Repaint};
use dc_core::{DeviceId, Timestamp};

use super::{Answer, InputHub};
use crate::view::kit::sentence;

/// A choice on the keyboard's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenIntent {
    /// Read a file locally.
    Preview(PathBuf),
    /// Forget a local preview or cancel a queued send.
    Cancel,
    /// Send the prepared bitmap, even if the original file has since changed.
    Send,
    /// Request the keyboard's own screen, including after a restart.
    Clear,
}

/// A temporary send, with separate answers for the picture and for releasing the screen.
pub struct ScreenTask {
    /// When the picture went out. Only after success does the release answer matter.
    pub sent: Answer<Timestamp>,
    /// Whether the request to resume the keyboard's own display went out.
    pub release: Answer<()>,
    /// Ask for early release. Dropping the task also stops it.
    pub stop: Box<dyn Fn() + Send>,
}

impl From<ScreenPreview> for ScreenTask {
    fn from(preview: ScreenPreview) -> Self {
        let preview = Arc::new(preview);
        let sent = Arc::clone(&preview);
        let release = Arc::clone(&preview);
        Self {
            sent: Box::new(move || sent.sent.poll()),
            release: Box::new(move || release.release.poll()),
            stop: Box::new(move || preview.stop()),
        }
    }
}

pub(crate) enum ScreenState {
    Loading(Answer<Result<Picture, PictureError>>),
    Ready(Box<Picture>),
    Failed(String),
    Active {
        task: ScreenTask,
        sent: bool,
        stopping: bool,
    },
    Clearing(Answer<()>),
    ClearSent,
    ClearFailed(String),
}

impl ScreenState {
    fn released(answer: Result<(), ApiError>) -> Self {
        match answer {
            Ok(()) => Self::ClearSent,
            Err(why) => Self::ClearFailed(sentence(&why.to_string())),
        }
    }

    /// Cancelling a send does not dismiss it. The service can still need to release
    /// the screen or report that this failed while the keyboard was unplugged.
    fn stop(&mut self) -> bool {
        if let Self::Active { task, stopping, .. } = self
            && !*stopping
        {
            (task.stop)();
            *stopping = true;
            return true;
        }
        false
    }

    fn poll(&mut self) -> bool {
        let next = match self {
            Self::Loading(answer) => answer().map(|end| match end {
                Ok(Ok(picture)) => Self::Ready(Box::new(picture)),
                Ok(Err(why)) => Self::Failed(why.to_string()),
                Err(why) => Self::Failed(sentence(&why.to_string())),
            }),
            Self::Active { task, sent, .. } if !*sent => match (task.sent)() {
                None => None,
                Some(Err(why)) if screen_may_need_release(&why) => {
                    Some(Self::ClearFailed(sentence(&why.to_string())))
                }
                Some(Err(why)) => Some(Self::Failed(sentence(&why.to_string()))),
                Some(Ok(_)) => {
                    *sent = true;
                    return true;
                }
            },
            Self::Active { task, .. } => (task.release)().map(Self::released),
            Self::Clearing(answer) => answer().map(Self::released),
            Self::Ready(_) | Self::Failed(_) | Self::ClearSent | Self::ClearFailed(_) => None,
        };
        if let Some(next) = next {
            *self = next;
            true
        } else {
            false
        }
    }
}

fn available(device: &InputSnapshot) -> bool {
    device.state == InputState::On && has_screen(device)
}

impl InputHub {
    pub(crate) fn screen(&self, id: DeviceId) -> Option<&ScreenState> {
        self.screens.get(&id)
    }

    pub(crate) fn screen_busy(&self, id: DeviceId) -> bool {
        self.busy(id)
            || self
                .trial_view()
                .is_some_and(|view| view.device == id && !super::trials::is_over(view))
    }

    pub(crate) fn apply_screen(&mut self, id: DeviceId, step: ScreenIntent, repaint: Repaint) {
        let Some(service) = self.service.as_ref() else {
            return;
        };
        if !self
            .list
            .iter()
            .any(|s| s.peripheral.id == id && available(s))
        {
            return;
        }
        let busy = self.screen_busy(id);
        let state = self.screens.get_mut(&id);
        if let Some(active @ ScreenState::Active { .. }) = state {
            if matches!(step, ScreenIntent::Cancel | ScreenIntent::Clear) {
                active.stop();
            }
            return;
        }
        if matches!(state, Some(ScreenState::Clearing(_))) {
            return;
        }
        let next = match step {
            ScreenIntent::Preview(path) => {
                if !matches!(
                    state,
                    None | Some(ScreenState::Failed(_) | ScreenState::ClearSent)
                ) {
                    return;
                }
                ScreenState::Loading(service.load_picture(&self.loader, path, repaint))
            }
            ScreenIntent::Cancel => {
                self.screens.remove(&id);
                return;
            }
            ScreenIntent::Send => {
                let Some(ScreenState::Ready(picture)) = state.filter(|_| !busy) else {
                    return;
                };
                let Some(task) = service.send_picture(id, picture.as_ref().clone()) else {
                    return;
                };
                ScreenState::Active {
                    task,
                    sent: false,
                    stopping: false,
                }
            }
            ScreenIntent::Clear if busy => return,
            ScreenIntent::Clear => ScreenState::Clearing(service.release_screen(id)),
        };
        self.screens.insert(id, next);
    }

    pub(super) fn poll_screens(&mut self) -> bool {
        let mut changed = false;
        self.screens.retain(|id, state| {
            let connected = self
                .list
                .iter()
                .any(|s| s.peripheral.id == *id && available(s));
            if !connected {
                changed |= state.stop();
            }
            changed |= state.poll();
            // A local bitmap belongs to this connection. An unresolved release
            // belongs to the keyboard, including on its next connection.
            let keep = connected
                || matches!(
                    state,
                    ScreenState::Active { .. }
                        | ScreenState::Clearing(_)
                        | ScreenState::ClearFailed(_)
                );
            changed |= !keep;
            keep
        });
        changed
    }
}
