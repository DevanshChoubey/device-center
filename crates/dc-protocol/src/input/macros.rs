//! Macros that a mouse stores and plays by itself: finding room for one, storing it, reading it back, giving it to a
//! button, and removing one that this app made.
//!
//! The owner allowed this for Logitech and Razer mice on 2026-12-25, and no more than what is written here:
//!
//! - A macro of another program is never written over and never removed. What could not be read counts as used.
//! - The order is always: the macro, reading all of it back, and only then the button. A button gets a macro only by
//!   [`InMouse`], which nothing but such a reading makes.
//! - The caller keeps the [`MacroCopy`] on disk before [`store`] is called: it is how a macro of ours is known later.
//! - A place is written again, or a macro removed, only while it holds byte for byte what the copy says, and no button of
//!   any profile plays it in any layer. All of that is read again just before.
//! - A write is never sent twice.
//!
//! Nothing here does I/O, and nothing says what is in a macro: `Debug` does not. Sources: `docs/research/stored-macros.md`.

use std::fmt;

use dc_core::input_keys::{KeyChange, KeyPosition};
use dc_core::macros::{Macro, MacroPress};
use dc_core::{ReadError, Timestamp};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::keys::{KeyBackup, KeyDialog, KeyReading, Layout, NotChanged, RawKey};
use super::logitech::macros as logitech;
use super::razer::macros as razer;
use super::{Exchange, Family, Model};

/// Where a mouse keeps a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Place {
    /// Logitech: a sector of the memory, which holds one macro of ours.
    Sector(u8),
    /// Razer: the number of the macro.
    Number(u16),
}

/// How much of a macro of ours the mouse has, as far as we saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    /// Storing it was begun. This many bytes from its start were taken by the mouse and read back.
    Begun(u16),
    /// All of it was read back.
    Whole,
}

/// The copy this app keeps of a macro that it stores.
///
/// It can be stored in a file: what is read back in is checked.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct MacroCopy {
    layout: Layout,
    place: Place,
    /// Byte for byte what is in the mouse: for Logitech the whole sector, for Razer the steps.
    bytes: Vec<u8>,
    made_of: Macro,
    progress: Progress,
}

/// [`MacroCopy`] in a file.
#[derive(Serialize, Deserialize)]
struct Stored {
    layout: Layout,
    place: Place,
    bytes: Vec<u8>,
    #[serde(rename = "macro")]
    made_of: Macro,
    progress: Progress,
}

impl fmt::Debug for MacroCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MacroCopy")
            .field("layout", &self.layout)
            .field("place", &self.place)
            .field("progress", &self.progress)
            .finish_non_exhaustive()
    }
}

/// What is in the file is not a copy of a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("this is not the copy of a macro")]
pub struct BadCopy;

impl TryFrom<Stored> for MacroCopy {
    type Error = BadCopy;

    fn try_from(stored: Stored) -> Result<Self, Self::Error> {
        let Stored {
            layout,
            place,
            bytes,
            made_of,
            progress,
        } = stored;
        let whole = match place {
            Place::Sector(sector) => logitech::is_whole(layout, sector, &bytes),
            Place::Number(number) => razer::is_whole(layout, number, &bytes),
        };
        let begun = match progress {
            Progress::Begun(taken) => usize::from(taken) <= bytes.len(),
            Progress::Whole => true,
        };
        if !whole || !begun {
            return Err(BadCopy);
        }
        Ok(Self {
            layout,
            place,
            bytes,
            made_of,
            progress,
        })
    }
}

impl From<MacroCopy> for Stored {
    fn from(copy: MacroCopy) -> Self {
        Self {
            layout: copy.layout,
            place: copy.place,
            bytes: copy.bytes,
            made_of: copy.made_of,
            progress: copy.progress,
        }
    }
}

impl MacroCopy {
    /// The copy of a macro that is to be stored at `place`, before anything is sent.
    pub(super) fn begun(layout: Layout, place: Place, bytes: Vec<u8>, made_of: Macro) -> Self {
        Self {
            layout,
            place,
            bytes,
            made_of,
            progress: Progress::Begun(0),
        }
    }

    /// The model it is of.
    #[must_use]
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Where it is.
    #[must_use]
    pub fn place(&self) -> Place {
        self.place
    }

    /// What it presses.
    #[must_use]
    pub fn made_of(&self) -> &Macro {
        &self.made_of
    }

    /// How much of it the mouse has.
    #[must_use]
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// Notes how far storing it came.
    pub fn came_to(&mut self, progress: Progress) {
        self.progress = progress;
    }

    /// Whether the two are of the same bytes at the same place of such a model.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        (self.layout, self.place, &self.bytes) == (other.layout, other.place, &other.bytes)
    }

    /// What the mouse has of it, or should have.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A macro of ours that was read back from the mouse whole. Only a dialog of this module makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InMouse(MacroCopy);

impl InMouse {
    /// `copy`, whose every byte was just read back.
    pub(super) fn seen(mut copy: MacroCopy) -> Self {
        copy.progress = Progress::Whole;
        Self(copy)
    }

    /// The copy of it.
    #[must_use]
    pub fn copy(&self) -> &MacroCopy {
        &self.0
    }
}

/// A button that plays a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    /// The profile, from 1.
    pub profile: u8,
    /// The button.
    pub position: KeyPosition,
}

/// What is at the place of a macro of ours now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum There {
    /// The macro, byte for byte.
    Whole,
    /// Not all of it: storing it was cut off.
    Part,
    /// Something else. Another program wrote there.
    Other,
    /// Nothing.
    Nothing,
    /// The mouse does not say for certain.
    Unsure,
    /// It was read twice alike and is not whole: nobody can tell whose it is, and it does not go by itself.
    Damaged,
}

/// A macro of ours, as the mouse has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ours {
    /// Which of the copies that were given to [`read`] it is, counted from 0.
    pub of: usize,
    /// Where it should be.
    pub place: Place,
    /// What is there.
    pub there: There,
    /// The buttons that play what is there, in every profile.
    pub on: Vec<Use>,
}

/// What a macro of this mouse can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Takes {
    /// Middle clicks.
    pub middle: bool,
    /// Steps of the wheel.
    pub wheel: bool,
    /// Media keys.
    pub media: bool,
}

/// What a mouse says of its macros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroReading {
    /// The model, as copies of its macros name it.
    pub layout: Layout,
    /// How many macros there can be.
    pub most: u16,
    /// How many more can be stored. A place that could not be read is not one of them.
    pub free: u16,
    /// Whether a place could not be read, so that nobody can tell whether it is free.
    pub unread: bool,
    /// Why nothing can be stored although the mouse did not say that it is full.
    pub unsure: Option<&'static str>,
    /// How many there are.
    pub there: u16,
    /// How many there are that are none of the copies that were given.
    pub others: u16,
    /// The copies that were given to [`read`] and are of such a mouse, each with what is there.
    pub ours: Vec<Ours>,
    /// What a macro of it can press.
    pub takes: Takes,
    /// Nobody was seen to store a macro on this model: separate sources say how, on others of its family.
    pub not_tried: bool,
    /// The same for macros with modifiers or clicks, where only plain keys were seen.
    pub combos_not_tried: bool,
    /// Where the next macro goes; `None` when there is no room.
    pub(super) next: Option<Place>,
    /// The most bytes it can have there.
    pub(super) room: usize,
}

/// Why nothing was sent that changes the mouse, or not all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NotStored {
    /// This model has no macros that are known here.
    #[error("this mouse has no memory for macros that is known here")]
    Model,
    /// The mouse says so itself.
    #[error("this mouse says that it has no memory for macros")]
    NoMemory,
    /// Its memory is of another kind than the known one.
    #[error(
        "the memory of this mouse is of a kind that no two sources say how to store a macro in"
    )]
    OtherMemory,
    /// The mouse says or shows this about itself. It can be over in a moment.
    #[error("{0}")]
    Mouse(&'static str),
    /// This profile is damaged, by its checksum: nobody can tell which macros its buttons play.
    #[error("profile {0} in the mouse is damaged. The maker's program can write it again")]
    Damaged(u8),
    /// No place is free.
    #[error("this mouse has no room for another macro")]
    NoRoom,
    /// The macro is longer than one place.
    #[error("the macro is too long for this mouse")]
    TooLong,
    /// The macro presses something that no two sources say how to store.
    #[error("{0}")]
    NotPossible(&'static str),
    /// The place is not free any more.
    #[error("another program used the place of the macro meanwhile; try again")]
    PlaceTaken,
    /// What is there is not byte for byte what this app stored.
    #[error("what is there now is not what Device Center stored, so it is left alone")]
    NotOurs,
    /// The mouse does not have it: nothing was sent.
    #[error("this macro is not in this mouse, so nothing was deleted")]
    NotThere,
    /// This button plays it.
    #[error("a button still plays this macro")]
    InUse(Use),
    /// The copy is of another model.
    #[error("the copy of the macro is of another device")]
    OtherDevice,
    /// The memory was written to a moment ago, or too often today.
    #[error("the memory of the device was written to too often; try again later")]
    TooOften,
}

impl NotStored {
    /// Whether it says of the mouse itself that it has no macros that are known here. Everything else can be over at the next try.
    #[must_use]
    pub fn is_of_the_mouse(self) -> bool {
        match self {
            Self::Model | Self::NoMemory | Self::OtherMemory => true,
            Self::Mouse(_)
            | Self::Damaged(_)
            | Self::NoRoom
            | Self::TooLong
            | Self::NotPossible(_)
            | Self::PlaceTaken
            | Self::NotOurs
            | Self::NotThere
            | Self::InUse(_)
            | Self::OtherDevice
            | Self::TooOften => false,
        }
    }
}

/// How a dialog about macros ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroOutcome {
    /// The mouse was read.
    Read(MacroReading),
    /// It could not be read, or the dialog was not finished. Nothing was changed.
    NotRead(ReadError),
    /// Nothing was changed, for this reason.
    Refused(NotStored),
    /// The macro is there, read back byte for byte. No button was changed.
    Stored(InMouse),
    /// The mouse was read again and does not have it, or not all of it. No button was changed.
    NotKept(Progress),
    /// It was written to, and could not be read afterwards, or the dialog was not finished. No button was changed.
    NotConfirmed(ReadError, Progress),
    /// The macro is gone from the mouse.
    Removed,
    /// The mouse was read again and still has it.
    StillThere,
}

/// Talks with one mouse about its macros.
pub trait MacroDialog: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// How it ended, or how it stands when it is broken off here.
    fn outcome(&self) -> MacroOutcome;

    /// Whether everything was written, and is being read back.
    fn reads_back(&self) -> bool;
}

/// The copies that are of a mouse with this layout, each with its number.
pub(super) fn of_layout(
    ours: &[MacroCopy],
    layout: Layout,
) -> impl Iterator<Item = (usize, &MacroCopy)> {
    let all = ours.iter().enumerate();
    all.filter(move |(_, c)| c.layout == layout)
}

/// Asks the mouse in `slot` of `model` for its macros. `ours` are the copies that are kept. `None` for a model that has
/// none we know.
#[must_use]
pub fn read(model: &'static Model, slot: u8, ours: &[MacroCopy]) -> Option<Box<dyn MacroDialog>> {
    match model.family {
        Family::Logitech => Some(Box::new(logitech::Macros::read(model, slot, ours)?)),
        Family::Razer if slot == 0 => Some(Box::new(razer::Macros::read(model, ours)?)),
        Family::Razer
        | Family::RongYuan
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => None,
    }
}

/// Finds `new` a place in the mouse that was read. Nothing is sent. The copy is to be kept on disk before [`store`].
///
/// # Errors
/// [`NotStored`] when there is no room, or the mouse cannot press what is in it.
pub fn place(reading: &MacroReading, new: &Macro) -> Result<MacroCopy, NotStored> {
    let bytes = encoded(reading, new)?;
    let place = reading
        .next
        .ok_or(reading.unsure.map_or(NotStored::NoRoom, NotStored::Mouse))?;
    let bytes = match place {
        Place::Sector(_) => logitech::sealed(reading.layout, &bytes).ok_or(NotStored::TooLong)?,
        Place::Number(_) => bytes,
    };
    Ok(MacroCopy::begun(reading.layout, place, bytes, new.clone()))
}

/// Whether the mouse that was read can have `new`, whether or not there is room now.
///
/// # Errors
/// [`NotStored`] when it is too long, or the mouse cannot press what is in it.
pub fn fits(reading: &MacroReading, new: &Macro) -> Result<(), NotStored> {
    encoded(reading, new).map(|_| ())
}

fn encoded(reading: &MacroReading, new: &Macro) -> Result<Vec<u8>, NotStored> {
    let bytes = if matches!(reading.layout, Layout::Logitech { .. }) {
        logitech::encode(new)
    } else {
        razer::encode(new)?
    };
    if bytes.len() > reading.room {
        return Err(NotStored::TooLong);
    }
    Ok(bytes)
}

/// Stores the macro of `copy` at its place and reads all of it back. When it is there already, nothing is written. No
/// button is changed.
///
/// It counts against the limit of `backup`: keep that again before the dialog runs.
///
/// # Errors
/// [`NotStored`]: then nothing is sent. The dialog can still refuse, once it has read the mouse.
pub fn store(
    model: &'static Model,
    slot: u8,
    backup: &mut KeyBackup,
    copy: &MacroCopy,
    now: Timestamp,
) -> Result<Box<dyn MacroDialog>, NotStored> {
    if backup.layout() != copy.layout {
        return Err(NotStored::OtherDevice);
    }
    let dialog: Box<dyn MacroDialog> = match (model.family, copy.place) {
        (Family::Logitech, Place::Sector(_)) => {
            Box::new(logitech::Macros::store(model, slot, copy).ok_or(NotStored::Model)?)
        }
        (Family::Razer, Place::Number(_)) if slot == 0 => Box::new(
            razer::Macros::store(model, copy, places(backup)).ok_or(NotStored::OtherDevice)?,
        ),
        _ => return Err(NotStored::OtherDevice),
    };
    // Its button is changed next. A macro that no button can get any more today only takes a place.
    if !backup.has_left(2, now) {
        return Err(NotStored::TooOften);
    }
    backup.count(now).map_err(|_| NotStored::TooOften)?;
    Ok(dialog)
}

/// The places that a copy of the buttons has.
fn places(backup: &KeyBackup) -> Vec<(u8, u8)> {
    let keys = backup.keys().iter();
    keys.map(|k| (k.layer, k.position)).collect()
}

/// Reads the macro of `copy` back: [`MacroOutcome::Stored`] when all of it is there, byte for byte, and otherwise refused with
/// [`NotStored::NotOurs`]. Nothing is written.
///
/// # Errors
/// [`NotStored`] when the copy is not of such a mouse.
pub fn confirm(
    model: &'static Model,
    slot: u8,
    copy: &MacroCopy,
) -> Result<Box<dyn MacroDialog>, NotStored> {
    confirm_one_of(model, slot, std::slice::from_ref(copy))
}

/// The same for several copies of one place, which is read once: [`MacroOutcome::Stored`] with the one that is there. When two
/// are of the same bytes, it is the first of them.
///
/// # Errors
/// [`NotStored`] when the first copy is not of such a mouse, or there is none.
pub fn confirm_one_of(
    model: &'static Model,
    slot: u8,
    copies: &[MacroCopy],
) -> Result<Box<dyn MacroDialog>, NotStored> {
    let first = copies.first().ok_or(NotStored::OtherDevice)?;
    let same_place = |c: &&MacroCopy| (c.layout, c.place) == (first.layout, first.place);
    let copies: Vec<MacroCopy> = copies.iter().filter(same_place).cloned().collect();
    Ok(match (model.family, first.place) {
        (Family::Logitech, Place::Sector(_)) => {
            Box::new(logitech::Macros::confirm(model, slot, copies).ok_or(NotStored::Model)?)
        }
        (Family::Razer, Place::Number(_)) if slot == 0 => {
            Box::new(razer::Macros::confirm(model, &copies).ok_or(NotStored::OtherDevice)?)
        }
        _ => return Err(NotStored::OtherDevice),
    })
}

/// Removes the macro of `copy` from the mouse. Everything is read again first: it must be byte for byte the copy, and no
/// button of any profile may play it.
///
/// `same_connection`: the mouse was not unplugged since this copy was begun. Only then can one that was cut off be removed:
/// nothing else tells the mouse apart from another of its model.
///
/// # Errors
/// [`NotStored`]: then nothing is sent. The dialog can still refuse, once it has read the mouse.
pub fn remove(
    model: &'static Model,
    slot: u8,
    backup: &mut KeyBackup,
    copy: &MacroCopy,
    same_connection: bool,
    now: Timestamp,
) -> Result<Box<dyn MacroDialog>, NotStored> {
    if copy.progress != Progress::Whole && !same_connection {
        return Err(NotStored::NotOurs);
    }
    super::keys::check(model, backup).map_err(|_| NotStored::OtherDevice)?;
    let dialog: Box<dyn MacroDialog> = match (model.family, copy.place) {
        (Family::Logitech, Place::Sector(_)) => {
            Box::new(logitech::Macros::remove(model, slot, copy).ok_or(NotStored::Model)?)
        }
        (Family::Razer, Place::Number(_)) if slot == 0 => Box::new(
            razer::Macros::remove(model, copy, places(backup)).ok_or(NotStored::OtherDevice)?,
        ),
        _ => return Err(NotStored::OtherDevice),
    };
    backup.count(now).map_err(|_| NotStored::TooOften)?;
    Ok(dialog)
}

/// What a button is to do.
#[derive(Debug, Clone, Copy)]
pub enum ButtonTo<'a> {
    /// It plays this macro.
    Macro(&'a InMouse),
    /// Something else, for a button that plays one of ours.
    Key(KeyChange),
}

/// Changes a button to a macro of ours, or from one to something else, in the profile of `backup`, which must be the one in
/// use. `ours` are the macros that were read back: a button that plays any other macro is not changed. `kept` are the copies of
/// all that this app stored, by which an original that is one of them is known for none.
///
/// As [`super::keys::change`], with the same copy of the buttons and the same checks: the main buttons stay, a left click
/// is left, and what the button does is read back.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the mouse.
pub fn set_button(
    model: &'static Model,
    slot: u8,
    backup: &mut KeyBackup,
    position: KeyPosition,
    to: ButtonTo<'_>,
    (ours, kept): (&[InMouse], &[MacroCopy]),
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    let dialog = dialog(model, slot, backup, position, to, (ours, kept), false)?;
    backup.count(now)?;
    Ok(dialog)
}

/// The dialog of a change, or, with `only_looks`, one that ends before its first write.
fn dialog(
    model: &'static Model,
    slot: u8,
    backup: &KeyBackup,
    position: KeyPosition,
    to: ButtonTo<'_>,
    (ours, kept): (&[InMouse], &[MacroCopy]),
    only_looks: bool,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    super::keys::check(model, backup)?;
    let of_this = |m: &&InMouse| m.0.layout == backup.layout();
    let to_this = match to {
        ButtonTo::Macro(new) => of_this(&new),
        ButtonTo::Key(_) => true,
    };
    if !to_this {
        return Err(NotChanged::OtherDevice);
    }
    // The original of a copy that was made while the button played a macro of ours: it is no original, and must not keep the
    // button from getting anything else.
    let no_original = original_is_ours(backup, position, kept);
    if no_original && matches!(to, ButtonTo::Key(KeyChange::Original)) {
        return Err(NotChanged::NoOriginal);
    }
    let ours: Vec<&MacroCopy> = ours.iter().filter(of_this).map(InMouse::copy).collect();
    Ok(match model.family {
        Family::Logitech => Box::new(
            super::logitech::buttons::Buttons::with_macros(
                model,
                slot,
                (backup, no_original),
                position,
                to,
                &ours,
            )?
            .only_looks(only_looks),
        ),
        Family::Razer if slot == 0 => Box::new(
            super::razer::buttons::Buttons::with_macros(
                model,
                (backup, no_original),
                position,
                to,
                &ours,
            )?
            .only_looks(only_looks),
        ),
        Family::Razer
        | Family::RongYuan
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => return Err(NotChanged::Model),
    })
}

/// Asks whether the button at `position` can get the macro of `copy`, before that is stored: everything that [`set_button`]
/// looks at is read, and nothing is written. The dialog ends with [`super::keys::KeyOutcome::Read`] when it can.
///
/// # Errors
/// [`NotChanged`], as [`set_button`].
pub fn can_give(
    model: &'static Model,
    slot: u8,
    backup: &KeyBackup,
    position: KeyPosition,
    copy: &MacroCopy,
    ours: (&[InMouse], &[MacroCopy]),
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    // It is not in the mouse yet. This dialog never writes, so nothing can point to it.
    let planned = InMouse::seen(copy.clone());
    let to = ButtonTo::Macro(&planned);
    dialog(model, slot, backup, position, to, ours, true)
}

/// Whether the original of `position` is not known, by the copy of the buttons: it was noted there, or it is a macro of `ours`.
#[must_use]
pub fn original_is_ours(backup: &KeyBackup, position: KeyPosition, ours: &[MacroCopy]) -> bool {
    let layout = backup.layout();
    let mut played = played_ours(layout, backup.keys(), ours);
    backup.unknown().contains(&position) || played.any(|p| p == position)
}

/// Whether the original of `position` in this copy is a macro, whoever made it: it could not be put back.
#[must_use]
pub fn original_is_a_macro(backup: &KeyBackup, position: KeyPosition) -> bool {
    let layout = backup.layout();
    let of_logitech = matches!(layout, Layout::Logitech { .. });
    let is = |k: &RawKey| {
        if of_logitech {
            logitech::position(k) == position && logitech::sector_played(k.block).is_some()
        } else {
            razer::place(layout, k) == position && razer::played(k.block).is_some()
        }
    };
    backup.keys().iter().any(is)
}

/// The buttons of these that play one of `ours`.
fn played_ours(
    layout: Layout,
    keys: &[RawKey],
    ours: &[MacroCopy],
) -> impl Iterator<Item = KeyPosition> {
    let of_logitech = matches!(layout, Layout::Logitech { .. });
    let playing = keys.iter().filter(move |k| plays(layout, k, ours));
    playing.map(move |k| {
        if of_logitech {
            logitech::position(k)
        } else {
            razer::place(layout, k)
        }
    })
}

/// Whether these bytes of a button play one of `ours`.
fn plays(layout: Layout, key: &RawKey, ours: &[MacroCopy]) -> bool {
    let mut ours = ours.iter().filter(|c| c.layout == layout);
    ours.any(|c| match c.place {
        Place::Sector(number) => logitech::sector_played(key.block) == Some(number),
        Place::Number(number) => razer::played(key.block) == Some(number),
    })
}

/// The buttons that play one of `ours`, or a macro where one of them is: what they did before is not known, and this reading
/// says nothing of it ([`KeyBackup::mark_unknown`]).
#[must_use]
pub fn plays_ours(reading: &KeyReading, ours: &[MacroCopy]) -> Vec<KeyPosition> {
    let of = |layout| played_ours(layout, &reading.raw, ours).collect();
    reading.layout.map_or_default(of)
}

/// Whether the original of a button in this copy is this macro, or another one where it was, and that is not noted there yet.
#[must_use]
pub fn is_an_original(backup: &KeyBackup, copy: &MacroCopy) -> bool {
    let one = std::slice::from_ref(copy);
    let mut played = played_ours(backup.layout(), backup.keys(), one);
    played.any(|p| !backup.unknown().contains(&p))
}

/// Whether a mouse with these abilities can press this.
#[must_use]
pub fn can_press(takes: Takes, press: MacroPress) -> bool {
    use dc_core::input_keys::MouseButton as B;
    match press {
        MacroPress::Key(_) | MacroPress::Mouse(B::Left | B::Right | B::Back | B::Forward) => true,
        MacroPress::Mouse(B::Middle) => takes.middle,
        MacroPress::Mouse(B::WheelUp | B::WheelDown) => takes.wheel,
        MacroPress::Media(_) => takes.media,
    }
}
