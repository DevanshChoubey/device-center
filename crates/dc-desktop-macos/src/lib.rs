//! macOS desktop calls for device-center: the headset microphone through Core Audio.
//!
//! The only `unsafe` code of this crate is the Core Audio and Core Foundation calls in
//! `src/sys/` (rule B1); this file is their safe surface. What is read, per audio device with an
//! input: its id and unique id (a Bluetooth device's begins with its address), whether it is
//! Bluetooth or built in, whether its input is muted, and whether an app records from it. The
//! default input can be read and set, and an input muted.
//!
//! Not reached by tests on a Mac (rule E5): the pure parts are tested on every target, the calls
//! by the owner's hardware checklist.

mod error;
pub mod front;
pub mod hotkey;
pub mod output;
mod pick;
pub mod running;
pub mod screen;
pub mod typing;

#[cfg(target_os = "macos")]
mod sys;

pub use error::AudioError;
pub use pick::{InputDevice, Transport, fourcc, other_input};

#[cfg(target_os = "macos")]
pub use sys::{default_input, input_devices, set_default_input, set_mute};

#[cfg(target_os = "macos")]
pub use sys::wake::wake_clocks;
