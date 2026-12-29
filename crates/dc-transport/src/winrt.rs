//! The Windows (WinRT) backend's entry point. The backend itself lives in `dc-transport-windows`
//! and is wired in by the Windows track.

use dc_protocol::model::Uuid128;
#[cfg(test)]
use dc_transport_windows::pick_pnp;
use dc_transport_windows::{PnpId, RawDevice, RawEvent, RawUnread, WinError};

use crate::modalias::modalias_from_pnp;
use crate::{BtAddr, LinkProfile, Listing, PairedDevice, TransportError, TransportEvent, Unread};

/// Why Windows cannot connect or disconnect a device that is not an audio device
/// ([`TransportError::Unsupported`]'s reason; see `dc_transport_windows::audio_link`).
pub use dc_transport_windows::AUDIO_ONLY;

/// Attaches the process to its parent's console (see `dc_transport_windows::attach_parent_console`).
#[cfg(target_os = "windows")]
pub use dc_transport_windows::attach_parent_console;

#[cfg(target_os = "windows")]
use std::sync::Arc;

#[cfg(target_os = "windows")]
use dc_core::steps::LinkNotes;
#[cfg(target_os = "windows")]
use dc_transport_windows::WinBluetooth;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
use crate::{BoxFuture, Link, Transport};

/// Opens the WinRT Bluetooth stack.
#[cfg(target_os = "windows")]
pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>> {
    Box::pin(async {
        let transport: Arc<dyn Transport> = Arc::new(WinRtTransport::new()?);
        Ok(transport)
    })
}

/// The Windows Bluetooth stack as a [`Transport`].
///
/// Listing, forgetting, opening an RFCOMM link, connecting and disconnecting (audio devices only,
/// through the audio driver) and connection events work; `scan` and `pair` keep the trait's
/// `NotOnThisPlatform` defaults. The events come from a `DeviceWatcher`, a connection
/// handler per paired device and the radio's state (`pending` until hardware steps W-5 to W-9).
/// A radio change is reported as `Changed` for one device, not `Disconnected` for each: the
/// manager lists again on any event, which is what the `Transport::events` contract needs.
#[cfg(target_os = "windows")]
#[derive(Debug, Clone)]
pub struct WinRtTransport {
    bt: WinBluetooth,
    /// The runtime the event forwarder runs on, captured at `new` as `bluez.rs` does.
    handle: Handle,
}

#[cfg(target_os = "windows")]
impl WinRtTransport {
    /// Captures the runtime. No adapter is looked up and the radio is not checked here: "missing"
    /// and "off" surface from `paired_devices` and `forget`, and the event stream waits for an
    /// adapter that is not there yet, so an app started at login keeps running and recovers.
    ///
    /// # Errors
    /// An error when no tokio runtime is running.
    pub fn new() -> Result<Self, TransportError> {
        let handle = Handle::try_current().map_err(|_| map_error(WinError::NoRuntime))?;
        Ok(Self {
            bt: WinBluetooth::new().map_err(map_error)?,
            handle,
        })
    }
}

#[cfg(target_os = "windows")]
impl Transport for WinRtTransport {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move { self.list().await?.complete() })
    }

    fn list(&self) -> BoxFuture<'_, Result<Listing, TransportError>> {
        Box::pin(async move {
            let (raw, unread) = self.bt.paired_devices().await.map_err(map_error)?;
            let listing = to_listing(raw, unread)?;
            for d in &listing.devices {
                // Address masked by BtAddr's Debug; no name.
                tracing::debug!(
                    addr = ?d.addr,
                    modalias = ?d.modalias,
                    uuids = d.uuids.len(),
                    connected = d.connected,
                    "listed"
                );
            }
            Ok(listing)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.open_noted(addr, profile, LinkNotes::none())
    }

    fn open_noted(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
        notes: LinkNotes,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let service = rfcomm_service(profile)?;
            let raw = self
                .bt
                .open_rfcomm(addr.0, service.0, notes)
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

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bt.connect(addr.0).await.map_err(map_error) })
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move { self.bt.disconnect(addr.0).await.map_err(map_error) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        forward(self.bt.events(), &self.handle)
    }
}

/// Maps the watcher's [`RawEvent`]s to [`TransportEvent`]s on a bounded stream. The stream ends
/// when the watcher's does, and dropping it drops `raw`, which stops the watcher.
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
)]
pub(crate) fn forward(
    mut raw: mpsc::Receiver<RawEvent>,
    handle: &Handle,
) -> mpsc::Receiver<TransportEvent> {
    let (tx, rx) = mpsc::channel(dc_transport_windows::EVENT_CAPACITY);
    handle.spawn(async move {
        loop {
            tokio::select! {
                () = tx.closed() => break,
                next = raw.recv() => match next {
                    Some(event) => {
                        if tx.send(to_event(event)).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
            }
        }
    });
    rx
}

/// The RFCOMM service a link profile opens. The other link kinds are refused with a reason for the
/// user: Windows gives user-mode programs RFCOMM and GATT, and L2CAP only through a kernel-mode
/// profile driver, which is out of scope (spec section 5.3); GATT is not built for Windows yet.
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
)]
pub(crate) fn rfcomm_service(profile: LinkProfile) -> Result<Uuid128, TransportError> {
    match profile {
        LinkProfile::Rfcomm { service } => Ok(service),
        LinkProfile::L2cap { .. } => Err(TransportError::Unsupported {
            reason: "L2CAP not available on Windows",
        }),
        LinkProfile::Gatt { .. } | LinkProfile::GattNamed { .. } => {
            Err(TransportError::Unsupported {
                reason: "Bluetooth LE (GATT) devices are not supported on Windows yet",
            })
        }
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
        WinError::ConnectionRefused => TransportError::ConnectionRefused,
        WinError::Timeout => TransportError::Timeout,
        WinError::PermissionDenied => TransportError::PermissionDenied,
        WinError::RadioUnsupported => TransportError::Unsupported {
            reason: "the Bluetooth adapter does not support this connection",
        },
        WinError::UnpairInProgress => {
            TransportError::Os("Windows is already removing this device".to_owned())
        }
        WinError::NoRuntime => {
            TransportError::Os("device-center's async runtime is not running".to_owned())
        }
        WinError::BluetoothStatus(c) => TransportError::Os(format!("Windows Bluetooth status {c}")),
        WinError::Hresult(h) => TransportError::Os(format!("Windows error 0x{h:08X}")),
        WinError::RadioState(c) => TransportError::Os(format!("Windows radio state {c}")),
        WinError::UnpairStatus(c) => {
            TransportError::Os(format!("Windows could not remove the device (status {c})"))
        }
        WinError::NotAudio => TransportError::Unsupported { reason: AUDIO_ONLY },
        WinError::NoAudioEndpoint => {
            TransportError::Os("Windows lists no audio endpoint for this device".to_owned())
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
        identity_known: d.identity_read,
    }
}

/// The listing of the devices Windows read and the ones it could not.
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
)]
pub(crate) fn to_listing(
    raw: Vec<RawDevice>,
    unread: Vec<RawUnread>,
) -> Result<Listing, TransportError> {
    let mut listing = Listing {
        devices: raw.into_iter().map(to_paired).collect(),
        unread: Vec::new(),
    };
    for d in unread {
        listing.add_unread(Unread {
            addr: BtAddr(d.addr),
            name: d.name,
            connected: d.connected,
            error: map_error(d.error),
        })?;
    }
    Ok(listing)
}

/// Maps a WinRT event to a [`TransportEvent`].
#[cfg_attr(
    not(any(test, target_os = "windows")),
    expect(dead_code, reason = "only the WinRT transport calls it")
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

    // derived-doc: docs/superpowers/specs/2026-11-29-device-center-design.md section 5.3, the
    // Windows row (L2CAP "Not available", reason "L2CAP not available on Windows"), read
    // 2026-12-05. The GATT text is this build's own wording: WinRT has GATT, device-center does not
    // use it yet. Both are refusals, never a retryable error.
    #[test]
    fn only_rfcomm_links_open_and_the_others_are_refused_with_a_reason() {
        let service = Uuid128([7; 16]);
        assert_eq!(rfcomm_service(LinkProfile::Rfcomm { service }), Ok(service));
        assert_eq!(
            rfcomm_service(LinkProfile::L2cap { psm: 0x1001 }),
            Err(TransportError::Unsupported {
                reason: "L2CAP not available on Windows"
            })
        );
        assert_eq!(
            rfcomm_service(LinkProfile::Gatt {
                claim: dc_protocol::address::AddressClaim::Starts(1),
                service: None,
                notify: Uuid128([1; 16]),
                write: Uuid128([2; 16]),
                asides: &[],
                discover: true,
            }),
            Err(TransportError::Unsupported {
                reason: "Bluetooth LE (GATT) devices are not supported on Windows yet"
            })
        );
        assert_eq!(
            rfcomm_service(LinkProfile::GattNamed {
                suffix: "-LE",
                notify: Uuid128([1; 16]),
                write: Uuid128([2; 16]),
                discover: true,
            }),
            Err(TransportError::Unsupported {
                reason: "Bluetooth LE (GATT) devices are not supported on Windows yet"
            })
        );
    }

    // derived-doc: Ksmedia.h one-shot properties (dc_transport_windows::audio_link, read
    // 2026-12-06): Windows connects only audio devices for apps. The reason's words are the
    // coordinator's (G119); the app keys its banner on this exact constant.
    #[test]
    fn a_device_that_is_not_audio_is_refused_with_the_audio_only_reason() {
        assert_eq!(
            map_error(WinError::NotAudio),
            TransportError::Unsupported {
                reason: "Windows lets apps connect only Bluetooth audio devices"
            }
        );
        assert_eq!(
            map_error(WinError::NoAudioEndpoint),
            TransportError::Os("Windows lists no audio endpoint for this device".to_owned())
        );
    }

    #[test]
    fn a_device_windows_could_not_read_leaves_the_others_listed() {
        // Behaviour defined here: only an adapter or permission error fails the whole listing.
        let good = RawDevice {
            addr: [2, 0, 0, 0, 0, 1],
            name: Some("Studio Cans".to_owned()),
            pnp: None,
            uuids: Vec::new(),
            connected: true,
            identity_read: true,
        };
        let bad = |error| RawUnread {
            addr: [2, 0, 0, 0, 0, 2],
            name: Some("Pocket Buds".to_owned()),
            connected: true,
            error,
        };
        let listing = to_listing(vec![good.clone()], vec![bad(WinError::Timeout)]).unwrap();
        assert_eq!(listing.devices.len(), 1);
        assert_eq!(listing.unread.len(), 1);
        assert_eq!(listing.unread[0].addr, BtAddr([2, 0, 0, 0, 0, 2]));
        assert_eq!(listing.unread[0].error, TransportError::Timeout);
        assert_eq!(
            to_listing(vec![good], vec![bad(WinError::AdapterOff)]),
            Err(TransportError::AdapterOff)
        );
    }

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
            identity_read: true,
        });
        assert_eq!(d.modalias.as_deref(), Some("bluetooth:v054Cp0D58d0C00"));
        assert!(d.identity_known);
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
                identity_read: true,
            })
        };
        assert_eq!(device(pick_pnp(&[id(7)])).modalias, None);
        assert_eq!(
            device(pick_pnp(&[id(7), id(1)])).modalias.as_deref(),
            Some("bluetooth:v054Cp0D58d0C00")
        );
    }

    #[test]
    fn unread_service_records_are_not_identified() {
        // W3 parked item (c), the macOS ruling (M3 review I1): a disconnected device with a cold
        // cache is "not identified yet", never "no services".
        let d = to_paired(RawDevice {
            addr: [2, 0, 0, 0, 0, 1],
            name: None,
            pnp: None,
            uuids: vec![],
            connected: false,
            identity_read: false,
        });
        assert!(!d.identity_known);
    }

    #[test]
    fn missing_runtime_is_a_typed_error() {
        assert_eq!(
            map_error(WinError::NoRuntime),
            TransportError::Os("device-center's async runtime is not running".to_owned())
        );
    }

    #[tokio::test]
    async fn forwarded_events_map_and_end_with_the_source() {
        let a = [2, 0, 0, 0, 0, 1];
        let (raw_tx, raw_rx) = mpsc::channel(4);
        let mut rx = forward(raw_rx, &tokio::runtime::Handle::current());
        assert!(raw_tx.send(RawEvent::Connected(a)).await.is_ok());
        assert!(raw_tx.send(RawEvent::Changed(a)).await.is_ok());
        assert_eq!(rx.recv().await, Some(TransportEvent::Connected(BtAddr(a))));
        assert_eq!(rx.recv().await, Some(TransportEvent::Changed(BtAddr(a))));
        // The watcher ending closes the stream.
        drop(raw_tx);
        assert_eq!(rx.recv().await, None);
    }

    #[tokio::test]
    async fn dropping_the_stream_stops_the_source() {
        let (raw_tx, raw_rx) = mpsc::channel::<RawEvent>(4);
        let rx = forward(raw_rx, &tokio::runtime::Handle::current());
        drop(rx);
        // The forwarder drops the raw receiver, which is what stops the watcher.
        raw_tx.closed().await;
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
        // Contract clause 1 and 3 (`TransportEvent::Adapter`): the radio event names no device and
        // does not end the stream.
        let (raw_tx, raw_rx) = mpsc::channel(4);
        let mut rx = forward(raw_rx, &tokio::runtime::Handle::current());
        raw_tx.send(RawEvent::Adapter).await.unwrap();
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        raw_tx.send(RawEvent::Adapter).await.unwrap();
        assert_eq!(rx.recv().await, Some(TransportEvent::Adapter));
        assert_eq!(to_event(RawEvent::Adapter), TransportEvent::Adapter);
    }
}
