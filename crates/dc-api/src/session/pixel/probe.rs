// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the Pixel Buds session: after 60 s with no frame from the buds, one more
//! `SubscribeRuntimeInfo`. The timing and precedence are in [`crate::session::watchdog`].
//!
//! Why this request (rule H6): a Pixel Buds Pro 2 (`release_5.203`) answers it at any time on an open
//! link with its batteries. In two published captures (CAP-063 and CAP-079 of
//! `tedsluis/opencontrolpixelbudspro2`) 12 of 12 repeated ones were answered, one of them after 93 s
//! without a packet and with both buds in the case. `docs/pixel-id-audit.md` has the details.
//! The probe uses call id 0, as the captured requests did.
//!
//! No other model was captured, and the app cannot tell the models apart. So buds are shown as not
//! answering only when they answered an earlier probe of this link. Until then a quiet device stays
//! connected.

use dc_protocol::pixel::messages::Request;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stop};
use crate::Silence;
use crate::session::watchdog::{Due, REPLY_WAIT};

/// The call id of the captured requests.
const PROBE_CALL_ID: u32 = 0;

/// What this link's probes showed.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Probed {
    /// When the last probe went out, until its answer.
    asked: Option<Instant>,
    /// The buds answered one.
    answered: bool,
}

impl Session {
    /// Runtime info arrived. Within the probe's wait it is the answer to it.
    pub(super) fn probe_answered(&mut self) {
        if let Some(asked) = self.probed.asked.take()
            && asked.elapsed() <= REPLY_WAIT
        {
            self.probed.answered = true;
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

    /// When the silence timer is due. Never before the buds named their channel: nothing can be
    /// asked of them until then.
    pub(super) fn silence_due(&self) -> Option<Instant> {
        self.watchdog.deadline().filter(|_| self.channel.is_some())
    }

    /// The silence timer's deadline passed: send the probe, or give up on its reply. Frames
    /// already received are handled first, so buds that spoke just now are not asked.
    pub(super) async fn watchdog_due(&mut self) -> Result<(), Stop> {
        self.drain().await?;
        match self.watchdog.expire(Instant::now()) {
            None => Ok(()),
            Some(Due::Probe) => {
                debug!("no frame for 60 s; asking the buds for their batteries once");
                self.watchdog.probe_sent(Instant::now());
                self.probed.asked = Some(Instant::now());
                self.send(Request::SubscribeRuntimeInfo, PROBE_CALL_ID)
                    .await
            }
            Some(Due::Unanswered) => {
                self.watchdog.gave_up();
                if !self.probed.answered {
                    debug!("no reply within 5 s, as on every earlier probe; that says nothing");
                    return Ok(());
                }
                debug!("no reply within 5 s; showing the buds as not answering");
                let last_frame = self.watchdog.last_frame_at();
                self.state
                    .send_modify(|s| s.silence = Silence::Silent { last_frame });
                Ok(())
            }
        }
    }
}
