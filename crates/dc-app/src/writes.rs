//! Writes in flight: one ticket per device, and the last request a device refused.
//!
//! A change is a request to the manager ([`DeviceManager::set`]); the answer arrives later on a
//! ticket, which [`Writes::poll`] reads without blocking. The snapshot, not this type, says what
//! a setting shows: a write is pending or not confirmed only as its `WriteState` says (rule A5),
//! and a value is applied only when the device has confirmed it. This type keeps three things the
//! snapshot has no place for:
//!
//! - that a request is outstanding, so a second one for the same device is refused here and
//!   nothing is sent (the session would refuse it with [`ApiError::WritePending`] too; this gate
//!   means one click is exactly one request);
//! - a request the manager refused before it reached the device (G8), with the setting it was
//!   for, so a screen shows the refusal only where it belongs;
//! - how the device's last request ended, for a setting the device confirms but never reports
//!   (Melomania A100 noise control), whose reading has no `WriteState` to say it.
//!
//! Nothing is ever retried: a new request is the user's own click ("Try again" included).

use std::collections::BTreeMap;

use dc_api::{ApiError, DeviceManager, Setting, Ticket, WriteOutcome};
use dc_core::DeviceId;

/// A request that was sent and has not been answered.
struct Outstanding {
    ticket: Ticket<WriteOutcome>,
    setting: Setting,
}

/// A request the manager refused, and what it was for.
struct Refusal {
    setting: Setting,
    error: ApiError,
}

/// How a request the device was sent ended, and what it was for.
struct Answer {
    setting: Setting,
    outcome: WriteOutcome,
}

/// The writes of every device.
#[derive(Default)]
pub struct Writes {
    outstanding: BTreeMap<DeviceId, Outstanding>,
    refusals: BTreeMap<DeviceId, Refusal>,
    answers: BTreeMap<DeviceId, Answer>,
}

impl Writes {
    /// No write outstanding and no refusal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the manager to change `setting` on device `id`. One ticket per call.
    ///
    /// Refused here, with nothing sent, while the device has a ticket outstanding: the answer is
    /// `false` and no refusal is recorded (the screen already shows the write pending, and a
    /// stored "already waiting" would outlive it). Otherwise the earlier refusal and answer of
    /// this device are forgotten, the request is sent and the answer is `true`.
    pub fn request(&mut self, manager: &DeviceManager, id: DeviceId, setting: Setting) -> bool {
        if self.outstanding.contains_key(&id) {
            return false;
        }
        self.refusals.remove(&id);
        self.answers.remove(&id);
        let ticket = manager.set(&id, setting);
        self.outstanding.insert(id, Outstanding { ticket, setting });
        true
    }

    /// Records that `setting` could not be asked for at all (there is no manager): the same
    /// refusal as a manager's, so the screen says so.
    pub fn refuse(&mut self, id: DeviceId, setting: Setting, error: ApiError) {
        if !self.outstanding.contains_key(&id) {
            self.refusals.insert(id, Refusal { setting, error });
        }
    }

    /// The tickets that were answered since the last call, in device order. Never blocks. A
    /// refusal is kept (see [`Writes::refusal`]); a confirmation or a "not confirmed" is already
    /// in the device's snapshot, so only the fact that something happened is returned.
    pub fn poll(&mut self) -> Vec<(DeviceId, Result<WriteOutcome, ApiError>)> {
        let answered: Vec<(DeviceId, Result<WriteOutcome, ApiError>)> = self
            .outstanding
            .iter()
            .filter_map(|(id, o)| o.ticket.poll().map(|answer| (*id, answer)))
            .collect();
        for (id, answer) in &answered {
            let Some(done) = self.outstanding.remove(id) else {
                continue;
            };
            let setting = done.setting;
            match answer {
                Ok(outcome) => {
                    let outcome = *outcome;
                    self.answers.insert(*id, Answer { setting, outcome });
                }
                Err(error) => {
                    let error = error.clone();
                    self.refusals.insert(*id, Refusal { setting, error });
                }
            }
        }
        answered
    }

    /// Drops the device's stored refusal and answer. The app calls it when the device's link
    /// changes: both belong to the link they were made on, and a new one never starts with the
    /// old error, or an old confirmation, on the mode line.
    pub fn forget_refusal(&mut self, id: DeviceId) {
        self.refusals.remove(&id);
        self.answers.remove(&id);
    }

    /// Whether a request of this device has not been answered.
    pub fn pending(&self, id: DeviceId) -> bool {
        self.outstanding.contains_key(&id)
    }

    /// What the device's unanswered request asks for.
    pub fn outstanding(&self, id: DeviceId) -> Option<&Setting> {
        self.outstanding.get(&id).map(|o| &o.setting)
    }

    /// How the device's last request ended on this link, with its setting; `None` before one, and
    /// while a newer one waits. Only for a setting whose reading never says it: any other shows
    /// its snapshot's `WriteState`.
    pub fn answer_of(&self, id: DeviceId) -> Option<(&Setting, WriteOutcome)> {
        self.answers.get(&id).map(|a| (&a.setting, a.outcome))
    }

    /// Writes whose last request, `setting` of device `id`, ended as `outcome`.
    #[cfg(test)]
    pub(crate) fn answered(id: DeviceId, setting: Setting, outcome: WriteOutcome) -> Self {
        let mut writes = Self::new();
        writes.answers.insert(id, Answer { setting, outcome });
        writes
    }

    /// The error of the device's last request, if the manager refused it before it reached the
    /// device (G8). A confirmed or unconfirmed write is not a refusal: the snapshot says so.
    pub fn refusal(&self, id: DeviceId) -> Option<&ApiError> {
        self.refusals.get(&id).map(|r| &r.error)
    }

    /// As [`Writes::refusal`], with the setting that was refused, so a screen shows a refusal
    /// only for its own setting.
    pub fn refusal_of(&self, id: DeviceId) -> Option<(&Setting, &ApiError)> {
        self.refusals.get(&id).map(|r| (&r.setting, &r.error))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use dc_api::testing::{self, ReplayOptions};
    use dc_api::{ListeningMode, ManagerConfig, NcAsmSetting, Repaint};
    use dc_core::Clock;
    use tokio::runtime::{Builder, Runtime};

    use super::*;
    use crate::boot::REPLAY_ID_KEY;

    // derived-upstream: the fixture's own header (BudsLink sonySocketV1.js, c7d169b): the init
    // exchange, then one write of Ambient (level 12, voice on) at t = 1000 ms confirmed 450 ms
    // later.
    const CONFIRMS: &str = include_str!("../tests/fixtures/xm4_mock_write_confirms_derived.txt");

    fn noop() -> Repaint {
        Arc::new(|| {})
    }

    fn paused_runtime() -> Runtime {
        Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap()
    }

    fn drive(rt: &Runtime, ms: u64) {
        rt.block_on(async {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            for _ in 0..32 {
                tokio::task::yield_now().await;
            }
        });
    }

    fn manager(rt: &Runtime) -> DeviceManager {
        let transport = testing::recorded(CONFIRMS, ReplayOptions::default()).unwrap();
        testing::start_on(
            rt.handle(),
            transport,
            Clock::fixed(dc_core::Timestamp::from_millis(0)),
            noop(),
            ManagerConfig::new(REPLAY_ID_KEY),
        )
    }

    fn ambient() -> Setting {
        Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: true,
            ambient_level: 12,
        })
    }

    fn xm4(m: &DeviceManager) -> DeviceId {
        m.devices().first().unwrap().id
    }

    #[test]
    fn a_second_request_while_one_is_outstanding_sends_nothing() {
        let rt = paused_runtime();
        let m = manager(&rt);
        drive(&rt, 500);
        let id = xm4(&m);
        let mut writes = Writes::new();
        assert!(writes.request(&m, id, ambient()), "the first is sent");
        assert!(writes.pending(id));
        assert_eq!(writes.outstanding(id), Some(&ambient()));
        assert_eq!(writes.answer_of(id), None, "nothing answered yet");
        // The same instant, before the runtime ran: refused here, and not recorded as a refusal.
        assert!(!writes.request(&m, id, ambient()), "the second is not");
        assert_eq!(writes.refusal(id), None);
        assert!(writes.poll().is_empty(), "nothing answered yet");
        drive(&rt, 2000);
        // One ticket, one answer. The fixture has one `out` write: a second would break its
        // lockstep and drop the link.
        assert_eq!(writes.poll(), vec![(id, Ok(WriteOutcome::Confirmed))]);
        assert!(!writes.pending(id));
        assert_eq!(writes.refusal(id), None);
        assert!(writes.poll().is_empty(), "an answer is given once");
        assert_eq!(writes.outstanding(id), None);
        assert_eq!(
            writes.answer_of(id),
            Some((&ambient(), WriteOutcome::Confirmed))
        );
        drive(&rt, 1000);
        assert!(matches!(
            m.devices().first().map(|d| d.link),
            Some(dc_core::LinkState::Connected { .. })
        ));
        // The answer belongs to this link.
        writes.forget_refusal(id);
        assert_eq!(writes.answer_of(id), None);
    }

    #[test]
    fn a_request_the_manager_refuses_keeps_its_error_and_its_setting() {
        let rt = paused_runtime();
        let m = manager(&rt);
        drive(&rt, 500);
        let unknown = DeviceId::from_bytes([9; 16]);
        let mut writes = Writes::new();
        assert!(writes.request(&m, unknown, ambient()));
        assert_eq!(writes.poll(), vec![(unknown, Err(ApiError::DeviceUnknown))]);
        assert_eq!(writes.refusal(unknown), Some(&ApiError::DeviceUnknown));
        assert_eq!(
            writes.refusal_of(unknown),
            Some((&ambient(), &ApiError::DeviceUnknown))
        );
        // The next request is the user's own and starts clean.
        assert!(writes.request(&m, unknown, ambient()));
        assert_eq!(writes.refusal(unknown), None);
    }

    #[test]
    fn a_device_has_its_own_ticket() {
        let rt = paused_runtime();
        let m = manager(&rt);
        drive(&rt, 500);
        let other = DeviceId::from_bytes([9; 16]);
        let id = xm4(&m);
        let mut writes = Writes::new();
        assert!(writes.request(&m, id, ambient()));
        assert!(
            writes.request(&m, other, ambient()),
            "another device is free"
        );
        assert!(writes.pending(id) && writes.pending(other));
    }

    #[test]
    fn no_manager_is_a_refusal_the_screen_can_show() {
        let id = DeviceId::from_bytes([1; 16]);
        let mut writes = Writes::new();
        writes.refuse(id, ambient(), ApiError::NotConnected);
        assert_eq!(writes.refusal(id), Some(&ApiError::NotConnected));
    }
}
