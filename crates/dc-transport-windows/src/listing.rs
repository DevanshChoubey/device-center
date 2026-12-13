//! The pure rules of a WinRT listing: when to ask the OS again, how UUID sources merge, and what
//! a radio state means.

use crate::{PnpId, WinError, from_bluetooth_error, from_hresult};

/// Whether a listing must ask the OS once more with `BluetoothCacheMode::Uncached`: true when
/// the cached SDP records or the cached RFCOMM services came back empty. It runs once per
/// listing, never in a loop.
#[must_use]
pub fn needs_uncached_requery(sdp_records: usize, rfcomm_uuids: usize) -> bool {
    sdp_records == 0 || rfcomm_uuids == 0
}

/// Whether a listing read a device's service records, so its UUIDs and `PnP` ID mean something.
///
/// `false` is "not identified yet" (never "no services", rule A1): the RFCOMM status was
/// `DeviceNotConnected` or the device is disconnected, and the cache held nothing, or the uncached
/// requery timed out. A connected device whose services came back empty did answer, so it is
/// `true`.
#[must_use]
pub fn identity_read(
    connected: bool,
    not_connected_status: bool,
    requery_timed_out: bool,
    sdp_records: usize,
    rfcomm_uuids: usize,
) -> bool {
    if requery_timed_out {
        return false;
    }
    // A disconnected device with nothing cached is unread whatever status Windows gave: whether
    // it says `DeviceNotConnected` or an empty `Success` is `pending` (hardware step W-1).
    let cold = !connected || not_connected_status;
    !(cold && sdp_records == 0 && rfcomm_uuids == 0)
}

/// Maps the failure of the default-adapter lookup. A null result (code 0) means there is no
/// adapter; any other failure keeps its own typed mapping, so a refusal is not read as "missing".
#[must_use]
pub fn adapter_lookup_error(hresult: u32) -> WinError {
    match hresult {
        0 => WinError::AdapterMissing,
        other => from_hresult(other),
    }
}

/// The RFCOMM and SDP service UUIDs as one sorted list without duplicates.
#[must_use]
pub fn merge_uuids(rfcomm: Vec<[u8; 16]>, sdp: Vec<[u8; 16]>) -> Vec<[u8; 16]> {
    let mut all = rfcomm;
    all.extend(sdp);
    all.sort_unstable();
    all.dedup();
    all
}

/// Maps a `RadioState` to the adapter's usability; `None` is a null `Radio`.
///
/// derived-doc: <https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radiostate>
/// (read 2026-11-30): Unknown 0, On 1, Off 2, Disabled 3. Unknown and any other value are not
/// guessed as on or off.
///
/// # Errors
/// Every state except `On`.
pub fn radio_state(raw: Option<i32>) -> Result<(), WinError> {
    match raw {
        None => Err(WinError::AdapterMissing),
        Some(1) => Ok(()),
        Some(2 | 3) => Err(WinError::AdapterOff),
        Some(other) => Err(WinError::RadioState(other)),
    }
}

/// Picks the Device ID a listing reports. Device ID Profile 1.3 allows a `VendorIDSource` other
/// than 1 (Bluetooth SIG) and 2 (USB-IF); such a record is never preferred, so it cannot be
/// matched as a vendor (rule A1). With no known-source record the first record is kept as is,
/// and the transport adapter then builds no model identifier from it.
#[must_use]
pub fn pick_pnp(ids: &[PnpId]) -> Option<PnpId> {
    ids.iter()
        .find(|p| matches!(p.source, 1 | 2))
        .or(ids.first())
        .copied()
}

/// Whether the listing must read the Device ID Windows keeps on the device's node: true when no
/// SDP record gave one with a known `VendorIDSource`. Windows often returns no SDP records at all
/// for a connected classic device, while its node still carries the Device ID it read at pairing.
#[must_use]
pub fn needs_node_pnp(sdp: &[PnpId]) -> bool {
    !sdp.iter().any(|p| matches!(p.source, 1 | 2))
}

/// The Device ID from the node properties `DEVPKEY_Bluetooth_DeviceVIDSource`, `DeviceVID`,
/// `DevicePID` and `DeviceProductVersion`, each read as an unsigned number.
///
/// Source, vendor and product are the identity: `None` unless all three are present and fit in
/// 16 bits, so a partial or out-of-range identity is never completed or truncated (rule A1).
/// Windows often stores no `DeviceProductVersion` at all; then the version is 0. No model matcher
/// reads the version (they match the vendor and product, and at most need the `d` field to be
/// there), so a missing version changes no identity. A version that is present but does not fit
/// in 16 bits is still refused, never truncated.
#[must_use]
pub fn pnp_from_node(
    source: Option<u32>,
    vendor: Option<u32>,
    product: Option<u32>,
    version: Option<u32>,
) -> Option<PnpId> {
    let field = |v: Option<u32>| v.and_then(|v| u16::try_from(v).ok());
    let version = match version {
        None => 0,
        Some(v) => u16::try_from(v).ok()?,
    };
    Some(PnpId {
        source: field(source)?,
        vendor: field(vendor)?,
        product: field(product)?,
        version,
    })
}

/// The SDP Device IDs followed by the node's, so [`pick_pnp`] still prefers an SDP record with a
/// known source and takes the node's only in its place.
#[must_use]
pub fn with_node_pnp(mut sdp: Vec<PnpId>, node: Option<PnpId>) -> Vec<PnpId> {
    sdp.extend(node);
    sdp
}

/// The AQS filter that selects the device nodes of the container `container` (a GUID as
/// `windows_core::GUID::to_u128` gives it).
#[must_use]
pub fn container_filter(container: u128) -> String {
    let data1 = container >> 96;
    let data2 = (container >> 80) & 0xFFFF;
    let data3 = (container >> 64) & 0xFFFF;
    let data4 = (container >> 48) & 0xFFFF;
    let data5 = container & 0xFFFF_FFFF_FFFF;
    format!(
        "System.Devices.ContainerId:=\"{{{data1:08x}-{data2:04x}-{data3:04x}-{data4:04x}-{data5:012x}}}\""
    )
}

/// Whether a failed `BluetoothDevice::FromIdAsync` means the device is gone, so a listing skips
/// it as BlueZ skips one removed mid-listing. True only for a null result (code 0) and
/// `HRESULT_FROM_WIN32(ERROR_NOT_FOUND)` (0x80070490, "Element not found"); every other error,
/// including a refusal or a timeout, must fail the listing so no device vanishes silently.
///
/// derived-doc: `ERROR_NOT_FOUND` 1168 = 0x490, <https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299->
/// (read 2026-11-30).
#[must_use]
pub fn device_removed(hresult: u32) -> bool {
    matches!(hresult, 0 | 0x8007_0490)
}

/// What an RFCOMM services status means for a listing. `Ok` means the status carries services
/// (or, for `DeviceNotConnected` on a disconnected device, truly none to read); every other
/// status is an error the listing returns, because the device's services were not read (rule A1).
///
/// # Errors
/// Every status except `Success` and `DeviceNotConnected`.
pub fn rfcomm_status(code: i32) -> Result<(), WinError> {
    match from_bluetooth_error(code) {
        None | Some(WinError::NotConnected) => Ok(()),
        Some(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PnpId, WinError};

    #[test]
    fn listing_requery_rule() {
        // Behaviour defined here (Review Focus 1): one uncached retry when the cache is empty.
        assert!(needs_uncached_requery(0, 3));
        assert!(needs_uncached_requery(2, 0));
        assert!(!needs_uncached_requery(2, 3));
    }

    #[test]
    fn identity_is_unread_only_when_nothing_could_be_read() {
        // Behaviour defined here, matching the macOS ruling (M3 review I1): a cold cache is
        // "not identified yet", never "no services", and never a failed listing.
        // A disconnected device (RFCOMM status DeviceNotConnected) with no cached records.
        assert!(!identity_read(false, true, false, 0, 0));
        // Whatever status Windows gives a disconnected device with an empty cache (I4).
        assert!(!identity_read(false, false, false, 0, 0));
        // The same device with cached records, or one record kind, was read.
        assert!(identity_read(false, true, false, 2, 3));
        assert!(identity_read(false, true, false, 0, 1));
        assert!(identity_read(false, true, false, 1, 0));
        // A connected device whose (uncached) services came back: truly no services.
        assert!(identity_read(true, false, false, 0, 0));
        // The uncached requery timed out: nothing was learned.
        assert!(!identity_read(true, false, true, 0, 0));
        assert!(!identity_read(true, false, true, 2, 0));
    }

    #[test]
    fn adapter_lookup_errors_stay_typed() {
        // Behaviour defined here (W3 review M2): only a null adapter is "missing"; any other
        // failure keeps its own mapping instead of reading as "no adapter".
        assert_eq!(adapter_lookup_error(0), WinError::AdapterMissing);
        assert_eq!(
            adapter_lookup_error(0x8007_0005),
            WinError::PermissionDenied
        );
        assert_eq!(adapter_lookup_error(0x8007_05B4), WinError::Timeout);
        assert_eq!(
            adapter_lookup_error(0x8000_4005),
            WinError::Hresult(0x8000_4005)
        );
    }

    #[test]
    fn radio_states_map() {
        // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radiostate
        // (read 2026-11-30): Unknown 0, On 1, Off 2, Disabled 3.
        assert_eq!(radio_state(None), Err(WinError::AdapterMissing));
        assert_eq!(radio_state(Some(1)), Ok(()));
        assert_eq!(radio_state(Some(2)), Err(WinError::AdapterOff));
        assert_eq!(radio_state(Some(3)), Err(WinError::AdapterOff));
        assert_eq!(radio_state(Some(0)), Err(WinError::RadioState(0)));
        assert_eq!(radio_state(Some(7)), Err(WinError::RadioState(7)));
    }

    #[test]
    fn uuids_merge_sorted_and_unique() {
        assert_eq!(
            merge_uuids(vec![[3; 16], [1; 16]], vec![[1; 16], [2; 16]]),
            vec![[1; 16], [2; 16], [3; 16]]
        );
    }

    #[test]
    fn pnp_prefers_a_known_vendor_id_source() {
        // Behaviour defined here (W2 review carry-over, rule A1): Device ID Profile 1.3 allows
        // sources other than 1 (Bluetooth SIG) and 2 (USB-IF); such a record is never matched as
        // a vendor, so a later record with a known source wins, and an unknown-only list keeps
        // the raw record for the transport to refuse.
        let id = |source| PnpId {
            source,
            vendor: 0x054C,
            product: 0x0D58,
            version: 0x0C00,
        };
        assert_eq!(pick_pnp(&[id(7), id(1)]), Some(id(1)));
        assert_eq!(pick_pnp(&[id(2), id(1)]), Some(id(2)));
        assert_eq!(pick_pnp(&[id(7)]), Some(id(7)));
        assert_eq!(pick_pnp(&[]), None);
    }

    /// The XM4's Device ID: vendor 0x054C (Sony), product 0x0D58.
    ///
    /// observed: a WH-1000XM4 that `dcx list` showed as "not recognised" on Windows
    /// (device-center v0.1.10, firmware not recorded, 2026-12-13) had VID 054C, PID 0D58 on its
    /// Windows device node and the Sony RFCOMM service 96cc203e-…; derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58',
    /// c7d169b. The version 0x0C00 is a test input.
    const XM4: PnpId = PnpId {
        source: 1,
        vendor: 0x054C,
        product: 0x0D58,
        version: 0x0C00,
    };

    #[test]
    fn node_properties_make_a_device_id_only_when_the_identity_fits() {
        // derived-doc: DEVPKEY_Bluetooth_DeviceVIDSource (pid 6, DEVPROP_TYPE_BYTE), DeviceVID 7,
        // DevicePID 8, DeviceProductVersion 9 (DEVPROP_TYPE_UINT16), fmtid
        // {2bd67d8b-8beb-48d5-87e0-6cda3428040a}: windows 0.62.2 Wdk::Devices::Bluetooth and
        // devpkey.h, read 2026-12-13.
        assert_eq!(
            pnp_from_node(Some(1), Some(0x054C), Some(0x0D58), Some(0x0C00)),
            Some(XM4)
        );
        // A missing source, vendor or product: no Device ID, never a guessed one (rule A1).
        assert_eq!(
            pnp_from_node(None, Some(0x054C), Some(0x0D58), Some(0x0C00)),
            None
        );
        assert_eq!(
            pnp_from_node(Some(1), None, Some(0x0D58), Some(0x0C00)),
            None
        );
        assert_eq!(
            pnp_from_node(Some(1), Some(0x054C), None, Some(0x0C00)),
            None
        );
        // A missing version is not part of the identity: version 0 (see the observed case below).
        assert_eq!(
            pnp_from_node(Some(1), Some(0x054C), Some(0x0D58), None),
            Some(PnpId { version: 0, ..XM4 })
        );
        // A value that is not a 16-bit Device ID field is not truncated into one.
        assert_eq!(
            pnp_from_node(Some(1), Some(0x1_054C), Some(0x0D58), Some(0x0C00)),
            None
        );
        assert_eq!(
            pnp_from_node(Some(0x1_0001), Some(0x054C), Some(0x0D58), Some(0x0C00)),
            None
        );
        assert_eq!(
            pnp_from_node(Some(1), Some(0x054C), Some(0x0D58), Some(0x1_0C00)),
            None
        );
    }

    #[test]
    fn a_node_without_a_product_version_still_gives_the_xm4() {
        // observed: a connected WH-1000XM4 on Windows 11 Pro 10.0.26300, Intel Wireless Bluetooth
        // adapter, device-center v0.1.12 still "not recognised", firmware not recorded,
        // 2026-12-14. Every node of its container (the device node and each service node) carried
        // DeviceVIDSource 2 (Byte), DeviceVID 1356 = 0x054C and DevicePID 3416 = 0x0D58 (UInt16),
        // and none carried DeviceProductVersion (pid 9).
        assert_eq!(
            pnp_from_node(Some(2), Some(1356), Some(3416), None),
            Some(PnpId {
                source: 2,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0,
            })
        );
        // With no SDP record it is the Device ID the listing reports.
        let node = pnp_from_node(Some(2), Some(1356), Some(3416), None);
        assert_eq!(
            pick_pnp(&with_node_pnp(Vec::new(), node)),
            Some(PnpId {
                source: 2,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0,
            })
        );
    }

    #[test]
    fn the_node_is_asked_only_when_no_sdp_record_has_a_known_source() {
        // Behaviour defined here: Windows often returns no SDP records for a connected classic
        // device (the XM4 above), so its node's Device ID is the fallback, never an override.
        assert!(needs_node_pnp(&[]));
        assert!(needs_node_pnp(&[PnpId { source: 7, ..XM4 }]));
        assert!(!needs_node_pnp(&[XM4]));
        assert!(!needs_node_pnp(&[PnpId { source: 2, ..XM4 }]));
    }

    #[test]
    fn an_sdp_record_wins_over_the_node_and_the_node_fills_an_empty_list() {
        let node = PnpId {
            product: 0x0DF0,
            ..XM4
        };
        // No SDP record (the reported XM4): the node's Device ID is listed.
        assert_eq!(pick_pnp(&with_node_pnp(Vec::new(), Some(XM4))), Some(XM4));
        // A known-source SDP record keeps winning.
        assert_eq!(pick_pnp(&with_node_pnp(vec![XM4], Some(node))), Some(XM4));
        // An unknown-source SDP record loses to the node's known-source one.
        let odd = PnpId { source: 7, ..XM4 };
        assert_eq!(pick_pnp(&with_node_pnp(vec![odd], Some(node))), Some(node));
        // No node Device ID: the list is unchanged.
        assert_eq!(with_node_pnp(vec![odd], None), vec![odd]);
    }

    #[test]
    fn container_query_names_the_guid_in_its_text_form() {
        // derived-doc: GUID text form {xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}, the u128 layout of
        // windows-core GUID::from_u128; AQS `System.Devices.ContainerId:=`, Microsoft Learn
        // "Build a device selector", read 2026-12-13.
        assert_eq!(
            container_filter(0x0123_4567_89ab_cdef_0011_2233_4455_6677),
            "System.Devices.ContainerId:=\"{01234567-89ab-cdef-0011-223344556677}\""
        );
        assert_eq!(
            container_filter(1),
            "System.Devices.ContainerId:=\"{00000000-0000-0000-0000-000000000001}\""
        );
    }

    #[test]
    fn only_a_missing_device_is_skipped() {
        // derived-doc: ERROR_NOT_FOUND 1168 = 0x490 (HRESULT_FROM_WIN32), Microsoft Learn
        // system-error-codes--1000-1299-, read 2026-11-30; null result is code 0.
        assert!(device_removed(0));
        assert!(device_removed(0x8007_0490));
        assert!(!device_removed(0x8007_0005));
        assert!(!device_removed(0x8007_05B4));
        assert!(!device_removed(0x8000_4005));
    }

    #[test]
    fn rfcomm_status_fails_unless_services_were_read() {
        // derived-doc: BluetoothError values, learn.microsoft.com .../bluetootherror, read 2026-11-30.
        assert_eq!(rfcomm_status(0), Ok(()));
        assert_eq!(rfcomm_status(3), Ok(()));
        assert_eq!(rfcomm_status(1), Err(WinError::AdapterOff));
        for c in [6, 9] {
            assert_eq!(rfcomm_status(c), Err(WinError::RadioUnsupported));
        }
        for c in [5, 7, 8] {
            assert_eq!(rfcomm_status(c), Err(WinError::PermissionDenied));
        }
        assert_eq!(rfcomm_status(2), Err(WinError::ProfileBusy));
        assert_eq!(rfcomm_status(4), Err(WinError::BluetoothStatus(4)));
    }
}
