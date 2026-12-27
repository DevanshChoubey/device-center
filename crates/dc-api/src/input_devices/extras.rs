//! The settings a keyboard keeps that have no place among those every device can have ([`dc_protocol::input::extras`]): read, changed, and
//! put back. The value something had before its first change here is on the disk before that change is sent, and stays there.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard, PoisonError};

use dc_core::{DeviceId, ReadError, Timestamp};
use dc_protocol::input::extras::{self, End, Item};
pub use dc_protocol::input::extras::{
    Extra, Takes, Tap, action as extra_action, code_of as extra_code,
};
use serde::{Deserialize, Serialize};

use super::backups::Failure;
use super::keys::refused;
use super::more::More;
use super::settings::{Desk, Fault, NO_ANSWER};
use super::{InputDevices, Known, Order, Shared, Worker, exchange, hear, whole};
use crate::{ApiError, Ticket, WriteOutcome};

const FILE: &str = "extras.json";
const LOCK: &str = "extras.lock";

const NO_PLACE: &str = "there is no place to keep the old value, so nothing was changed";
const NOT_KEPT: &str = "the old value could not be written to the disk, so nothing was changed";
const UNREADABLE: &str = "the file extras.json in Device Center's data folder cannot be read, so nothing was changed. It can hold old \
                          values, so it was left as it is";
const OTHER: &str =
    "another Device Center, the app or dcx, changes such a setting now; try again when it is done";
const NOT_READ: &str = "it was not read yet, so its old value is not known. Read it first";
const NOT_OFFERED: &str = "it does not take this value";
const NO_WAY_OUT: &str = "it cannot be sent to another computer from here";
const NO_ORIGINAL: &str = "nothing was changed here, so there is nothing to put back";

/// One of them, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraView {
    /// Which one.
    pub which: Extra,
    /// What the keyboard's own definition calls it; empty for one with a name of ours (`super::extra_words`).
    pub label: String,
    /// The values it takes.
    pub takes: Takes,
    /// What the device said last.
    pub value: Result<u32, ReadError>,
    /// Why it cannot be changed.
    pub read_only: Option<&'static str>,
    /// What it had before the first change here; `None` when it was never changed here.
    pub original: Option<u32>,
}

impl ExtraView {
    /// Whether it has another value than before the first change here.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.original.is_some_and(|o| self.value != Ok(o))
    }
}

/// All of them on one device, as it said at that time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extras {
    /// In the order they are shown.
    pub all: Vec<ExtraView>,
    /// When it was asked.
    pub read_at: Timestamp,
}

/// What something had before its first change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Original {
    device: DeviceId,
    which: Extra,
    value: u32,
    made: Timestamp,
}

/// What is wanted of one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wish {
    Value(u32),
    /// What it had before the first change.
    Original,
}

#[derive(Default)]
pub(super) struct Table {
    dir: Option<PathBuf>,
    devices: BTreeMap<DeviceId, Extras>,
}

fn load(dir: &Path) -> Result<Vec<Original>, Failure> {
    let bytes = whole::read(dir, FILE)?;
    bytes.map_or_else(
        || Ok(Vec::new()),
        |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable),
    )
}

fn save(dir: &Path, all: &[Original]) -> Result<(), Failure> {
    let failed = |_| Failure::Io(ErrorKind::InvalidData);
    let bytes = serde_json::to_vec(all).map_err(failed)?;
    whole::write(dir, FILE, &bytes)
}

impl Shared {
    fn extras(&self) -> MutexGuard<'_, Table> {
        self.extras.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn keep_extras_in(&self, dir: &Path) {
        self.extras().dir = Some(dir.to_owned());
    }

    /// It was unplugged: what it said is not current any more.
    pub(super) fn forget_extras(&self, known: &Known) {
        let mut table = self.extras();
        for snapshot in known.snapshots.values() {
            table.devices.remove(&snapshot.peripheral.id);
        }
    }

    fn originals(&self) -> Vec<Original> {
        let dir = self.extras().dir.clone();
        dir.and_then(|dir| load(&dir).ok()).unwrap_or_default()
    }

    fn view(item: Item, id: DeviceId, originals: &[Original]) -> ExtraView {
        let ours = |o: &&Original| (o.device, o.which) == (id, item.which);
        ExtraView {
            original: originals.iter().find(ours).map(|o| o.value),
            which: item.which,
            label: item.label,
            takes: item.takes,
            value: item.value,
            read_only: item.read_only,
        }
    }

    /// Takes in what the device said of one of them.
    fn take_extra(&self, id: DeviceId, item: Item) {
        let view = Self::view(item, id, &self.originals());
        let mut table = self.extras();
        let all = table.devices.get_mut(&id).map(|e| &mut e.all);
        let place = all.and_then(|all| all.iter_mut().find(|e| e.which == view.which));
        if let Some(place) = place {
            *place = view;
        }
        drop(table);
        (self.repaint)();
    }
}

impl InputDevices {
    /// What a device has of them, as it said when it was last asked. `None` until [`Self::read_extras`] was answered.
    #[must_use]
    pub fn extras(&self, id: DeviceId) -> Option<Extras> {
        self.shared.extras().devices.get(&id).cloned()
    }

    /// Asks a device for all of them.
    ///
    /// [`ApiError::NotSupported`]: none are known for this model.
    #[must_use]
    pub fn read_extras(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::ReadExtras { id, done }));
        ticket
    }

    /// Changes one of them, once it was read. The old value is saved first, and the device is asked afterwards.
    #[must_use]
    pub fn set_extra(&self, id: DeviceId, which: Extra, value: u32) -> Ticket<WriteOutcome> {
        self.wish(id, which, Wish::Value(value))
    }

    /// Puts back what one of them had before its first change here.
    #[must_use]
    pub fn put_extra_back(&self, id: DeviceId, which: Extra) -> Ticket<WriteOutcome> {
        self.wish(id, which, Wish::Original)
    }

    /// Sends a device to the other computer at place `to` ([`Extra::Place`]), when the device says that it knows one there. It is gone from this
    /// computer then, and does not say whether it arrived. Only for a person who was asked first: no scene and no action may call this.
    #[must_use]
    pub fn send_to_computer(&self, id: DeviceId, to: u8) -> Ticket<()> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Leave { id, to, done }));
        ticket
    }

    fn wish(&self, id: DeviceId, which: Extra, wish: Wish) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::SetExtra {
            id,
            which,
            wish,
            done,
        }));
        ticket
    }
}

impl Worker {
    pub(super) fn read_extras(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let shared = Arc::clone(&self.shared);
        let (desk, known) = self.at(id)?;
        let talk = desk
            .awake(known, id)
            .map(|slot| (slot, extras::read(known.interface.model, slot)))?;
        let (slot, talk) = talk;
        let talk = talk.ok_or(ApiError::NotSupported {
            reason: "no such settings are known for this model",
        })?;
        let end = desk.talk_extras(known, slot, talk)?;
        let End::Read(items) = end else {
            shared.extras().devices.remove(&id);
            return Err(refused(NO_ANSWER));
        };
        let originals = shared.originals();
        let view = |item| Shared::view(item, id, &originals);
        let read = Extras {
            all: items.into_iter().map(view).collect(),
            read_at: desk.clock.now(),
        };
        shared.extras().devices.insert(id, read);
        (shared.repaint)();
        Ok(())
    }

    pub(super) fn set_extra(
        &mut self,
        id: DeviceId,
        which: Extra,
        wish: Wish,
    ) -> Result<WriteOutcome, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let dir = shared.extras().dir.clone().ok_or(refused(NO_PLACE))?;
        let _lock = whole::lock(&dir, LOCK)
            .map_err(|_| refused(NOT_KEPT))?
            .ok_or(refused(OTHER))?;
        let read = shared.extras().devices.get(&id).cloned();
        let view = read.and_then(|e| e.all.into_iter().find(|v| v.which == which));
        let view = view.ok_or(refused(NOT_READ))?;
        let old = *view.value.as_ref().map_err(|_| refused(NOT_READ))?;
        if let Some(why) = view.read_only {
            return Err(refused(why));
        }
        let mut originals = load(&dir).map_err(|_| refused(UNREADABLE))?;
        let ours = |o: &&Original| (o.device, o.which) == (id, which);
        let original = originals.iter().find(ours).map(|o| o.value);
        let new = match wish {
            Wish::Value(value) if view.takes.takes(value) => value,
            Wish::Value(_) => return Err(refused(NOT_OFFERED)),
            Wish::Original => original.ok_or(refused(NO_ORIGINAL))?,
        };
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        let talk = extras::set(known.interface.model, slot, which, old, new);
        let talk = talk.ok_or(refused(NOT_OFFERED))?;
        if original.is_none() {
            originals.push(Original {
                device: id,
                which,
                value: old,
                made: desk.clock.now(),
            });
            save(&dir, &originals).map_err(|_| refused(NOT_KEPT))?;
        }
        let end = desk.talk_extras(known, slot, talk);
        if original.is_none()
            && !matches!(
                end,
                Ok(End::Confirmed(_) | End::Differs(_) | End::NotConfirmed(_))
            )
        {
            // Nothing was sent, perhaps because this is not its value any more.
            originals.pop();
            if save(&dir, &originals).is_err() {
                tracing::warn!("an old value that is not needed is still in its file");
            }
        }
        match end? {
            End::Confirmed(item) => {
                shared.take_extra(id, item);
                Ok(WriteOutcome::Confirmed)
            }
            End::Differs(item) => {
                shared.take_extra(id, item);
                Ok(WriteOutcome::NotConfirmed)
            }
            End::Refused(why) => Err(refused(why)),
            End::NotRead(_) | End::Read(_) | End::Left => Err(refused(super::settings::NOT_SENT)),
            End::NotConfirmed(_) => {
                // What it has now nobody knows.
                shared.extras().devices.remove(&id);
                Ok(WriteOutcome::NotConfirmed)
            }
        }
    }
}

impl Worker {
    pub(super) fn leave(&mut self, id: DeviceId, to: u8) -> Result<(), ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        let talk = extras::leave(known.interface.model, slot, to);
        let talk = talk.ok_or(refused(NO_WAY_OUT))?;
        match desk.talk_extras(known, slot, talk)? {
            End::Left => {
                shared.extras().devices.remove(&id);
                // Nothing it said is current any more.
                desk.give_up(known, slot, Fault::Away);
                shared.publish(known);
                Ok(())
            }
            End::Refused(why) => Err(refused(why)),
            End::Read(_)
            | End::Confirmed(_)
            | End::Differs(_)
            | End::NotRead(_)
            | End::NotConfirmed(_) => Err(refused(NO_ANSWER)),
        }
    }
}

impl Desk<'_> {
    fn talk_extras(
        &self,
        known: &mut Known,
        slot: u8,
        mut talk: Box<dyn extras::Talk>,
    ) -> Result<End, ApiError> {
        let mut link = match self.bus.open(&known.interface) {
            Ok(link) => link,
            Err(error) => return Err(self.lost(known, slot, error)),
        };
        while let Some(next) = talk.next() {
            match exchange(&mut *link, &next, self.stop()) {
                Ok(Some(report)) => hear(report, |r| talk.answer(r)),
                // Told to stop.
                Ok(None) => break,
                Err(error) => {
                    self.lost(known, slot, error);
                    break;
                }
            }
        }
        Ok(talk.end())
    }
}
