//! The Windows (WinRT) backend's entry point. The backend itself lives in `dc-transport-windows`
//! and is wired in by the Windows track.

use dc_protocol::model::Uuid128;
use dc_transport_windows::{PnpId, RawDevice, RawEvent, WinError};

use crate::modalias::modalias_from_pnp;
use crate::{BtAddr, PairedDevice, TransportError, TransportEvent};

#[cfg(target_os = "windows")]
use std::sync::Arc;

#[cfg(target_os = "windows")]
use crate::{BoxFuture, Transport};

/// Opens the WinRT Bluetooth stack. Until the Windows track lands this answers
/// [`TransportError::Unsupported`].
#[cfg(target_os = "windows")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        Err(TransportError::Unsupported {
            reason: "device-center reaches Bluetooth devices only on Linux so far",
        })
    })
}

/// Maps a Windows error to the transport's error. Text is fixed English, never an OS string.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the WinRT transport calls it once written")
)]
pub(crate) fn map_error(e: WinError) -> TransportError {
    match e {
        WinError::AdapterMissing => TransportError::AdapterMissing,
        WinError::AdapterOff => TransportError::AdapterOff,
        WinError::NoClassic => TransportError::Unsupported {
            reason: "this Bluetooth adapter has no classic Bluetooth, which headphones use",
        },
        WinError::NotPaired => TransportError::NotPaired,
        WinError::NotConnected => TransportError::NotConnected,
        WinError::ServiceNotFound => TransportError::Os(
            "the device does not offer the service device-center needs".to_owned(),
        ),
        WinError::ProfileBusy => TransportError::ProfileBusy,
        WinError::Timeout => TransportError::Timeout,
        WinError::PermissionDenied => TransportError::PermissionDenied,
        WinError::RadioUnsupported => TransportError::Unsupported {
            reason: "the Bluetooth adapter does not support this connection",
        },
        WinError::UnpairInProgress => {
            TransportError::Os("Windows is already removing this device".to_owned())
        }
        WinError::BluetoothStatus(c) => TransportError::Os(format!("Windows Bluetooth status {c}")),
        WinError::Hresult(h) => TransportError::Os(format!("Windows error 0x{h:08X}")),
        WinError::UnpairStatus(c) => {
            TransportError::Os(format!("Windows could not remove the device (status {c})"))
        }
    }
}

/// Maps a WinRT device to a [`PairedDevice`], with sorted, deduplicated UUIDs.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the WinRT transport calls it once written")
)]
pub(crate) fn to_paired(d: RawDevice) -> PairedDevice {
    let modalias = d.pnp.and_then(
        |PnpId {
             source,
             vendor,
             product,
             version,
         }| { modalias_from_pnp(source, vendor, product, version) },
    );
    let mut uuids = d.uuids;
    uuids.sort_unstable();
    uuids.dedup();
    PairedDevice {
        addr: BtAddr(d.addr),
        name: d.name,
        modalias,
        uuids: uuids.into_iter().map(Uuid128).collect(),
        connected: d.connected,
        identity_known: true,
    }
}

/// Maps a WinRT event to a [`TransportEvent`].
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the WinRT transport calls it once written")
)]
pub(crate) fn to_event(e: RawEvent) -> TransportEvent {
    match e {
        RawEvent::Connected(a) => TransportEvent::Connected(BtAddr(a)),
        RawEvent::Disconnected(a) => TransportEvent::Disconnected(BtAddr(a)),
        RawEvent::Changed(a) => TransportEvent::Changed(BtAddr(a)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_errors_are_numeric() {
        assert_eq!(
            map_error(WinError::Hresult(0x8000_4005)),
            TransportError::Os("Windows error 0x80004005".to_owned())
        );
        assert_eq!(
            map_error(WinError::BluetoothStatus(4)),
            TransportError::Os("Windows Bluetooth status 4".to_owned())
        );
        assert_eq!(
            map_error(WinError::PermissionDenied),
            TransportError::PermissionDenied
        );
        assert_eq!(
            map_error(WinError::NoClassic),
            TransportError::Unsupported {
                reason: "this Bluetooth adapter has no classic Bluetooth, which headphones use"
            }
        );
        assert_eq!(
            map_error(WinError::RadioUnsupported),
            TransportError::Unsupported {
                reason: "the Bluetooth adapter does not support this connection"
            }
        );
    }

    #[test]
    fn raw_device_maps_with_modalias_and_sorted_uuids() {
        // modalias per modalias_matches_bluez_bt_modalias; ordering per Calls made item 7.
        let d = to_paired(RawDevice {
            addr: [2, 0, 0, 0, 0, 1],
            name: Some("Studio Cans".into()),
            pnp: Some(PnpId {
                source: 1,
                vendor: 0x054C,
                product: 0x0D58,
                version: 0x0C00,
            }),
            uuids: vec![[2; 16], [1; 16], [2; 16]],
            connected: true,
        });
        assert_eq!(d.modalias.as_deref(), Some("bluetooth:v054Cp0D58d0C00"));
        assert_eq!(d.uuids, vec![Uuid128([1; 16]), Uuid128([2; 16])]);
    }

    #[test]
    fn events_map() {
        let a = [2, 0, 0, 0, 0, 1];
        assert_eq!(
            to_event(RawEvent::Connected(a)),
            TransportEvent::Connected(BtAddr(a))
        );
        assert_eq!(
            to_event(RawEvent::Disconnected(a)),
            TransportEvent::Disconnected(BtAddr(a))
        );
        assert_eq!(
            to_event(RawEvent::Changed(a)),
            TransportEvent::Changed(BtAddr(a))
        );
    }
}
