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
