//! A small Linux program between the app and a mouse whose settings come with its keys.
//!
//! The ATK, VXE and VGN mice, and those of other makers with the same protocol, have their settings on a USB interface that also sends the keys their buttons press. Linux
//! gives every program that opens such an interface all that it sends (`drivers/hid/hidraw.c`, `hidraw_report_event`), so
//! neither the app nor any other program of the person gets it. This program does, for the moment of one question. Of the V3
//! mice of MCHOSE no source shows whether keys come along, so they are asked the same way. So is the Omni receiver of ASUS, which can
//! carry a keyboard beside the mouse: that is never asked, and what it sends there is dropped like the keys of a mouse.
//!
//! - `pkexec` starts it with all rights for the person who sits at the computer, by its own policy file
//!   (`packaging/linux`), without a password. It is no service and keeps nothing.
//! - Before it reads anything it closes what it inherited and gives away every capability, for good (`confine.rs`).
//! - It takes no path, no argument and no setting from outside: only [`wire`], with fixed lengths. It looks for the mouse
//!   itself, and only one of the lists of `dc-protocol` counts, of a maker that has an entry in `makers.rs`.
//! - A report goes out only when the guard takes it (`dc_protocol::input::Frame`): what is never sent, is not sent here.
//! - The interface is open for one question and closed after it; after a change it is closed at once and nothing is read.
//! - Some mice speak in feature reports. Those are set and fetched one by one, and no input report is asked for: what the
//!   buttons press meanwhile stays in the kernel and goes with the open file.
//! - The answers of Rapoo's mice are fetched the same way, as an input report that is asked for by its number (6 or BA).
//! - With the other mice, keys that the buttons press in that moment reach this program. Every report but those with
//!   settings (number 8 of an ATK mouse, 4D of an MCHOSE one, 1 and 3 of the Omni receiver of ASUS) is overwritten and dropped, unread but for its number, and
//!   never passed on, counted or written anywhere. Of the others only the answer to the question goes to the app.
//!
//! Any program of the person can start it, too, and gets no more than the app.

pub mod wire;

#[cfg(target_os = "linux")]
mod confine;
#[cfg(target_os = "linux")]
mod exchange;
#[cfg(target_os = "linux")]
mod makers;
#[cfg(target_os = "linux")]
mod node;
#[cfg(target_os = "linux")]
mod serve;

#[cfg(target_os = "linux")]
pub use confine::confine;
#[cfg(target_os = "linux")]
pub use exchange::{Door, MAX_REPORT, Node};
#[cfg(target_os = "linux")]
pub use node::Usb;
#[cfg(target_os = "linux")]
pub use serve::{Limits, serve};

/// The longest that this program waits for one answer of a mouse. The app waits longer for this program.
pub const LONGEST: std::time::Duration = std::time::Duration::from_millis(1200);

/// Where the packages put it. The policy file names the same place.
pub const PROGRAM: &str = "/usr/libexec/device-center/mouse-helper";
