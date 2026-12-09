//! The IOBluetooth FFI layer. Every `unsafe` block in this crate lives under this module.
#![allow(unsafe_code, reason = "IOBluetooth FFI")]

mod audio;
mod delegate;
mod link;
mod list;
mod main_loop;
mod notify;
mod open;
pub mod probe;
mod runloop;
mod waker;

pub use list::MacBluetooth;
pub use main_loop::run_with_main_loop;
