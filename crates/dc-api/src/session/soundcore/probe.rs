// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Soundcore session: after 60 s with no frame from the earbuds, one host
//! list request (`0b 01`). A captured Liberty 4 NC answers it any number of times on one link, and
//! unlike a state request its reply can never be taken for the read-back of a write. The timing
//! and precedence are in [`crate::session::watchdog`].

use dc_protocol::soundcore::messages::Request;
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
    /// already received are handled first, so earbuds that spoke just now are not asked.
    pub(super) async fn watchdog_due(&mut self) -> Result<(), Stop> {
        self.ready().await?;
        match self.watchdog.expire(Instant::now()) {
            None => Ok(()),
            Some(Due::Probe) => {
                debug!("no frame for 60 s; asking the earbuds for their host list once");
                self.watchdog.probe_sent(Instant::now());
                let due = self.send_now(&Request::GetHosts).await?;
                self.hosts_due = Some(due);
                Ok(())
            }
            Some(Due::Unanswered) => {
                debug!("no reply within 5 s; showing the earbuds as not answering");
                self.watchdog.gave_up();
                let last_frame = self.watchdog.last_frame_at();
                self.state
                    .send_modify(|s| s.silence = Silence::Silent { last_frame });
                Ok(())
            }
        }
    }
}
