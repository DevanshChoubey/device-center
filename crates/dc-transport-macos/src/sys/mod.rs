//! The IOBluetooth FFI layer. Every `unsafe` block in this crate lives under this module.
#![allow(unsafe_code, reason = "IOBluetooth FFI")]

mod delegate;
mod link;
mod list;
mod notify;
mod open;
pub mod probe;
mod runloop;
mod waker;

pub use list::MacBluetooth;
