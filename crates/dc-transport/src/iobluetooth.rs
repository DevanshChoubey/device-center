//! The macOS (IOBluetooth) backend's entry point. The backend itself lives in
//! `dc-transport-macos`; `MacTransport` adapts it to `Transport`.
//!
//! Listing, forgetting, `open` (an RFCOMM or an L2CAP channel), `connect` and `disconnect` (the baseband
//! link, asynchronous `openConnection:` and `closeConnection` on the IOBluetooth thread) and `events` (connect and disconnect notifications; macOS reports
//! no pairing changes) work. `scan` and `pair` keep the `Transport` defaults
//! (`NotOnThisPlatform`) on macOS.

#[cfg(target_os = "macos")]
use std::sync::Arc;

#[cfg(target_os = "macos")]
use crate::{BoxFuture, Link, Transport};
use crate::{LinkProfile, TransportError};
#[cfg(target_os = "macos")]
use dc_core::steps::{LinkNotes, Permission, Radio, RadioHealth};
#[cfg(target_os = "macos")]
use dc_transport_macos::{EVENT_CAPACITY, MacBluetooth};
#[cfg(target_os = "macos")]
use tokio::sync::mpsc;

/// The IOBluetooth transport: paired-device listing, RFCOMM and L2CAP `open`, connect and disconnect, and
/// forget (which macOS refuses).
#[cfg(target_os = "macos")]
#[derive(Clone)]
pub struct MacTransport {
    bluetooth: MacBluetooth,
}

#[cfg(target_os = "macos")]
impl MacTransport {
    /// Starts the IOBluetooth thread. It touches no Bluetooth API, so a denied permission or a
    /// switched-off adapter shows up as the error of the first call that needs Bluetooth.
    ///
    /// # Errors
    /// [`TransportError::Os`] when the IOBluetooth thread cannot start.
    pub async fn new() -> Result<Self, TransportError> {
        let bluetooth = MacBluetooth::start().await.map_err(map_error)?;
        Ok(Self { bluetooth })
    }
}

#[cfg(target_os = "macos")]
impl Transport for MacTransport {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<crate::PairedDevice>, TransportError>> {
        Box::pin(async {
            let devices = self.bluetooth.paired_devices().await.map_err(map_error)?;
            Ok(devices.into_iter().map(to_paired).collect())
        })
    }

    fn open(
        &self,
        addr: crate::BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.open_noted(addr, profile, LinkNotes::none())
    }

    fn open_noted(
        &self,
        addr: crate::BtAddr,
        profile: LinkProfile,
        notes: LinkNotes,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let raw = match mac_link(profile)? {
                MacLink::Rfcomm(service) => {
                    self.bluetooth.open_rfcomm(addr.0, service.0, notes).await
                }
                MacLink::L2cap(psm) => self.bluetooth.open_l2cap(addr.0, psm, notes).await,
            }
            .map_err(map_error)?;
            Ok(Link {
                rx: raw.rx,
                tx: raw.tx,
            })
        })
    }

    fn health(&self) -> BoxFuture<'_, RadioHealth> {
        Box::pin(async move {
            self.bluetooth.health().await.unwrap_or(RadioHealth {
                permission: Permission::NotKnown(None),
                radio: Radio::NotKnown(None),
            })
        })
    }

    fn forget(&self, addr: crate::BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bluetooth.forget(addr.0).await.map_err(map_error) })
    }

    fn connect(&self, addr: crate::BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bluetooth.connect(addr.0).await.map_err(map_error) })
    }

    fn disconnect(&self, addr: crate::BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bluetooth.disconnect(addr.0).await.map_err(map_error) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (sender, receiver) = mpsc::channel(EVENT_CAPACITY);
        let raw = self.bluetooth.events();
        // Without a runtime nothing could forward: the sender drops and the stream is closed,
        // which dc-api handles.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(forward(raw, sender));
        }
        receiver
    }
}

/// Opens the IOBluetooth stack.
#[cfg(target_os = "macos")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        let transport: Arc<dyn Transport> = Arc::new(MacTransport::new().await?);
        Ok(transport)
    })
}

use dc_protocol::model::Uuid128;
use dc_transport_macos::{MacError, PnpId, RawDevice, RawEvent};

use crate::modalias::modalias_from_pnp;
use crate::{BtAddr, PairedDevice, TransportEvent};

/// What IOBluetooth opens for a link profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MacLink {
    /// The RFCOMM channel of this service.
    Rfcomm(Uuid128),
    /// An L2CAP channel to this PSM.
    L2cap(u16),
}

/// What a link profile opens on macOS. GATT is refused with a reason for the user:
/// `CoreBluetooth` has it, but device-center does not use it on macOS yet.
#[cfg_attr(
    not(any(test, target_os = "macos")),
    expect(dead_code, reason = "only the macOS transport calls it")
)]
pub(crate) fn mac_link(profile: LinkProfile) -> Result<MacLink, TransportError> {
    match profile {
        LinkProfile::Rfcomm { service } => Ok(MacLink::Rfcomm(service)),
        LinkProfile::L2cap { psm } => Ok(MacLink::L2cap(psm)),
        LinkProfile::Gatt { .. } | LinkProfile::GattNamed { .. } => {
            Err(TransportError::Unsupported {
                reason: "Bluetooth LE (GATT) devices are not supported on macOS yet",
            })
        }
    }
}

/// Maps a macOS error to the transport's error. Text is fixed English, never an OS string.
#[cfg_attr(
    not(any(test, target_os = "macos")),
    expect(dead_code, reason = "only the macOS transport calls it")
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
    not(any(test, target_os = "macos")),
    expect(dead_code, reason = "only the macOS transport calls it")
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
        identity_known: d.identity_read,
    }
}

/// Forwards raw events to the host until the host drops its receiver (seen at once, even while
/// idle, as BlueZ does: review m9) or the IOBluetooth thread ends the stream. Dropping `raw`
/// lets the thread prune the subscriber.
#[cfg_attr(
    not(any(test, target_os = "macos")),
    expect(dead_code, reason = "only the macOS transport calls it")
)]
pub(crate) async fn forward(
    mut raw: tokio::sync::mpsc::Receiver<RawEvent>,
    sender: tokio::sync::mpsc::Sender<TransportEvent>,
) {
    loop {
        tokio::select! {
            () = sender.closed() => break,
            event = raw.recv() => {
                let Some(event) = event else { break };
                if sender.send(to_event(event)).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Maps an IOBluetooth event to a [`TransportEvent`].
#[cfg_attr(
    not(any(test, target_os = "macos")),
    expect(dead_code, reason = "only the macOS transport calls it")
)]
pub(crate) fn to_event(e: RawEvent) -> TransportEvent {
    match e {
        RawEvent::Connected(a) => TransportEvent::Connected(BtAddr(a)),
        RawEvent::Disconnected(a) => TransportEvent::Disconnected(BtAddr(a)),
        RawEvent::Changed(a) => TransportEvent::Changed(BtAddr(a)),
        RawEvent::Adapter => TransportEvent::Adapter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Both texts are this build's own wording, not from a document: the spec's macOS row lists
    // IOBluetooth L2CAP and CoreBluetooth GATT as available, and device-center does not use them
    // yet. Both are refusals, never a retryable error.
    #[test]
    fn rfcomm_and_l2cap_links_open_and_gatt_is_refused_with_a_reason() {
        let service = Uuid128([7; 16]);
        assert_eq!(
            mac_link(LinkProfile::Rfcomm { service }),
            Ok(MacLink::Rfcomm(service))
        );
        assert_eq!(
            mac_link(LinkProfile::L2cap { psm: 0x1001 }),
            Ok(MacLink::L2cap(0x1001))
        );
        let refused = Err(TransportError::Unsupported {
            reason: "Bluetooth LE (GATT) devices are not supported on macOS yet",
        });
        assert_eq!(
            mac_link(LinkProfile::Gatt {
                claim: dc_protocol::address::AddressClaim::Starts(1),
                service: None,
                notify: Uuid128([1; 16]),
                write: Uuid128([2; 16]),
                asides: &[],
                discover: true,
            }),
            refused
        );
        assert_eq!(
            mac_link(LinkProfile::GattNamed {
                suffix: "-LE",
                notify: Uuid128([1; 16]),
                write: Uuid128([2; 16]),
                discover: true,
            }),
            refused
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
            identity_read: true,
        });
        assert_eq!(d.modalias.as_deref(), Some("bluetooth:v054Cp0D58d0C00"));
        assert_eq!(d.uuids, vec![Uuid128([1; 16]), Uuid128([2; 16])]);
        assert!(d.identity_known);
    }

    #[test]
    fn unread_service_records_are_not_identified() {
        // M3 review I1: no cached SDP records is "unread", never "no services".
        let d = to_paired(RawDevice {
            addr: [2, 0, 0, 0, 0, 1],
            name: None,
            pnp: None,
            uuids: vec![],
            connected: true,
            identity_read: false,
        });
        assert!(!d.identity_known);
    }

    #[tokio::test]
    async fn the_forwarder_ends_when_the_host_drops_its_receiver() {
        // Review m9: no event is needed to notice the host is gone, and the raw receiver closes.
        let (raw_tx, raw) = tokio::sync::mpsc::channel(4);
        let (sender, receiver) = tokio::sync::mpsc::channel(4);
        let task = tokio::spawn(forward(raw, sender));
        let a = [2, 0, 0, 0, 0, 1];
        raw_tx.send(RawEvent::Connected(a)).await.unwrap();
        let mut receiver = receiver;
        assert_eq!(
            receiver.recv().await,
            Some(TransportEvent::Connected(BtAddr(a)))
        );
        drop(receiver);
        task.await.unwrap();
        assert!(raw_tx.is_closed());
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

    #[tokio::test]
    async fn an_addressless_adapter_event_is_forwarded_and_keeps_the_stream_open() {
        // Contract clause 1 and 3 (`TransportEvent::Adapter`): the power event names no device
        // and does not end the stream.
        let (raw_tx, raw) = tokio::sync::mpsc::channel(4);
        let (sender, mut receiver) = tokio::sync::mpsc::channel(4);
        let task = tokio::spawn(forward(raw, sender));
        raw_tx.send(RawEvent::Adapter).await.unwrap();
        assert_eq!(receiver.recv().await, Some(TransportEvent::Adapter));
        raw_tx.send(RawEvent::Adapter).await.unwrap();
        assert_eq!(receiver.recv().await, Some(TransportEvent::Adapter));
        assert!(!task.is_finished());
        task.abort();
        assert_eq!(to_event(RawEvent::Adapter), TransportEvent::Adapter);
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
