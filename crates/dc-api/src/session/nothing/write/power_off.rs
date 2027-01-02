//! What comes before a change of the timed power off: a fresh read, and the old value on the disk.

use dc_core::{ReadError, Reading, WriteState};
use dc_protocol::nothing::message::Request;
use tracing::{debug, warn};

use super::super::{Session, Stop};
use super::{WRITE_WAIT, lacks};
use crate::nothing::NothingSetting;
use crate::saved_curves::unreadable;
use crate::{ApiError, Setting};

/// The group the store of old timers files these under: the devices have one menu.
const MENU: u8 = 0;
const DAMAGED: &str = "power-off-timers.json in device-center's data folder cannot be read; move that file away, then try \
    again";
const NOT_KEPT: &str =
    "device-center could not keep what the power-off timer says now, so it is not changed";

impl Session {
    /// For a change of the timer: asks what it says now, puts that on the disk, and turns "put back" into the old value.
    /// Every other setting is returned as it is. Nothing is sent where an error is.
    pub(super) async fn before_power_off(
        &mut self,
        setting: Setting,
    ) -> Result<Result<Setting, ApiError>, Stop> {
        const FEATURE: &str = "power-off timer";
        let put_back = Setting::Nothing(NothingSetting::PutBackPowerOffTime);
        let asked = if let Setting::Nothing(NothingSetting::PowerOffTime(minutes)) = setting {
            Some(minutes)
        } else if setting == put_back {
            None
        } else {
            return Ok(Ok(setting));
        };
        let Some(model) = self.model.filter(|m| m.caps.power_off) else {
            return Ok(match (self.model, asked) {
                (Some(model), None) => Err(lacks(FEATURE, model)),
                // `begin` says why.
                _ => Ok(setting),
            });
        };
        let Some(seq) = self.send(&Request::PowerOff).await? else {
            return Ok(Err(lacks(FEATURE, model)));
        };
        let deadline = tokio::time::Instant::now()
            .checked_add(WRITE_WAIT)
            .unwrap_or_else(tokio::time::Instant::now);
        if !self
            .pump_until(deadline, |s| !s.owed.contains(&seq))
            .await?
        {
            self.state.send_modify(|s| {
                if let Some(n) = s.nothing.as_mut() {
                    n.power_off = Reading::Error(ReadError::NoReply);
                }
            });
            return Ok(Err(ApiError::StateUnknown { feature: FEATURE }));
        }
        let (says, before, device) = {
            let state = self.state.borrow();
            let n = state.nothing.as_ref();
            let says = n.and_then(|n| match n.power_off.value() {
                Some(
                    WriteState::Confirmed(minutes)
                    | WriteState::NotConfirmed {
                        last_confirmed: minutes,
                        ..
                    },
                ) => Some(*minutes),
                Some(WriteState::Pending { .. }) | None => None,
            });
            (says, n.and_then(|n| n.power_off_before), state.id)
        };
        let Some(minutes) = asked.or(before) else {
            return Ok(Err(ApiError::Refused {
                reason: "there is no old value of the power-off timer to put back",
            }));
        };
        let Some(says) = says else {
            return Ok(Err(ApiError::StateUnknown { feature: FEATURE }));
        };
        if says != minutes
            && let Err(error) = self.kept.keep_timer(device, MENU, says)
        {
            warn!(%error, "the old value of the timer was not kept");
            let reason = if unreadable(&error) {
                DAMAGED
            } else {
                NOT_KEPT
            };
            return Ok(Err(ApiError::Refused { reason }));
        }
        Ok(Ok(Setting::Nothing(NothingSetting::PowerOffTime(minutes))))
    }

    /// After the timer was read: shows the old value while it differs, and forgets it once the device says it again.
    pub(in super::super) fn note_power_off(&mut self) {
        let (device, says) = {
            let state = self.state.borrow();
            let says = state
                .nothing
                .as_ref()
                .and_then(|n| match n.power_off.value() {
                    Some(WriteState::Confirmed(minutes)) => Some(*minutes),
                    Some(WriteState::Pending { .. } | WriteState::NotConfirmed { .. }) | None => {
                        None
                    }
                });
            (state.id, says)
        };
        let Some(says) = says else {
            return;
        };
        let mut before = self.kept.timer_before(device, MENU);
        if before == Some(says) {
            if let Err(error) = self.kept.drop_timer(device, MENU) {
                debug!(%error, "the old value of the timer stays on the disk");
            }
            before = None;
        }
        self.state.send_modify(|s| {
            if let Some(n) = s.nothing.as_mut() {
                n.power_off_before = before;
            }
        });
    }
}
