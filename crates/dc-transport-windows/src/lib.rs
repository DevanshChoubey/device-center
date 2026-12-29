//! The Windows backend for device-center, WinRT Bluetooth and USB HID: pure helpers (address, error,
//! GUID, SDP, listing rules, raw data, HID paths and reports) everywhere, and the calls in `sys` on
//! Windows only.

pub mod addr;
pub mod audio_link;
pub mod error;
pub mod guid;
pub mod hid;
pub mod link;
pub mod listing;
pub mod lookup;
pub mod pads;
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
pub use sys::{
    FeatureLink, ReportLink, WinBluetooth, attach_parent_console, hid_collections, next_reports,
    pads, slept_so_far, slots, system_version,
};
