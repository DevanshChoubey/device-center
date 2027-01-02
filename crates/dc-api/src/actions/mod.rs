//! Actions: what a mouse button or a key does while the app runs. An action opens something, types a text, presses keys, puts
//! a scene on or uses the mouse.
//!
//! The device stores a key that usual keyboards do not have ([`ActionKey`]); the system gives that key to the app, and the
//! app does the action when it comes. The key belongs to the action, so two buttons can have the same one.
//!
//! A text can be a password, although the pages ask for none. So everything a person writes in an action is [`Private`]: it
//! is never in a log, an error or `Debug` output, only on its page, in the file on this computer and in an export.

mod file;
mod library;
mod places;
mod play;
mod ready;
mod seen;
mod store;
mod words;

pub use dc_core::pointer::{ClickButton, FARTHEST, MOST_TIMES, PointerWork, WheelWay};
pub use dc_core::sequence::{Private, Sequence, Step};
pub use dc_desktop::open::{
    CAN_CHOOSE, OpenError, choose_file, is_a_program, is_on_a_network, is_there, may_run,
};
pub use dc_desktop::programs::{Installed, NoList, installed};
pub use dc_desktop::shortcuts::ActionKey;
pub use dc_desktop::typing::{Leave, Played, TypeError, Use, ask, can_forget, leave};
pub use file::{FileError, Kind, MAX_BYTES, VERSION, parse};
pub use library::{
    Action, Does, Library, Limit, MAX_ACTIONS, MAX_KEYS, MAX_LETTERS, MAX_NAME, MAX_TIMES,
    MAX_WAIT_MS, Open, TOTAL_MS, valid_name,
};
pub use places::{Button, Places, Seen, keys_in_copies};
pub use play::{Ended, Now, Playing, forget};
pub use ready::Ready;
pub use seen::marked;
pub use store::{FILE, StoreError, export, export_into, import, load, save};
pub use words::{RUNS, seconds};

#[cfg(test)]
mod tests;
