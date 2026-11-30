//! The macOS (IOBluetooth) backend's entry point. The backend itself lives in
//! `dc-transport-macos` and is wired in by the macOS track.

#[cfg(target_os = "macos")]
use std::sync::Arc;

use crate::TransportError;
#[cfg(target_os = "macos")]
use crate::{BoxFuture, Transport};

/// Opens the IOBluetooth stack. Until the macOS track lands this answers
/// [`TransportError::Unsupported`].
#[cfg(target_os = "macos")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        Err(TransportError::Unsupported {
            reason: "device-center reaches Bluetooth devices only on Linux so far",
        })
    })
}

use dc_protocol::model::Uuid128;
use dc_transport_macos::{MacError, PnpId, RawDevice, RawEvent};

use crate::modalias::modalias_from_pnp;
use crate::{BtAddr, PairedDevice, TransportEvent};

/// Maps a macOS error to the transport's error. Text is fixed English, never an OS string.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the IOBluetooth transport calls it once written")
)]
pub(crate) fn map_error(e: MacError) -> TransportError {
    match e {
        MacError::AdapterMissing => TransportError::AdapterMissing,
        MacError::AdapterOff => TransportError::AdapterOff,
        MacError::NotPaired => TransportError::NotPaired,
        MacError::NotConnected => TransportError::NotConnected,
        MacError::ServiceNotFound => TransportError::Os(
            "the device does not offer the service device-center needs".to_owned(),
        ),
        MacError::ProfileBusy => TransportError::ProfileBusy,
        MacError::Timeout => TransportError::Timeout,
        MacError::PermissionDenied => TransportError::PermissionDenied,
        MacError::Unpair => TransportError::Unsupported {
            reason: "macOS does not let apps unpair a device; remove it in System Settings > Bluetooth",
        },
        MacError::Stopped => TransportError::Os("the macOS Bluetooth thread stopped".to_owned()),
        MacError::IoReturn(c) => TransportError::Os(format!("macOS Bluetooth error 0x{c:08X}")),
        MacError::PowerState(p) => TransportError::Os(format!("macOS Bluetooth power state {p}")),
        MacError::AuthorizationUnknown(a) => {
            TransportError::Os(format!("macOS Bluetooth authorization status {a}"))
        }
    }
}

/// Maps an IOBluetooth device to a [`PairedDevice`], with sorted, deduplicated UUIDs.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the IOBluetooth transport calls it once written")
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
    }
}

/// Maps an IOBluetooth event to a [`TransportEvent`].
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the IOBluetooth transport calls it once written")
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

    #[test]
    fn unpair_is_unsupported_with_the_settings_hint() {
        assert_eq!(
            map_error(MacError::Unpair),
            TransportError::Unsupported {
                reason: "macOS does not let apps unpair a device; remove it in System Settings > Bluetooth"
            }
        );
        assert_eq!(
            map_error(MacError::IoReturn(0xE000_02BC)),
            TransportError::Os("macOS Bluetooth error 0xE00002BC".to_owned())
        );
    }
}
