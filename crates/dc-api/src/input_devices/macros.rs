//! Macros that a mouse stores and plays by itself: what is in it, storing one for a button, and deleting one of ours.
//!
//! The order is fixed. The copy of the buttons is kept first, as for every change of them. Then the copy of the macro goes to
//! the disk, then the macro to the mouse, which is asked for all of it again, and only when it gave that back does the button
//! change. Whatever goes wrong before that leaves every button as it was. The rules that keep other macros safe are in
//! `dc_protocol::input::macros`.
//!
//! What is in a macro is never logged, and a report of "Check my device" says only how many there are.

use std::path::Path;
use std::sync::{Arc, PoisonError};

use dc_core::macros::Macro;
use dc_core::{DeviceId, Freshness, ReadError, Reading};
use dc_protocol::input::guard::Purpose;
use dc_protocol::input::keys::{KeyBackup, NotChanged, PLAYS_MACRO};
use dc_protocol::input::macros::{
    self, ButtonTo, InMouse, MacroDialog, MacroOutcome, MacroReading, NotStored, Place, Progress,
    There,
};
use dc_transport::input::HidError;

use super::backups::Backups;
use super::check::ChangeNote;
use super::keys::{not_changed, not_kept, refused};
use super::macro_copies::{Kept, MacroCopies};
use super::settings::{Desk, Fault, NO_ANSWER, NOT_SENT};
use super::{
    InputDevices, InputSnapshot, KeyAction, KeyChange, KeyPosition, KeyRequest, Known, MacroId,
    Order, OtherAction, Shared, Worker, exchange,
};
use crate::session::reading::update;
use crate::{ApiError, Ticket, WriteOutcome};

pub use dc_core::macros::{
    HOLD_MS, MOST_MS, MOST_STEPS, MOST_TIMES, MOST_WAIT_MS, MacroPlay, MacroPress, MacroStep,
    NoMacro,
};
pub use dc_protocol::input::macros::{Takes, Use as MacroUse, can_press};

const NO_MACROS: &str = "Device Center knows no way to store macros in this device";
const NO_FOLDER: &str = "there is no place to keep a copy of the macro, so nothing is stored";
const NOT_WRITTEN: &str = "the copy of the macro could not be written, so nothing was stored";
const NO_SUCH: &str =
    "Device Center did not store this macro in this mouse, or it is not there any more";
const IN_USE: &str = "a button still plays this macro; put its original back first";
const STILL_THERE: &str = "the mouse said yes and still has the macro";
const STAYS_NOT_WHOLE: &str =
    "Device Center empties a place only when it holds exactly the macro that was stored";
const STAYS_UNPLUGGED: &str = "the mouse was unplugged since, and Device Center can't tell it from another mouse of this model";
const STAYS_UNCONFIRMED: &str =
    "the mouse confirmed no part of it, so Device Center can't tell that it is its own";
/// The most characters of the name of a macro.
pub const MACRO_NAME: usize = 40;

/// What is at the place of a macro of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroThere {
    /// The macro, as it was stored.
    Whole,
    /// Only a part of it: storing it was cut off. No button plays it.
    Part,
    /// Something else. Another program wrote there.
    Other,
}

/// A macro that this app stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredMacro {
    /// Names it.
    pub id: MacroId,
    /// What the person calls it. The mouse does not know it.
    pub name: String,
    /// What it presses.
    pub made_of: Macro,
    /// What the mouse has of it.
    pub there: MacroThere,
    /// The buttons that play it, in every profile.
    pub on: Vec<MacroUse>,
    /// Whether [`InputDevices::delete_macro`] can be asked for.
    pub can_delete: bool,
    /// Why one of which only a part is there cannot be deleted.
    pub stays: Option<&'static str>,
}

/// What a mouse says of its macros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputMacros {
    /// How many there can be.
    pub most: u16,
    /// How many more can be stored.
    pub free: u16,
    /// Not everything could be read, so there may be more room than [`Self::free`] says.
    pub unread: bool,
    /// How many are from other programs. They are not shown, changed or deleted.
    pub others: u16,
    /// Those of this app, the oldest first.
    pub stored: Vec<StoredMacro>,
    /// What one can press.
    pub takes: Takes,
    /// Nobody was seen to store a macro on this model ([`InputSnapshot::macros_not_tried`]).
    pub not_tried: bool,
    /// The same for one with Ctrl, Shift, Alt, Win or a click.
    pub combos_not_tried: bool,
    /// What was read: it plans the next macro, and storing one checks all of it again. `None` only for one that a test of a
    /// front end made up.
    reading: Option<MacroReading>,
}

/// Why [`InputMacros::fits`] refuses a macro that is longer than one place.
pub const MACRO_TOO_LONG: &str = "the macro is too long for this mouse";
/// How many steps one that a test made up takes.
#[cfg(any(test, feature = "testing"))]
const MADE_UP_STEPS: usize = 20;

impl InputMacros {
    /// Whether the mouse can have `new`, whether or not there is room now.
    ///
    /// # Errors
    /// [`ApiError::Refused`] with the reason.
    pub fn fits(&self, new: &Macro) -> Result<(), ApiError> {
        match &self.reading {
            Some(reading) => macros::fits(reading, new).map_err(not_stored),
            #[cfg(any(test, feature = "testing"))]
            None if new.steps().len() <= MADE_UP_STEPS => Ok(()),
            None => Err(refused(MACRO_TOO_LONG)),
        }
    }

    /// Macros that no mouse said, for the tests of a front end.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn made_up((free, most): (u16, u16), others: u16, stored: Vec<StoredMacro>) -> Self {
        Self {
            most,
            free,
            unread: false,
            others,
            stored,
            takes: Takes {
                middle: false,
                wheel: false,
                media: false,
            },
            not_tried: true,
            combos_not_tried: true,
            reading: None,
        }
    }

    /// The macro that `position` plays in `profile`, when it is one of ours and whole.
    #[must_use]
    pub fn on(&self, profile: u8, position: KeyPosition) -> Option<&StoredMacro> {
        let here = MacroUse { profile, position };
        let whole = |m: &&StoredMacro| m.there == MacroThere::Whole && m.on.contains(&here);
        self.stored.iter().find(whole)
    }
}

/// How far a change of the macros is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroStage {
    /// The mouse is read, and then given the macro.
    Storing,
    /// All of it is read back.
    ReadingBack,
    /// The mouse has it. The button is changed.
    Button,
    /// One is being deleted.
    Deleting,
}

/// How storing, giving or deleting a macro ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroEnd {
    /// All of it is done, and the mouse confirmed it.
    Done,
    /// The mouse gave something else back than it was given. No button was changed.
    NotKept,
    /// It could not be asked any more: whether a part of the macro is there is not known. No button was changed.
    CutOff,
    /// The macro is stored, and the mouse did not confirm the button.
    ButtonNotConfirmed,
}

/// What is asked of the macros.
#[derive(Debug, Clone)]
pub(super) enum MacroOrder {
    /// Store a new one for a button.
    Store(KeyPosition, String, Macro),
    /// Give a button one that is there.
    Give(KeyPosition, MacroId),
    Delete(MacroId),
}

impl InputDevices {
    /// Reads which macros a mouse has. They are then in its snapshot, or why there are none.
    ///
    /// Answered as [`Self::read_keys`]. It reads what every button of every profile does, which can take some seconds.
    #[must_use]
    pub fn read_macros(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ReadMacros { id, done });
        ticket
    }

    /// Stores a macro in a mouse, and then gives it to the button at `position` in the profile in use.
    /// [`InputSnapshot::macro_stage`] says how far it is.
    ///
    /// One change at a time, with [`Self::set`] and [`Self::set_key`]. Never sent again by itself.
    #[must_use]
    pub fn store_macro(
        &self,
        id: DeviceId,
        position: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Ticket<MacroEnd> {
        self.order_macro(id, MacroOrder::Store(position, clean(name), new))
    }

    /// Gives a button a macro of ours that is in the mouse.
    #[must_use]
    pub fn give_macro(
        &self,
        id: DeviceId,
        position: KeyPosition,
        given: MacroId,
    ) -> Ticket<MacroEnd> {
        self.order_macro(id, MacroOrder::Give(position, given))
    }

    /// Deletes a macro of ours from the mouse: a sensitive action (rule A4), to be confirmed by the person first. It is refused
    /// while a button of any profile plays it, and when what is in the mouse is not what this app stored.
    #[must_use]
    pub fn delete_macro(&self, id: DeviceId, which: MacroId) -> Ticket<MacroEnd> {
        self.order_macro(id, MacroOrder::Delete(which))
    }

    fn order_macro(&self, id: DeviceId, asked: MacroOrder) -> Ticket<MacroEnd> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Macro { id, asked, done });
        ticket
    }

    pub(super) fn keep_macros_in(&self, dir: &Path) {
        let copies = self.shared.macro_copies.lock();
        *copies.unwrap_or_else(PoisonError::into_inner) = Some(MacroCopies::in_data_dir(dir));
    }
}

/// A name on one line, not too long.
fn clean(name: &str) -> String {
    let visible: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(MACRO_NAME).collect();
    let short = short.trim_end();
    if short.is_empty() { "Macro" } else { short }.to_owned()
}

fn not_stored(why: NotStored) -> ApiError {
    refused(match why {
        NotStored::Mouse(why) | NotStored::NotPossible(why) => why,
        NotStored::Model => NO_MACROS,
        NotStored::NoRoom => "this mouse has no room for another macro",
        NotStored::TooLong => MACRO_TOO_LONG,
        NotStored::PlaceTaken => "another program used the place of the macro meanwhile; try again",
        NotStored::NotOurs => {
            "what is there now is not what Device Center stored, so it is left alone"
        }
        NotStored::InUse(_) => IN_USE,
        NotStored::OtherDevice => "the copy of the macro is of another device",
        NotStored::TooOften => return not_changed(NotChanged::TooOften),
    })
}

/// How a conversation about macros went.
struct Heard {
    outcome: MacroOutcome,
    /// How many reports that change something were given to the system.
    changes: usize,
    error: Option<HidError>,
    stopped: bool,
    /// It was a reading, and ended for a change that is asked for.
    gave_way: bool,
}

impl Heard {
    fn fault(&self) -> Fault {
        match &self.error {
            _ if self.stopped => Fault::Stopping,
            Some(error) => Fault::Hid(error.clone()),
            None => Fault::Silent,
        }
    }
}

impl Shared {
    pub(super) fn macro_copies(&self) -> Option<MacroCopies> {
        let copies = self.macro_copies.lock();
        copies.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Says how far a change is, while its conversation goes on.
    fn macro_stage(&self, id: DeviceId, stage: MacroStage) {
        let mut all = self
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(snapshot) = all.get_mut(&id).filter(|s| s.macro_stage != Some(stage)) else {
            return;
        };
        snapshot.macro_stage = Some(stage);
        drop(all);
        (self.repaint)();
    }
}

impl InputSnapshot {
    /// What it said of its macros is not current any more.
    pub(super) fn macros_are_old(&mut self, now: dc_core::Timestamp) {
        if let Some(macros) = &mut self.macros {
            update(macros, |r| r.make_stale(now));
        }
    }

    /// The macro of ours that a button plays in the profile in use.
    #[must_use]
    pub fn macro_on(&self, position: KeyPosition) -> Option<&StoredMacro> {
        let macros = self.macros.as_ref()?.value()?;
        let map = self.keys.as_ref()?.map.value()?;
        let plays = map.action(position) == Some(KeyAction::Other(OtherAction::Macro));
        macros.on(map.profile, position).filter(|_| plays)
    }

    /// A button that plays a macro of ours can be changed: the macro is kept, so that nothing is lost.
    pub(super) fn free_our_buttons(&mut self) {
        let Some(keys) = &self.keys else { return };
        let positions: Vec<KeyPosition> = keys
            .offers
            .iter()
            .filter(|o| o.read_only.as_deref() == Some(PLAYS_MACRO))
            .map(|o| o.position)
            .filter(|p| self.macro_on(*p).is_some())
            .collect();
        let offers = self.keys.iter_mut().flat_map(|k| &mut k.offers);
        for offer in offers.filter(|o| positions.contains(&o.position)) {
            offer.read_only = None;
        }
    }
}

impl Worker {
    pub(super) fn read_macros(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let copies = self.shared.macro_copies();
        let (desk, known) = self.at(id)?;
        known.is_for_macros(id)?;
        let slot = desk.awake(known, id)?;
        desk.read_macros(known, (slot, id), copies.as_ref(), true)
    }

    /// After the keys were read: a button that plays a macro may play one of ours, which only its macros tell.
    pub(super) fn read_macros_on_keys(&mut self, id: DeviceId) {
        let Some(copies) = self.shared.macro_copies() else {
            return;
        };
        let plays = |known: &Known| {
            let map = known
                .find(id)
                .and_then(|(_, s)| s.keys.as_ref()?.map.value().cloned());
            let mut keys = map.into_iter().flat_map(|m| m.keys);
            keys.any(|k| k.action == KeyAction::Other(OtherAction::Macro))
        };
        if self.known.iter().any(plays) && !copies.all().is_empty() {
            // A failure is told by the page of the macros.
            let _ = self.read_macros(id);
        }
    }

    /// For a report: how many macros there are. `None` for a device that is not asked. Nothing it said before is changed by it.
    pub(super) fn count_macros(&mut self, id: DeviceId) -> Option<Result<Counted, String>> {
        let (desk, known) = self.at(id).ok()?;
        let (slot, snapshot) = known.find(id)?;
        let on = snapshot.state == super::InputState::On && snapshot.stores_macros;
        on.then(|| desk.count_macros(known, slot)).flatten()
    }

    /// After a change was answered: what is there now, and which buttons play it, only the mouse says.
    pub(super) fn macros_again(&mut self, id: DeviceId) {
        let read = |known: &Known| {
            let snapshot = known.find(id).map(|(_, s)| s);
            let old = |s: &InputSnapshot| {
                matches!(
                    s.macros,
                    Some(Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    })
                )
            };
            snapshot.is_some_and(|s| s.state == super::InputState::On && old(s))
        };
        if self.known.iter().any(read) {
            // A failure marks what is shown as old.
            let _ = self.read_macros(id);
        }
    }

    pub(super) fn change_macros(
        &mut self,
        id: DeviceId,
        asked: MacroOrder,
    ) -> Result<MacroEnd, ApiError> {
        let mut note = ChangeNote::of_macros();
        let end = self.change_macros_noted(id, asked, &mut note);
        note.ended(&end.clone().map(|e| match e {
            MacroEnd::Done => WriteOutcome::Confirmed,
            MacroEnd::NotKept | MacroEnd::CutOff | MacroEnd::ButtonNotConfirmed => {
                WriteOutcome::NotConfirmed
            }
        }));
        self.changes.insert(id, note);
        end
    }

    fn change_macros_noted(
        &mut self,
        id: DeviceId,
        asked: MacroOrder,
        note: &mut ChangeNote,
    ) -> Result<MacroEnd, ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let copies = self.shared.macro_copies().ok_or(refused(NO_FOLDER))?;
        let (desk, known) = self.at(id)?;
        known.is_for_macros(id)?;
        let slot = desk.awake(known, id)?;
        let at = (slot, id);
        known.macro_stage(
            slot,
            Some(match asked {
                MacroOrder::Delete(_) => MacroStage::Deleting,
                MacroOrder::Store(..) | MacroOrder::Give(..) => MacroStage::Storing,
            }),
        );
        desk.shared.publish(known);
        let end = match asked {
            MacroOrder::Store(position, name, new) => {
                desk.store_macro(known, at, position, (name, &new), (&backups, &copies), note)
            }
            MacroOrder::Give(position, given) => {
                desk.give_macro(known, at, position, given, (&backups, &copies), note)
            }
            MacroOrder::Delete(which) => desk.delete_macro(known, at, which, &copies, note),
        };
        known.macro_stage(slot, None);
        if let Some(snapshot) = known.snapshots.get_mut(&slot) {
            snapshot.macros_are_old(desk.clock.now());
        }
        desk.shared.publish(known);
        end
    }
}

/// Where the copies of the buttons and of the macros are.
type Folders<'a> = (&'a Backups, &'a MacroCopies);

impl Desk<'_> {
    fn talk_macros(
        &self,
        known: &Known,
        mut dialog: Box<dyn MacroDialog>,
        id: DeviceId,
        gives_way: bool,
    ) -> Heard {
        let mut error = None;
        let mut gave_way = false;
        let mut changes = 0_usize;
        match self.bus.open(&known.interface) {
            Err(e) => error = Some(e),
            Ok(mut link) => {
                while !self.pausing()
                    && let Some(next) = dialog.next()
                {
                    if gives_way && self.shared.changing().contains(&id) {
                        gave_way = true;
                        break;
                    }
                    let sent = next.frame.as_ref().map(|f| f.command().purpose);
                    changes = changes
                        .saturating_add(usize::from(matches!(sent, Some(Purpose::Change { .. }))));
                    if dialog.reads_back() {
                        self.shared.macro_stage(id, MacroStage::ReadingBack);
                    }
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
            changes,
            error,
            stopped: self.pausing(),
            gave_way,
        }
    }

    /// What the mouse has of its macros, for a report. Nothing is kept of it.
    pub(super) fn count_macros(&self, known: &Known, slot: u8) -> Option<Result<Counted, String>> {
        let id = known.snapshots.get(&slot)?.peripheral.id;
        let copies: Vec<_> = self.shared.macro_copies().map_or_default(|c| c.all());
        let copies: Vec<_> = copies.into_iter().map(|k| k.copy).collect();
        let dialog = macros::read(known.interface.model, slot, &copies)?;
        Some(match self.talk_macros(known, dialog, id, false).outcome {
            MacroOutcome::Read(r) => Ok(Counted {
                most: r.most,
                free: r.free,
                others: r.others,
                ours: r.ours.iter().filter(|o| o.there == There::Whole).count(),
            }),
            MacroOutcome::Refused(why) => Err(why.to_string()),
            MacroOutcome::NotRead(_)
            | MacroOutcome::Stored(_)
            | MacroOutcome::NotKept(_)
            | MacroOutcome::NotConfirmed(..)
            | MacroOutcome::Removed
            | MacroOutcome::StillThere => Err("no usable answer".to_owned()),
        })
    }

    /// Reads the macros of the mouse and publishes them.
    fn read_macros(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        copies: Option<&MacroCopies>,
        gives_way: bool,
    ) -> Result<(), ApiError> {
        let mut kept = copies.map_or_default(MacroCopies::all);
        let ours: Vec<_> = kept.iter().map(|k| k.copy.clone()).collect();
        let dialog = macros::read(known.interface.model, slot, &ours);
        let dialog = dialog.ok_or(ApiError::NotSupported { reason: NO_MACROS })?;
        let heard = self.talk_macros(known, dialog, id, gives_way);
        if heard.gave_way {
            return Err(ApiError::WritePending);
        }
        let now = self.clock.now();
        let result = match heard.outcome {
            MacroOutcome::Read(reading) => {
                complete(&reading, &mut kept, copies);
                let shown = shown(&reading, &kept, id, &known.cut_off);
                known.has_macros(
                    slot,
                    Reading::Value {
                        value: shown,
                        freshness: Freshness::Snapshot { read_at: now },
                    },
                );
                Ok(())
            }
            MacroOutcome::Refused(why) => {
                let refusal = not_stored(why);
                let reason = if let ApiError::Refused { reason } = refusal {
                    reason
                } else {
                    NO_MACROS
                };
                known.has_macros(
                    slot,
                    Reading::Unsupported {
                        reason: reason.to_owned(),
                    },
                );
                Ok(())
            }
            MacroOutcome::NotRead(_)
            | MacroOutcome::Stored(_)
            | MacroOutcome::NotKept(_)
            | MacroOutcome::NotConfirmed(..)
            | MacroOutcome::Removed
            | MacroOutcome::StillThere => {
                let error = self.keys_unknown(known, slot, heard.fault());
                if known
                    .snapshots
                    .get(&slot)
                    .is_some_and(|s| s.macros.is_none())
                {
                    known.has_macros(slot, Reading::Error(ReadError::NoReply));
                } else if let Some(snapshot) = known.snapshots.get_mut(&slot) {
                    snapshot.macros_are_old(now);
                }
                Err(error)
            }
        };
        self.shared.publish(known);
        result
    }

    /// What the next macro is planned by: what was read last, unless it is old.
    fn planned_by(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        copies: &MacroCopies,
    ) -> Result<MacroReading, ApiError> {
        let current = |known: &Known| {
            let Some(Reading::Value {
                value,
                freshness: Freshness::Snapshot { .. } | Freshness::Live { .. },
            }) = known.snapshots.get(&at.0)?.macros.as_ref()
            else {
                return None;
            };
            value.reading.clone()
        };
        if let Some(reading) = current(known) {
            return Ok(reading);
        }
        self.read_macros(known, at, Some(copies), false)?;
        let snapshot = known.snapshots.get(&at.0);
        let why = match snapshot.and_then(|s| s.macros.as_ref()) {
            Some(Reading::Unsupported { reason }) => super::settings::reason(reason),
            Some(Reading::Value { .. } | Reading::Error(_)) | None => NO_MACROS,
        };
        current(known).ok_or(refused(why))
    }

    /// Reads one macro of ours back, for a button that gets it or loses it.
    fn confirmed(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        which: MacroId,
        copies: &MacroCopies,
    ) -> Result<InMouse, ApiError> {
        let kept = copies.all().into_iter().find(|k| k.id == which);
        let kept = kept.ok_or(refused(NO_SUCH))?;
        let dialog = macros::confirm(known.interface.model, slot, &kept.copy);
        let heard = self.talk_macros(known, dialog.map_err(not_stored)?, id, false);
        match &heard.outcome {
            MacroOutcome::Stored(there) => Ok(there.clone()),
            MacroOutcome::Refused(why) => Err(not_stored(*why)),
            MacroOutcome::NotRead(_)
            | MacroOutcome::Read(_)
            | MacroOutcome::NotKept(_)
            | MacroOutcome::NotConfirmed(..)
            | MacroOutcome::Removed
            | MacroOutcome::StillThere => Err(self.unsent(known, slot, &heard)),
        }
    }

    fn store_macro(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        position: KeyPosition,
        (name, new): (String, &Macro),
        folders: Folders<'_>,
        note: &mut ChangeNote,
    ) -> Result<MacroEnd, ApiError> {
        let (backups, copies) = folders;
        // Nothing is stored for a button that cannot get it.
        let mut backup = self.backup_for(known, at, position, backups)?;
        let reading = self.planned_by(known, at, copies)?;
        let copy = macros::place(&reading, new).map_err(not_stored)?;
        let mut kept = Kept {
            id: MacroCopies::new_id().map_err(|_| refused(NOT_WRITTEN))?,
            name,
            device: at.1,
            made: self.clock.now(),
            copy,
        };
        copies.keep(&kept).map_err(|failure| {
            tracing::warn!(?failure, "the copy of a macro was not written");
            refused(NOT_WRITTEN)
        })?;
        match self.put(known, at, &mut kept, &mut backup, folders, note) {
            Ok(Ok(there)) => {
                let to = (position, ButtonTo::Macro(&there));
                self.set_button(known, at, to, &mut backup, folders, note)
                    .map(ended)
            }
            Ok(Err(end)) => Ok(end),
            Err(error) => Err(error),
        }
    }

    fn give_macro(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        position: KeyPosition,
        given: MacroId,
        folders: Folders<'_>,
        note: &mut ChangeNote,
    ) -> Result<MacroEnd, ApiError> {
        let mut backup = self.backup_for(known, at, position, folders.0)?;
        let there = self.confirmed(known, at, given, folders.1)?;
        let to = ButtonTo::Macro(&there);
        self.set_button(known, at, (position, to), &mut backup, folders, note)
            .map(ended)
    }

    fn delete_macro(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        which: MacroId,
        copies: &MacroCopies,
        note: &mut ChangeNote,
    ) -> Result<MacroEnd, ApiError> {
        let kept = copies.all().into_iter().find(|k| k.id == which);
        let kept = kept.ok_or(refused(NO_SUCH))?;
        let same = known.cut_off.contains(&which);
        let dialog = macros::remove(known.interface.model, at.0, &kept.copy, same);
        let heard = self.talk_macros(known, dialog.map_err(not_stored)?, at.1, false);
        note.sent = Some(heard.changes);
        match &heard.outcome {
            MacroOutcome::Removed => {
                copies.forget(which);
                known.cut_off.remove(&which);
                Ok(MacroEnd::Done)
            }
            MacroOutcome::StillThere => Err(refused(STILL_THERE)),
            MacroOutcome::Refused(why) => Err(not_stored(*why)),
            MacroOutcome::NotKept(_) => Ok(MacroEnd::NotKept),
            MacroOutcome::NotConfirmed(..) if heard.changes > 0 => {
                self.keys_unknown(known, at.0, heard.fault());
                Ok(MacroEnd::CutOff)
            }
            MacroOutcome::NotConfirmed(..)
            | MacroOutcome::NotRead(_)
            | MacroOutcome::Read(_)
            | MacroOutcome::Stored(_) => Err(self.unsent(known, at.0, &heard)),
        }
    }

    /// Nothing was sent that changes the mouse.
    fn unsent(&self, known: &mut Known, slot: u8, heard: &Heard) -> ApiError {
        let error = self.keys_unknown(known, slot, heard.fault());
        if error == refused(NO_ANSWER) {
            refused(NOT_SENT)
        } else {
            error
        }
    }

    /// Stores what `kept` is of. When it is there, read back whole, it can go on a button.
    fn put(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        kept: &mut Kept,
        backup: &mut super::backups::Kept,
        (backups, copies): Folders<'_>,
        note: &mut ChangeNote,
    ) -> Result<Result<InMouse, MacroEnd>, ApiError> {
        let (model, now) = (known.interface.model, self.clock.now());
        let dialog = macros::store(model, slot, &mut backup.backup, &kept.copy, now);
        let ready = dialog.map_err(not_stored).and_then(|dialog| {
            // It has the time of this change now, which must outlive this program.
            backups.update(id, backup).map_err(not_kept)?;
            Ok(dialog)
        });
        let dialog = ready.inspect_err(|_| copies.forget(kept.id))?;
        known.cut_off.insert(kept.id);
        let heard = self.talk_macros(known, dialog, id, false);
        note.sent = Some(heard.changes);
        let mut came_to = |progress| {
            kept.copy.came_to(progress);
            if let Err(failure) = copies.keep(kept) {
                // It stays "begun", so that less is allowed with it, not more.
                tracing::warn!(?failure, "the copy of a macro was not updated");
            }
        };
        match &heard.outcome {
            MacroOutcome::Stored(there) => {
                came_to(Progress::Whole);
                Ok(Ok(there.clone()))
            }
            MacroOutcome::NotKept(progress) => {
                came_to(*progress);
                Ok(Err(MacroEnd::NotKept))
            }
            MacroOutcome::NotConfirmed(_, progress) if heard.changes > 0 => {
                came_to(*progress);
                self.keys_unknown(known, slot, heard.fault());
                Ok(Err(MacroEnd::CutOff))
            }
            MacroOutcome::Refused(why) => {
                copies.forget(kept.id);
                Err(not_stored(*why))
            }
            MacroOutcome::NotConfirmed(..)
            | MacroOutcome::NotRead(_)
            | MacroOutcome::Read(_)
            | MacroOutcome::Removed
            | MacroOutcome::StillThere => {
                copies.forget(kept.id);
                Err(self.unsent(known, slot, &heard))
            }
        }
    }

    /// Changes a button to or from a macro of ours, and takes in how that ended. What it plays now is read back first: only
    /// one that is whole can be given back later.
    fn set_button(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        (position, to): (KeyPosition, ButtonTo<'_>),
        kept: &mut super::backups::Kept,
        (backups, copies): Folders<'_>,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let plays = known
            .snapshots
            .get(&slot)
            .and_then(|s| s.macro_on(position));
        let ours = match plays.map(|m| m.id) {
            Some(which) => vec![self.confirmed(known, (slot, id), which, copies)?],
            None => Vec::new(),
        };
        self.shared.macro_stage(id, MacroStage::Button);
        known.macro_stage(slot, Some(MacroStage::Button));
        let (model, now) = (known.interface.model, self.clock.now());
        let backup: &mut KeyBackup = &mut kept.backup;
        let dialog = macros::set_button(model, slot, backup, position, to, &ours, now);
        let dialog = dialog.map_err(not_changed)?;
        backups.update(id, kept).map_err(not_kept)?;
        let requested = match to {
            ButtonTo::Macro(_) => KeyRequest::Macro(position),
            ButtonTo::Key(change) => KeyRequest::One(position, change),
        };
        self.run_keys(known, slot, (requested, dialog), backups, note)
    }

    /// Takes a macro of ours from a button. `None` when the button plays none.
    pub(super) fn off_macro(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        (position, change): (KeyPosition, KeyChange),
        backups: &Backups,
        note: &mut ChangeNote,
    ) -> Option<Result<WriteOutcome, ApiError>> {
        let copies = self.shared.macro_copies()?;
        known.snapshots.get(&at.0)?.macro_on(position)?;
        let mut kept = match self.backup(known, at.0, at.1, backups, true) {
            Ok(kept) => kept,
            Err(error) => return Some(Err(error)),
        };
        let to = (position, ButtonTo::Key(change));
        let end = self.set_button(known, at, to, &mut kept, (backups, &copies), note);
        known.macro_stage(at.0, None);
        if let Some(snapshot) = known.snapshots.get_mut(&at.0) {
            snapshot.macros_are_old(self.clock.now());
        }
        Some(end)
    }

    /// The copy of the buttons, for a button that can have a macro.
    fn backup_for(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        position: KeyPosition,
        backups: &Backups,
    ) -> Result<super::backups::Kept, ApiError> {
        if known.snapshots.get(&slot).is_none_or(|s| s.keys.is_none()) {
            self.read_keys(known, slot, Some(backups), None)?;
        }
        let snapshot = known.snapshots.get_mut(&slot);
        if let Some(snapshot) = snapshot {
            snapshot.free_our_buttons();
            if let Some(keys) = &snapshot.keys {
                keys.possible(KeyRequest::Macro(position))?;
            }
        }
        self.backup(known, slot, id, backups, true)
    }
}

/// What a report says of the macros of a mouse.
pub(super) struct Counted {
    pub(super) most: u16,
    pub(super) free: u16,
    pub(super) others: u16,
    pub(super) ours: usize,
}

fn ended(button: WriteOutcome) -> MacroEnd {
    match button {
        WriteOutcome::Confirmed => MacroEnd::Done,
        WriteOutcome::NotConfirmed => MacroEnd::ButtonNotConfirmed,
    }
}

/// A macro that is there whole was stored, also when this program ended before it noted that.
fn complete(reading: &MacroReading, kept: &mut [Kept], copies: Option<&MacroCopies>) {
    let whole = |index| {
        let mut ours = reading.ours.iter();
        ours.any(|o| o.of == index && o.there == There::Whole)
    };
    for (index, one) in kept.iter_mut().enumerate() {
        if whole(index) && one.copy.progress() != Progress::Whole {
            one.copy.came_to(Progress::Whole);
            if let Some(Err(failure)) = copies.map(|c| c.keep(one)) {
                tracing::warn!(?failure, "the copy of a macro was not updated");
            }
        }
    }
}

/// What the page shows. The copy of a macro that is not there is one of another mouse of this model, or was deleted by
/// another program; only for the mouse it was stored in is something else in its place worth telling.
fn shown(
    reading: &MacroReading,
    kept: &[Kept],
    device: DeviceId,
    cut_off: &std::collections::BTreeSet<MacroId>,
) -> InputMacros {
    let stored = reading.ours.iter().filter_map(|ours| {
        let kept = kept.get(ours.of)?;
        let here = kept.device == device;
        let begun = matches!(kept.copy.progress(), Progress::Begun(taken) if taken > 0);
        let there = match ours.there {
            There::Whole => MacroThere::Whole,
            There::Part if here => MacroThere::Part,
            There::Other if here => MacroThere::Other,
            There::Part | There::Other | There::Nothing => return None,
        };
        let can_delete = ours.on.is_empty()
            && match there {
                MacroThere::Whole => true,
                MacroThere::Part => begun && cut_off.contains(&kept.id),
                MacroThere::Other => false,
            };
        let stays = match there {
            MacroThere::Part if can_delete => None,
            MacroThere::Part => Some(match kept.copy.place() {
                Place::Sector(_) => STAYS_NOT_WHOLE,
                Place::Number(_) if !cut_off.contains(&kept.id) => STAYS_UNPLUGGED,
                Place::Number(_) => STAYS_UNCONFIRMED,
            }),
            MacroThere::Whole | MacroThere::Other => None,
        };
        Some(StoredMacro {
            stays,
            id: kept.id,
            name: kept.name.clone(),
            made_of: kept.copy.made_of().clone(),
            there,
            on: ours.on.clone(),
            can_delete,
        })
    });
    let mut stored: Vec<StoredMacro> = stored.collect();
    // Two copies of the same bytes at the same place are one macro.
    let mut seen = Vec::new();
    stored.retain(|m| {
        let place = reading
            .ours
            .iter()
            .find(|o| kept.get(o.of).is_some_and(|k| k.id == m.id));
        let key = place.map(|o| (o.place, m.there));
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    InputMacros {
        most: reading.most,
        free: reading.free,
        unread: reading.unread,
        others: reading.others,
        stored,
        takes: reading.takes,
        not_tried: reading.not_tried,
        combos_not_tried: reading.combos_not_tried,
        reading: Some(reading.clone()),
    }
}

impl Known {
    /// Macros are for mice: a receiver can have a keyboard with such a memory, too, and that is left alone.
    fn is_for_macros(&self, id: DeviceId) -> Result<(), ApiError> {
        let known = self.find(id).is_some_and(|(_, s)| s.stores_macros);
        let no = ApiError::NotSupported { reason: NO_MACROS };
        known.then_some(()).ok_or(no)
    }

    fn has_macros(&mut self, slot: u8, macros: Reading<InputMacros>) {
        if let Some(snapshot) = self.snapshots.get_mut(&slot) {
            snapshot.macros = Some(macros);
            snapshot.free_our_buttons();
        }
    }

    fn macro_stage(&mut self, slot: u8, stage: Option<MacroStage>) {
        if let Some(snapshot) = self.snapshots.get_mut(&slot) {
            snapshot.macro_stage = stage;
        }
    }
}
