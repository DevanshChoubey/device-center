// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Sony session: after 60 s with no frame from the device, one battery
//! request (the first the model has; the firmware request if the model has no battery part),
//! the same GET the init and a refresh send. The timing and precedence are in
//! [`crate::session::watchdog`].
//!
//! A request the model's protocol cannot build is not sent and no timer runs, so the device is
//! never shown as not answering to a request nobody sent.

use dc_protocol::sony::v1::Request;
use tokio::time::Instant;
use tracing::debug;

use super::values::Want;
use super::{Session, Stop};
use crate::Silence;
use crate::session::watchdog::Due;

impl Session {
    /// The request that probes this device and what its reply is, or `None` when the protocol
    /// cannot build it.
    fn probe_request(&self) -> Option<(Request, Want)> {
        // The first battery request the wire guard lets through (a code turned off there is
        // skipped), else the firmware request, which every model answers.
        let battery = self.askable_kinds().into_iter().find_map(|kind| {
            let request = Request::Battery(kind);
            self.protocol
                .payload(&request, &self.model.caps)
                .ok()
                .map(|_| (request, Want::Battery(kind)))
        });
        battery.or_else(|| {
            let request = Request::Firmware;
            self.protocol
                .payload(&request, &self.model.caps)
                .ok()
                .map(|_| (request, Want::Firmware))
        })
    }

    /// When the idle loop next has to look at the silence timer; `None` when no probe can be
    /// sent or the device is already judged not answering.
    pub(super) fn silence_deadline(&self) -> Option<Instant> {
        self.probe_request()?;
        self.watchdog.deadline()
    }

    /// A frame arrived: the silence period is over, and a verdict of "not answering" is lifted.
    pub(super) fn heard(&mut self) {
        if self.watchdog.heard(Instant::now(), self.clock.now()) {
            self.state.send_if_modified(|s| {
                let changed = s.silence != Silence::Answering;
                s.silence = Silence::Answering;
                changed
            });
        }
    }

    /// The silence timer's deadline passed: send the probe, or give up on its reply. Frames
    /// already received are handled first, so a device that spoke just now is not asked.
    pub(super) async fn watchdog_due(&mut self) -> Result<(), Stop> {
        self.drain().await?;
        match self.watchdog.expire(Instant::now()) {
            None => Ok(()),
            Some(Due::Probe) => {
                let Some((request, want)) = self.probe_request() else {
                    return Ok(());
                };
                debug!("no frame for 60 s; asking the device its status once");
                // Before sending, so a frame that arrives while the request is written clears it.
                self.watchdog.probe_sent(Instant::now());
                self.replies.expect(want);
                self.send_request(&request).await?;
                Ok(())
            }
            Some(Due::Unanswered) => {
                debug!(
                    "no reply to the status request within 5 s; showing the device as not answering"
                );
                self.watchdog.gave_up();
                let last_frame = self.watchdog.last_frame_at();
                self.state
                    .send_modify(|s| s.silence = Silence::Silent { last_frame });
                Ok(())
            }
        }
    }
}
