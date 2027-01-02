//! The automatic power-off timer in the Edifier session: read before a change, kept on disk, changed, read back.

use dc_core::{Freshness, ReadError, Reading};
use dc_protocol::edifier::messages::Request;
use dc_protocol::edifier::timer::durations;
use tracing::{debug, warn};

use super::values::{bad_length, keep_pending, settle};
use super::{NO_TIMER, Session, Stop, TIMER_NOT_KEPT, TIMERS_DAMAGED, UNKNOWN_TIMER};
use crate::edifier::EdifierSetting;
use crate::saved_curves::unreadable;
use crate::{ApiError, WriteOutcome};

impl Session {
    /// The capability answer named the menu of the timer, or none.
    pub(super) fn name_timer(&mut self, group: Option<u8>) {
        let Some((group, menu)) = group.and_then(|g| Some((g, durations(g)?))) else {
            if self.timer.is_none() && self.protocol.asks_group {
                self.readings(|e| {
                    e.power_off = Reading::Unsupported {
                        reason: NO_TIMER.to_owned(),
                    };
                });
            }
            return;
        };
        if self.timer.is_some() {
            return;
        }
        self.timer = Some(group);
        self.readings(|e| {
            e.power_off_choices = std::iter::once(0).chain(menu.iter().copied()).collect();
            e.power_off = Reading::Error(ReadError::NotReadYet);
        });
        self.ask_later(vec![Request::Timer]);
    }

    /// Whether the earbuds' menu has `minutes`; 0 is off, which every menu has.
    pub(super) fn takes_minutes(&self, minutes: u16) -> bool {
        self.timer
            .and_then(durations)
            .is_some_and(|menu| minutes == 0 || menu.contains(&minutes))
    }

    /// The change that puts the timer back.
    pub(super) fn old_timer(&self) -> Result<EdifierSetting, ApiError> {
        self.state
            .borrow()
            .edifier
            .as_ref()
            .and_then(|e| e.power_off_before)
            .map(EdifierSetting::PowerOffTimer)
            .ok_or(ApiError::Refused {
                reason: "there is no old value of the power-off timer to put back",
            })
    }

    /// What the timer says. A number that is not in the menu is not a value: it is not shown as one or written over.
    pub(super) async fn timer_said(
        &mut self,
        said: Result<u16, usize>,
        freshness: Freshness,
    ) -> Result<(), Stop> {
        let Some(group) = self.timer else {
            return Ok(());
        };
        let (wanted, fresh) = match self.write.as_ref() {
            Some(w) => match w.change {
                EdifierSetting::PowerOffTimer(minutes) => (Some(minutes), w.fresh),
                EdifierSetting::PutBackPowerOffTimer
                | EdifierSetting::Touch(..)
                | EdifierSetting::PutBackTouch(_)
                | EdifierSetting::NoiseControl(_)
                | EdifierSetting::SoundMode(_)
                | EdifierSetting::Equalizer(_) => (None, false),
            },
            None => (None, false),
        };
        let value = match said {
            // Also a number that is not in the menu: `D3` may give the time left. It is shown as read, and neither kept
            // nor written back.
            Ok(minutes) => Ok(minutes),
            Err(len) => Err(bad_length("power-off timer length", len)),
        };
        let value = match value {
            Ok(value) => value,
            Err(shown) => {
                self.readings(|e| e.power_off = shown);
                if wanted.is_some() {
                    if fresh {
                        self.fail(ApiError::Refused {
                            reason: UNKNOWN_TIMER,
                        });
                    } else {
                        self.conclude(WriteOutcome::NotConfirmed);
                    }
                }
                return Ok(());
            }
        };
        if value == 0
            && let Err(error) = self.kept.forget_sent_timers(self.state.borrow().id, group)
        {
            debug!(%error, "the sent times stay on the disk");
        }
        if let Some(target) = wanted.filter(|_| fresh) {
            return self.timer_after_read(group, value, target, freshness).await;
        }
        let device = self.state.borrow().id;
        if wanted == Some(value)
            && let Err(error) = self.kept.took_timer(device, group)
        {
            debug!(%error, "the time that was taken stays as sent");
        }
        // The old value need not be kept once the earbuds say it again, unless another change of the timer waits.
        if wanted.is_none_or(|w| w == value) {
            self.forget_timer_before(group, value);
        }
        self.show_timer_before(group, value);
        self.report(Ok(value), wanted, freshness, |e| &mut e.power_off);
        Ok(())
    }

    /// The read right before a change has come: the old value and what is sent are put on the disk, and only then is
    /// `target` sent. A time outside the menu is written over only where what we sent explains it.
    async fn timer_after_read(
        &mut self,
        group: u8,
        value: u16,
        target: u16,
        freshness: Freshness,
    ) -> Result<(), Stop> {
        let device = self.state.borrow().id;
        let now = self.clock.now().as_millis();
        let behind = self.kept.sent_behind(device, group, value, now);
        // What is left of a longer time we sent: the setting is that time, not what is read.
        let counted = behind.filter(|sent| *sent != value);
        if value == target && counted.is_none() {
            self.readings(|e| settle(&mut e.power_off, value, freshness));
            self.forget_timer_before(group, value);
            self.show_timer_before(group, value);
            self.conclude(WriteOutcome::Confirmed);
            return Ok(());
        }
        if !self.takes_minutes(value) && behind.is_none() {
            self.readings(|e| settle(&mut e.power_off, value, freshness));
            self.fail(ApiError::TimerNotOurs { minutes: value });
            return Ok(());
        }
        let kept = self
            .kept
            .keep_timer(device, group, counted.unwrap_or(value))
            .and_then(|()| self.kept.sending_timer(device, group, target, now));
        if let Err(error) = kept {
            warn!(%error, "the old value of the timer was not kept");
            let reason = if unreadable(&error) {
                TIMERS_DAMAGED
            } else {
                TIMER_NOT_KEPT
            };
            self.readings(|e| settle(&mut e.power_off, value, freshness));
            self.fail(ApiError::Refused { reason });
            return Ok(());
        }
        self.readings(|e| keep_pending(&mut e.power_off, value, freshness));
        if let Some(write) = self.write.as_mut() {
            write.fresh = false;
        }
        self.show_timer_before(group, value);
        self.send(Request::SetTimer {
            group,
            minutes: target,
        })
        .await?;
        self.ask_later(vec![Request::Timer]);
        Ok(())
    }

    /// Whether `value`, read now, is what is left of a longer time we sent.
    fn counted_down(&self, group: u8, value: u16) -> bool {
        let device = self.state.borrow().id;
        let now = self.clock.now().as_millis();
        self.kept
            .sent_behind(device, group, value, now)
            .is_some_and(|sent| sent != value)
    }

    /// Drops the old value where the earbuds say it again, and not by counting down.
    fn forget_timer_before(&self, group: u8, value: u16) {
        let device = self.state.borrow().id;
        if self.kept.timer_before(device, group) == Some(value)
            && !self.counted_down(group, value)
            && let Err(error) = self.kept.drop_timer(device, group)
        {
            debug!(%error, "the old value of the timer stays on the disk");
        }
    }

    /// Shows what the timer said before this app changed it, while that is something else than it is set to.
    fn show_timer_before(&self, group: u8, now: u16) {
        let device = self.state.borrow().id;
        let counted = self.counted_down(group, now);
        let before = self
            .kept
            .timer_before(device, group)
            .filter(|b| *b != now || counted);
        self.readings(|e| e.power_off_before = before);
    }
}
