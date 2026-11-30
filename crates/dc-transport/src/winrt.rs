//! The Windows (WinRT) backend's entry point. The backend itself lives in `dc-transport-windows`
//! and is wired in by the Windows track.

use dc_protocol::model::Uuid128;
#[cfg(test)]
use dc_transport_windows::pick_pnp;
use dc_transport_windows::{PnpId, RawDevice, RawEvent, WinError};

use crate::modalias::modalias_from_pnp;
use crate::{BtAddr, PairedDevice, TransportError, TransportEvent};

#[cfg(target_os = "windows")]
use std::sync::Arc;

#[cfg(target_os = "windows")]
use dc_transport_windows::WinBluetooth;
#[cfg(target_os = "windows")]
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
use crate::{BoxFuture, Link, LinkProfile, Transport};

/// Opens the WinRT Bluetooth stack.
#[cfg(target_os = "windows")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        let transport: Arc<dyn Transport> = Arc::new(WinRtTransport::new().await?);
        Ok(transport)
    })
}

/// The Windows Bluetooth stack as a [`Transport`].
///
/// Listing, forgetting and opening an RFCOMM link work. `events` is a closed stream; `scan` and
/// `pair` keep the trait's `NotOnThisPlatform` defaults. Recovery when the user turns Bluetooth
/// on arrives with W4b (events); until then a relist happens only on a supervisor exit or a
/// forget.
#[cfg(target_os = "windows")]
#[derive(Debug, Clone)]
pub struct WinRtTransport {
    bt: WinBluetooth,
}

#[cfg(target_os = "windows")]
impl WinRtTransport {
    /// Looks up the default adapter. The radio is not checked here: "off" surfaces from
    /// `paired_devices` and `forget`, so the manager keeps running and recovers.
    ///
    /// # Errors
    /// [`TransportError::AdapterMissing`] or the lookup's own failure.
    pub async fn new() -> Result<Self, TransportError> {
        Ok(Self {
            bt: WinBluetooth::new().await.map_err(map_error)?,
        })
    }
}

#[cfg(target_os = "windows")]
impl Transport for WinRtTransport {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let raw = self.bt.paired_devices().await.map_err(map_error)?;
            let devices: Vec<PairedDevice> = raw.into_iter().map(to_paired).collect();
            for d in &devices {
                // Address masked by BtAddr's Debug; no name.
                tracing::debug!(
                    addr = ?d.addr,
                    modalias = ?d.modalias,
                    uuids = d.uuids.len(),
                    connected = d.connected,
                    "listed"
                );
            }
            Ok(devices)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let LinkProfile::Rfcomm { service } = profile;
            let raw = self
                .bt
                .open_rfcomm(addr.0, service.0)
                .await
                .map_err(map_error)?;
            Ok(Link {
                rx: raw.rx,
                tx: raw.tx,
            })
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bt.forget(addr.0).await.map_err(map_error) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        // No events is the truthful answer of a transport that cannot watch yet: the sender is
        // dropped at once, and the manager already handles a closed stream.
        tracing::debug!("windows events not watched yet; the stream is closed");
        let (_tx, rx) = mpsc::channel(1);
        rx
    }
}

/// Maps a Windows error to the transport's error. Text is fixed English, never an OS string.
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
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
        WinError::RadioState(c) => TransportError::Os(format!("Windows radio state {c}")),
        WinError::UnpairStatus(c) => {
            TransportError::Os(format!("Windows could not remove the device (status {c})"))
        }
    }
}

/// Maps a WinRT device to a [`PairedDevice`], with sorted, deduplicated UUIDs.
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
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
    expect(dead_code, reason = "the event watcher calls it once written")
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
            map_error(WinError::RadioState(0)),
            TransportError::Os("Windows radio state 0".to_owned())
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
    fn unknown_device_id_source_gives_no_model() {
        // Behaviour defined here (W2 review carry-over, rule A1): a Device ID whose VendorIDSource
        // is neither 1 (Bluetooth SIG) nor 2 (USB-IF) is never matched as a vendor, and a record
        // set that lists it first still yields the known-source record (through `pick_pnp`).
        let id = |source| PnpId {
            source,
            vendor: 0x054C,
            product: 0x0D58,
            version: 0x0C00,
        };
        let device = |pnp| {
            to_paired(RawDevice {
                addr: [2, 0, 0, 0, 0, 1],
                name: None,
                pnp,
                uuids: vec![],
                connected: false,
            })
        };
        assert_eq!(device(pick_pnp(&[id(7)])).modalias, None);
        assert_eq!(
            device(pick_pnp(&[id(7), id(1)])).modalias.as_deref(),
            Some("bluetooth:v054Cp0D58d0C00")
        );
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
