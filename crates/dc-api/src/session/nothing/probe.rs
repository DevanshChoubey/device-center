// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Nothing session: after 60 s with no frame from the device, one battery
//! request (`0xC007`), which every model answers and which the init and a refresh also send. The
//! timing and precedence are in [`crate::session::watchdog`].

use dc_protocol::nothing::message::Request;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stop};
use crate::Silence;
use crate::session::watchdog::Due;

impl Session {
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
        self.drain()?;
        match self.watchdog.expire(Instant::now()) {
            None => Ok(()),
            Some(Due::Probe) => {
                debug!("no frame for 60 s; asking the device its battery once");
                self.watchdog.probe_sent(Instant::now());
                self.send(&Request::Battery).await.map(|_| ())
            }
            Some(Due::Unanswered) => {
                debug!("no reply within 5 s; showing the device as not answering");
                self.watchdog.gave_up();
                let last_frame = self.watchdog.last_frame_at();
                self.state
                    .send_modify(|s| s.silence = Silence::Silent { last_frame });
                Ok(())
            }
        }
    }
}
