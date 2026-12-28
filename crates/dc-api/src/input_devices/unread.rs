//! "Send": changes of a device that never says how it is set, and keeping in its memory what a mouse has now (rule H2).
//!
//! Nothing here becomes a setting of a snapshot: what was sent is told with its time ([`SentNote`]) and is never what the device has.
//! Keeping is offered only after something was changed here, because it also keeps what another program set.

use std::collections::BTreeMap;
use std::sync::{Arc, MutexGuard, PoisonError};

use dc_core::{DeviceId, Timestamp};
pub use dc_protocol::input::unread::{Unread, UnreadOffer};
use dc_protocol::input::{find, unread};

use super::keys::refused;
use super::more::More;
use super::settings::Desk;
use super::{InputDevices, InputSnapshot, Known, Order, Shared, Worker, exchange, hear};
use crate::{ApiError, Ticket};

const NOT_HERE: &str = "this cannot be sent to this device";
const ASLEEP: &str =
    "the device sleeps or is out of reach, so it did not get this. Move it and send it again";
const SILENT: &str =
    "it was sent, and the device did not say that it came. Nobody can say whether it took it";
const NOTHING_CHANGED: &str =
    "nothing was changed here since it was connected, so there is nothing to keep";

/// What is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sending {
    /// One of the values of [`unread_offers`].
    Value(Unread, u16),
    /// Keep in its memory what it has now ([`InputDevices::can_keep`]).
    Keep,
}

/// What was sent last, and when. It says nothing about what the device has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentNote {
    /// What it was.
    pub what: Sending,
    /// When the device said that the report came, or when it went out to one that never says so.
    pub at: Timestamp,
}

/// What the service remembers of a device while it is connected.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Notes {
    last: Option<SentNote>,
    /// Something was changed or sent that is not kept yet.
    changed: bool,
}

/// What can be sent to a device that never says how it is set. Empty for every other one.
#[must_use]
pub fn unread_offers(snapshot: &InputSnapshot) -> &'static [UnreadOffer] {
    let (vendor, product) = snapshot.ids;
    find(vendor, product).map_or(&[], unread::offers)
}

/// The title of something that can be sent, and the line under it.
#[must_use]
pub fn unread_title(what: Unread) -> (&'static str, &'static str) {
    match what {
        Unread::PollingRate => (
            "Polling rate",
            "How often the mouse reports to the computer, in times a second",
        ),
        Unread::Dpi => (
            "DPI",
            "Takes the place of all DPI steps stored in the mouse: its button then has only this one",
        ),
        Unread::SleepAfter => ("Sleep when not used", "Minutes until it sleeps"),
        Unread::DimAfter => (
            "Dims its lights",
            "Seconds without use until they get dark. The same command sets full brightness and turns the smart mode of the lights off",
        ),
        Unread::PressDepth => (
            "How deep all keys must go",
            "In millimetres. Every key gets the same, also those you had set to another depth. When it is unplugged, the keyboard goes back to what it has stored",
        ),
        Unread::RapidTrigger => (
            "Rapid trigger for all keys",
            "Each key reacts as soon as it changes direction. When the keyboard is unplugged, it goes back to what it has stored",
        ),
    }
}

/// One value, as a choice.
#[must_use]
pub fn unread_value(what: Unread, value: u16) -> String {
    match (what, value) {
        (Unread::SleepAfter | Unread::DimAfter, 0) => "Never".to_owned(),
        (Unread::PressDepth, _) => millimetres(value),
        (Unread::RapidTrigger, 0) => "Off".to_owned(),
        (Unread::RapidTrigger, _) => "On".to_owned(),
        (Unread::SleepAfter | Unread::DimAfter | Unread::PollingRate | Unread::Dpi, _) => {
            value.to_string()
        }
    }
}

/// One value, in a sentence.
#[must_use]
pub fn unread_line(what: Unread, value: u16) -> String {
    match (what, value) {
        (Unread::PollingRate, _) => format!("{value} a second"),
        (Unread::Dpi, _) => format!("{value} DPI"),
        (Unread::SleepAfter, 0) => "never sleep".to_owned(),
        (Unread::SleepAfter, 1) => "sleep after 1 minute".to_owned(),
        (Unread::SleepAfter, _) => format!("sleep after {value} minutes"),
        (Unread::DimAfter, 0) => "never dim".to_owned(),
        (Unread::DimAfter, _) => format!("dim after {value} seconds"),
        (Unread::PressDepth, _) => format!("{} mm for all keys", millimetres(value)),
        (Unread::RapidTrigger, 0) => "rapid trigger off for all keys".to_owned(),
        (Unread::RapidTrigger, _) => "rapid trigger on for all keys".to_owned(),
    }
}

/// Hundredths of a millimetre, as a number of millimetres.
fn millimetres(hundredths: u16) -> String {
    format!("{}.{}", hundredths / 100, hundredths % 100 / 10)
}

/// Whether anybody is known to have sent these to this model.
#[must_use]
pub fn not_tried_to_send(snapshot: &InputSnapshot) -> &'static str {
    // gort818's captures and alloyctl are of an Aerox 3 Wireless by its receiver.
    if snapshot.ids == (0x1038, 0x1838) {
        "The maker's app was seen to send the same to this model."
    } else if snapshot.ids == (0x1038, 0x1628) {
        "Others have sent both to this model, but nobody has yet with Device Center."
    } else if snapshot.ids == (0x1038, 0x1642) {
        "Others have sent the depth to this model. As far as we know, nobody has tried rapid trigger this way yet."
    } else {
        "As far as we know, nobody has tried these changes on this model yet."
    }
}

impl Shared {
    fn unread(&self) -> MutexGuard<'_, BTreeMap<DeviceId, Notes>> {
        self.unread.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The device confirmed a change.
    pub(super) fn was_changed(&self, id: DeviceId) {
        self.unread().entry(id).or_default().changed = true;
    }

    /// It was unplugged: what was not kept is gone.
    pub(super) fn forget_sent(&self, known: &Known) {
        let mut notes = self.unread();
        for snapshot in known.snapshots.values() {
            notes.remove(&snapshot.peripheral.id);
        }
    }
}

impl InputDevices {
    /// What was sent last to a device since it was connected.
    #[must_use]
    pub fn last_sent(&self, id: DeviceId) -> Option<SentNote> {
        self.shared.unread().get(&id)?.last
    }

    /// Whether a device can be told to keep what it has now: it would lose that else, there is a command for it, and something
    /// was changed or sent here since it was connected.
    #[must_use]
    pub fn can_keep(&self, id: DeviceId) -> bool {
        let changed = self.shared.unread().get(&id).is_some_and(|n| n.changed);
        let snapshots = self.shared.snapshots.lock();
        let ids = snapshots
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .map(|s| s.ids);
        let model = ids.and_then(|(vendor, product)| find(vendor, product));
        changed && model.is_some_and(unread::can_keep)
    }

    /// Sends something that nothing can confirm, once. The answer says that the device got it, never that it took it.
    ///
    /// An error can also come after it was sent: its text says so.
    #[must_use]
    pub fn send_unread(&self, id: DeviceId, what: Sending) -> Ticket<SentNote> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Send { id, what, done }));
        ticket
    }
}

impl Worker {
    pub(super) fn send_unread(
        &mut self,
        id: DeviceId,
        what: Sending,
    ) -> Result<SentNote, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let model = known.interface.model;
        let delivery = match what {
            Sending::Value(what, value) => unread::send(model, what, value),
            Sending::Keep => {
                if !shared.unread().get(&id).is_some_and(|n| n.changed) {
                    return Err(refused(NOTHING_CHANGED));
                }
                unread::keep(model)
            }
        };
        let delivery = delivery.ok_or(refused(NOT_HERE))?;
        let slot = desk.awake(known, id)?;
        let end = desk.deliver(known, slot, delivery)?;
        let note = SentNote {
            what,
            at: desk.clock.now(),
        };
        let gone_out = matches!(
            end,
            unread::Delivered::Received | unread::Delivered::Silent | unread::Delivered::Sent
        );
        if gone_out {
            let mut notes = shared.unread();
            let notes = notes.entry(id).or_default();
            // Nobody said that it is kept, so it can be asked again.
            notes.changed |= what != Sending::Keep;
            notes.last = Some(note);
        }
        match end {
            unread::Delivered::Received | unread::Delivered::Sent => Ok(note),
            unread::Delivered::Silent => Err(refused(SILENT)),
            unread::Delivered::Asleep => Err(refused(ASLEEP)),
            unread::Delivered::NotSent => Err(refused(super::settings::NOT_SENT)),
        }
    }
}

impl Desk<'_> {
    fn deliver(
        &self,
        known: &mut Known,
        slot: u8,
        mut delivery: unread::Delivery,
    ) -> Result<unread::Delivered, ApiError> {
        let mut link = match self.bus.open(&known.interface) {
            Ok(link) => link,
            Err(error) => return Err(self.lost(known, slot, error)),
        };
        while let Some(next) = delivery.step() {
            match exchange(&mut *link, &next, self.stop()) {
                Ok(Some(report)) => hear(report, |r| delivery.answer(r)),
                // Told to stop: whether it came is not known.
                Ok(None) => return Ok(unread::Delivered::Silent),
                Err(error) => {
                    // Nobody knows how far it came.
                    self.lost(known, slot, error);
                    return Ok(unread::Delivered::Silent);
                }
            }
        }
        Ok(delivery.end())
    }
}
