//! The WinRT Bluetooth backend for device-center. Only the pure address helpers exist so far; the
//! `sys` module and transport come with the Windows track.

pub mod addr;

pub use addr::*;
