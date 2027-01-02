// Ours, not upstream's: BudsLink sends one packet at a time and waits up to 100 ms for each reply
// (nothingBudsSocket.js:60-87, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5). Listed in
// docs/upstream-sync.md.

//! The read-back of a change on the models that need a pause before it.
//!
//! These models drop a request that arrives right after another, or still report the old value just
//! after a change. So the GET leaves after a pause. A push that shows the change ends the wait, and
//! then no GET is sent. When the reply to the GET still shows the old value, the GET (a read, never
//! the change) is sent once more after another pause; that reply decides. A report of a third value
//! decides at once. All of it stays within the 5 s of the write, and the change waits throughout.

use std::time::Duration;

use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::nothing::frame::Frame;
use dc_protocol::nothing::message::{Message, Request};
use dc_protocol::nothing::models::NothingModel;
use tokio::time::Instant;
use tracing::debug;

use super::{Op, feature_of, on_slot};
use crate::nothing::{NothingReadings, NothingSetting};
use crate::session::nothing::read::{self, Feature};
use crate::session::nothing::{Session, Stop};

/// The pause between a change and its read-back, by model id. Every other model gets both back to
/// back: on a Headphone (1) (B170, firmware 1.0.1.81) that returns the new value (ear-web issue 172).
// derived-doc, read 2026-12-21:
// - CMF Buds Pro 2 (B172, and B187, the same buds under another id): Daaarlis/MuggleBuds
//   `CmfBudsHeadset.cs` L27-28, commit 54a8b5e (300 ms); faustyu1/nothinx `BudsController.swift`
//   L105-108, commit fd7b9c3 (a read right after a change can return the old mode).
// - CMF Headphone Pro (B175): SoftARV/cmfctl `cli.py`, commit 4476a04 (500 ms: requests back to back
//   are ignored); Garlics07/Nothing-Headphones `session.py` L180-201, commit afe76a4 (reads back up to
//   four times until the value settles).
const READ_BACK_PAUSES: [(u16, Duration); 3] = [
    (0xB172, Duration::from_millis(300)),
    (0xB187, Duration::from_millis(300)),
    (0xB175, Duration::from_millis(500)),
];

/// The pause `model` needs between a change and its read-back, if it is known to need one.
pub(super) fn read_back_pause(model: Option<&NothingModel>) -> Option<Duration> {
    let id = model?.id;
    READ_BACK_PAUSES
        .iter()
        .find(|(model, _)| *model == id)
        .map(|(_, pause)| *pause)
}

/// Whether both hold the same value for `setting`, whatever the state of a write.
fn same_shown(a: &NothingReadings, b: &NothingReadings, setting: NothingSetting) -> bool {
    fn same<T: PartialEq>(a: &Reading<WriteState<T>>, b: &Reading<WriteState<T>>) -> bool {
        let (a, b) = (
            a.value().map(WriteState::shown),
            b.value().map(WriteState::shown),
        );
        a.is_some() && a == b
    }
    match setting {
        NothingSetting::NoiseControl(_) => same(&a.noise_control, &b.noise_control),
        NothingSetting::PersonalizedAnc(_) => same(&a.personalized_anc, &b.personalized_anc),
        NothingSetting::EqPreset(_) => same(&a.eq_preset, &b.eq_preset),
        NothingSetting::EnhancedBass(_) => same(&a.enhanced_bass, &b.enhanced_bass),
        NothingSetting::LowLatency(_) => same(&a.low_latency, &b.low_latency),
        NothingSetting::PowerOffTime(_) | NothingSetting::PutBackPowerOffTime => {
            same(&a.power_off, &b.power_off)
        }
        NothingSetting::InEarDetection(_) => same(&a.in_ear_detection, &b.in_ear_detection),
        NothingSetting::SpatialAudio(_) => same(&a.spatial_audio, &b.spatial_audio),
        NothingSetting::Multipoint(_) => same(&a.multipoint, &b.multipoint),
        NothingSetting::CustomEq(_) => same(&a.custom_eq, &b.custom_eq),
        NothingSetting::Gesture(_) => same(&a.gestures, &b.gestures),
    }
}

impl Session {
    /// Waits `pause`, sends the read-back GET and waits for the device to decide the write in
    /// flight, with one more GET if the first still finds the old value. Returns whether the device
    /// decided it before `deadline`.
    pub(super) async fn read_back_after(
        &mut self,
        get: &Request,
        pause: Duration,
        deadline: Instant,
    ) -> Result<bool, Stop> {
        for (before, after) in [(2, 1), (1, 0)] {
            // In the pause only a push can decide: no GET has been sent that a reply could answer.
            self.expect_read_back(None, before);
            let due = Instant::now()
                .checked_add(pause)
                .map_or(deadline, |due| due.min(deadline));
            if self.pump_until(due, Self::settled).await? {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            let sent = self.send(get).await?;
            self.expect_read_back(sent, after);
            self.pump_until(deadline, |s| s.settled() || s.read_old_value())
                .await?;
            if self.settled() || !self.read_old_value() {
                break;
            }
            debug!("the read-back still shows the old value; reading once more");
        }
        Ok(self.settled())
    }

    fn expect_read_back(&mut self, read_back: Option<u8>, reads_left: u8) {
        if let Some(write) = self.write.as_mut() {
            write.read_back = read_back;
            write.reads_left = reads_left;
            write.read_old = false;
        }
    }

    fn read_old_value(&self) -> bool {
        self.write.as_ref().is_some_and(|write| write.read_old)
    }

    /// Whether `message` reports the value the setting had before the write in flight while a read
    /// is still to come. It says nothing new, and must not decide the write.
    pub(in crate::session::nothing) fn still_old(
        &mut self,
        frame: &Frame,
        message: &Message,
        freshness: Freshness,
    ) -> bool {
        let (Some(write), Some(model)) = (self.write.as_mut(), self.model) else {
            return false;
        };
        if write.reads_left == 0 || Feature::of_kind(frame.kind) != Some(feature_of(write.setting))
        {
            return false;
        }
        let before = self.state.borrow().clone();
        let mut after = before.clone();
        read::apply(&mut after, model, message.clone(), freshness);
        let (Some(before), Some(mut after)) = (before.nothing, after.nothing) else {
            return false;
        };
        if on_slot(&mut after, write.setting, Op::Confirmed)
            || !same_shown(&before, &after, write.setting)
        {
            return false;
        }
        // Past `cannot_settle`, a reply is the one to this write's own GET.
        write.read_old |= write.read_back == Some(frame.seq) && frame.kind & 0xF000 == 0x4000;
        debug!(
            kind = frame.kind,
            "old value reported; the read-back decides"
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use dc_protocol::nothing::models::NOTHING_MODELS;

    use super::*;

    // provenance: derived-doc, the sources at `READ_BACK_PAUSES`.
    #[test]
    fn only_the_models_a_source_names_get_a_pause() {
        for model in &NOTHING_MODELS {
            let expected = match model.id {
                0xB172 | 0xB187 => Some(300),
                0xB175 => Some(500),
                _ => None,
            };
            assert_eq!(
                read_back_pause(Some(model)).map(|p| p.as_millis()),
                expected,
                "{}",
                model.name
            );
        }
        assert_eq!(read_back_pause(None), None);
    }
}
