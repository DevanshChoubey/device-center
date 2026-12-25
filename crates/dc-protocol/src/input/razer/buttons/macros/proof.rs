//! What may be sent about macros.
//!
//! The questions are free for every mouse whose buttons are changed here. A write is not: it goes out only with a
//! [`MacroUse`], which is made here alone, after the conditions were checked, and which fits only the very bytes it was
//! made for. [`Frame::new`](crate::input::guard::Frame::new) refuses every one of them.
//!
//! The owner allowed this on 2026-12-25: a new macro under a free number, a button that plays it, and deleting a macro that
//! this app made and that no button plays. Never the format of the memory (06/0A), never a name (06/04, 06/0C).

use super::super::super::settings::{Command, PROFILES};
use super::super::super::{CLASS, ID, TRANSACTION, report};
use super::super::tables::{Kind, MICE, Mouse};
use super::super::{ARGS, ARGS_LEN, GET, SET, stored};
use super::line::Key;
use super::steps::{self, MOST_BYTES};
use crate::input::Model;
use crate::input::keys::RawKey;
use crate::input::macros::{MacroCopy, NotStored, Place, Progress, Use};

pub(in crate::input::razer) const STORAGE: u16 = 0x068E;
pub(in crate::input::razer) const COUNT: u16 = 0x0680;
pub(in crate::input::razer) const LIST: u16 = 0x068B;
pub(in crate::input::razer) const SIZE: u16 = 0x0688;
pub(in crate::input::razer) const READ: u16 = 0x0689;
pub(in crate::input::razer) const CREATE: u16 = 0x0608;
pub(in crate::input::razer) const WRITE: u16 = 0x0609;
pub(in crate::input::razer) const DELETE: u16 = 0x0603;

/// How many bytes of a macro one report holds.
pub(in crate::input::razer::buttons) const PART: usize = 64;
/// How many numbers one part of the list has.
pub(super) const LISTED: u16 = 32;
/// The memory is given out in pages of this many bytes. One page more than needed must be free.
const PAGE: usize = 256;

pub(super) const BUTTONS: &str =
    "not every button of the mouse could be read, so nobody can tell which macros are in use";
pub(super) const PART_UNREAD: &str = "a part of the macro could not be read now; try again";
pub(super) const LISTS: &str = "the list of the macros in the mouse and their number do not match now, so nobody can tell which places are free";

/// How many bytes of arguments a question or write announces.
pub(in crate::input::razer::buttons) fn length(key: &Key) -> u8 {
    match key.id {
        STORAGE => 0x0E,
        COUNT | DELETE => 2,
        LIST => 0x44,
        SIZE | CREATE => 6,
        READ => 0x47,
        GET => ARGS_LEN,
        // What it has: the list of profiles, and a part of a macro.
        _ => u8::try_from(key.arguments.len()).unwrap_or(u8::MAX),
    }
}

/// The command of `bytes`, when it is exactly a question about macros.
pub(in crate::input::razer) fn asks(bytes: &[u8]) -> Option<u16> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let transaction = *bytes.get(TRANSACTION)?;
    let all = bytes.get(ARGS..)?.first_chunk::<7>()?;
    let &[high, low, a, b, c, d, count] = all;
    let numbered = (high, low) != (0, 0);
    let used = match id {
        STORAGE | COUNT => 0,
        LIST => 2,
        SIZE if numbered => 2,
        READ if numbered => {
            let from = usize::try_from(u32::from_be_bytes([a, b, c, d])).ok()?;
            let end = from.checked_add(count.into())?;
            let fits = (1..=PART).contains(&count.into()) && end <= MOST_BYTES;
            fits.then_some(7)?
        }
        _ => return None,
    };
    let key = Key {
        id,
        arguments: all.get(..used)?.to_vec(),
        round: 0,
    };
    let command = Command::new(id, length(&key), key.arguments);
    let mut mice = MICE.iter().filter(|m| m.layout.is_some());
    (mice.any(|m| m.answers(transaction)) && bytes == report(transaction, &command)).then_some(id)
}

/// Why one write about a macro is allowed.
#[derive(Debug, Clone)]
pub struct MacroUse(Proof);

#[derive(Debug, Clone)]
enum Proof {
    /// This macro goes to a number that is free.
    Store { transaction: u8, copy: MacroCopy },
    /// This macro is ours and is played by no button.
    Remove { transaction: u8, number: u16 },
    /// This button is to play a macro of ours.
    Button {
        transaction: u8,
        profile: u8,
        key: RawKey,
    },
}

/// Which macros the mouse says it has.
#[derive(Debug, Clone, Default)]
pub(super) struct Numbers {
    /// How many, by its count.
    pub(super) count: u16,
    /// How many, by its list.
    pub(super) total: u16,
    /// The list, without the zeros that can stand in it for a macro that is there.
    pub(super) all: Vec<u16>,
}

impl Numbers {
    /// Whether count and list say the same. After a macro was deleted the list can leave out others.
    pub(super) fn agree(&self) -> bool {
        let mut all = self.all.clone();
        all.sort_unstable();
        all.dedup();
        self.count == self.total
            && self.all.len() == usize::from(self.count)
            && all.len() == self.all.len()
    }
}

/// Which macros the buttons play.
#[derive(Debug, Clone, Default)]
pub(super) struct Uses {
    pub(super) all: Vec<(u16, Use)>,
    /// Every button of every profile was read, in both layers, or is one that the mouse does not have.
    pub(super) whole: bool,
}

impl Uses {
    pub(super) fn of(&self, number: u16) -> impl Iterator<Item = Use> {
        let of = self.all.iter().filter(move |(n, _)| *n == number);
        of.map(|(_, by)| *by)
    }

    /// That nothing plays it.
    fn none_of(&self, number: u16) -> Result<(), NotStored> {
        match self.of(number).next() {
            Some(by) => Err(NotStored::InUse(by)),
            None if self.whole => Ok(()),
            None => Err(NotStored::Mouse(BUTTONS)),
        }
    }
}

/// How many bytes a new macro can have while this many are free.
pub(super) fn room(free: u32) -> usize {
    let pages = usize::try_from(free).unwrap_or(0).div_euclid(PAGE);
    let bytes = pages.saturating_sub(1).saturating_mul(PAGE);
    bytes.min(MOST_BYTES)
}

/// What the mouse said just before a macro is stored.
pub(super) struct Before<'a> {
    pub(super) numbers: &'a Numbers,
    /// The most macros it takes, and the bytes that are free.
    pub(super) most: u16,
    pub(super) free: u32,
    /// The length it gave for the number; `None` when it refused to give one.
    pub(super) size: Option<u32>,
    pub(super) uses: &'a Uses,
}

fn number_of(copy: &MacroCopy) -> Result<u16, NotStored> {
    match copy.place() {
        Place::Number(number) if steps::is_whole(copy.layout(), number, copy.bytes()) => Ok(number),
        Place::Number(_) | Place::Sector(_) => Err(NotStored::OtherDevice),
    }
}

impl MacroUse {
    /// The macro of `copy` may be stored on this mouse: its number is free.
    pub(super) fn store(
        (mouse, model): (&Mouse, &Model),
        copy: &MacroCopy,
        now: &Before<'_>,
    ) -> Result<Self, NotStored> {
        let number = number_of(copy)?;
        if mouse.layout != Some(copy.layout()) {
            return Err(NotStored::OtherDevice);
        }
        if !now.numbers.agree() {
            return Err(NotStored::Mouse(LISTS));
        }
        if now.size.is_some() || now.numbers.all.contains(&number) {
            return Err(NotStored::PlaceTaken);
        }
        now.uses.none_of(number)?;
        if now.numbers.count >= now.most || copy.bytes().len() > room(now.free) {
            return Err(NotStored::NoRoom);
        }
        Ok(Self(Proof::Store {
            transaction: mouse.transaction(model),
            copy: copy.clone(),
        }))
    }

    /// The macro of `copy` may be deleted: the mouse gave its number `size` bytes, of which the first `same` were just
    /// read again as those of the copy, and nothing plays it. All of a whole one must be the same, and of one that was cut
    /// off all that was seen to be stored.
    pub(super) fn remove(
        (mouse, model): (&Mouse, &Model),
        copy: &MacroCopy,
        (size, same): (u32, usize),
        uses: &Uses,
    ) -> Result<Self, NotStored> {
        let number = number_of(copy)?;
        if mouse.layout != Some(copy.layout()) {
            return Err(NotStored::OtherDevice);
        }
        let all = copy.bytes().len();
        let must = match copy.progress() {
            Progress::Whole => all,
            Progress::Begun(seen) => seen.into(),
        };
        if must == 0 || same < must || usize::try_from(size) != Ok(all) {
            return Err(NotStored::NotOurs);
        }
        uses.none_of(number)?;
        Ok(Self(Proof::Remove {
            transaction: mouse.transaction(model),
            number,
        }))
    }

    /// This place may get the macro it is to play: it is one of `ours`, and the place is one that is changed here.
    pub(in crate::input::razer::buttons) fn button(
        (mouse, model): (&Mouse, &Model),
        profile: u8,
        key: RawKey,
        ours: &[MacroCopy],
    ) -> Option<Self> {
        let plays = |c: &MacroCopy| {
            mouse.layout == Some(c.layout())
                && number_of(c).is_ok()
                && steps::block(c) == Some(key.block)
        };
        let fits = mouse.kind == Kind::Mouse
            && stored(profile)
            && mouse.changes(key.layer)
            && mouse.can_change(key.position)
            && ours.iter().any(plays);
        fits.then(|| {
            Self(Proof::Button {
                transaction: mouse.transaction(model),
                profile,
                key,
            })
        })
    }

    /// The command of `bytes`, when this allows exactly them.
    pub(in crate::input::razer) fn allows(&self, bytes: &[u8]) -> Option<u16> {
        let is = |transaction, id, arguments: Vec<u8>| {
            let key = Key {
                id,
                arguments,
                round: 0,
            };
            let command = Command::new(id, length(&key), key.arguments);
            (bytes == report(transaction, &command)).then_some(id)
        };
        match &self.0 {
            Proof::Store { transaction, copy } => {
                let create = create(copy).and_then(|c| is(*transaction, CREATE, c));
                let part = |from| is(*transaction, WRITE, part(copy, from, true)?);
                create.or_else(|| parts(copy).find_map(part))
            }
            Proof::Remove {
                transaction,
                number,
            } => is(*transaction, DELETE, number.to_be_bytes().to_vec()),
            Proof::Button {
                transaction,
                profile,
                key,
            } => {
                let place = [*profile, key.position, key.layer];
                is(
                    *transaction,
                    SET,
                    place.into_iter().chain(key.block).collect(),
                )
            }
        }
    }
}

/// Where the parts of a macro begin.
pub(in crate::input::razer::buttons) fn parts(
    copy: &MacroCopy,
) -> impl Iterator<Item = usize> + use<> {
    (0..copy.bytes().len()).step_by(PART)
}

/// What makes the macro and keeps its room.
pub(super) fn create(copy: &MacroCopy) -> Option<Vec<u8>> {
    let size = u32::try_from(copy.bytes().len()).ok()?;
    let number = number_of(copy).ok()?.to_be_bytes();
    Some([&number[..], &size.to_be_bytes()].concat())
}

/// What asks for the part of a macro that begins at `from`, or, with its bytes, what writes it.
pub(in crate::input::razer::buttons) fn part(
    copy: &MacroCopy,
    from: usize,
    bytes: bool,
) -> Option<Vec<u8>> {
    let part = copy.bytes().get(from..)?.chunks(PART).next()?;
    let number = number_of(copy).ok()?.to_be_bytes();
    let from = u32::try_from(from).ok()?.to_be_bytes();
    let count = [u8::try_from(part.len()).ok()?];
    let data = if bytes { part } else { &[] };
    Some([&number[..], &from, &count, data].concat())
}

/// The list of the profiles, asked with the length that was tried on the model.
pub(super) fn profiles(length: u8, round: u32) -> Key {
    Key {
        id: PROFILES,
        arguments: vec![0; length.into()],
        round,
    }
}
