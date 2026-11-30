//! The IOBluetooth FFI layer. Every `unsafe` block in this crate lives under this module.
#![allow(unsafe_code, reason = "IOBluetooth FFI")]

pub mod probe;
mod runloop;
mod waker;
