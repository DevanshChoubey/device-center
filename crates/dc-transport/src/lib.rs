//! The one seam between device-center and the OS Bluetooth stack.
//!
//! [`Transport`] lists paired devices, opens byte links and reports connection events. The
//! [`Fixture`] type ([`parse`], [`render`]) is the text format for recorded byte streams, and
//! [`RecordedTransport`] replays such a fixture so protocol and session tests need no hardware.
//!
//! Only this crate and `dc-api` may see a [`BtAddr`] in full; nothing here logs one.

#[cfg(target_os = "linux")]
mod bluez;
mod fixture;
pub mod iobluetooth;
mod link;
mod modalias;
mod recorded;
mod redact;
mod system;
pub mod winrt;

#[cfg(target_os = "linux")]
pub use bluez::BluezTransport;
pub use fixture::{Dir, Fixture, FixtureError, FixtureLine, parse, render};
pub use link::{
    BoxFuture, BtAddr, Link, LinkProfile, PERMISSION_DENIED, PairedDevice, Transport,
    TransportError, TransportEvent,
};
pub use recorded::RecordedTransport;
pub use system::{system_backend, system_transport};
