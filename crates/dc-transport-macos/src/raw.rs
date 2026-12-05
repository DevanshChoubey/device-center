//! Plain data the IOBluetooth layer hands to the transport adapter, free of macOS types.

use crate::uuid::expand_uuid;
use std::time::Duration;
use tokio::sync::mpsc;

/// How long an `open` may take before it answers a timeout.
pub const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one job may take on the run-loop thread before its caller answers a timeout (D2).
/// Behaviour defined here; the docs give no figure.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);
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

/// The `PnP` ID of one service record, only if its `ServiceClassIDList` names the Device ID class
/// 0x1200, as W3 does (review I2, carry m8): attributes 0x0201..0x0205 mean something else in
/// other classes (a HID record would otherwise report a bogus vendor). `numbers` are the
/// `VendorIDSource`, `VendorID`, `ProductID` and `Version` attributes, in that order.
#[must_use]
pub fn pnp_from_record(class_uuids: &[[u8; 16]], numbers: [Option<u64>; 4]) -> Option<PnpId> {
    let did = expand_uuid(&[0x12, 0x00])?;
    if !class_uuids.contains(&did) {
        return None;
    }
    let [source, vendor, product, version] = numbers;
    pnp_from_numbers(source, vendor, product, version)
}

/// Picks the Device ID a listing reports, as W3's `pick_pnp` does (M3 review m8). Device ID
/// Profile 1.3 allows a `VendorIDSource` other than 1 (Bluetooth SIG) and 2 (USB-IF); such a
/// record is never preferred, so it cannot be matched as a vendor (rule A1). With no known-source
/// record the first one is kept as is.
#[must_use]
pub fn pick_pnp(ids: &[PnpId]) -> Option<PnpId> {
    ids.iter()
        .find(|p| matches!(p.source, 1 | 2))
        .or(ids.first())
        .copied()
}

/// A device name from an optional macOS string: nil and empty are both no name.
#[must_use]
pub fn device_name(name: Option<String>) -> Option<String> {
    name.filter(|n| !n.is_empty())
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
    /// Whether the cached service records were read. `false` means macOS has not run an SDP
    /// query for this device, so `uuids` and `pnp` are empty because they are unread, not because
    /// the device has none.
    pub identity_read: bool,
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
        // Every position must be present and fit 16 bits (review m3); 0xFFFF itself is allowed.
        let ok = Some(1);
        let big = Some(0x1_0000);
        assert_eq!(pnp_from_numbers(None, ok, ok, ok), None);
        assert_eq!(pnp_from_numbers(ok, None, ok, ok), None);
        assert_eq!(pnp_from_numbers(ok, ok, None, ok), None);
        assert_eq!(pnp_from_numbers(ok, ok, ok, None), None);
        assert_eq!(pnp_from_numbers(big, ok, ok, ok), None);
        assert_eq!(pnp_from_numbers(ok, big, ok, ok), None);
        assert_eq!(pnp_from_numbers(ok, ok, big, ok), None);
        assert_eq!(pnp_from_numbers(ok, ok, ok, big), None);
        let max = Some(0xFFFF);
        assert_eq!(
            pnp_from_numbers(max, max, max, max),
            Some(PnpId {
                source: 0xFFFF,
                vendor: 0xFFFF,
                product: 0xFFFF,
                version: 0xFFFF
            })
        );
    }

    #[test]
    fn a_missing_or_empty_name_is_none() {
        // derived-doc: IOBluetoothDevice name, objc2-io-bluetooth 0.3.2 IOBluetoothDevice.rs:580-590
        // (read 2026-12-01): nil until a remote name request completes (review C1).
        assert_eq!(device_name(None), None);
        assert_eq!(device_name(Some(String::new())), None);
        assert_eq!(
            device_name(Some("Studio".to_owned())),
            Some("Studio".to_owned())
        );
    }

    #[test]
    fn a_known_vendor_source_is_preferred() {
        // Behaviour defined here, mirroring dc-transport-windows `pick_pnp` (M3 review m8).
        let id = |source| PnpId {
            source,
            vendor: 1,
            product: 2,
            version: 3,
        };
        assert_eq!(pick_pnp(&[]), None);
        assert_eq!(pick_pnp(&[id(7), id(2), id(1)]), Some(id(2)));
        assert_eq!(pick_pnp(&[id(7), id(8)]), Some(id(7)));
    }

    #[test]
    fn only_a_device_id_record_gives_a_pnp_id() {
        // Review I2 / carry m8, as W3 does: attributes 0x0201..0x0205 mean something else in other
        // classes. derived-doc: HID Profile 1.1 SDP table (0x0201 HIDParserVersion, 0x0202
        // HIDDeviceSubclass, 0x0203 HIDCountryCode, 0x0205 HIDReconnectInitiate, a boolean) and
        // Device ID Profile 1.3 (class 0x1200), both read 2026-12-01 from the specs' attribute
        // tables as cited in dc-transport-windows `sdp.rs`.
        let did = expand_uuid(&[0x12, 0x00]).unwrap();
        let hid = expand_uuid(&[0x11, 0x24]).unwrap();
        let hid_numbers = [Some(1), Some(0x0111), Some(0x40), Some(0)];
        assert_eq!(pnp_from_record(&[hid], hid_numbers), None);
        assert_eq!(
            pnp_from_record(
                &[hid, did],
                [Some(1), Some(0x054C), Some(0x0D58), Some(0x0C00)]
            ),
            Some(PnpId {
                source: 1,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0x0C00
            })
        );
        assert_eq!(pnp_from_record(&[did], [None, None, None, None]), None);
    }
}
