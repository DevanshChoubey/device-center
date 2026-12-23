// Our addition, not upstream: BudsLink keeps no silence timer. Listed in docs/upstream-sync.md.

//! The silence probe of the OPPO-family session: after 60 s with no frame from the earbuds, the feature
//! switches are read once more. The timing and precedence are in [`crate::session::watchdog`].
//!
//! Why this request (rule H6): a Realme Buds Air 7 Pro answers it at any time on an open link, once after
//! 106 s without a frame (`docs/oppo-id-audit.md`). No other model was recorded idle, so earbuds are shown
//! as not answering only when they answered an earlier probe of this link. Until then quiet earbuds stay
//! connected.

use dc_protocol::oppo::messages::Request;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stop};
use crate::session::watchdog::{Due, REPLY_WAIT};
use crate::{Silence, oppo::OppoModel};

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

    fn asked(&self) -> Option<&'static OppoModel> {
        self.model
            .or(self.by_name)
            .filter(|m| !m.features.is_empty())
    }

    /// When the silence timer is due. Never while neither the product id nor the name says a model,
    /// and so its switches.
    pub(super) fn silence_due(&self) -> Option<Instant> {
        self.watchdog.deadline().filter(|_| self.asked().is_some())
    }

    /// The silence timer's deadline passed: ask once and wait for the answer. Frames already received
    /// are handled first, so earbuds that spoke just now are not asked.
    pub(super) async fn watchdog_due(&mut self) -> Result<(), Stop> {
        self.drain()?;
        let Some(model) = self.asked() else {
            return Ok(());
        };
        if self.watchdog.expire(Instant::now()) != Some(Due::Probe) {
            return Ok(());
        }
        debug!("no frame for 60 s; asking for the settings once");
        self.watchdog.probe_sent(Instant::now());
        if self
            .exchange(Request::FeatureSwitches(model.features), REPLY_WAIT)
            .await?
        {
            self.probed = true;
            return Ok(());
        }
        // Any other frame in the meantime ended the silence.
        if self.watchdog.expire(Instant::now()) != Some(Due::Unanswered) {
            return Ok(());
        }
        self.watchdog.gave_up();
        if self.probed {
            debug!("no reply within 5 s; showing the earbuds as not answering");
            let last_frame = self.watchdog.last_frame_at();
            self.state
                .send_modify(|s| s.silence = Silence::Silent { last_frame });
        } else {
            debug!("no reply within 5 s; nothing shows that these earbuds answer at any time");
        }
        Ok(())
    }
}
