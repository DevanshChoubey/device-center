//! What the OPPO-family session knows of the find-my-earbuds sound, and the stop it sends itself.
//!
//! A start and a stop are sent and answered in `write.rs` (`Session::find`). Here, as in the Galaxy
//! session (`galaxy/find.rs`):
//! - What was sent and answered is in the snapshot ([`FindSound`]) and outlives the link, so a sound a
//!   lost link left behind can still be stopped. The earbuds report no ringing state, and this app
//!   reads neither whether they are worn nor whether they are in the case: only an acknowledged stop
//!   ends it. For the same reason, unlike the Galaxy session, it cannot stop the sound when an earbud
//!   goes into an ear: the user, or the link being closed, has to.
//! - A stop never waits behind a whole write or the first reads: it goes out before the next request.
//!   A start that waits then is cancelled.
//! - An acknowledgement carries the number of its command, so a late one is never taken for another
//!   command's. The models that answer with a number of their own are not rung (`guard::FIND_WRITES`);
//!   one that is would need the count the Galaxy session keeps ([`crate::FindAnswers`]).
//! - The session sends one stop before it closes the link. A link that drops cannot.

use std::time::Duration;

use dc_protocol::oppo::models::OppoModel;
use tokio::time::timeout;
use tracing::debug;

use super::{Awaiting, Held, Session, SessionCommand, Stop};
use crate::find_sound::{FindSound, STOPPED_BEFORE_SENT};
use crate::oppo::{FindAction, OppoSetting};
use crate::{ApiError, Setting, WriteOutcome};

/// How long the session keeps the link open for the answer to the stop it sends as it closes (as
/// the Galaxy session does). Dropping the link can discard a frame that is still queued.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Whether `setting` stops find my earbuds.
pub(super) fn is_stop(setting: &Setting) -> bool {
    *setting == Setting::Oppo(OppoSetting::Find(FindAction::Stop))
}

/// Whether `setting` starts it.
fn is_start(setting: &Setting) -> bool {
    *setting == Setting::Oppo(OppoSetting::Find(FindAction::Start))
}

impl Session {
    fn sound(&self) -> FindSound {
        self.state.borrow().find_sound()
    }

    /// Changes what the snapshot says of the sound.
    fn show_sound(&self, change: impl FnOnce(FindSound) -> FindSound) {
        self.state.send_if_modified(|s| {
            let Some(o) = s.oppo.as_mut() else {
                return false;
            };
            let before = o.find;
            o.find = change(before);
            o.find != before
        });
    }

    /// `action` is about to be sent. Returns what was known of the sound before.
    pub(super) fn sound_asked(&self, action: FindAction) -> FindSound {
        let before = self.sound();
        let sent_at = self.clock.now();
        self.show_sound(|sound| match action {
            FindAction::Start => FindSound::Starting { sent_at },
            FindAction::Stop => sound.stopping(),
        });
        before
    }

    /// `action` was answered, or its answer given up. A start they refused leaves what was before.
    pub(super) fn sound_answered(
        &self,
        action: FindAction,
        before: FindSound,
        outcome: &Result<WriteOutcome, ApiError>,
    ) {
        let now = self.clock.now();
        self.show_sound(|sound| match (action, outcome) {
            (FindAction::Start, Ok(WriteOutcome::Confirmed)) => FindSound::Accepted { at: now },
            (FindAction::Start, Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed)) => {
                FindSound::Sent {
                    at: sound.sent_at().unwrap_or(now),
                }
            }
            (FindAction::Start, Err(_)) => before,
            (FindAction::Stop, Ok(WriteOutcome::Confirmed)) => FindSound::Quiet,
            (
                FindAction::Stop,
                Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) | Err(_),
            ) => sound.stop_given_up(),
        });
    }

    /// Answers a held start as not sent: a stop was asked for after it.
    pub(super) fn cancel_held_start(&mut self) {
        for held in std::mem::take(&mut self.deferred) {
            match held.command {
                SessionCommand::Set(setting, reply) if is_start(&setting) => {
                    let _ = reply.send(Err(ApiError::Refused {
                        reason: STOPPED_BEFORE_SENT,
                    }));
                }
                command @ (SessionCommand::Set(..)
                | SessionCommand::Refresh
                | SessionCommand::Allow(_)
                | SessionCommand::Close) => {
                    self.deferred.push_back(Held { command, ..held });
                }
            }
        }
    }

    /// The held stop that may go out now: what decides whether it may be sent was read on this link.
    /// A start still held was asked for after it ([`Self::cancel_held_start`]).
    pub(super) fn stop_held(&self) -> Option<usize> {
        if self.caps.is_none() || self.model.is_none() {
            return None;
        }
        self.deferred
            .iter()
            .position(|h| matches!(&h.command, SessionCommand::Set(s, _) if is_stop(s)))
    }

    /// Sends the stop that is held, if one may go out: before the next request, not after them all.
    pub(super) async fn send_held_stop(&mut self) -> Result<(), Stop> {
        while let Some(held) = self.stop_held().and_then(|i| self.deferred.remove(i)) {
            if let SessionCommand::Set(_, reply) = held.command {
                self.find(FindAction::Stop, reply).await?;
            }
        }
        Ok(())
    }

    /// Sends one stop if the earbuds may ring, also after a stop that was given up: it is the last
    /// chance. Gives the link up to [`CLOSE_WAIT`] to carry it, or one asked for a moment ago.
    pub(super) async fn stop_ringing_before_close(&mut self) {
        let sound = self.sound();
        if sound == FindSound::Quiet {
            return;
        }
        let stopped = matches!(
            timeout(CLOSE_WAIT, self.stop_and_wait(sound)).await,
            Ok(Ok(true))
        );
        if stopped {
            self.show_sound(|_| FindSound::Quiet);
        }
        debug!(stopped, "stopped the find sound before closing");
    }

    /// Whether the earbuds acknowledged the stop.
    async fn stop_and_wait(&mut self, sound: FindSound) -> Result<bool, Stop> {
        // Some models answer with a number of their own: the answer to a start that still waits
        // would be taken for the stop's.
        let mut start_answers = matches!(sound, FindSound::Starting { .. })
            && self.model.is_some_and(OppoModel::replies_with_own_seq);
        if !matches!(sound, FindSound::Stopping { .. }) && !self.send_last_stop().await? {
            return Ok(false);
        }
        loop {
            match self.awaiting.as_mut() {
                None => return Ok(false),
                Some(a) if a.answered && start_answers => {
                    a.answered = false;
                    start_answers = false;
                    self.ack_status = None;
                }
                Some(a) if a.answered => return Ok(self.ack_status == Some(0)),
                Some(_) => {
                    if let Some(frame) = self.inbox.pop_front() {
                        self.handle_frame(&frame);
                    } else {
                        let chunk = self.rx.recv().await;
                        self.receive(chunk)?;
                    }
                }
            }
        }
    }

    /// Sends the stop of a closing session; `false` where it may not be sent.
    async fn send_last_stop(&mut self) -> Result<bool, Stop> {
        let Ok(request) = self.find_request(OppoSetting::Find(FindAction::Stop)) else {
            return Ok(false);
        };
        self.seq = self.next_seq();
        let Ok(bytes) = request.encode(self.seq) else {
            return Ok(false);
        };
        self.ack_status = None;
        self.awaiting = Some(Awaiting {
            command: request.reply_command(),
            seq: self.seq,
            target: None,
            answered: false,
        });
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
        self.show_sound(FindSound::stopping);
        Ok(true)
    }
}
