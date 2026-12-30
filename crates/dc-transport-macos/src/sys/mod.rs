//! The IOBluetooth and `IOKit` FFI layer. Every `unsafe` block in this crate lives under this module.
#![allow(unsafe_code, reason = "IOBluetooth and IOKit FFI")]

mod audio;
mod controllers;
mod delegate;
mod hid;
mod l2cap;
mod link;
mod list;
mod main_loop;
mod notify;
mod open;
pub mod probe;
mod runloop;
mod waker;

pub use controllers::controllers;
pub use hid::{HidLink, hid_device, hid_devices, input_access, request_input_access};
pub use list::MacBluetooth;
pub use main_loop::run_with_main_loop;
