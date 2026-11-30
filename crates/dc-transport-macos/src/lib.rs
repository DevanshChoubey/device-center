//! The IOBluetooth backend for device-center. Only the pure helpers exist so far (address, error,
//! UUID, raw-data seams, run-loop bridge, event fan-out and link sink), with the macOS-only `sys` FFI layer; the transport comes with the macOS track.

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

pub use addr::*;
pub use bridge::*;
pub use error::*;
pub use fanout::*;
pub use host::*;
pub use raw::*;
pub use sink::*;
pub use uuid::*;
