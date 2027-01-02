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
use std::time::Duration;

use dc_core::macros::Macro;
use dc_core::{DeviceId, Freshness, ReadError, Reading};
use dc_protocol::input::guard::Purpose;
use dc_protocol::input::keys::{KeyBackup, KeyOutcome, NotChanged, PLAYS_MACRO};
use dc_protocol::input::macros::{
    self, ButtonTo, InMouse, MacroDialog, MacroOutcome, MacroReading, NotStored, Place, Progress,
    There,
};
use dc_transport::input::{HidError, InputLink};

use super::backups::Backups;
use super::check::ChangeNote;
use super::keys::{not_changed, not_kept, refused};
use super::macro_copies::{Kept, MacroCopies};
use super::settings::{Desk, Fault, NO_ANSWER, NOT_SENT};
use super::{
    InputDevices, InputSnapshot, KeyAction, KeyChange, KeyPosition, KeyRequest, Known, MacroId,
    Order, OtherAction, Shared, Worker, exchange, hear,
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
const NOT_THERE: &str = "this macro is not in this mouse, so nothing was deleted";
const IS_THERE: &str = "only an entry whose macro is not in the mouse can be hidden";
const NOT_HIDDEN: &str = "the entry could not be written, so it stays in the list";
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
    /// Nothing: another program deleted it, or this is another mouse of the model.
    Gone,
    /// The mouse does not say for certain. Reading it again can tell.
    Unsure,
    /// It is damaged, by its checksum: nobody can tell whose it is, and reading it again does not help.
    Damaged,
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
    /// Whether [`InputDevices::hide_macro`] can be asked for.
    pub can_hide: bool,
    /// Why one of which only a part is there cannot be deleted.
    pub stays: Option<&'static str>,
}

impl StoredMacro {
    /// One that was read back whole a moment ago.
    pub(super) fn seen(kept: &Kept, on: Vec<MacroUse>) -> Self {
        Self {
            id: kept.id,
            name: kept.name.clone(),
            made_of: kept.copy.made_of().clone(),
            there: MacroThere::Whole,
            on,
            // Only a reading of every button tells.
            can_delete: false,
            can_hide: false,
            stays: None,
        }
    }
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
    /// Why nothing can be stored although the mouse did not say that it is full. It can be over at the next reading.
    pub unsure: Option<&'static str>,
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

/// Why there are no macros in a mouse that says so itself.
pub const NO_MACRO_MEMORY: &str = "this mouse says that it has no memory for macros";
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
            unsure: None,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroEnd {
    /// All of it is done, and the mouse confirmed it.
    Done,
    /// The mouse gave something else back than it was given. No button was changed.
    NotKept,
    /// It could not be asked any more: whether a part of the macro is there is not known. No button was changed.
    CutOff,
    /// The macro is stored, and the mouse did not confirm the button.
    ButtonNotConfirmed,
    /// The macro was stored, and the button was not changed, for this reason.
    ButtonRefused(ApiError),
}

/// What is asked of the macros.
#[derive(Debug, Clone)]
pub(super) enum MacroOrder {
    /// Store a new one for a button.
    Store(KeyPosition, String, Macro),
    /// Give a button one that is there.
    Give(KeyPosition, MacroId),
    Delete(MacroId),
    /// From the list only.
    Hide(MacroId),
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

    /// Takes a macro from the list that is not in the mouse any more, or in whose place is something else. Its copy stays on
    /// this computer, so that it is shown again when the macro turns up in this mouse again. Nothing is sent.
    #[must_use]
    pub fn hide_macro(&self, id: DeviceId, which: MacroId) -> Ticket<MacroEnd> {
        self.order_macro(id, MacroOrder::Hide(which))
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
        self.shared.take_turns_in(dir);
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
        NotStored::Damaged(_) => super::settings::reason(&why.to_string()),
        NotStored::Mouse(why) | NotStored::NotPossible(why) => why,
        NotStored::Model => NO_MACROS,
        NotStored::NoMemory => NO_MACRO_MEMORY,
        NotStored::OtherMemory => {
            "the memory of this mouse is of a kind that no two sources say how to store a macro in"
        }
        NotStored::NoRoom => "this mouse has no room for another macro",
        NotStored::TooLong => MACRO_TOO_LONG,
        NotStored::PlaceTaken => "another program used the place of the macro meanwhile; try again",
        NotStored::NotOurs => {
            "what is there now is not what Device Center stored, so it is left alone"
        }
        NotStored::NotThere => NOT_THERE,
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
        let keys = self.keys.as_ref()?;
        let map = keys.map.value()?;
        let own = keys.own.iter().find(|(on, _)| *on == position);
        if let Some((_, own)) = own {
            return Some(own);
        }
        let macros = self.macros.as_ref()?.value()?;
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
        let shared = Arc::clone(&self.shared);
        let (desk, known) = self.at(id)?;
        known.is_for_macros(id)?;
        let slot = desk.awake(known, id)?;
        let _turn = shared.turn_if_there_is_one()?;
        desk.read_macros(known, (slot, id), copies.as_ref(), true)
    }

    /// For a report: how many macros there are. `None` for a device that is not asked. Nothing it said before is changed by it.
    pub(super) fn count_macros(&mut self, id: DeviceId) -> Option<Result<Counted, String>> {
        let shared = Arc::clone(&self.shared);
        let (desk, known) = self.at(id).ok()?;
        let (slot, snapshot) = known.find(id)?;
        let on = snapshot.state == super::InputState::On && snapshot.stores_macros;
        if !on {
            return None;
        }
        match shared.turn_if_there_is_one() {
            Ok(_turn) => desk.count_macros(known, slot),
            Err(error) => Some(Err(error.to_string())),
        }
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
        if let MacroOrder::Hide(which) = asked {
            return self.hide_macro(id, which);
        }
        let mut note = ChangeNote::of_macros();
        let end = self.change_macros_noted(id, asked, &mut note);
        note.ended(&end.clone().map(|e| match e {
            MacroEnd::Done => WriteOutcome::Confirmed,
            MacroEnd::NotKept
            | MacroEnd::CutOff
            | MacroEnd::ButtonNotConfirmed
            | MacroEnd::ButtonRefused(_) => WriteOutcome::NotConfirmed,
        }));
        self.changes.insert(id, note);
        end
    }

    /// Nothing is asked of the mouse, and nothing is lost: when the macro is there after all, it is shown again.
    fn hide_macro(&mut self, id: DeviceId, which: MacroId) -> Result<MacroEnd, ApiError> {
        let copies = self.shared.macro_copies().ok_or(refused(NO_FOLDER))?;
        let shared = Arc::clone(&self.shared);
        let known = self.known.iter_mut().find(|k| k.find(id).is_some());
        let known = known.ok_or(ApiError::DeviceUnknown)?;
        let mut snapshots = known.snapshots.values_mut();
        let snapshot = snapshots.find(|s| s.peripheral.id == id);
        let snapshot = snapshot.ok_or(ApiError::DeviceUnknown)?;
        let Some(Reading::Value { value, .. }) = &mut snapshot.macros else {
            return Err(refused(NO_SUCH));
        };
        let one = value.stored.iter().find(|m| m.id == which);
        if !one.ok_or(refused(NO_SUCH))?.can_hide {
            return Err(refused(IS_THERE));
        }
        copies.hide(which).map_err(|failure| {
            tracing::warn!(?failure, "the copy of a macro was not hidden");
            refused(NOT_HIDDEN)
        })?;
        value.stored.retain(|m| m.id != which);
        shared.publish(known);
        Ok(MacroEnd::Done)
    }

    fn change_macros_noted(
        &mut self,
        id: DeviceId,
        asked: MacroOrder,
        note: &mut ChangeNote,
    ) -> Result<MacroEnd, ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let copies = self.shared.macro_copies().ok_or(refused(NO_FOLDER))?;
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        known.is_for_macros(id)?;
        let slot = desk.awake(known, id)?;
        // Before anything is read that decides what is written.
        let _turn = shared.turn()?;
        let at = (slot, id);
        known.macro_stage(
            slot,
            Some(match asked {
                MacroOrder::Delete(_) | MacroOrder::Hide(_) => MacroStage::Deleting,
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
            MacroOrder::Hide(_) => Err(refused(NO_SUCH)),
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
        dialog: Box<dyn MacroDialog>,
        id: DeviceId,
        gives_way: bool,
    ) -> Heard {
        match self.bus.open(&known.interface) {
            Ok(mut link) => self.talk_macros_by(Ok(&mut *link), dialog, id, gives_way),
            Err(error) => self.talk_macros_by(Err(error), dialog, id, gives_way),
        }
    }

    /// The same by a handle that is open already.
    fn talk_macros_by(
        &self,
        opened: Result<&mut dyn InputLink, HidError>,
        mut dialog: Box<dyn MacroDialog>,
        id: DeviceId,
        gives_way: bool,
    ) -> Heard {
        let mut error = None;
        let mut gave_way = false;
        let mut changes = 0_usize;
        match opened {
            Err(e) => error = Some(e),
            Ok(link) => {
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
                    match exchange(link, &next, self.stop()) {
                        Ok(Some(report)) => hear(report, |r| dialog.answer(r)),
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
        let dialog = macros::read(known.interface.model, slot, &self.kept_macros())?;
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
            MacroOutcome::Refused(why) if !why.is_of_the_mouse() => {
                // It has macros, and something is not certain now. What was read before is not current.
                match known.snapshots.get_mut(&slot) {
                    Some(s) if matches!(s.macros, Some(Reading::Value { .. })) => {
                        s.macros_are_old(now);
                    }
                    Some(_) | None => {
                        known.has_macros(slot, Reading::Error(ReadError::NotReported));
                    }
                }
                Err(not_stored(why))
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
        // A macro takes a place, so it is asked first whether its button can get it, with everything that button does now.
        self.can_give(known, at, position, (&copy, &backup.backup), copies)?;
        let mut kept = Kept {
            id: MacroCopies::new_id().map_err(|_| refused(NOT_WRITTEN))?,
            name,
            device: at.1,
            made: self.clock.now(),
            copy,
            hidden: false,
        };
        copies.keep(&kept).map_err(|failure| {
            tracing::warn!(?failure, "the copy of a macro was not written");
            refused(NOT_WRITTEN)
        })?;
        match self.put(known, at, &mut kept, &mut backup, folders, note) {
            Ok(Ok(there)) => {
                let to = (position, ButtonTo::Macro(&there));
                let end = self.set_button(known, at, to, &mut backup, folders, note);
                known.has_macro(at.0, &kept);
                if end == Ok(WriteOutcome::Confirmed) {
                    known.plays_macro(at.0, position, Some(kept.id));
                }
                // The macro is in the mouse, whatever became of the button.
                Ok(end.map_or_else(MacroEnd::ButtonRefused, ended))
            }
            Ok(Err(end)) => Ok(end),
            Err(error) => Err(error),
        }
    }

    /// Whether a button can get the macro of `copy`, which is not stored yet. Nothing is written.
    fn can_give(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        position: KeyPosition,
        (copy, backup): (&macros::MacroCopy, &KeyBackup),
        copies: &MacroCopies,
    ) -> Result<(), ApiError> {
        let ours = self.played_now(known, (slot, id), position, copies)?;
        let model = known.interface.model;
        let dialog = macros::can_give(model, slot, backup, position, copy, (&ours, &[]));
        let heard = self.talk_keys(known, dialog.map_err(not_changed)?, None);
        match heard.outcome {
            KeyOutcome::Read(_) => Ok(()),
            KeyOutcome::Refused(why) => Err(not_changed(why)),
            KeyOutcome::NotRead(_)
            | KeyOutcome::NotConfirmed(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::NotStored(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..) => {
                let error = self.keys_unknown(known, slot, heard.fault());
                Err(if error == refused(NO_ANSWER) {
                    refused(NOT_SENT)
                } else {
                    error
                })
            }
        }
    }

    /// The macro of ours that a button plays, read back: only one that is whole can be given back later.
    fn played_now(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        position: KeyPosition,
        copies: &MacroCopies,
    ) -> Result<Vec<InMouse>, ApiError> {
        let snapshot = known.snapshots.get(&slot);
        let plays = snapshot.and_then(|s| s.macro_on(position)).map(|m| m.id);
        Ok(match plays {
            Some(which) => vec![self.confirmed(known, (slot, id), which, copies)?],
            None => Vec::new(),
        })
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
        let end = self.set_button(known, at, (position, to), &mut backup, folders, note)?;
        if end == WriteOutcome::Confirmed {
            known.plays_macro(at.0, position, Some(given));
        }
        Ok(ended(end))
    }

    /// Whether what the mouse says now lets this one be deleted. Something that was read before the mouse was away is not
    /// what it says now.
    fn can_delete(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        which: MacroId,
        copies: &MacroCopies,
    ) -> Result<(), ApiError> {
        self.planned_by(known, at, copies)?;
        let snapshot = known.snapshots.get(&at.0);
        let macros = snapshot.and_then(|s| s.macros.as_ref()?.value());
        let one = macros.and_then(|m| m.stored.iter().find(|m| m.id == which));
        match one {
            None => Err(refused(NO_SUCH)),
            Some(one) if one.can_delete => Ok(()),
            Some(one) if one.there == MacroThere::Gone => Err(refused(NOT_THERE)),
            Some(one) if !one.on.is_empty() => Err(refused(IN_USE)),
            Some(_) => Err(not_stored(NotStored::NotOurs)),
        }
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
        self.can_delete(known, at, which, copies)?;
        // One that is there whole says itself that it is ours.
        let is_part = kept.copy.progress() != Progress::Whole;
        let same = is_part && known.cut_off.contains(&which);
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        // Emptying a place is a write like any other: it rests, and it counts for the day.
        let mut backup = self.backup(known, at.0, at.1, &backups, true)?;
        self.let_rest(&backup.backup);
        let (model, now) = (known.interface.model, self.clock.now());
        let copy = &kept.copy;
        let dialog = macros::remove(model, at.0, &mut backup.backup, copy, same, now);
        let dialog = dialog.map_err(not_stored)?;
        backups.update(at.1, &backup).map_err(not_kept)?;
        let held = if same { known.held.take() } else { None };
        let heard = match held {
            Some(mut link) => {
                let heard = self.talk_macros_by(Ok(&mut *link), dialog, at.1, false);
                if heard.error.is_none() {
                    known.held = Some(link);
                } else {
                    known.lose_touch();
                }
                heard
            }
            None => self.talk_macros(known, dialog, at.1, false),
        };
        note.sent = Some(heard.changes);
        match &heard.outcome {
            MacroOutcome::Removed => {
                // Every record of what was there in this mouse is over with it.
                let same = |k: &Kept| k.device == at.1 && k.copy.is_same(&kept.copy);
                for one in copies.all().into_iter().filter(same) {
                    copies.forget(one.id);
                }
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
        let heard = match self.bus.open(&known.interface) {
            Ok(mut link) => {
                let heard = self.talk_macros_by(Ok(&mut *link), dialog, id, false);
                let done = matches!(heard.outcome, MacroOutcome::Stored(_));
                if heard.error.is_none() && heard.changes > 0 && !done {
                    // The older handle, when there is one, tells of this one too.
                    known.held.get_or_insert(link);
                    known.cut_off.insert(kept.id);
                }
                heard
            }
            Err(error) => self.talk_macros_by(Err(error), dialog, id, false),
        };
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
                copies.took_over(kept);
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

    /// The copies of all macros that this app stored.
    fn kept_macros(&self) -> Vec<macros::MacroCopy> {
        let copies = self.shared.macro_copies().map_or_default(|c| c.all());
        copies.into_iter().map(|kept| kept.copy).collect()
    }

    /// The macros of ours that this mouse gives back whole now, of those for which `is` holds, the newest of each place. A
    /// number or a sector alone never says that what is there is ours, and neither does a record: it can be of another mouse of
    /// the model.
    ///
    /// `Err` with those that would have been asked for, when another Device Center has the turn: an answer to it could be taken.
    pub(super) fn own_macros(
        &self,
        known: &Known,
        slot: u8,
        is: impl Fn(&macros::MacroCopy) -> bool,
    ) -> Result<Vec<Kept>, Vec<Kept>> {
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        let all = self.shared.macro_copies().map_or_default(|c| c.all());
        let mut asked: Vec<Kept> = all.into_iter().filter(|k| is(&k.copy)).collect();
        asked.reverse();
        let Some(id) = id.filter(|_| !asked.is_empty()) else {
            return Ok(Vec::new());
        };
        let turn = (!self.shared.has_turn()).then(|| self.shared.turn_if_there_is_one());
        let Ok(_turn) = turn.transpose() else {
            return Err(asked);
        };
        let places: std::collections::BTreeSet<Place> =
            asked.iter().map(|k| k.copy.place()).collect();
        let mut own: Vec<Kept> = Vec::new();
        for place in places {
            // Each place is read once, however many records there are of it.
            let of_it = asked.iter().filter(|k| k.copy.place() == place);
            let of_it: Vec<_> = of_it.map(|k| k.copy.clone()).collect();
            let Ok(dialog) = macros::confirm_one_of(known.interface.model, slot, &of_it) else {
                continue;
            };
            let heard = self.talk_macros(known, dialog, id, false);
            if let MacroOutcome::Stored(there) = heard.outcome {
                let is_it = |k: &&Kept| k.copy.is_same(there.copy());
                own.extend(asked.iter().find(is_it).cloned());
            }
        }
        Ok(own)
    }

    /// Waits until the memory rested from the write before this one, which was the macro of this button. When that does not
    /// end, the count refuses the next one.
    pub(super) fn let_rest(&self, backup: &KeyBackup) {
        const STEP: Duration = Duration::from_millis(50);
        // A little more than it rests.
        const STEPS: u8 = 25;
        for _ in 0..STEPS {
            if self.pausing() || !backup.must_rest(self.clock.now()) {
                return;
            }
            std::thread::sleep(STEP);
        }
    }

    /// Changes a button to or from a macro of ours, and takes in how that ended.
    fn set_button(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        (position, to): (KeyPosition, ButtonTo<'_>),
        kept: &mut super::backups::Kept,
        (backups, copies): Folders<'_>,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let ours = self.played_now(known, (slot, id), position, copies)?;
        self.shared.macro_stage(id, MacroStage::Button);
        known.macro_stage(slot, Some(MacroStage::Button));
        self.let_rest(&kept.backup);
        let (model, now) = (known.interface.model, self.clock.now());
        let backup: &mut KeyBackup = &mut kept.backup;
        let dialog = macros::set_button(model, slot, backup, position, to, (&ours, &[]), now);
        let dialog = dialog.map_err(not_changed)?;
        backups.update(id, kept).map_err(not_kept)?;
        let requested = match to {
            ButtonTo::Macro(_) => KeyRequest::Macro(position),
            ButtonTo::Key(change) => KeyRequest::One(position, change),
        };
        self.run_keys(known, slot, (requested, dialog), backups, note)
    }

    /// Takes a macro of ours from a button, or changes one whose copy has such a macro for its original. `None` when neither is
    /// so.
    pub(super) fn off_macro(
        &self,
        known: &mut Known,
        at: (u8, DeviceId),
        (position, change): (KeyPosition, KeyChange),
        backups: &Backups,
        note: &mut ChangeNote,
    ) -> Option<Result<WriteOutcome, ApiError>> {
        let copies = self.shared.macro_copies()?;
        let snapshot = known.snapshots.get(&at.0)?;
        let no_original = |s: &InputSnapshot| {
            let keys = s.keys.as_ref();
            keys.is_some_and(|k| k.no_original.contains(&position))
        };
        if snapshot.macro_on(position).is_none() && !no_original(snapshot) {
            return None;
        }
        if let Err(error) = self.shared.can_take_turns() {
            return Some(Err(error));
        }
        let mut kept = match self.backup(known, at.0, at.1, backups, true) {
            Ok(kept) => kept,
            Err(error) => return Some(Err(error)),
        };
        let to = (position, ButtonTo::Key(change));
        let end = self.set_button(known, at, to, &mut kept, (backups, &copies), note);
        known.macro_stage(at.0, None);
        if end == Ok(WriteOutcome::Confirmed) {
            known.plays_macro(at.0, position, None);
        }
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
        // No mouse with macros says this; if one did, the button is not called done.
        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => MacroEnd::ButtonNotConfirmed,
    }
}

/// A macro that is there whole was stored, also when this program ended before it noted that.
fn complete(reading: &MacroReading, kept: &mut [Kept], copies: Option<&MacroCopies>) {
    let whole = |index| {
        let mut ours = reading.ours.iter();
        ours.any(|o| o.of == index && o.there == There::Whole)
    };
    // Of several records of the same bytes at one place the newest is the one that counts.
    let copies_of: Vec<_> = kept.iter().map(|k| k.copy.clone()).collect();
    let is_newest = |index: usize| {
        let one = copies_of.get(index);
        let mut later = copies_of.iter().skip(index.saturating_add(1));
        one.is_some_and(|one| !later.any(|c| c.is_same(one)))
    };
    for (index, one) in kept.iter_mut().enumerate() {
        let news = one.hidden || one.copy.progress() != Progress::Whole;
        if whole(index) && is_newest(index) && news {
            one.copy.came_to(Progress::Whole);
            one.hidden = false;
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
        let kept = kept.get(ours.of).filter(|k| !k.hidden)?;
        let here = kept.device == device;
        let begun = matches!(kept.copy.progress(), Progress::Begun(taken) if taken > 0);
        let there = match ours.there {
            There::Whole => MacroThere::Whole,
            There::Part if here => MacroThere::Part,
            There::Other if here && kept.copy.progress() == Progress::Whole => MacroThere::Other,
            There::Nothing if here && kept.copy.progress() == Progress::Whole => MacroThere::Gone,
            There::Unsure if here => MacroThere::Unsure,
            There::Damaged if here => MacroThere::Damaged,
            There::Part | There::Other | There::Nothing | There::Unsure | There::Damaged => {
                return None;
            }
        };
        let can_delete = ours.on.is_empty()
            && match there {
                MacroThere::Whole => true,
                MacroThere::Part => begun && cut_off.contains(&kept.id),
                MacroThere::Other | MacroThere::Gone | MacroThere::Unsure | MacroThere::Damaged => {
                    false
                }
            };
        let stays = match there {
            MacroThere::Part if can_delete => None,
            MacroThere::Part => Some(match kept.copy.place() {
                Place::Sector(_) => STAYS_NOT_WHOLE,
                Place::Number(_) if !cut_off.contains(&kept.id) => STAYS_UNPLUGGED,
                Place::Number(_) => STAYS_UNCONFIRMED,
            }),
            MacroThere::Whole
            | MacroThere::Other
            | MacroThere::Gone
            | MacroThere::Unsure
            | MacroThere::Damaged => None,
        };
        let can_hide = match there {
            MacroThere::Gone | MacroThere::Other | MacroThere::Damaged => true,
            MacroThere::Whole | MacroThere::Part | MacroThere::Unsure => false,
        };
        Some(StoredMacro {
            can_hide,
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
    // Two copies of the same bytes at the same place are one macro, which has the newest name.
    let of = |m: &StoredMacro| kept.iter().find(|k| k.id == m.id).map(|k| &k.copy);
    let mut seen: Vec<&macros::MacroCopy> = Vec::new();
    stored.reverse();
    stored.retain(|m| {
        let copy = of(m);
        let new = copy.is_some_and(|c| !seen.iter().any(|s| s.is_same(c)));
        seen.extend(copy);
        new
    });
    stored.reverse();
    // Every other one is of another program, or not known for one of ours in this mouse.
    let shown: std::collections::BTreeSet<Place> = stored
        .iter()
        .filter(|m| matches!(m.there, MacroThere::Whole | MacroThere::Part))
        .filter_map(|m| Some(kept.iter().find(|k| k.id == m.id)?.copy.place()))
        .collect();
    let shown = u16::try_from(shown.len()).unwrap_or(u16::MAX);
    InputMacros {
        most: reading.most,
        free: reading.free,
        unread: reading.unread,
        unsure: reading.unsure,
        others: reading.there.saturating_sub(shown),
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

    /// Nothing tells any more that the mouse is the one in which a macro was cut off.
    pub(super) fn lose_touch(&mut self) {
        self.cut_off.clear();
        self.held = None;
    }

    fn has_macros(&mut self, slot: u8, macros: Reading<InputMacros>) {
        if let Some(snapshot) = self.snapshots.get_mut(&slot) {
            snapshot.macros = Some(macros);
            snapshot.free_our_buttons();
        }
    }

    /// The macro of `kept` was read back whole a moment ago: it is known before the mouse is asked for all of them again.
    fn has_macro(&mut self, slot: u8, kept: &Kept) {
        let snapshot = self.snapshots.get_mut(&slot);
        let macros = snapshot.and_then(|s| s.macros.as_mut());
        let Some(Reading::Value { value, .. }) = macros else {
            return;
        };
        let others = value.stored.iter().filter(|m| m.id != kept.id);
        let mut stored: Vec<StoredMacro> = others.cloned().collect();
        stored.push(StoredMacro::seen(kept, Vec::new()));
        value.stored = stored;
    }

    /// The mouse confirmed that a button plays this macro of ours in the profile in use, or none any more.
    fn plays_macro(&mut self, slot: u8, position: KeyPosition, which: Option<MacroId>) {
        let Some(snapshot) = self.snapshots.get_mut(&slot) else {
            return;
        };
        let map = snapshot.keys.as_ref().and_then(|k| k.map.value());
        let Some(profile) = map.map(|m| m.profile) else {
            return;
        };
        let here = MacroUse { profile, position };
        if let Some(Reading::Value { value, .. }) = &mut snapshot.macros {
            for one in &mut value.stored {
                one.on.retain(|on| *on != here);
                if Some(one.id) == which {
                    one.on.push(here);
                    one.can_delete = false;
                }
            }
        }
        snapshot.free_our_buttons();
    }

    fn macro_stage(&mut self, slot: u8, stage: Option<MacroStage>) {
        if let Some(snapshot) = self.snapshots.get_mut(&slot) {
            snapshot.macro_stage = stage;
        }
    }
}
