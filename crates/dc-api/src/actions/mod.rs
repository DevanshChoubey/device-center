//! Actions: what a mouse button or a key does while the app runs. An action opens something, types a text, presses keys or
//! puts a scene on.
//!
//! The device stores a key that usual keyboards do not have ([`ActionKey`]); the system gives that key to the app, and the
//! app does the action when it comes. The key belongs to the action, so two buttons can have the same one.
//!
//! A text can be a password, although the pages ask for none. So everything a person writes in an action is [`Private`]: it
//! is never in a log, an error or `Debug` output, only on its page, in the file on this computer and in an export.

mod file;
mod library;
mod play;
mod private;
mod store;
mod words;

pub use dc_desktop::open::{OpenError, is_there};
pub use dc_desktop::shortcuts::ActionKey;
pub use dc_desktop::typing::{Leave, Played, TypeError, ask, leave};
pub use file::{FileError, Kind, MAX_BYTES, VERSION, parse};
pub use library::{
    Action, Does, Library, Limit, MAX_ACTIONS, MAX_KEYS, MAX_LETTERS, MAX_TIMES, MAX_WAIT_MS, Open,
    Sequence, Step, TOTAL_MS, valid_name,
};
pub use play::{Ended, Now, Playing};
pub use private::Private;
pub use store::{FILE, StoreError, export, export_into, import, load, save};
pub use words::seconds;

#[cfg(test)]
mod tests;
