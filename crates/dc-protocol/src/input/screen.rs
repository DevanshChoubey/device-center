//! A picture on the small screen of a keyboard, for a while: 128 by 40 dots, each on or off. Only some Apex keyboards of `SteelSeries` on their cable
//! ([`super::steelseries::screen`]).
//!
//! Nothing is stored, and no question tells what the screen shows, so a picture is only ever "sent" (rule H2, "Send"). Two of these keyboards say
//! that they gave their own screen back.

use std::time::Duration;

use super::guard::Frame;
use super::{Exchange, Family, Model, steelseries};

/// How many dots a screen is wide.
pub const WIDTH: usize = 128;
/// How many it is high.
pub const HEIGHT: usize = 40;
/// How many bytes a picture has.
pub const BYTES: usize = 640;
/// How long a keyboard gets after a report.
const TAKES: Duration = Duration::from_millis(20);
/// How many reports are read for the answer: turning the wheel sends some, too.
pub const READS: u8 = 8;

/// The dots of a picture: 16 bytes a row, the leftmost dot in the highest bit of each.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture(Box<[u8; BYTES]>);

/// Every dot is off.
impl Default for Picture {
    fn default() -> Self {
        Self(Box::new([0; BYTES]))
    }
}

// What a person chose to show is nobody else's.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture").finish_non_exhaustive()
    }
}

fn place(x: usize, y: usize) -> Option<(usize, u8)> {
    if x >= WIDTH || y >= HEIGHT {
        return None;
    }
    let byte = y.checked_mul(WIDTH)?.checked_add(x)?.checked_div(8)?;
    let bit = 0x80_u8.checked_shr(u32::try_from(x & 7).ok()?)?;
    Some((byte, bit))
}

impl Picture {
    /// Whether the dot at `x` from the left and `y` from the top is on.
    #[must_use]
    pub fn is_lit(&self, x: usize, y: usize) -> bool {
        place(x, y).is_some_and(|(byte, bit)| self.0.get(byte).is_some_and(|b| b & bit != 0))
    }

    /// Switches a dot on. Nothing happens outside the screen.
    pub fn light(&mut self, x: usize, y: usize) {
        if let Some((byte, bit)) = place(x, y)
            && let Some(b) = self.0.get_mut(byte)
        {
            *b |= bit;
        }
    }

    /// The same picture with light and dark swapped.
    #[must_use]
    pub fn swapped(&self) -> Self {
        Self(Box::new(self.0.map(|b| !b)))
    }

    /// Its bytes, row by row.
    #[must_use]
    pub fn rows(&self) -> &[u8; BYTES] {
        &self.0
    }
}

/// What is known of the screen of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// Whether the keyboard says that it gave its own screen back.
    pub confirms: bool,
    /// Whether somebody is known to have shown a picture on this model.
    pub shown_by_others: bool,
    /// The same of giving its own screen back.
    pub given_back_by_others: bool,
}

/// The screen of `model`; `None` when it has none that is known.
#[must_use]
pub fn of(model: &Model) -> Option<&'static Screen> {
    if model.family == Family::SteelSeries {
        steelseries::screen::screen(model.product)
    } else {
        None
    }
}

/// Whether one with this firmware takes a picture, or why not.
///
/// # Errors
/// The reason, to be shown.
pub fn can(model: &Model, firmware: Option<u16>) -> Result<(), &'static str> {
    if of(model).is_none() {
        return Err("this model has no screen that Device Center knows");
    }
    steelseries::screen::can(model.product, firmware)
}

/// How the interface of `model` is opened: first for a picture, then for its own screen again. The two are different kinds of report.
#[must_use]
pub fn ways(model: &'static Model) -> Option<(&'static Model, &'static Model)> {
    of(model)?;
    steelseries::screen::ways(model)
}

/// Shows `picture`, once. No answer comes.
#[must_use]
pub fn show(model: &Model, picture: &Picture) -> Option<Exchange> {
    of(model)?;
    exchange(
        model,
        steelseries::screen::show(model.product, picture)?,
        false,
    )
}

/// Gives the screen back, once. An answer comes only from one that [`Screen::confirms`]: [`is_back`].
#[must_use]
pub fn give_back(model: &Model) -> Option<Exchange> {
    let confirms = of(model)?.confirms;
    exchange(
        model,
        steelseries::screen::give_back(model.product)?,
        confirms,
    )
}

/// Whether `answer` says that the keyboard has its own screen again.
#[must_use]
pub fn is_back(model: &Model, answer: &[u8]) -> bool {
    of(model).is_some() && steelseries::screen::is_back(model.product, answer)
}

fn exchange(model: &Model, bytes: Vec<u8>, read: bool) -> Option<Exchange> {
    Some(Exchange {
        frame: Some(Frame::screen(model, bytes).ok()?),
        wait: if read { Duration::ZERO } else { TAKES },
        read,
    })
}

#[cfg(test)]
mod tests;
