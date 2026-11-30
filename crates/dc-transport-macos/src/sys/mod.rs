//! The IOBluetooth FFI layer. Every `unsafe` block in this crate lives under this module.
#![allow(unsafe_code, reason = "IOBluetooth FFI")]

mod list;
pub mod probe;
mod runloop;
mod waker;

pub use list::MacBluetooth;
