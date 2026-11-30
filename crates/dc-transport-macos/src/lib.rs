//! The IOBluetooth backend for device-center: pure helpers (address, error, UUID, raw-data seams,
//! run-loop bridge, event fan-out and link sink) and the macOS-only `sys` FFI layer, whose
//! [`MacBluetooth`] lists paired devices on the `dc-iobluetooth` thread.

pub mod addr;
pub mod bridge;
pub mod error;
pub mod fanout;
pub mod host;
pub mod raw;
pub mod sink;
pub mod uuid;

#[cfg(target_os = "macos")]
pub mod sys;

#[cfg(target_os = "macos")]
pub use sys::MacBluetooth;

pub use addr::*;
pub use bridge::*;
pub use error::*;
pub use fanout::*;
pub use host::*;
pub use raw::*;
pub use sink::*;
pub use uuid::*;
