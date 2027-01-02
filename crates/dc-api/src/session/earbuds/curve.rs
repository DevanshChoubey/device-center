//! Sending an equalizer curve of the person's own: one frame per band, as the maker's app sends them, and nothing after it.
//! The earbuds cannot say how their equalizer is, so the change ends as not confirmed and no value is shown (rule H2, "Send").

use std::collections::VecDeque;
use std::time::Duration;

use dc_protocol::earbuds::guard;
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stage, Stop};
use crate::earbuds::{Curve, SentCurve};
use crate::{ApiError, WriteOutcome};

/// Between two bands: `PeatsAudio` sends them about 50 ms apart (PairFree 67877f47, `docs/soundpeats/PROTOCOL.md` section 11).
const GAP: Duration = Duration::from_millis(50);

/// A curve on its way.
#[derive(Debug)]
pub(super) struct Sending {
    frames: VecDeque<Vec<u8>>,
    curve: Curve,
    /// Some band has gone out.
    begun: bool,
    /// When the next band goes out.
    next: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl Sending {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        self.next
    }
}

impl Session {
    /// Refuses the curve, or leaves its bands waiting to be sent.
    pub(super) fn send_curve(
        &mut self,
        curve: Curve,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        match self.bands(curve) {
            Ok(frames) => {
                self.sending = Some(Sending {
                    frames,
                    curve,
                    begun: false,
                    next: Instant::now(),
                    reply,
                });
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn bands(&self, curve: Curve) -> Result<VecDeque<Vec<u8>>, ApiError> {
        if self.write.is_some() || self.sending.is_some() {
            return Err(ApiError::WritePending);
        }
        let has = self
            .state
            .borrow()
            .earbuds
            .as_ref()
            .is_some_and(|e| e.curve.is_some());
        if self.stage != Stage::Ready {
            return Err(ApiError::StateUnknown {
                feature: "equalizer of your own",
            });
        }
        if !has {
            return Err(ApiError::FeatureNotOnModel {
                feature: "equalizer of your own",
                model: self.model.name,
            });
        }
        guard::curve(self.model, self.code.as_deref(), &curve)
            .map(VecDeque::from)
            .map_err(|_| ApiError::InvalidValue {
                what: "equalizer of your own",
            })
    }

    /// Sends the next band if it is due; after the last one the change is over.
    pub(super) async fn band(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        let Some(sending) = self.sending.as_mut().filter(|s| s.next <= now) else {
            return Ok(());
        };
        if let Some(frame) = sending.frames.pop_front() {
            sending.next = now.checked_add(GAP).unwrap_or(now);
            self.tx.send(frame).await.map_err(|_| Stop::LinkLost)?;
            sending.begun = true;
        }
        if let Some(done) = self.sending.take_if(|s| s.frames.is_empty()) {
            let sent = SentCurve {
                curve: done.curve,
                at: self.clock.now(),
            };
            self.readings(|e| {
                e.cut_short = None;
                if let Some(own) = e.curve.as_mut() {
                    own.sent = Some(sent);
                }
            });
            debug!("equalizer curve sent");
            let _ = done.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
        Ok(())
    }

    /// The session ends with a curve on its way. With a band gone out, the earbuds may hold part of it.
    pub(super) fn cut_short(&mut self) {
        let Some(sending) = self.sending.take() else {
            return;
        };
        let error = if sending.begun {
            self.readings(|e| e.cut_short = Some(sending.curve));
            ApiError::SentInPart
        } else {
            ApiError::NotConnected
        };
        let _ = sending.reply.send(Err(error));
    }
}
