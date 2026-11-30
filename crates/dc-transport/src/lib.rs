//! The one seam between device-center and the OS Bluetooth stack.
//!
//! [`Transport`] lists paired devices, opens byte links and reports connection events. The
//! [`Fixture`] type ([`parse`], [`render`]) is the text format for recorded byte streams, and
//! [`RecordedTransport`] replays such a fixture so protocol and session tests need no hardware.
//!
//! Only this crate and `dc-api` may see a [`BtAddr`] in full; nothing here logs one.

#[cfg(target_os = "linux")]
mod bluez;
#[cfg(target_os = "linux")]
mod bluez_pair;
#[cfg(target_os = "linux")]
mod bluez_scan;
#[cfg(feature = "fake")]
mod fake_radio;
mod fixture;
mod link;
mod radio;
mod recorded;

#[cfg(target_os = "linux")]
pub use bluez::BluezTransport;
#[cfg(feature = "fake")]
#[allow(
    unused_imports,
    unreachable_pub,
    reason = "fake_radio is empty until Task 9 fills it, which then needs no edit of this file"
)]
pub use fake_radio::*;
pub use fixture::{Dir, Fixture, FixtureError, FixtureLine, parse, render};
pub use link::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, Transport, TransportError, TransportEvent,
};
pub use radio::{
    ADAPTER_POLL, AdapterState, Answer, BOND_WATCH, CancelReason, CodeKind, Nearby, PAIR_ANSWERS,
    PAIR_EVENTS, PairError, PairEvent, PairSession, Paired, Prompt, SCAN_EVENTS, ScanEvent,
    ScanSession,
};
pub use recorded::RecordedTransport;
