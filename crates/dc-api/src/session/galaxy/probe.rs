// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Galaxy session: after 60 s with no frame from the device, one 0x61
//! (the extended status), the same request the init and a refresh send. The timing and
//! precedence are in [`crate::session::watchdog`].
//!
//! The 0x61 is owed like any other (see `request_status`), so an unanswered probe leaves one owed
//! entry that a late status pays off; it holds a write undecided exactly as an unanswered refresh
//! does.

use dc_protocol::galaxy::messages::Request;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stop};
use crate::Silence;
use crate::session::watchdog::Due;

impl Session {
    /// Whether the model's 0x61 can be built (it always can for a ported model; checked so no
    /// timer runs for a request nobody sends).
    fn can_probe(&self) -> bool {
        Request::ExtendedStatus.frame(self.model).is_ok()
    }

    /// When the idle loop next has to look at the silence timer; `None` when no probe can be
    /// sent or the device is already judged not answering.
    pub(super) fn silence_deadline(&self) -> Option<Instant> {
        if self.can_probe() {
            self.watchdog.deadline()
        } else {
            None
        }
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
    /// already received are handled first, so a device that spoke just now is not asked. A 0x61
    /// already in flight is the probe: no second one goes out.
    pub(super) async fn watchdog_due(&mut self) -> Result<(), Stop> {
        self.drain().await?;
        match self.watchdog.expire(Instant::now()) {
            None => Ok(()),
            Some(Due::Probe) => {
                debug!("no frame for 60 s; asking the device its status once");
                self.watchdog.probe_sent(Instant::now());
                if !self.status_in_flight() {
                    self.request_status().await?;
                }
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
