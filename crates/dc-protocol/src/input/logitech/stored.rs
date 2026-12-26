//! The profile a mouse uses, read whole from its memory, and stored again after a change.
//!
//! What is stored is always a whole profile that the mouse itself gave a moment before, with only the bytes of the
//! change and its checksum different. It is read back and compared. When it is neither the new nor the old one, the
//! old one is stored once more. The list of profiles and the factory's profiles are never written; macros are in `macros`.

use dc_core::ReadError;

use super::kind_of;
use super::line::{Line, Reply, Walk, first, word};
use super::sector::{self, Shape};
use super::wire::{DEVICE_NAME, NAME_BYTES, NAME_PART, ONBOARD_PROFILES, PART, PROFILES};
use crate::input::Kind;
use crate::input::keys::Layout;

/// The rounds of questions that are asked more than once.
const NEW: u8 = 1;
const OLD: u8 = 2;
/// What is asked after a change.
pub(super) const AFTER: u8 = 3;

/// The factory's profiles are these sectors.
const FACTORY: u8 = 1;

/// Why the stored profile of a device is not changed.
pub(super) const NOT_A_MOUSE: &str = "the device's onboard profiles are on and decide this; Device Center changes \
                                      stored profiles only on mice";
pub(super) const FORMAT: &str = "the mouse's onboard profiles decide this, and they are of a kind that no two sources say how to \
                      change";
pub(super) const BLANK: &str = "the mouse has no stored profiles of its own yet and uses the ones of its factory, \
                                which can't be changed. Save a profile once with the maker's program";
const IN_FACTORY: &str = "the mouse uses one of its factory profiles, which can't be changed. Choose one of its own \
                          profiles first, with its profile button or the maker's program";
const LIST: &str = "the mouse's own list of profiles is damaged, so nothing is stored on it";
pub(super) const DAMAGED: &str = "the stored profile in use is damaged. \"Put every original back\" stores the copy \
                                  from before the first change again, when there is one";
pub(super) const UNKNOWN: &str = "the device did not say whether its onboard profiles decide this";
const SWITCHED_OFF: &str =
    "the mouse uses a profile that its own list has switched off, so nothing is stored in it";

/// What of a stored profile was changed on a real mouse, by what the mouse calls itself
/// (`docs/research/input/logitech.md`, "Stored profiles"). For any other it is marked as not tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// Which profile is used.
    Profile,
    Resolution,
    Rate,
    Buttons,
    /// What the buttons do in the second layer.
    Layer,
    /// Which resolution is used first, and which while a button for it is held.
    Steps,
    LiftOff,
    Lights,
    /// A macro of its own.
    Macros,
}

pub(super) fn was_seen(name: &str, part: Part) -> bool {
    let names: &[&str] = match part {
        Part::Profile => &["G502 X", "G502 LIGHTSPEED", "G502 HERO", "G305"],
        Part::Resolution => &["G502 X", "G502 LIGHTSPEED", "G502 HERO", "G305", "PRO X 2"],
        Part::Rate => &[
            "G502 LIGHTSPEED",
            "G502 X LIGHTSPEED",
            "G502 HERO",
            "PRO X 2",
        ],
        Part::Buttons | Part::Layer | Part::Steps => &["G502 X", "G502 LIGHTSPEED", "G502 HERO"],
        Part::Macros => &["G502 LIGHTSPEED", "G502 HERO"],
        Part::LiftOff => &[],
        Part::Lights => &["G502 X PLUS", "G502 HERO", "G502 LIGHTSPEED"],
    };
    let name = name.strip_prefix("Logitech ").unwrap_or(name);
    // The names of the others begin with the one of the G502 X on its cable.
    let cabled = part == Part::Rate && name == "G502 X";
    cabled || names.iter().any(|n| name.starts_with(n))
}

/// A profile in use, as it is in the memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) shape: Shape,
    /// What the mouse calls itself.
    pub(super) name: String,
    /// The profile, from 1.
    pub(super) number: u8,
    /// The profiles that are switched on.
    pub(super) on: Vec<u8>,
    pub(super) sector: Vec<u8>,
    /// Its checksum is right, and a button does the left click.
    pub(super) whole: bool,
    /// The mouse uses it now. One that is damaged is not used.
    in_use: bool,
}

impl Held {
    /// Whose places a copy of it has. The name is in it as a number: a receiver says nothing of which mouse it has.
    pub(super) fn layout(&self) -> Layout {
        let hash = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        Layout::Logitech {
            name: self.name.bytes().fold(0x811C_9DC5, hash),
            format: self.shape.format,
            size: self.shape.size,
            buttons: self.shape.buttons,
        }
    }
}

/// What decides on a device with or without profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Decides {
    /// The computer: it has no profiles, or they are switched off.
    Computer {
        /// It has profiles, and could go back to them.
        profiles: bool,
    },
    /// This profile.
    Profile(Box<Held>),
    /// The factory's profile of a mouse that never had its own.
    Factory,
    /// Something that is not changed here, for this reason.
    Other(&'static str),
}

/// How storing ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stored {
    /// It is there, byte for byte.
    Done,
    /// The profile is as it was.
    AsBefore,
    /// It is neither.
    Damaged(Vec<u8>),
    /// It could not be read back.
    Unknown(ReadError),
}

impl Line {
    fn onboard(&self, round: u8, function: u8, params: Vec<u8>) -> Walk<Reply> {
        self.call_in(round, ONBOARD_PROFILES, function, params)
    }

    /// Reads a whole sector.
    pub(super) fn sector(&self, round: u8, (high, number): (u8, u8), size: u16) -> Walk<Reply> {
        let last = size.saturating_sub(PART);
        let mut all = Vec::new();
        let mut from = 0_u16;
        while from < size {
            // No part may reach past the end, so the last one can begin inside the one before.
            let at = from.min(last);
            let [at_high, at_low] = at.to_be_bytes();
            let params = vec![high, number, at_high, at_low];
            match self.onboard(round, 5, params)? {
                Ok(part) => all.extend(part.iter().skip(from.saturating_sub(at).into())),
                Err(error) => return Ok(Err(error)),
            }
            from = from.saturating_add(PART);
        }
        all.truncate(size.into());
        Ok(Ok(all))
    }

    fn mouse(&self) -> Walk<Option<String>> {
        self.name_of(Kind::Mouse)
    }

    /// What the device calls itself, when it is of this kind.
    pub(super) fn name_of(&self, wanted: Kind) -> Walk<Option<String>> {
        if !self.has(DEVICE_NAME)? {
            return Ok(None);
        }
        let kind = self.call(DEVICE_NAME, 2, vec![0; 3])?;
        if !kind.is_ok_and(|k| kind_of(first(&k)) == wanted) {
            return Ok(None);
        }
        let Ok(length) = self.call(DEVICE_NAME, 0, vec![0; 3])? else {
            return Ok(None);
        };
        let length = first(&length).min(NAME_BYTES);
        let mut name = Vec::new();
        for at in (0..length).step_by(NAME_PART.into()) {
            match self.call(DEVICE_NAME, 1, vec![at, 0, 0])? {
                Ok(part) => name.extend(part),
                Err(_) => return Ok(None),
            }
        }
        name.truncate(length.into());
        Ok(super::clean(&name))
    }

    /// What decides on the resolution, the rate and the buttons, and what is stored for it.
    pub(super) fn decides(&self) -> Walk<Decides> {
        match self.index(ONBOARD_PROFILES)? {
            Ok(None) => return Ok(Decides::Computer { profiles: false }),
            // Not known is not "off".
            Err(_) => return Ok(Decides::Other(UNKNOWN)),
            Ok(Some(_)) => {}
        }
        // 2: the computer decides. 1: the profiles do.
        match self.onboard(0, 2, vec![0; 3])?.map(|m| first(&m)) {
            Ok(1) => {}
            Ok(2) => return Ok(Decides::Computer { profiles: true }),
            Ok(_) | Err(_) => return Ok(Decides::Other(UNKNOWN)),
        }
        let Some(name) = self.mouse()? else {
            return Ok(Decides::Other(NOT_A_MOUSE));
        };
        let Ok(says) = self.onboard(0, 0, vec![0; 3])? else {
            return Ok(Decides::Other(UNKNOWN));
        };
        let Some(shape) = Shape::of(&says) else {
            return Ok(Decides::Other(FORMAT));
        };
        self.profile(&name, shape)
    }

    /// Whether it is a mouse that only has the profiles of its factory, whoever decides now.
    pub(super) fn has_none_of_its_own(&self) -> Walk<bool> {
        if self.mouse()?.is_none() {
            return Ok(false);
        }
        let known = self.onboard(0, 0, vec![0; 3])?;
        if !known.is_ok_and(|says| Shape::of(&says).is_some()) {
            return Ok(false);
        }
        let start = self.onboard(0, 5, vec![0; 4])?;
        Ok(start.is_ok_and(|s| sector::is_blank(&s)))
    }

    fn profile(&self, name: &str, shape: Shape) -> Walk<Decides> {
        // A list that was never written can be refused.
        let blank = match self.onboard(0, 5, vec![0; 4])? {
            Ok(start) => sector::is_blank(&start),
            Err(ReadError::NotReported) => true,
            Err(_) => return Ok(Decides::Other(UNKNOWN)),
        };
        if blank {
            return Ok(Decides::Factory);
        }
        let Ok(list) = self.sector(0, (0, 0), shape.size)? else {
            return Ok(Decides::Other(UNKNOWN));
        };
        let on = sector::is_whole(&list).then(|| sector::switched_on(&list, shape.profiles));
        let Some(on) = on.flatten() else {
            return Ok(Decides::Other(LIST));
        };
        let Ok(used) = self.onboard(0, 4, vec![0; 3])? else {
            return Ok(Decides::Other(UNKNOWN));
        };
        let held = |number, sector: Vec<u8>, in_use| {
            let whole = sector::is_whole(&sector) && shape.has_left(&sector);
            Held {
                shape,
                name: name.to_owned(),
                number,
                on: on.clone(),
                sector,
                whole,
                in_use,
            }
        };
        let [high, number] = word(&used, 0).to_be_bytes();
        if high == 0 {
            if !on.contains(&number) {
                return Ok(Decides::Other(SWITCHED_OFF));
            }
            let read = self.sector(0, (0, number), shape.size)?;
            return Ok(match read {
                Ok(sector) => Decides::Profile(Box::new(held(number, sector, true))),
                Err(_) => Decides::Other(UNKNOWN),
            });
        }
        // A mouse whose own profile is damaged takes one of the factory.
        for number in on.iter().copied() {
            if let Ok(sector) = self.sector(0, (0, number), shape.size)?
                && !sector::is_whole(&sector)
            {
                return Ok(Decides::Profile(Box::new(held(number, sector, false))));
            }
        }
        Ok(Decides::Other(IN_FACTORY))
    }

    /// Sends a whole sector: a profile, or one for a macro. It stops at the first part that is not confirmed: nothing is sent twice.
    pub(super) fn write(&self, round: u8, number: u8, sector: &[u8]) -> Walk<()> {
        let [high, low] = u16::try_from(sector.len()).unwrap_or(0).to_be_bytes();
        let start = vec![0, number, 0, 0, high, low];
        if self.onboard(round, 6, start)?.is_err() {
            return Ok(());
        }
        for (at, part) in (0_u8..).zip(sector.chunks(PART.into())) {
            // Two parts can be the same bytes: each is a question of its own.
            let round = round.saturating_mul(0x20).saturating_add(at);
            if self.onboard(round, 7, part.to_vec())?.is_err() {
                return Ok(());
            }
        }
        let _ = self.onboard(round, 8, vec![0; 3])?;
        Ok(())
    }

    /// Stores `new` in place of the profile that was read, and has the mouse use it. It must be whole.
    pub(super) fn store(&self, held: &Held, new: &[u8]) -> Walk<Stored> {
        let usable = sector::is_whole(new)
            && held.shape.has_left(new)
            && new.len() == usize::from(held.shape.size)
            && (1..=PROFILES).contains(&held.number);
        if !usable {
            return Ok(Stored::AsBefore);
        }
        if new == held.sector {
            return Ok(Stored::Done);
        }
        // The step of resolution can change when the profile is taken again.
        let step = self.step(0)?;
        let at = (0, held.number);
        self.write(NEW, held.number, new)?;
        let now = match self.sector(NEW, at, held.shape.size)? {
            Ok(now) => now,
            Err(error) => return Ok(Stored::Unknown(error)),
        };
        if now == new {
            self.use_again(held, new, step)?;
            return Ok(Stored::Done);
        }
        if now == held.sector {
            return Ok(Stored::AsBefore);
        }
        if !held.whole {
            return Ok(Stored::Damaged(now));
        }
        self.write(OLD, held.number, &held.sector)?;
        Ok(match self.sector(OLD, at, held.shape.size)? {
            Ok(now) if now == held.sector => {
                self.use_again(held, &held.sector, step)?;
                Stored::AsBefore
            }
            Ok(now) => Stored::Damaged(now),
            Err(error) => Stored::Unknown(error),
        })
    }

    /// The step of resolution in use, from 0.
    pub(super) fn step(&self, round: u8) -> Walk<Option<u8>> {
        let step = self.onboard(round, 0xB, vec![0; 3])?;
        Ok(step.ok().map(|s| first(&s)))
    }

    /// Uses the step of resolution `step`, from 0.
    pub(super) fn use_step(&self, step: u8) -> Walk<()> {
        let _ = self.onboard(NEW, 0xC, vec![step, 0, 0])?;
        Ok(())
    }

    /// Uses the profile `number`, from 1.
    pub(super) fn use_profile(&self, round: u8, number: u8) -> Walk<()> {
        let _ = self.onboard(round, 3, vec![0, number, 0])?;
        Ok(())
    }

    /// The profile in use, from 1; `None` for one of the factory.
    pub(super) fn used(&self, round: u8) -> Walk<Result<Option<u8>, ReadError>> {
        let used = self.onboard(round, 4, vec![0; 3])?;
        Ok(used.map(|p| {
            let [high, number] = word(&p, 0).to_be_bytes();
            (high != FACTORY).then_some(number)
        }))
    }

    /// Some mice go on with what they had loaded until another profile was in use. A profile that is switched off is
    /// refused, so without another one nothing is done.
    fn use_again(&self, held: &Held, now: &[u8], step: Option<u8>) -> Walk<()> {
        let other = held.on.iter().find(|n| **n != held.number);
        match (held.in_use, other) {
            (true, None) => return Ok(()),
            (true, Some(other)) => self.use_profile(NEW, *other)?,
            (false, _) => {}
        }
        self.use_profile(OLD, held.number)?;
        if self.used(NEW)?.is_ok_and(|n| n != Some(held.number)) {
            self.use_profile(AFTER, held.number)?;
        }
        let steps = held.shape.resolutions(now).map_or(0, |r| r.len());
        if let Some(step) = step.filter(|s| held.in_use && usize::from(*s) < steps) {
            self.use_step(step)?;
        }
        Ok(())
    }
}
