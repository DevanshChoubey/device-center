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
mod bluez_adapter;
#[cfg(target_os = "linux")]
mod bluez_gatt;
#[cfg(target_os = "linux")]
mod bluez_pair;
#[cfg(target_os = "linux")]
mod bluez_scan;
#[cfg(feature = "fake")]
mod fake_radio;
mod fixture;
pub mod hid;
pub mod input;
pub mod iobluetooth;
mod link;
mod listing;
mod modalias;
pub mod pads;
mod radio;
mod recorded;
mod redact;
mod system;
pub mod winrt;

#[cfg(target_os = "linux")]
pub use bluez::BluezTransport;
#[cfg(feature = "fake")]
#[allow(
    unused_imports,
    unreachable_pub,
    reason = "a glob re-export: not every item is used in every build"
)]
pub use fake_radio::*;
pub use fixture::{Dir, Fixture, FixtureError, FixtureLine, parse, render};
pub use link::{
    BoxFuture, BtAddr, Link, LinkProfile, PERMISSION_DENIED, PairedDevice, Transport,
    TransportError, TransportEvent, claims_address, health_of, named_after,
};
pub use listing::{Listing, Unread};
pub use radio::{
    ADAPTER_POLL, AdapterState, Answer, BOND_WATCH, CancelReason, CodeKind, Nearby, PAIR_ANSWERS,
    PAIR_EVENTS, PairError, PairEvent, PairSession, Paired, Prompt, SCAN_EVENTS, ScanEvent,
    ScanSession,
};
pub use recorded::RecordedTransport;
pub use system::{
    run_with_main_loop, slept_so_far, system_backend, system_transport, system_version,
};
