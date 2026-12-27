//! Following the device whose page is open: what its own buttons change shows by itself.
//!
//! A short question ([`Glance`]) every few seconds asks which profile and which resolution it uses. Another profile
//! means that everything known is of the old one: it is marked as old at once, and then read again. All of this goes
//! last: it is asked only while no order waits, and is broken off between two reports when one comes. What is moved
//! or typed is never read.

use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use dc_core::{DeviceId, Freshness};
use dc_protocol::input::settings::{Glance, InUse};

use super::settings::Desk;
use super::{
    InputDevices, InputField, InputSetting, InputState, Known, Order, Worker, exchange, hear,
};
use crate::ApiError;
use crate::session::reading::observe;

/// How long until the next look: after an answer, after the first look without one, and after more of them.
pub(super) const PACE: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// The device that is followed.
pub(super) struct Follow {
    id: DeviceId,
    next: Option<Instant>,
    /// Looks without an answer, one after the other.
    misses: usize,
    /// What has to be read again.
    settings: bool,
    keys: bool,
}

impl Follow {
    pub(super) fn is(&self, id: DeviceId) -> bool {
        self.id == id
    }
}

/// How a look ended.
enum Look {
    Answered,
    /// An order came: it is taken up again after it.
    PutOff,
    Silent,
    /// There is no short question for this device.
    Never,
}

impl InputDevices {
    /// Follows the device whose page is open, or none: a profile or resolution chosen on the device itself is then in
    /// its snapshot within a few seconds. Say none while nobody looks at the page, since each look asks the device.
    ///
    /// Not every family has a short question for this; the others are read only by [`Self::read_settings`].
    pub fn follow(&self, id: Option<DeviceId>) {
        let followed = self.shared.followed.lock();
        *followed.unwrap_or_else(PoisonError::into_inner) = id;
        // Only wakes the thread: with a full queue it is awake.
        self.order(Order::Follow);
    }
}

impl Worker {
    /// Takes up what [`InputDevices::follow`] last said.
    pub(super) fn follow_page(&mut self) {
        let wanted = self.shared.followed.lock();
        let wanted = *wanted.unwrap_or_else(PoisonError::into_inner);
        if self.follow.as_ref().map(|f| f.id) == wanted {
            return;
        }
        // What it used may have changed while nobody looked.
        for known in &mut self.known {
            known.in_use.clear();
        }
        // The page has everything read first.
        let next = Instant::now().checked_add(self.dialogs.pace[0]);
        self.follow = wanted.map(|id| Follow {
            id,
            next,
            misses: 0,
            settings: false,
            keys: false,
        });
    }

    /// How long until the next look; `None` when nothing is followed.
    pub(super) fn look_in(&self) -> Option<Duration> {
        let follow = self.follow.as_ref().filter(|_| self.open)?;
        let next = follow.next?;
        Some(next.saturating_duration_since(Instant::now()))
    }

    /// Everything the page shows was read just now, or only the keys.
    pub(super) fn was_read(&mut self, id: DeviceId, keys: bool) {
        if let Some(follow) = self.follow.as_mut().filter(|f| f.id == id) {
            if keys {
                follow.keys = false;
            } else {
                follow.settings = false;
            }
        }
    }

    /// Another profile was chosen from here, or found: its keys are read again too, when they were read before.
    pub(super) fn profile_was_set(&mut self, id: DeviceId) {
        let has_keys = |k: &Known| k.find(id).is_some_and(|(_, s)| s.keys.is_some());
        let keys = self.known.iter().any(has_keys);
        if let Some(follow) = self.follow.as_mut().filter(|f| f.id == id) {
            follow.keys |= keys;
            follow.next = Some(Instant::now());
        }
    }

    /// Has one look, or reads one thing again that is due. Whether the batteries are to be asked now.
    pub(super) fn look(&mut self) -> bool {
        let Some(mut follow) = self.follow.take() else {
            return false;
        };
        let backups = self.shared.backups();
        let mut ask_battery = false;
        let look = match self.at(follow.id) {
            Err(_) => Look::Silent,
            Ok((desk, known)) => {
                let desk = Desk {
                    yields: true,
                    ..desk
                };
                let found = known.find(follow.id);
                match found.map(|(slot, s)| (slot, s.state == InputState::On)) {
                    None => Look::Silent,
                    Some((slot, true)) if follow.settings => {
                        let read = desk.read(known, slot);
                        follow.settings = read.is_err();
                        done(&read)
                    }
                    Some((slot, true)) if follow.keys => {
                        // It gives way to every order, not only to a change of this device.
                        let read = desk.read_keys(known, slot, backups.as_ref(), None);
                        follow.keys = read.is_err();
                        done(&read)
                    }
                    Some((slot, on)) => {
                        let look = desk.look(known, slot, &mut follow);
                        // Not on and it answers: it is back. On and silent: it may be away. The battery says it.
                        let news = match look {
                            Look::Answered => !on,
                            Look::Silent => on && follow.misses == 0,
                            Look::PutOff | Look::Never => false,
                        };
                        if news {
                            known.next = None;
                            ask_battery = true;
                        }
                        look
                    }
                }
            }
        };
        let [soon, later, seldom] = self.dialogs.pace;
        let wait = match look {
            Look::PutOff => Duration::ZERO,
            Look::Answered => {
                follow.misses = 0;
                if follow.settings || follow.keys {
                    Duration::ZERO
                } else {
                    soon
                }
            }
            Look::Silent => {
                follow.misses = follow.misses.saturating_add(1);
                if follow.misses == 1 { later } else { seldom }
            }
            Look::Never => seldom,
        };
        follow.next = Instant::now().checked_add(wait);
        self.follow = Some(follow);
        ask_battery
    }
}

fn done<T>(read: &Result<T, ApiError>) -> Look {
    match read {
        Ok(_) => Look::Answered,
        // Broken off: the service stops, or an order waits.
        Err(ApiError::Shutdown) => Look::PutOff,
        Err(_) => Look::Silent,
    }
}

impl Desk<'_> {
    /// Asks the device in `slot` what it uses now, and compares it with `before`. `None` when there is no short
    /// question for it.
    fn glance(&self, known: &Known, slot: u8, before: &InUse) -> Option<Result<InUse, Look>> {
        let settings = known.snapshots.get(&slot).and_then(|s| s.settings.as_ref());
        let offers = settings.map_or(&[][..], |s| &s.offers);
        let mut glance = (self.dialogs.glance)(known.interface.model, slot, before, offers)?;
        Some(self.hear(known, &mut *glance))
    }

    fn hear(&self, known: &Known, glance: &mut dyn Glance) -> Result<InUse, Look> {
        if let Ok(mut link) = self.bus.open(&known.interface) {
            while !self.pausing()
                && let Some(next) = glance.next()
            {
                match exchange(&mut *link, &next, self.stop()) {
                    Ok(Some(report)) => hear(report, |r| glance.answer(r)),
                    Ok(None) => {}
                    Err(_) => return Err(Look::Silent),
                }
            }
        }
        glance.in_use().ok_or(if self.pausing() {
            Look::PutOff
        } else {
            Look::Silent
        })
    }

    /// Before everything is read: which profile it will be of. A change while it is read is then seen by the next look.
    pub(super) fn note_profile(&self, known: &mut Known, slot: u8) {
        known.in_use.remove(&slot);
        if self.follows
            && let Some(Ok(now)) = self.glance(known, slot, &InUse::default())
            && let Some(profile) = now.profile
        {
            known.in_use.insert(slot, profile);
        }
    }

    fn look(&self, known: &mut Known, slot: u8, follow: &mut Follow) -> Look {
        let before = known.used_before(slot);
        let now = match self.glance(known, slot, &before) {
            None => return Look::Never,
            Some(Err(look)) => return look,
            Some(Ok(now)) => now,
        };
        if let Some(profile) = now.profile {
            known.in_use.insert(slot, profile);
            if before.profile != Some(profile)
                && let Some(snapshot) = known.snapshots.get_mut(&slot)
            {
                let now = self.clock.now();
                snapshot.said_is_old(now);
                if before.profile.is_some() {
                    // What is shown is of the profile before (rule A2).
                    let used = InputSetting::Profile(profile);
                    snapshot.profile_is(&used);
                    if let Some(reading) = snapshot.reading(InputField::Profile) {
                        observe(reading, used, Freshness::Snapshot { read_at: now });
                    }
                }
                follow.settings |= snapshot.settings.is_some();
                follow.keys |= snapshot.keys.is_some();
                known.read.remove(&slot);
                known.keys_read.remove(&slot);
                self.shared.publish(known);
                return Look::Answered;
            }
        }
        let read_at = self.clock.now();
        for value in now.values {
            // One that is the same is not news.
            if before.value(value.field()).is_some_and(|b| *b != value) || is_more(&before, &value)
            {
                known.now_uses(slot, value, Freshness::Snapshot { read_at });
            }
        }
        self.shared.publish(known);
        Look::Answered
    }
}

/// Whether `value` is one that is asked only because another one changed.
fn is_more(before: &InUse, value: &InputSetting) -> bool {
    before.value(value.field()).is_none() && value.field() == InputField::DpiStages
}

impl Known {
    /// What the device used when it was last asked.
    fn used_before(&self, slot: u8) -> InUse {
        let settings = self.snapshots.get(&slot).and_then(|s| s.settings.as_ref());
        let shown = |field| {
            let reading = settings?.values.get(&field)?;
            reading.value().map(|v| v.shown().clone())
        };
        // Where the profile is a setting, it was read with the others.
        let read = match shown(InputField::Profile) {
            Some(InputSetting::Profile(profile)) => Some(profile),
            Some(_) | None => None,
        };
        InUse {
            profile: self.in_use.get(&slot).copied().or(read),
            values: shown(InputField::Dpi).into_iter().collect(),
        }
    }

    /// The device uses `value` now, by its own button.
    fn now_uses(&mut self, slot: u8, value: InputSetting, freshness: Freshness) {
        let snapshot = self.snapshots.get_mut(&slot);
        if let Some(reading) = snapshot.and_then(|s| s.reading(value.field())) {
            observe(reading, value.clone(), freshness);
        }
        if let Some(read) = self.read.get_mut(&slot) {
            read.put(value);
        }
    }
}

impl super::Shared {
    /// Whether an order waits for the thread.
    pub(super) fn busy(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) > 0
    }
}
