//! Find my earbuds in the Galaxy session: both earbuds beep until they are told to stop (rule A4).
//!
//! The ids, the models and their sources are in `dc_protocol::galaxy::messages` (`find.rs`). What is
//! ours, on the safe side of someone's hearing:
//! - A start is refused while an earbud is worn, and also when that is not known: no status on this
//!   link, a stale or unreadable wear byte, or an earbud that is not connected. `GalaxyBudsClient`
//!   only shows a warning (`FindMyBudsPageViewModel.cs:79-91`, 9896f5e).
//! - While this session's beeping goes on, a report that an earbud is worn sends one stop.
//! - The session sends one stop before it closes the link, as `GalaxyBudsClient` does
//!   (`MainWindow.axaml.cs:101-102`). A link that drops, or a process that is killed, cannot.
//! - What was sent is in the snapshot ([`FindSound`]) and outlives the link: the next session on the
//!   device takes it over, so a sound a lost link left behind can still be stopped. It ends when the
//!   earbuds say they stopped, asked to or not, or when both go back in the case.
//! - A stop never waits behind another request: it goes out while a write or the first read is
//!   under way, and other requests go on while its answer is awaited.
//!
//! No source shows an acknowledgement of a start, so one is never `Confirmed` (rule H5). The earbuds
//! send 0xA1 themselves when they stop (`SppMessageReceiver.cs:79-80`): that confirms a stop. A
//! start and a stop are each sent once.

use std::time::Duration;

use dc_core::{Freshness, PartReading, Reading};
use dc_protocol::galaxy::messages::Request;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep_until, timeout};
use tracing::debug;

use super::write::request_for;
use super::{REPLY_WAIT, Session, SessionCommand, Stop};
use crate::find_sound::FindSound;
use crate::galaxy_snapshot::{
    FindWear, GALAXY_FIND_WEAR_NOT_KNOWN as WEAR_NOT_KNOWN, GALAXY_FIND_WORN as WORN, WearState,
};
use crate::oppo::FindAction;
use crate::{ApiError, GalaxySetting, Setting, WriteOutcome};

/// How long the session keeps the link open after the stop it sends as it closes. Dropping the link
/// can discard a frame that is still queued, so it waits for the earbuds' own 0xA1 up to this long.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Where the answer to a start or a stop goes.
type Reply = oneshot::Sender<Result<WriteOutcome, ApiError>>;

/// The beeping the session knows of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Ring {
    /// None: never started, or the earbuds said they stopped.
    #[default]
    Quiet,
    /// A start was sent and no stop.
    Started,
    /// A stop was sent and the earbuds have not said they stopped.
    StopSent,
}

impl Ring {
    /// What an earlier link left behind.
    fn left_by(sound: FindSound) -> Self {
        match sound {
            FindSound::Quiet => Self::Quiet,
            FindSound::Starting { .. }
            | FindSound::Accepted { .. }
            | FindSound::Sent { .. }
            | FindSound::LinkEnded { .. } => Self::Started,
            FindSound::Stopping { .. } | FindSound::StopNotConfirmed { .. } => Self::StopSent,
        }
    }
}

/// A stop whose answer is awaited.
struct StopWait {
    /// When it is given up.
    due: Instant,
    /// Who asked for it: nobody when the session did.
    replies: Vec<Reply>,
}

/// The beeping, and the stop on its way.
#[derive(Default)]
pub(super) struct Beeping {
    ring: Ring,
    stop: Option<StopWait>,
    /// Both earbuds were in the case at the last report, or when the beeping started.
    cased: bool,
}

/// Resolves when the stop is given up; never when none is awaited.
pub(super) async fn overdue(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => std::future::pending().await,
    }
}

/// Whether the tone can start: both earbuds reported on this link that they are not worn.
pub(super) fn not_worn(wear: &[PartReading<WearState>]) -> Result<(), ApiError> {
    match FindWear::of(wear) {
        FindWear::Out => Ok(()),
        FindWear::Worn { .. } => Err(ApiError::NotSupported { reason: WORN }),
        FindWear::NotKnown { .. } => Err(ApiError::NotSupported {
            reason: WEAR_NOT_KNOWN,
        }),
    }
}

impl Session {
    /// Starts or stops the beeping, once. A start answers `NotConfirmed` as soon as it is sent:
    /// nothing is known that would confirm it. A stop is confirmed by the earbuds' own 0xA1, which
    /// answers it later ([`Self::beeping_stopped`]).
    pub(super) async fn find(&mut self, action: FindAction, reply: Reply) -> Result<(), Stop> {
        let request = match self.find_request(action) {
            Ok(request) => request,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        match action {
            // The 0xA1 that answers a stop would be taken for the end of the new beeping.
            FindAction::Start if self.beeping.stop.is_some() => {
                let _ = reply.send(Err(ApiError::WritePending));
                Ok(())
            }
            FindAction::Start => {
                if let Err(stop) = self.send(&request).await {
                    let _ = reply.send(Err(ApiError::NotConnected));
                    return Err(stop);
                }
                self.beeping.ring = Ring::Started;
                self.beeping.cased = self.both_in_case();
                let at = self.clock.now();
                self.show_sound(|_| FindSound::Sent { at });
                debug!("find started");
                let _ = reply.send(Ok(WriteOutcome::NotConfirmed));
                Ok(())
            }
            FindAction::Stop => self.send_stop(Some(reply)).await,
        }
    }

    /// A sound an earlier link left behind can still be stopped, by the user or when worn.
    pub(super) fn take_over_beeping(&mut self) {
        let state = self.state.borrow();
        let left = state.galaxy.as_ref().map(|g| g.find).unwrap_or_default();
        drop(state);
        self.beeping.ring = Ring::left_by(left);
        self.beeping.cased = false;
    }

    /// The request, checked against the model and, for a start, the wear readings.
    fn find_request(&self, action: FindAction) -> Result<Request, ApiError> {
        let state = self.state.borrow();
        let readings = state.galaxy.as_ref().ok_or(ApiError::StateUnknown {
            feature: "settings",
        })?;
        request_for(&GalaxySetting::Find(action), readings, self.model)
    }

    /// Sends one stop and awaits the earbuds' own 0xA1 without holding anything else up.
    async fn send_stop(&mut self, reply: Option<Reply>) -> Result<(), Stop> {
        if let Err(stop) = self.send(&Request::Find(false)).await {
            if let Some(reply) = reply {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
            return Err(stop);
        }
        self.beeping.ring = Ring::StopSent;
        let now = Instant::now();
        let mut replies = self
            .beeping
            .stop
            .take()
            .map(|s| s.replies)
            .unwrap_or_default();
        replies.extend(reply);
        self.beeping.stop = Some(StopWait {
            due: now.checked_add(REPLY_WAIT).unwrap_or(now),
            replies,
        });
        self.show_sound(FindSound::stopping);
        Ok(())
    }

    /// Changes what the snapshot says of the sound.
    fn show_sound(&self, change: impl FnOnce(FindSound) -> FindSound) {
        self.state.send_if_modified(|s| {
            let Some(g) = s.galaxy.as_mut() else {
                return false;
            };
            let before = g.find;
            g.find = change(before);
            g.find != before
        });
    }

    /// Answers the stop that is awaited, if one is.
    fn answer_stop(&mut self, outcome: WriteOutcome) {
        let Some(stop) = self.beeping.stop.take() else {
            return;
        };
        debug!(?outcome, "find stop finished");
        for reply in stop.replies {
            let _ = reply.send(Ok(outcome));
        }
    }

    /// The earbuds said they stopped (0xA1), asked to or not.
    pub(super) fn beeping_stopped(&mut self) {
        self.beeping.ring = Ring::Quiet;
        self.show_sound(|_| FindSound::Quiet);
        self.answer_stop(WriteOutcome::Confirmed);
    }

    /// When the awaited stop is given up.
    pub(super) fn stop_due(&self) -> Option<Instant> {
        self.beeping.stop.as_ref().map(|s| s.due)
    }

    /// The earbuds did not say in time that they stopped. Nothing is sent again.
    pub(super) fn stop_overdue(&mut self) {
        self.show_sound(FindSound::stop_given_up);
        self.answer_stop(WriteOutcome::NotConfirmed);
    }

    /// The session ends: the earbuds may go on beeping, and the snapshot says so.
    pub(super) fn leave_beeping(&mut self) {
        self.stop_overdue();
        self.show_sound(FindSound::link_ended);
    }

    /// Takes a command while the session waits on the device: a stop is sent at once, unless a held
    /// start would then go out after it. Any other command is held.
    pub(super) async fn stop_or_hold(
        &mut self,
        command: Option<SessionCommand>,
    ) -> Result<(), Stop> {
        let start_held = self.deferred.iter().any(|c| {
            matches!(
                c,
                SessionCommand::Set(Setting::Galaxy(GalaxySetting::Find(FindAction::Start)), _)
            )
        });
        match command {
            Some(SessionCommand::Set(
                Setting::Galaxy(GalaxySetting::Find(FindAction::Stop)),
                reply,
            )) if !start_held => self.find(FindAction::Stop, reply).await,
            other => self.hold(other),
        }
    }

    /// Whether both earbuds reported on this link that they are in the case.
    fn both_in_case(&self) -> bool {
        self.state.borrow().galaxy.as_ref().is_some_and(|g| {
            !g.wear.is_empty()
                && g.wear.iter().all(|part| match &part.reading {
                    Reading::Value { value, freshness } => {
                        matches!(value, WearState::Case | WearState::ClosedCase)
                            && !matches!(freshness, Freshness::Stale { .. })
                    }
                    Reading::Unsupported { .. } | Reading::Error(_) => false,
                })
        })
    }

    /// Both earbuds went back in the case: the beeping is over (the coordinator's ruling,
    /// 2026-12-21), so a stop they never confirmed does not hold up the next start. Earbuds that were
    /// in the case when it started say nothing by still being there. A stop that waits is still
    /// answered by the earbuds, or given up.
    fn quiet_if_back_in_case(&mut self) {
        let cased = self.both_in_case();
        let went_in = cased && !self.beeping.cased;
        self.beeping.cased = cased;
        if went_in && self.beeping.ring != Ring::Quiet {
            debug!("both earbuds are back in the case: the beeping is over");
            self.beeping.ring = Ring::Quiet;
            self.show_sound(|_| FindSound::Quiet);
        }
    }

    /// Sends one stop when an earbud goes into an ear while this session makes them beep; when both
    /// went back in the case the beeping is over.
    pub(super) async fn stop_ringing_if_worn(&mut self) -> Result<(), Stop> {
        self.quiet_if_back_in_case();
        if self.beeping.ring != Ring::Started {
            return Ok(());
        }
        let worn = self
            .state
            .borrow()
            .galaxy
            .as_ref()
            .is_some_and(|g| matches!(FindWear::of(&g.wear), FindWear::Worn { .. }));
        if !worn {
            return Ok(());
        }
        debug!("an earbud is worn: stopping the beeping");
        self.send_stop(None).await
    }

    /// Sends one stop if this session's beeping still goes on, and gives the link time to carry it,
    /// or one asked for a moment ago.
    pub(super) async fn stop_ringing_before_close(&mut self) {
        if self.beeping.ring == Ring::Quiet
            || (self.beeping.ring == Ring::StopSent && self.beeping.stop.is_none())
        {
            return;
        }
        let stop = async {
            if self.beeping.ring == Ring::Started {
                self.send_stop(None).await?;
            }
            while self.beeping.ring != Ring::Quiet {
                if let Some(frame) = self.inbox.pop_front() {
                    self.handle_frame(frame).await?;
                } else {
                    let chunk = self.rx.recv().await;
                    self.receive(chunk)?;
                }
            }
            Ok::<(), Stop>(())
        };
        let stopped = matches!(timeout(CLOSE_WAIT, stop).await, Ok(Ok(())));
        debug!(stopped, "stopped the beeping before closing");
    }
}
