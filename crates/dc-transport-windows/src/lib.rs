//! The WinRT Bluetooth backend for device-center: pure helpers (address, error, GUID, SDP,
//! listing rules, raw data) everywhere, and the WinRT calls in `sys` on Windows only.

pub mod addr;
pub mod audio_link;
pub mod error;
pub mod guid;
pub mod link;
pub mod listing;
pub mod lookup;
pub mod pending;
pub mod raw;
pub mod sdp;
pub mod stream;
pub mod watch_rule;

pub use addr::*;
pub use audio_link::{AUDIO_ONLY, AudioEndpoint, Plan};
pub use error::*;
pub use guid::*;
pub use link::{LinkClosed, LinkIo, start as start_link};
pub use listing::*;
pub use pending::*;
pub use raw::*;
pub use stream::*;
pub use watch_rule::*;

#[cfg(windows)]
mod sys;
#[cfg(windows)]
pub use sys::{WinBluetooth, attach_parent_console};
