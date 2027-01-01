//! Windows desktop calls for device-center: the headset microphone through Core Audio.
//!
//! The only `unsafe` code of this crate is the COM calls in `src/sys/` (rule B1); this file is
//! their safe surface. What is read:
//! - each active capture endpoint: its id, its container (the physical device it belongs to),
//!   whether it is muted, and whether an app is recording from it (an active audio session);
//! - each paired Bluetooth device: its address and its container (WinRT, no `unsafe`).
//!
//! A headset's microphone is the capture endpoint in the same container as the Bluetooth device
//! ([`match_headsets`]). Not reached by tests on Windows hardware (rule E5): the pure parts are
//! tested on every target, the calls by the owner's hardware checklist.

pub mod ambient;
mod error;
pub mod front;
pub mod hotkey;
mod matching;
pub mod output;
pub mod pipe;
pub mod running;
pub mod screen;
pub mod typing;

#[cfg(windows)]
mod bluetooth;
#[cfg(windows)]
mod sys;

pub use error::AudioError;
pub use matching::{BluetoothDevice, CaptureEndpoint, Guid, HeadsetMic, Matched, match_headsets};

#[cfg(windows)]
pub use bluetooth::bluetooth_devices;
#[cfg(windows)]
pub use sys::{capture_endpoints, set_mute};

#[cfg(target_os = "windows")]
pub use sys::wake::wake_age;
