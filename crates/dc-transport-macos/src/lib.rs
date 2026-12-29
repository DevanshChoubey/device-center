//! The IOBluetooth backend for device-center: pure helpers (address, error, UUID, raw-data seams,
//! run-loop bridge, event fan-out, link sink and the audio rule that lets a device go once macOS
//! dropped its audio) and the macOS-only `sys` FFI layer, whose `MacBluetooth` lists paired
//! devices and opens RFCOMM channels on the `dc-iobluetooth` thread. Beside it, `hid_rule` and `sys::hid` reach
//! mice and keyboards on USB.

pub mod addr;
pub mod audio_rule;
pub mod bridge;
pub mod controllers;
pub mod error;
pub mod fanout;
pub mod hid_rule;
pub mod host;
pub mod identity_rule;
pub mod inbox;
pub mod notify_rule;
pub mod open_state;
pub mod raw;
pub mod sink;
pub mod stuck_link;
pub mod uuid;
pub mod writer;

#[cfg(target_os = "macos")]
pub mod sys;

#[cfg(target_os = "macos")]
pub use sys::{
    HidLink, MacBluetooth, controllers, hid_device, hid_devices, input_access,
    request_input_access, run_with_main_loop, slept_so_far,
};

pub use addr::*;
pub use audio_rule::*;
pub use bridge::*;
pub use controllers::RawController;
pub use error::*;
pub use fanout::*;
pub use hid_rule::*;
pub use host::*;
pub use identity_rule::*;
pub use inbox::*;
pub use notify_rule::*;
pub use open_state::*;
pub use raw::*;
pub use sink::*;
pub use stuck_link::*;
pub use uuid::*;
pub use writer::*;
