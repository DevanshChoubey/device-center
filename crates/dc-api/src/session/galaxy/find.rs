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
//!
//! No source shows an acknowledgement of a start, so one is never `Confirmed` (rule H5). The earbuds
//! send 0xA1 themselves when they stop (`SppMessageReceiver.cs:79-80`): that confirms a stop. A
//! start and a stop are each sent once.

use std::time::Duration;

use dc_core::{Freshness, PartReading, Reading};
use dc_protocol::galaxy::messages::Request;
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout};
use tracing::debug;

use super::write::request_for;
use super::{REPLY_WAIT, Session, Stop};
use crate::galaxy_snapshot::WearState;
use crate::oppo::FindAction;
use crate::{ApiError, GalaxySetting, WriteOutcome};

/// How long the session keeps the link open after the stop it sends as it closes. Dropping the link
/// can discard a frame that is still queued, so it waits for the earbuds' own 0xA1 up to this long.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Why a start is refused while an earbud is in an ear.
pub(super) const WORN: &str =
    "an earbud is in your ear, and the tone is loud; take both earbuds out and try again";
/// Why a start is refused when an earbud does not say whether it is in an ear.
pub(super) const WEAR_NOT_KNOWN: &str = "it is not known whether both earbuds are out of your \
     ears (one is not connected or did not say), and the tone is loud; nothing was sent";

/// The beeping this session started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ring {
    /// None: never started, or the earbuds said they stopped.
    Quiet,
    /// A start was sent and no stop.
    Started,
    /// A stop was sent and the earbuds have not said they stopped.
    StopSent,
}

/// Whether the tone can start: both earbuds reported on this link that they are not worn.
pub(super) fn not_worn(wear: &[PartReading<WearState>]) -> Result<(), ApiError> {
    let worn: Vec<Option<bool>> = wear.iter().map(|part| worn_now(&part.reading)).collect();
    if worn.contains(&Some(true)) {
        Err(ApiError::NotSupported { reason: WORN })
    } else if worn.is_empty() || worn.contains(&None) {
        Err(ApiError::NotSupported {
            reason: WEAR_NOT_KNOWN,
        })
    } else {
        Ok(())
    }
}

/// Whether an earbud is worn, from what it reported on this link; `None` when it is not known.
fn worn_now(reading: &Reading<WearState>) -> Option<bool> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Live { .. } | Freshness::Snapshot { .. } => value.worn(),
            Freshness::Stale { .. } => None,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

impl Session {
    /// Starts or stops the beeping, once. A start answers `NotConfirmed` as soon as it is sent:
    /// nothing is known that would confirm it. A stop is confirmed by the earbuds' own 0xA1.
    pub(super) async fn find(
        &mut self,
        action: FindAction,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let request = match self.find_request(action) {
            Ok(request) => request,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        self.ring = match action {
            FindAction::Start => Ring::Started,
            FindAction::Stop => Ring::StopSent,
        };
        let sent = self.send(&request).await;
        let stopped = match (&sent, action) {
            (Err(_), _) => {
                let _ = reply.send(Err(ApiError::NotConnected));
                return sent;
            }
            (Ok(()), FindAction::Start) => Ok(false),
            (Ok(()), FindAction::Stop) => {
                let now = Instant::now();
                let deadline = now.checked_add(REPLY_WAIT).unwrap_or(now);
                self.pump_until(deadline, |s| s.ring == Ring::Quiet).await
            }
        };
        let outcome = if matches!(stopped, Ok(true)) {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        };
        debug!(?action, ?outcome, "find finished");
        let _ = reply.send(Ok(outcome));
        stopped.map(drop)
    }

    /// The request, checked against the model and, for a start, the wear readings.
    fn find_request(&self, action: FindAction) -> Result<Request, ApiError> {
        let state = self.state.borrow();
        let readings = state.galaxy.as_ref().ok_or(ApiError::StateUnknown {
            feature: "settings",
        })?;
        request_for(&GalaxySetting::Find(action), readings, self.model)
    }

    /// Sends one stop when an earbud goes into an ear while this session makes them beep.
    pub(super) async fn stop_ringing_if_worn(&mut self) -> Result<(), Stop> {
        if self.ring != Ring::Started {
            return Ok(());
        }
        let worn = self.state.borrow().galaxy.as_ref().is_some_and(|g| {
            g.wear
                .iter()
                .any(|part| worn_now(&part.reading) == Some(true))
        });
        if !worn {
            return Ok(());
        }
        debug!("an earbud is worn: stopping the beeping");
        self.ring = Ring::StopSent;
        self.send(&Request::Find(false)).await
    }

    /// Sends one stop if this session's beeping still goes on, and gives the link time to carry it.
    pub(super) async fn stop_ringing_before_close(&mut self) {
        if self.ring != Ring::Started {
            return;
        }
        self.ring = Ring::StopSent;
        let stop = async {
            self.send(&Request::Find(false)).await?;
            while self.ring != Ring::Quiet {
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
