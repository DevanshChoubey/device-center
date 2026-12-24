//! Plain data the WinRT layer hands to the transport adapter, free of Windows types.

use std::time::Duration;
use tokio::sync::mpsc;

/// How long an `open` may take before it answers a timeout.
pub const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// Bytes read from the socket per chunk.
pub const READ_CHUNK: usize = 1024;
/// [`READ_CHUNK`] as the `u32` the WinRT read takes.
pub const READ_CHUNK_U32: u32 = 1024;
const _: () = assert!(READ_CHUNK == 1024 && READ_CHUNK_U32 == 1024);
/// How long the uncached service re-query of one device may take before the listing goes on with
/// that device marked "not identified yet". Our choice: a connected device answers an SDP query in
/// well under a second; `pending` until hardware step W-1 (cold cache).
pub const REQUERY_TIMEOUT: Duration = Duration::from_secs(5);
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

/// A paired device as the WinRT layer sees it.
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
    /// Whether Windows says it is connected.
    pub connected: bool,
    /// Whether the service records were read. `false` means `uuids` and `pnp` are empty because
    /// they are unread (a cold cache on a disconnected device, or a timed-out query), not
    /// because the device has none.
    pub identity_read: bool,
}

/// A paired device whose facts could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawUnread {
    /// Its address.
    pub addr: [u8; 6],
    /// The name, if known.
    pub name: Option<String>,
    /// Whether Windows says it is connected; `false` also when that could not be read.
    pub connected: bool,
    /// Why it could not be read.
    pub error: crate::WinError,
}

/// A change Windows reports about a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawEvent {
    /// The device connected.
    Connected([u8; 6]),
    /// The device disconnected.
    Disconnected([u8; 6]),
    /// Another property changed.
    Changed([u8; 6]),
    /// The adapter appeared, powered on or off, or went away. It names no device: it is sent
    /// even when nothing is paired or followed, so a listing error clears. The contract is
    /// `dc_transport::TransportEvent::Adapter`.
    Adapter,
}

/// The two byte channels of an open RFCOMM link.
#[derive(Debug)]
pub struct RawLink {
    /// Bytes read from the device.
    pub rx: mpsc::Receiver<Vec<u8>>,
    /// Bytes to write to the device.
    pub tx: mpsc::Sender<Vec<u8>>,
}

/// `DeviceFamilyVersion` as people write it: four 16-bit parts of one number, so 10 << 48 and
/// 17763 << 16 are `10.0.17763.0`. The page of the property does not describe the parts; that they
/// are these is `pending` until a Windows computer's report is compared with `winver`.
#[must_use]
pub fn version_of(number: &str) -> Option<String> {
    let bits: u64 = number.parse().ok()?;
    let part = |shift: u32| (bits >> shift) & 0xFFFF;
    let (major, minor, build, revision) = (part(48), part(32), part(16), part(0));
    Some(format!("{major}.{minor}.{build}.{revision}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_four_parts_of_one_number() {
        // 10 * 2^48 + 17763 * 2^16, worked out by hand (see `version_of`).
        let number = "2814750931222528";
        assert_eq!(version_of(number).as_deref(), Some("10.0.17763.0"));
        assert_eq!(version_of("Windows"), None);
    }
}
