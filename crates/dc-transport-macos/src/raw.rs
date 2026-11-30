//! Plain data the IOBluetooth layer hands to the transport adapter, free of macOS types.

use std::time::Duration;
use tokio::sync::mpsc;

/// How long an `open` may take before it answers a timeout.
pub const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// Bytes read from the socket per chunk.
pub const READ_CHUNK: usize = 1024;
/// Capacity of each direction of a [`RawLink`].
pub const LINK_CAPACITY: usize = 64;
/// Capacity of the event queue.
pub const EVENT_CAPACITY: usize = 16;

/// A device's `PnP` ID record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PnpId {
    /// Vendor-ID source (1 Bluetooth SIG, 2 USB-IF).
    pub source: u16,
    /// Vendor ID.
    pub vendor: u16,
    /// Product ID.
    pub product: u16,
    /// Product version.
    pub version: u16,
}

/// A paired device as the IOBluetooth layer sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDevice {
    /// Its address.
    pub addr: [u8; 6],
    /// The name, if known.
    pub name: Option<String>,
    /// Its `PnP` ID, if known.
    pub pnp: Option<PnpId>,
    /// Service UUIDs in text order.
    pub uuids: Vec<[u8; 16]>,
    /// Whether macOS says it is connected.
    pub connected: bool,
}

/// A change macOS reports about a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawEvent {
    /// The device connected.
    Connected([u8; 6]),
    /// The device disconnected.
    Disconnected([u8; 6]),
    /// Another property changed.
    Changed([u8; 6]),
}

/// The two byte channels of an open RFCOMM link.
#[derive(Debug)]
pub struct RawLink {
    /// Bytes read from the device.
    pub rx: mpsc::Receiver<Vec<u8>>,
    /// Bytes to write to the device.
    pub tx: mpsc::Sender<Vec<u8>>,
}
