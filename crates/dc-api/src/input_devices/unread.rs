//! "Send": changes of a device that never says how it is set, and keeping in its memory what a mouse has now (rule H2).
//!
//! Nothing here becomes a setting of a snapshot: what was sent is told with its time ([`SentNote`]) and is never what the device has.
//! Keeping is offered only after something was changed here, because it also keeps what another program set.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, MutexGuard, PoisonError};

use dc_core::{DeviceId, Timestamp};
pub use dc_protocol::input::unread::{LIGHT_COLOURS, Unread, UnreadOffer};
use dc_protocol::input::{atk::keep, find, unread};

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
    /// When the device said that the report came.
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

const LIGHT_NOT_KEPT: &str =
    "The colour of one light of the strip. Without power the mouse shows its own colours again";

/// The name of a colour that can be sent, with a capital.
fn colour_name(value: u16) -> String {
    let named = LIGHT_COLOURS.get(usize::from(value));
    let mut letters = named.map_or("?", |(name, _)| name).chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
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
        Unread::TopLight => ("Upper light", LIGHT_NOT_KEPT),
        Unread::MiddleLight => ("Middle light", LIGHT_NOT_KEPT),
        Unread::BottomLight => ("Lower light", LIGHT_NOT_KEPT),
    }
}

/// One value, as a choice.
#[must_use]
pub fn unread_value(what: Unread, value: u16) -> String {
    match (what, value) {
        (Unread::SleepAfter | Unread::DimAfter, 0) => "Never".to_owned(),
        (Unread::SleepAfter | Unread::DimAfter | Unread::PollingRate | Unread::Dpi, _) => {
            value.to_string()
        }
        (Unread::TopLight | Unread::MiddleLight | Unread::BottomLight, _) => colour_name(value),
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
        (Unread::TopLight, _) => format!("upper light {}", colour_name(value).to_lowercase()),
        (Unread::MiddleLight, _) => format!("middle light {}", colour_name(value).to_lowercase()),
        (Unread::BottomLight, _) => format!("lower light {}", colour_name(value).to_lowercase()),
    }
}

/// Whether anybody is known to have sent these to this model.
#[must_use]
pub fn not_tried_to_send(snapshot: &InputSnapshot) -> &'static str {
    // gort818's captures and alloyctl are of an Aerox 3 Wireless by its receiver.
    if snapshot.ids == (0x1038, 0x1838) {
        "The maker's app was seen to send the same to this model."
    } else {
        "As far as we know, nobody has tried these changes on this model yet."
    }
}

/// What happens before the original profile is restored. Shown before asking the mouse.
pub const KEEP_PROFILE_WARNING: &str = "The mouse briefly switches to another profile and back. Its pointer speed and button actions may change during the switch. Keep the mouse connected.";

/// Whether this mouse keeps settings by switching profiles temporarily.
#[must_use]
pub fn keeps_by_switching_profiles(snapshot: &InputSnapshot) -> bool {
    let (vendor, product) = snapshot.ids;
    let name = find(vendor, product).and_then(keep::eligible_name);
    name.is_some()
        && snapshot.peripheral.name.as_deref() == name
        && snapshot.settings.as_ref().is_some_and(|settings| {
            settings
                .offers
                .iter()
                .any(|offer| !offer.kept && offer.read_only.is_none())
        })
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
        let snapshots = snapshots.unwrap_or_else(PoisonError::into_inner);
        changed
            && snapshots.get(&id).is_some_and(|snapshot| {
                let (vendor, product) = snapshot.ids;
                keeps_by_switching_profiles(snapshot)
                    || find(vendor, product).is_some_and(unread::can_keep)
            })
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
                if known
                    .snapshots
                    .values()
                    .any(|s| s.peripheral.id == id && keeps_by_switching_profiles(s))
                {
                    let slot = desk.awake(known, id)?;
                    let result = desk.keep_profile(known, slot, model);
                    if let Some(snapshot) = known.snapshots.get_mut(&slot) {
                        if let Some(settings) = &mut snapshot.settings {
                            settings.are_old(desk.clock.now());
                        }
                        snapshot.keys = None;
                    }
                    known.read.remove(&slot);
                    known.keys_read.remove(&slot);
                    let outcome = result?;
                    if outcome == keep::Outcome::ReturnUnconfirmed {
                        // The temporary profile may now be active; a new Keep must not start from it.
                        shared.unread().entry(id).or_default().changed = false;
                    }
                    profile_result(outcome)?;
                    let note = SentNote {
                        what,
                        at: desk.clock.now(),
                    };
                    let mut notes = shared.unread();
                    let notes = notes.entry(id).or_default();
                    notes.changed = false;
                    notes.last = Some(note);
                    return Ok(note);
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
        let gone_out = matches!(end, unread::Delivered::Received | unread::Delivered::Silent);
        if gone_out {
            let mut notes = shared.unread();
            let notes = notes.entry(id).or_default();
            // Nobody said that it is kept, so it can be asked again.
            notes.changed |= what != Sending::Keep;
            notes.last = Some(note);
        }
        match end {
            unread::Delivered::Received => Ok(note),
            unread::Delivered::Silent => Err(refused(SILENT)),
            unread::Delivered::Asleep => Err(refused(ASLEEP)),
            unread::Delivered::NotSent => Err(refused(super::settings::NOT_SENT)),
        }
    }
}

fn profile_result(outcome: keep::Outcome) -> Result<(), ApiError> {
    match outcome {
        keep::Outcome::Returned => Ok(()),
        keep::Outcome::NotSent => Err(refused(super::settings::NOT_SENT)),
        keep::Outcome::SwitchUnconfirmed => Err(refused(
            "The original profile is active. The temporary switch could not be confirmed, so check your settings after switching the mouse off and on.",
        )),
        keep::Outcome::ReturnUnconfirmed => Err(refused(
            "The mouse may still be on the temporary profile. Reconnect it and restore the original profile in ATK HUB before trying again.",
        )),
    }
}

impl Desk<'_> {
    fn keep_profile(
        &self,
        known: &mut Known,
        slot: u8,
        model: &'static dc_protocol::input::Model,
    ) -> Result<keep::Outcome, ApiError> {
        let mut keep = keep::Keep::new(model).ok_or(refused(NOT_HERE))?;
        let mut link = self
            .bus
            .open(&known.interface)
            .map_err(|error| self.lost(known, slot, error))?;
        let finish = AtomicBool::new(false);
        let mut reopened = false;
        while !self.stopping() || keep.outcome() == keep::Outcome::ReturnUnconfirmed {
            let Some(next) = keep.step() else {
                break;
            };
            // Once a profile write was handed to the system, finish the bounded restoration even on shutdown.
            let stop = if keep.outcome() == keep::Outcome::ReturnUnconfirmed {
                &finish
            } else {
                self.stop()
            };
            match exchange(&mut *link, &next, stop) {
                Ok(Some(report)) => hear(report, |r| keep.answer(r)),
                Ok(None) if !next.read => {}
                Ok(None) => break,
                Err(error) => {
                    self.lost(known, slot, error);
                    if reopened || keep.outcome() != keep::Outcome::ReturnUnconfirmed {
                        break;
                    }
                    reopened = true;
                    drop(link);
                    let Ok(again) = self.bus.open(&known.interface) else {
                        break;
                    };
                    link = again;
                    keep.recover();
                }
            }
        }
        Ok(keep.outcome())
    }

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
