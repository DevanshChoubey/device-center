//! The one seam between device-center and the OS Bluetooth stack.
//!
//! [`Transport`] lists paired devices, opens byte links and reports connection events. The
//! [`fixture`] module defines the text format for recorded byte streams, and
//! [`RecordedTransport`] replays such a fixture so protocol and session tests need no hardware.
//!
//! Only this crate and `dc-api` may see a [`BtAddr`] in full; nothing here logs one.

mod fixture;
mod link;
mod recorded;

pub use fixture::{Dir, Fixture, FixtureError, FixtureLine, parse, render};
pub use link::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, Transport, TransportError, TransportEvent,
};
pub use recorded::RecordedTransport;
