//! Game controllers and their battery, on Windows and macOS. On Linux the system's own list has them (`dc-desktop`).
//!
//! What the system knows is taken first. Only where it knows nothing is a controller listened to: one report that it
//! sends anyway, of which only the battery is looked at (`dc_protocol::controllers::listen`), or, for a few receivers,
//! one question on their control interface (`dc_protocol::controllers::ask`). A controller is opened for that moment and
//! without the right to write, but for the question.

use std::fmt;

use dc_protocol::controllers::Told;
use thiserror::Error;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, test))]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::MacPads;
#[cfg(windows)]
pub use windows::WindowsPads;

/// A controller that is there.
#[derive(Clone, PartialEq, Eq)]
pub struct Pad {
    /// What tells it from others. Personal data (rule D7): it goes into a keyed id and nowhere else.
    pub identity: String,
    /// Its Bluetooth address, if the system gives it. Personal data.
    pub address: Option<[u8; 6]>,
    /// Its name.
    pub name: Option<String>,
    /// What is known of its battery.
    pub told: Told,
    /// Whether it may be off, and its level from when it was last on.
    pub may_be_off: bool,
}

impl fmt::Debug for Pad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pad")
            .field("told", &self.told)
            .field("may_be_off", &self.may_be_off)
            .finish_non_exhaustive()
    }
}

/// The system did not give its list of controllers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the system did not give its list of controllers")]
pub struct NoList;

/// Finds the controllers and reads their battery. Blocking: never called on the UI thread.
pub trait Pads: Send {
    /// The controllers that are there now, in a stable order.
    ///
    /// # Errors
    /// [`NoList`].
    fn read(&mut self) -> Result<Vec<Pad>, NoList>;
}

/// This system's, or `None` where the system's own list has them.
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Pads>> {
    #[cfg(windows)]
    {
        Some(Box::new(WindowsPads))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(MacPads))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}
