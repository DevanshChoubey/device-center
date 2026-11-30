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

/// Builds a [`PnpId`] from the four `PnP` attribute numbers; `None` unless all four are present
/// and fit in 16 bits.
///
/// derived-doc: Device ID Profile 1.3 (read 2026-11-30): `SpecificationID` aside, the vendor-ID
/// source, vendor ID, product ID and version attributes (0x0205, 0x0201, 0x0202, 0x0203) are
/// mandatory 16-bit values.
#[must_use]
pub fn pnp_from_numbers(
    source: Option<u64>,
    vendor: Option<u64>,
    product: Option<u64>,
    version: Option<u64>,
) -> Option<PnpId> {
    Some(PnpId {
        source: u16::try_from(source?).ok()?,
        vendor: u16::try_from(vendor?).ok()?,
        product: u16::try_from(product?).ok()?,
        version: u16::try_from(version?).ok()?,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pnp_needs_all_four_in_range() {
        // derived-doc: Device ID Profile 1.3 (URL in W2): all four attributes are mandatory, 16-bit.
        assert_eq!(
            pnp_from_numbers(Some(1), Some(0x054C), Some(0x0D58), Some(0x0C00)),
            Some(PnpId {
                source: 1,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0x0C00
            })
        );
        assert_eq!(pnp_from_numbers(None, Some(1), Some(2), Some(3)), None);
        assert_eq!(
            pnp_from_numbers(Some(1), Some(0x1_0000), Some(2), Some(3)),
            None
        );
    }
}
