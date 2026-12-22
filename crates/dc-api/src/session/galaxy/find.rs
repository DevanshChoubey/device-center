//! Find my earbuds in the Galaxy session: both earbuds beep until they are told to stop (rule A4).
//!
//! The ids, the models and their sources are in `dc_protocol::galaxy::messages` (`find.rs`). What is
//! ours, on the safe side of someone's hearing:
//! - A start is refused while an earbud is worn, and also when that is not known: no status on this
//!   link, a stale or unreadable wear byte, or an earbud that is not connected. `GalaxyBudsClient`
//!   only shows a warning (`FindMyBudsPageViewModel.cs:79-91`, 9896f5e).
//! - While they may beep, also after a stop they never confirmed, one stop goes out each time an
//!   earbud goes into an ear. A repeated report sends nothing. One put in while a stop is awaited does
//!   not double it: one more goes out if that stop is given up and an earbud is still worn.
//! - The session sends one stop before it closes the link, as `GalaxyBudsClient` does
//!   (`MainWindow.axaml.cs:101-102`). A link that drops, or a process that is killed, cannot.
//! - What was sent is in the snapshot ([`FindSound`]) and outlives the link: the next session on the
//!   device takes it over, so a sound a lost link left behind can still be stopped. It ends when the
//!   earbuds say they stopped, asked to or not, or when both go back in the case.
//! - An 0xA1 after a new start may be the late answer to an earlier stop. The stops that were never
//!   answered are counted ([`crate::FindAnswers`]), and while one of them is open an 0xA1 does not end
//!   the new sound: it may still ring, an earbud that is worn still stops it, and so can the user.
//! - A stop never waits behind another request: it goes out while a write or the first read is
//!   under way, and other requests go on while its answer is awaited. A start that waits then is
//!   cancelled.
//!
//! No source shows an acknowledgement of a start, so one is never `Confirmed` (rule H5). The earbuds
//! send 0xA1 themselves when they stop (`SppMessageReceiver.cs:79-80`): that confirms a stop. A
//! start is sent once, and so is each stop: another goes out only for something new, a press of Stop,
//! an earbud put in, or the link about to close.

use std::time::Duration;

use dc_core::{Freshness, PartReading, Reading};
use dc_protocol::galaxy::messages::Request;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep_until, timeout};
use tracing::debug;

use super::write::request_for;
use super::{REPLY_WAIT, Session, SessionCommand, Stop};
use crate::find_sound::{FindAnswers, FindSound, STOPPED_BEFORE_SENT};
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
    /// Which earbuds, left and right, were worn at the last report of this link.
    worn: [bool; 2],
    /// An earbud went into an ear, and no stop was sent since.
    stop_wanted: bool,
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
                self.answers(FindAnswers::started);
                self.beeping.ring = Ring::Started;
                self.beeping.cased = self.both_in_case();
                self.beeping.stop_wanted = false;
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
        let left = state.galaxy.as_ref().map_or_default(|g| g.find);
        drop(state);
        self.beeping.ring = Ring::left_by(left);
        self.beeping.cased = false;
        self.beeping.worn = [false; 2];
        self.beeping.stop_wanted = false;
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
        self.answers(FindAnswers::stop_sent);
        if let Err(stop) = self.send(&Request::Find(false)).await {
            if let Some(reply) = reply {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
            return Err(stop);
        }
        self.beeping.ring = Ring::StopSent;
        self.beeping.stop_wanted = false;
        let now = Instant::now();
        let mut replies = self.beeping.stop.take().map_or_default(|s| s.replies);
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

    /// Counts a start, a stop or an 0xA1. Nothing that is shown changes, so nobody is told.
    fn answers<T>(&self, count: impl FnOnce(&mut FindAnswers) -> T) -> Option<T> {
        let mut counted = None;
        self.state.send_if_modified(|s| {
            counted = Some(count(&mut s.find_answers));
            false
        });
        counted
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

    /// The earbuds said they stopped (0xA1), asked to or not. It ends nothing, and confirms no stop,
    /// while it may be the answer to a stop sent before the last start.
    pub(super) fn beeping_stopped(&mut self) {
        if self.answers(FindAnswers::stopped) == Some(false) {
            debug!("it may answer an earlier stop: the new sound may still go on");
            return;
        }
        self.beeping.ring = Ring::Quiet;
        self.show_sound(|_| FindSound::Quiet);
        self.answer_stop(WriteOutcome::Confirmed);
    }

    /// When the awaited stop is given up.
    pub(super) fn stop_due(&self) -> Option<Instant> {
        self.beeping.stop.as_ref().map(|s| s.due)
    }

    /// The earbuds did not say in time that they stopped. One more stop goes out only if an earbud
    /// was put in meanwhile and is still worn.
    pub(super) async fn stop_overdue(&mut self) -> Result<(), Stop> {
        self.give_up_stop();
        self.send_wanted_stop().await
    }

    /// The awaited stop was not confirmed.
    fn give_up_stop(&mut self) {
        self.show_sound(FindSound::stop_given_up);
        self.answer_stop(WriteOutcome::NotConfirmed);
    }

    /// The session ends: the earbuds may go on beeping, and the snapshot says so.
    pub(super) fn leave_beeping(&mut self) {
        self.give_up_stop();
        self.show_sound(FindSound::link_ended);
    }

    /// Takes a command while the session waits on the device: a stop is sent at once, and a start
    /// that is held never goes out. Any other command is held.
    pub(super) async fn stop_or_hold(
        &mut self,
        command: Option<SessionCommand>,
    ) -> Result<(), Stop> {
        match command {
            Some(SessionCommand::Set(
                Setting::Galaxy(GalaxySetting::Find(FindAction::Stop)),
                reply,
            )) => {
                self.cancel_held_start();
                self.find(FindAction::Stop, reply).await
            }
            other => self.hold(other),
        }
    }

    /// Answers a held start as not sent.
    fn cancel_held_start(&mut self) {
        for command in std::mem::take(&mut self.deferred) {
            match command {
                SessionCommand::Set(
                    Setting::Galaxy(GalaxySetting::Find(FindAction::Start)),
                    reply,
                ) => {
                    let _ = reply.send(Err(ApiError::Refused {
                        reason: STOPPED_BEFORE_SENT,
                    }));
                }
                other @ (SessionCommand::Set(..)
                | SessionCommand::Refresh
                | SessionCommand::Close) => {
                    self.deferred.push_back(other);
                }
            }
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

    /// Which earbuds, left and right, reported on this link that they are worn.
    fn worn(&self) -> [bool; 2] {
        let state = self.state.borrow();
        match state.galaxy.as_ref().map(|g| FindWear::of(&g.wear)) {
            Some(FindWear::Worn { left, right }) => [left, right],
            Some(FindWear::Out | FindWear::NotKnown { .. }) | None => [false; 2],
        }
    }

    /// Called after every frame: sends one stop when an earbud goes into an ear while they may beep;
    /// when both went back in the case the beeping is over.
    pub(super) async fn stop_ringing_if_worn(&mut self) -> Result<(), Stop> {
        self.quiet_if_back_in_case();
        let worn = self.worn();
        let before = std::mem::replace(&mut self.beeping.worn, worn);
        let went_in = worn.iter().zip(before).any(|(now, before)| *now && !before);
        self.beeping.stop_wanted = self.beeping.ring != Ring::Quiet
            && worn.contains(&true)
            && (went_in || self.beeping.stop_wanted);
        self.send_wanted_stop().await
    }

    /// Sends the stop an earbud that went in asks for, unless one is awaited already.
    async fn send_wanted_stop(&mut self) -> Result<(), Stop> {
        if !self.beeping.stop_wanted || self.beeping.stop.is_some() {
            return Ok(());
        }
        debug!("an earbud is worn: stopping the beeping");
        self.send_stop(None).await
    }

    /// Sends one stop if the beeping may still go on, also after a stop that was given up: it is the
    /// last chance. Gives the link time to carry it, or one asked for a moment ago.
    pub(super) async fn stop_ringing_before_close(&mut self) {
        if self.beeping.ring == Ring::Quiet {
            return;
        }
        let stop = async {
            if self.beeping.stop.is_none() {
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
