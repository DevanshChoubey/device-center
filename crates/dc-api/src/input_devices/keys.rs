//! What the keys and buttons of a device do: reading it, changing one, putting one or all back.
//!
//! Before the first change of a profile its whole map is kept on disk (`backups.rs`), and nothing is sent before
//! that. The rules that keep a mouse usable are in `dc_protocol::input::keys`.

use std::path::Path;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use dc_core::{DeviceId, Freshness, ReadError, Reading, Timestamp};
use dc_protocol::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};
use dc_transport::input::HidError;

use super::backups::{Backups, Failure};
use super::settings::{Desk, FRESH, Fault, NO_ANSWER};
use super::{
    DepthLimits, InputDevices, InputSnapshot, KeyChange, KeyDepth, KeyMap, KeyOffer, KeyPosition,
    Known, Order, Shared, Worker, exchange,
};
use crate::session::reading::update;
use crate::{ApiError, Ticket, WriteOutcome};

const NO_KEYS: &str = "Device Center does not know the keys of this model, or not by this way of \
                       connecting it";
const NO_FOLDER: &str =
    "there is no place to keep a copy of what the keys do, so nothing is changed";
const NOT_KEPT: &str = "the copy of what the keys do could not be written, so nothing was changed";
const UNREADABLE: &str = "the copy of what the keys did cannot be read, so nothing was changed. It is \
                          left as it is, in the folder key-backups of Device Center's data";
const NO_COPY: &str =
    "nothing was changed from here in this profile, so there is nothing to put back";
const REACHED_ANOTHER: &str = "the last change reached another key than the one that was asked for, so Device Center \
                               changes no more keys of this device. Put that key right with another program";
const OTHER_PROFILE: &str = "the device changed to another profile meanwhile; try again";

/// The keys and buttons of a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputKeys {
    /// Its keys, in the order they are shown.
    pub offers: Vec<KeyOffer>,
    /// What each does, in the profile that was in use when it was read.
    pub map: Reading<KeyMap>,
    /// How far magnetic keys are pressed. Read only; empty when it has none.
    pub depths: Vec<KeyDepth>,
    /// The depths it takes, when that is known.
    pub limits: Option<DepthLimits>,
    /// Whether there is a copy of this profile to go back to: one is kept before the first change.
    pub has_backup: bool,
    /// The last change, unless the device confirmed it.
    pub change: Option<KeyWrite>,
}

impl InputDevices {
    /// Keeps copies of key maps in the app's data folder `dir`, where the id key is too. Without it no key can be
    /// changed.
    pub fn keep_backups_in(&self, dir: &Path) {
        let mut backups = self
            .shared
            .backups
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *backups = Some(Backups::in_data_dir(dir));
    }

    /// Reads what the keys and buttons of a device do. It is then in its snapshot.
    ///
    /// Answered as [`Self::read_settings`]. A mouse can take some seconds.
    #[must_use]
    pub fn read_keys(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ReadKeys { id, done });
        ticket
    }

    /// Changes what one key or button does, in the profile in use; [`KeyChange::Original`] puts it back. Before the
    /// first change of a profile, a copy of all its keys is kept on disk; when that fails, nothing is sent.
    ///
    /// Answered as [`Self::set`], and one at a time with it.
    #[must_use]
    pub fn set_key(
        &self,
        id: DeviceId,
        position: KeyPosition,
        change: KeyChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::One(position, change))
    }

    /// Puts every key of the profile in use back as it was before the first change.
    ///
    /// Not confirmed when some key could not be put back; [`KeyWrite::NotConfirmed`] says which.
    #[must_use]
    pub fn restore_keys(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::PutAllBack)
    }

    fn change_keys(&self, id: DeviceId, requested: KeyRequest) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ChangeKeys {
            id,
            requested,
            done,
        });
        ticket
    }
}

impl Shared {
    fn backups(&self) -> Option<Backups> {
        let backups = self.backups.lock();
        backups.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// What was asked of the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRequest {
    /// One key.
    One(KeyPosition, KeyChange),
    /// Every key as in the copy.
    PutAllBack,
}

/// A change of the keys that the device has not confirmed. [`InputKeys::map`] is still what it last said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyWrite {
    /// It is on its way.
    Pending {
        /// What was asked.
        requested: KeyRequest,
        /// Since when.
        since: Timestamp,
    },
    /// The device did not say that it did all of it.
    NotConfirmed {
        /// What was asked.
        requested: KeyRequest,
        /// The keys that do something else than was asked, as the device said afterwards. Empty when it did not
        /// say.
        differing: Vec<KeyPosition>,
    },
    /// Another key was changed than the one that was asked for. Nothing more was sent, and no key of this device is
    /// changed any more until its keys do something else.
    OtherChanged {
        /// What was asked.
        requested: KeyRequest,
        /// The keys that were changed and should not have been.
        changed: Vec<KeyPosition>,
    },
}

/// The profile whose keys were read, and when.
pub(super) struct KeysRead {
    profile: u8,
    at: Instant,
}

impl InputKeys {
    /// The device cannot be asked as of `now`.
    pub(super) fn are_old(&mut self, now: Timestamp) {
        update(&mut self.map, |r| r.make_stale(now));
    }
}

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// Nothing was sent that changes the device, for this reason.
fn not_changed(why: NotChanged) -> ApiError {
    match why {
        NotChanged::Model => refused("the keys of this device cannot be changed here"),
        NotChanged::NoSuchKey => ApiError::InvalidValue { what: "key" },
        NotChanged::ReadOnly(why) => refused(why),
        NotChanged::OtherDevice => refused("the copy of what the keys did is of another device"),
        NotChanged::OtherProfile => refused(OTHER_PROFILE),
        NotChanged::BadBackup => refused(UNREADABLE),
        NotChanged::LeftClick => refused("no button would be left for the left click"),
        NotChanged::NoWayBack => refused("what this key does could not be put back later"),
        NotChanged::OtherPlaces => {
            refused("the keys of this keyboard are not where they are expected")
        }
        NotChanged::Depth => ApiError::InvalidValue { what: "depth" },
        NotChanged::NotPossible => refused("a key of this keyboard cannot do this"),
        NotChanged::TooOften => refused(
            "the memory of the device was written to a moment ago, or too often today; try again \
             later",
        ),
    }
}

fn not_kept(failure: Failure) -> ApiError {
    // Without the path, which has the name of the user.
    tracing::warn!(?failure, "a copy of the keys was not read or written");
    refused(match failure {
        Failure::Unreadable => UNREADABLE,
        Failure::Io(_) => NOT_KEPT,
    })
}

impl InputSnapshot {
    fn take_keys(&mut self, reading: &KeyReading, has_backup: bool, now: Timestamp) {
        let old = self.keys.take();
        // A change that failed is told until the device says something new.
        let change = old
            .filter(|old| old.map.value() == Some(&reading.map))
            .and_then(|old| old.change);
        self.keys = Some(InputKeys {
            offers: reading.offers.clone(),
            map: Reading::Value {
                value: reading.map.clone(),
                freshness: Freshness::Snapshot { read_at: now },
            },
            depths: reading.depths.clone(),
            limits: reading.limits,
            has_backup,
            change,
        });
    }
}

impl Worker {
    pub(super) fn read_keys(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let backups = self.shared.backups();
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        desk.read_keys(known, slot, backups.as_ref()).map(|_| ())
    }

    pub(super) fn change_keys(
        &mut self,
        id: DeviceId,
        requested: KeyRequest,
    ) -> Result<WriteOutcome, ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let (desk, known) = self.at(id)?;
        let keys = known.find(id).and_then(|(_, s)| s.keys.as_ref());
        if let Some(KeyWrite::OtherChanged { .. }) = keys.and_then(|k| k.change.as_ref()) {
            return Err(refused(REACHED_ANOTHER));
        }
        // What is known not to be possible is not worth waking it for.
        if let (KeyRequest::One(position, _), Some((_, snapshot))) = (requested, known.find(id))
            && let Some(keys) = &snapshot.keys
        {
            let offer = keys.offers.iter().find(|o| o.position == position);
            let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
            if let Some(why) = &offer.read_only {
                return Err(refused(super::settings::reason(why)));
            }
        }
        let slot = desk.awake(known, id)?;
        desk.change_keys(known, slot, id, requested, &backups)
    }
}

/// How a conversation about keys went.
struct Heard {
    outcome: KeyOutcome,
    error: Option<HidError>,
    stopped: bool,
}

impl Heard {
    /// Why the device could not be asked, or asked again.
    fn fault(&self) -> Fault {
        match &self.error {
            _ if self.stopped => Fault::Stopping,
            Some(error) => Fault::Hid(error.clone()),
            None => Fault::Silent,
        }
    }
}

impl Desk<'_> {
    fn talk_keys(&self, known: &Known, mut dialog: Box<dyn KeyDialog>) -> Heard {
        let mut error = None;
        match self.bus.open(&known.interface) {
            Err(e) => error = Some(e),
            Ok(mut link) => {
                while !self.stopping()
                    && let Some(next) = dialog.next()
                {
                    match exchange(&mut *link, &next, self.stop()) {
                        Ok(Some(report)) => dialog.answer(&report),
                        Ok(None) => {}
                        Err(e) => {
                            error = Some(e);
                            break;
                        }
                    }
                }
            }
        }
        Heard {
            outcome: dialog.outcome(),
            error,
            stopped: self.stopping(),
        }
    }

    /// Reads the whole map of the profile in use and publishes it.
    fn read_keys(
        &self,
        known: &mut Known,
        slot: u8,
        backups: Option<&Backups>,
    ) -> Result<KeyReading, ApiError> {
        // The conversation is with the device of the interface itself, not with others of its receiver.
        let dialog = (slot == 0)
            .then(|| keys::read(known.interface.model, known.interface.ids))
            .flatten();
        let dialog = dialog.ok_or(ApiError::NotSupported { reason: NO_KEYS })?;
        let heard = self.talk_keys(known, dialog);
        let result = match &heard.outcome {
            KeyOutcome::Read(reading)
            | KeyOutcome::Confirmed(reading)
            | KeyOutcome::Differs(reading, _)
            | KeyOutcome::OtherChanged(reading, _) => {
                self.keys_are(known, slot, reading, backups);
                Ok(reading.clone())
            }
            KeyOutcome::Refused(why) => Err(not_changed(*why)),
            // It answered, and is not the model it looked like.
            KeyOutcome::NotRead(ReadError::ModelNotRecognised) if heard.error.is_none() => {
                known.keys_are_old(slot, self.clock.now());
                Err(ApiError::NotSupported { reason: NO_KEYS })
            }
            KeyOutcome::NotRead(_) | KeyOutcome::NotConfirmed(_) => {
                Err(self.keys_unknown(known, slot, heard.fault()))
            }
        };
        self.shared.publish(known);
        result
    }

    /// The device said this about its keys just now.
    fn keys_are(
        &self,
        known: &mut Known,
        slot: u8,
        reading: &KeyReading,
        backups: Option<&Backups>,
    ) {
        let profile = reading.map.profile;
        if let Some(snapshot) = known.snapshots.get_mut(&slot) {
            let id = snapshot.peripheral.id;
            let kept = backups.map(|b| b.load(id, profile));
            let has_backup = matches!(kept, Some(Ok(Some(_))));
            snapshot.take_keys(reading, has_backup, self.clock.now());
        }
        let at = Instant::now();
        known.keys_read.insert(slot, KeysRead { profile, at });
    }

    /// The device could not be asked for its keys: what it said before is not current any more.
    fn keys_unknown(&self, known: &mut Known, slot: u8, fault: Fault) -> ApiError {
        known.keys_are_old(slot, self.clock.now());
        match fault {
            Fault::Silent => {
                // It may be only this conversation that failed; the battery is asked next.
                known.next = None;
                refused(NO_ANSWER)
            }
            Fault::Away | Fault::Hid(_) | Fault::Stopping => self.give_up(known, slot, fault),
        }
    }

    /// The copy for the profile in use. For a change (`make`), the first one is made when there is none.
    fn backup(
        &self,
        known: &mut Known,
        slot: u8,
        id: DeviceId,
        backups: &Backups,
        make: bool,
    ) -> Result<KeyBackup, ApiError> {
        let fresh = |r: &&KeysRead| r.at.elapsed() < FRESH;
        if let Some(read) = known.keys_read.get(&slot).filter(fresh)
            && let Some(backup) = backups.load(id, read.profile).map_err(not_kept)?
        {
            return Ok(backup);
        }
        let reading = self.read_keys(known, slot, Some(backups))?;
        let profile = reading.map.profile;
        if let Some(backup) = backups.load(id, profile).map_err(not_kept)? {
            return Ok(backup);
        }
        if !make {
            return Err(refused(NO_COPY));
        }
        let new = keys::back_up(&reading).ok_or(not_changed(NotChanged::Model))?;
        let first = backups.keep_first(id, new).map_err(not_kept)?;
        if let Some(keys) = known.keys(slot) {
            keys.has_backup = true;
        }
        Ok(first)
    }

    fn change_keys(
        &self,
        known: &mut Known,
        slot: u8,
        id: DeviceId,
        requested: KeyRequest,
        backups: &Backups,
    ) -> Result<WriteOutcome, ApiError> {
        let make = match requested {
            KeyRequest::One(_, KeyChange::Original) | KeyRequest::PutAllBack => false,
            KeyRequest::One(..) => true,
        };
        let mut backup = self.backup(known, slot, id, backups, make)?;
        let (model, now) = (known.interface.model, self.clock.now());
        let dialog = match requested {
            KeyRequest::One(position, change) => {
                keys::change(model, &mut backup, position, change, now)
            }
            KeyRequest::PutAllBack => keys::restore(model, &mut backup, now),
        };
        let dialog = dialog.map_err(not_changed)?;
        // It has the time of this change now, which must outlive this program.
        backups.update(id, &backup).map_err(not_kept)?;
        if let Some(keys) = known.keys(slot) {
            keys.change = Some(KeyWrite::Pending {
                requested,
                since: now,
            });
        }
        self.shared.publish(known);
        let heard = self.talk_keys(known, dialog);
        let result = self.changed(known, slot, requested, &heard, backups);
        self.shared.publish(known);
        result
    }

    /// Takes in how a change ended.
    fn changed(
        &self,
        known: &mut Known,
        slot: u8,
        requested: KeyRequest,
        heard: &Heard,
        backups: &Backups,
    ) -> Result<WriteOutcome, ApiError> {
        let ended = |known: &mut Known, change| {
            if let Some(keys) = known.keys(slot) {
                keys.change = change;
            }
        };
        let not_confirmed = |differing| {
            Some(KeyWrite::NotConfirmed {
                requested,
                differing,
            })
        };
        match &heard.outcome {
            // `Read`: it did already what was asked, and nothing had to be written.
            KeyOutcome::Read(reading) | KeyOutcome::Confirmed(reading) => {
                self.keys_are(known, slot, reading, Some(backups));
                ended(known, None);
                Ok(WriteOutcome::Confirmed)
            }
            KeyOutcome::Differs(reading, places) => {
                self.keys_are(known, slot, reading, Some(backups));
                ended(known, not_confirmed(places.clone()));
                Ok(WriteOutcome::NotConfirmed)
            }
            KeyOutcome::OtherChanged(reading, places) => {
                tracing::warn!(keys = places.len(), "a change reached other keys");
                self.keys_are(known, slot, reading, Some(backups));
                let changed = places.clone();
                ended(known, Some(KeyWrite::OtherChanged { requested, changed }));
                Ok(WriteOutcome::NotConfirmed)
            }
            KeyOutcome::Refused(why) => {
                ended(known, None);
                if *why == NotChanged::OtherProfile {
                    // What is shown is of a profile that is not in use any more.
                    known.keys_are_old(slot, self.clock.now());
                }
                Err(not_changed(*why))
            }
            KeyOutcome::NotRead(_) => {
                ended(known, None);
                Err(self.keys_unknown(known, slot, heard.fault()))
            }
            KeyOutcome::NotConfirmed(_) => {
                ended(known, not_confirmed(Vec::new()));
                let error = self.keys_unknown(known, slot, heard.fault());
                if error == ApiError::Shutdown {
                    return Err(error);
                }
                Ok(WriteOutcome::NotConfirmed)
            }
        }
    }
}

impl Known {
    fn keys(&mut self, slot: u8) -> Option<&mut InputKeys> {
        self.snapshots.get_mut(&slot)?.keys.as_mut()
    }

    /// What the device in `slot` said of its keys is not current any more.
    pub(super) fn keys_are_old(&mut self, slot: u8, now: Timestamp) {
        self.keys_read.remove(&slot);
        if let Some(keys) = self.keys(slot) {
            keys.are_old(now);
        }
    }
}
