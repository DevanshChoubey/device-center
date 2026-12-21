// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Bose session: after 60 s with no frame from the device, one battery
//! request (`02 02`). Every model answers it and no write uses the function, so its reply can never
//! be taken for the read-back of a write. A model that does not push its equalizer is asked for that
//! too, so a change made in another app is seen (`docs/bose-id-audit.md`). The timing and precedence are in
//! [`crate::session::watchdog`].

use dc_protocol::bose::messages::Request;
use tokio::time::Instant;
use tracing::debug;

use super::values::eq_not_pushed;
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

    /// When the silence timer is due: only while nothing is asked of the device.
    pub(super) fn silence_due(&self) -> Option<Instant> {
        let idle = self.queue.is_idle() && self.write.is_none() && self.queued.is_none();
        self.watchdog.deadline().filter(|_| idle)
    }

    /// If the silence timer's deadline has passed: queue the probe, or give up on its reply. Frames
    /// already received are handled first, so a device that spoke just now is not asked.
    pub(super) fn watchdog_due(&mut self) -> Result<(), Stop> {
        if self.silence_due().is_none_or(|due| Instant::now() < due) {
            return Ok(());
        }
        self.drain_rx()?;
        match self.watchdog.expire(Instant::now()) {
            None => {}
            Some(Due::Probe) => {
                debug!("no frame for 60 s; asking the device for its battery once");
                self.watchdog.probe_sent(Instant::now());
                self.queue.push(Request::GetBattery);
                if eq_not_pushed(self.model) {
                    self.queue.push(Request::GetEq);
                }
            }
            Some(Due::Unanswered) => {
                debug!("no reply within 5 s; showing the device as not answering");
                self.watchdog.gave_up();
                let last_frame = self.watchdog.last_frame_at();
                self.state
                    .send_modify(|s| s.silence = Silence::Silent { last_frame });
            }
        }
        Ok(())
    }
}
