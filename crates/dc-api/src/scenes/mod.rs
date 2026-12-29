//! Scenes: our own named sets of settings for one or more devices, whoever made them.
//!
//! "Profile" already means what a mouse or keyboard has stored in itself, so these have another name. A scene is made
//! from what the devices say now ([`places`], [`Found`]), kept in one file ([`load`], [`save`]), put on with the usual
//! changes, each confirmed by its device ([`Run`]), and carried to another computer in a file without anything
//! personal in it ([`export`], [`import`]). Nothing here talks to a device.

mod dark;
mod file;
mod find;
mod game;
mod item;
mod library;
mod models;
mod place;
mod play;
mod run;
mod store;
mod switch;
mod words;

pub use dark::{DARK_FILE, Dark, SCREEN_OFF, dark};
pub use file::{Effect, FileError, Incoming, Kind, MAX_BYTES, VERSION, lines, parse};
pub use find::{ForNow, Found, Gap, changes, key_title};
pub use game::Sign;
pub use item::{Item, Memory, Reach};
pub use library::{
    Group, Library, MAX_NAME, MAX_PROGRAMS, Part, SHORTCUTS, Scene, valid_name, valid_program,
};
pub use place::{Meant, Place, meant, places};
pub use play::{
    Act, HELD_FILE, Held, HeldItem, Left, Play, Standing, Stands, load_held, save_held,
};
pub use run::{By, Do, Run, State, Step, Why, read_first};
pub use store::{FILE, StoreError, export, export_into, import, load, save};
pub use switch::{SETTLES_AFTER_MS, Switcher};
pub use words::{title, value};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_play;
