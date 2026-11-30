//! The pure rules of a WinRT listing: when to ask the OS again, how UUID sources merge, and what
//! a radio state means.

use crate::{PnpId, WinError};

/// Whether a listing must ask the OS once more with `BluetoothCacheMode::Uncached`: true when
/// the cached SDP records or the cached RFCOMM services came back empty. It runs once per
/// listing, never in a loop.
#[must_use]
pub fn needs_uncached_requery(sdp_records: usize, rfcomm_uuids: usize) -> bool {
    sdp_records == 0 || rfcomm_uuids == 0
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
}
