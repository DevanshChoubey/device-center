//! The gestures of Huawei earbuds. A change is sent only after the earbuds have said once more what the gesture does, and it is done
//! when they say the new value.

use std::time::Duration;

use dc_protocol::huawei::gestures::{Ask, Said};
use dc_protocol::huawei::messages::Request;
use tokio::time::Instant;

use super::values::{Heard, expire, report};
use super::{Session, Stop, after_reply_wait};
use crate::ApiError;
use crate::huawei::{
    Feature, GestureAction, GestureReading, HuaweiReadings, HuaweiSetting, Slot,
    gesture_no_way_back,
};
use dc_core::Freshness;

/// Why an action that has a word is refused.
const NOT_OFFERED: &str = "these earbuds do not offer this for this gesture";
/// The question before a change had an answer without this gesture.
const NOT_SAID: &str = "the earbuds did not say what this gesture does now, so nothing was sent";
/// How long a change may be without an answer before the value is asked for all the same: a `FreeBuds` 7 does not answer every change of a
/// tap (`OpenFreebuds` d362277 `abstract/multi_tap.py`).
const NO_ANSWER: Duration = Duration::from_secs(2);

/// The reading of one gesture.
pub(super) fn slot_of(readings: &mut HuaweiReadings, slot: Slot) -> Option<&mut GestureReading> {
    readings.gestures.iter_mut().find(|one| one.slot == slot)
}

impl Session {
    /// Whether the earbuds offer this action. Before their answer the state is what is not known, and `start` says that.
    pub(super) fn offers_gesture(&self, slot: Slot, action: GestureAction) -> Result<(), ApiError> {
        let refused = |reason| Err(ApiError::Refused { reason });
        let state = self.state.borrow();
        let one = state.huawei.as_ref();
        let one = one.and_then(|h| h.gestures.iter().find(|one| one.slot == slot));
        match one {
            None => refused("this model does not have this gesture"),
            Some(one) if one.reading.value().is_some() && !one.offered.contains(&action) => {
                refused(NOT_OFFERED)
            }
            Some(_) => Ok(()),
        }
    }

    /// The gesture in flight, if it is one of `ask`.
    fn gesture_wanted(&self, ask: Ask) -> Option<(Slot, GestureAction)> {
        match self.wanted(Feature::Gestures) {
            Some(HuaweiSetting::Gesture(slot, action)) if slot.ask() == ask => Some((slot, action)),
            Some(_) | None => None,
        }
    }

    /// An answer about gestures.
    pub(super) async fn gestures(&mut self, ask: Ask, said: Vec<Said>) -> Result<(), Stop> {
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        let wanted = self.gesture_wanted(ask);
        let told = wanted.is_some_and(|(slot, _)| said.iter().any(|one| one.slot == slot));
        let mut heard = Heard::Nothing;
        self.readings(|h| {
            for one in said {
                let Some(row) = slot_of(h, one.slot) else {
                    continue;
                };
                row.offered = one.offered;
                let asked_for = wanted.filter(|(slot, _)| *slot == one.slot);
                let now = report(
                    &mut row.reading,
                    one.action,
                    freshness,
                    asked_for.map(|(_, action)| action),
                );
                if asked_for.is_some() {
                    heard = now;
                }
            }
        });
        if let Some((slot, action)) = wanted
            && heard != Heard::Wanted
            && self.write.as_ref().is_some_and(|w| w.before.is_some())
        {
            return self.send_gesture(slot, action, told).await;
        }
        self.heard(heard);
        Ok(())
    }

    /// The earbuds have said what the gesture does now: the change goes out, unless that forbids it.
    async fn send_gesture(
        &mut self,
        slot: Slot,
        action: GestureAction,
        told: bool,
    ) -> Result<(), Stop> {
        let stuck = if told {
            self.offers_gesture(slot, action).err().or_else(|| {
                let state = self.state.borrow();
                let held = state.huawei.as_ref().and_then(|h| {
                    // The change that waits is what is shown: what counts is the value under it.
                    let mut h = h.clone();
                    expire(&mut slot_of(&mut h, slot)?.reading);
                    gesture_no_way_back(self.model, &h, slot)
                });
                held.map(|reason| ApiError::Refused { reason })
            })
        } else {
            Some(ApiError::Refused { reason: NOT_SAID })
        };
        if let Some(error) = stuck {
            self.readings(|h| {
                if let Some(one) = slot_of(h, slot) {
                    expire(&mut one.reading);
                }
            });
            if let Some(write) = self.write.take() {
                let _ = write.reply.send(Err(error));
            }
            return Ok(());
        }
        let Some(write) = self.write.as_mut() else {
            return Ok(());
        };
        let Some(bytes) = write.before.take() else {
            return Ok(());
        };
        let now = Instant::now();
        write.due = now.checked_add(NO_ANSWER).unwrap_or(now);
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    /// A gesture's change had no answer: the value is asked for once all the same. `false` when that is not so, and the change is given
    /// up.
    pub(super) async fn ask_unanswered(&mut self) -> Result<bool, Stop> {
        let Some(write) = self.write.as_mut() else {
            return Ok(false);
        };
        let HuaweiSetting::Gesture(slot, _) = write.setting else {
            return Ok(false);
        };
        if write.asked || write.before.is_some() {
            return Ok(false);
        }
        write.asked = true;
        write.due = after_reply_wait();
        self.send(Request::Gesture(slot.ask())).await?;
        Ok(true)
    }
}
