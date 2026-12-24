//! The notices the person cleared.

use std::collections::BTreeMap;

use dc_core::DeviceId;

use super::{About, Alert, Attention, Event, Key, one_battery_each};

/// What was cleared, for this run of the app: nothing is written to disk.
///
/// A cleared notice stays hidden while its condition lasts. It comes back when the condition ended and
/// began again, or when another event is told of it ([`Event`]). A value that is not known, and a device
/// that is away, end nothing: only a current reading does.
#[derive(Debug, Default)]
pub struct Cleared {
    marks: BTreeMap<Key, Event>,
}

impl Cleared {
    /// Whether nothing is cleared, so that there is nothing to follow.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// The rows that are not cleared.
    #[must_use]
    pub fn rows(&self, now: &Attention) -> Vec<Alert> {
        one_battery_each(now.alerts.iter().filter(|a| !self.hides(a)))
    }

    fn hides(&self, alert: &Alert) -> bool {
        self.marks
            .get(&alert.notice.key)
            .is_some_and(|mark| !alert.notice.event.is_new_since(mark))
    }

    /// Clears the notice of `key`. The row of a low battery stands for every part of the device that is low
    /// now, so it clears them all; a part that gets low later is told of.
    pub fn clear(&mut self, now: &Attention, key: &Key) {
        let battery = matches!(key.about, About::Battery(_));
        for alert in &now.alerts {
            let one = &alert.notice;
            let same_row = battery
                && matches!(one.key.about, About::Battery(_))
                && one.key.device == key.device;
            if one.key == *key || same_row {
                self.mark(alert);
            }
        }
    }

    /// Clears every notice there is now.
    pub fn clear_all(&mut self, now: &Attention) {
        for alert in &now.alerts {
            self.mark(alert);
        }
    }

    fn mark(&mut self, alert: &Alert) {
        if !self.hides(alert) {
            let notice = alert.notice.clone();
            self.marks.insert(notice.key, notice.event);
        }
    }

    /// Follows the devices: forgets what is over, and what another event was told of. `stand_in` gives the
    /// id a device is shown by now when it is reached another way (a mouse put on its cable).
    pub fn follow(&mut self, now: &Attention, stand_in: impl Fn(DeviceId) -> Option<DeviceId>) {
        self.move_to_stand_ins(stand_in);
        for key in &now.over {
            self.marks.remove(key);
        }
        for alert in &now.alerts {
            if !self.hides(alert) {
                self.marks.remove(&alert.notice.key);
            }
        }
    }

    fn move_to_stand_ins(&mut self, stand_in: impl Fn(DeviceId) -> Option<DeviceId>) {
        let moved: Vec<(Key, Key)> = self
            .marks
            .keys()
            .filter_map(|key| {
                let device = stand_in(key.device).filter(|now| *now != key.device)?;
                let about = key.about.clone();
                Some((key.clone(), Key { device, about }))
            })
            .collect();
        for (from, to) in moved {
            if let Some(event) = self.marks.remove(&from) {
                self.marks.entry(to).or_insert(event);
            }
        }
    }
}
