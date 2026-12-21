//! Listing paired devices.

use windows::Devices::Bluetooth::Rfcomm::RfcommDeviceServicesResult;
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Foundation::{IPropertyValue, PropertyType};
use windows::Storage::Streams::DataReader;
use windows::core::{HSTRING, IInspectable, Interface as _};
use windows_collections::IIterable;

use super::adapter::checked_adapter;
use tokio::runtime::Handle;

use super::cancel::awaited;
use super::link::container_of;
use super::{timeout, win_error};
use crate::addr::{addr_from_id, addr_from_u64};
use crate::error::{WinError, from_bluetooth_error};
use crate::guid::uuid_from_guid_u128;
use crate::listing::{
    container_filter, device_removed, identity_read, merge_uuids, needs_node_pnp,
    needs_uncached_requery, pick_pnp, pnp_from_node, rfcomm_status, with_node_pnp,
};
use crate::raw::{PnpId, REQUERY_TIMEOUT, RawDevice, RawUnread};
use crate::sdp::{device_id, parse_record, service_class_uuids};
use crate::stream::E_UNEXPECTED;

/// `DEVPKEY_Bluetooth_DeviceVIDSource`, `DeviceVID`, `DevicePID` and `DeviceProductVersion` as
/// property names, in that order.
///
/// derived-doc: fmtid {2bd67d8b-8beb-48d5-87e0-6cda3428040a}, pids 6, 7, 8 and 9 (windows 0.62.2
/// `Wdk::Devices::Bluetooth`, from devpkey.h), read 2026-12-13.
const NODE_PNP_KEYS: [&str; 4] = [
    "{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 6",
    "{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 7",
    "{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 8",
    "{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 9",
];

/// What one cache mode told us about a device.
#[derive(Default)]
struct Gathered {
    sdp_records: usize,
    rfcomm: Vec<[u8; 16]>,
    sdp: Vec<[u8; 16]>,
    pnp: Vec<PnpId>,
    /// The RFCOMM status was `DeviceNotConnected`: Windows had nothing to read for the device.
    not_connected: bool,
}

pub(super) async fn paired_devices(
    handle: &Handle,
) -> Result<(Vec<RawDevice>, Vec<RawUnread>), WinError> {
    checked_adapter().await?;
    let selector =
        BluetoothDevice::GetDeviceSelectorFromPairingState(true).map_err(|e| win_error(&e))?;
    let infos =
        awaited!(DeviceInformation::FindAllAsyncAqsFilter(&selector)).map_err(|e| win_error(&e))?;
    // Collected first: the collection's iterator is `!Send` and must not live across an await.
    let infos: Vec<DeviceInformation> = infos.into_iter().collect();
    let mut devices = Vec::new();
    let mut unread = Vec::new();
    for info in &infos {
        let id = info.Id().map_err(|e| win_error(&e))?;
        let device = match awaited!(BluetoothDevice::FromIdAsync(&id)) {
            Ok(d) => d,
            // Only a device removed mid-listing is skipped, as BlueZ does; one that fails in any
            // other way is listed as unread, so no paired device vanishes silently.
            Err(e) if device_removed(e.code().0.cast_unsigned()) => continue,
            Err(e) => {
                let error = win_error(&e);
                let addr = addr_from_id(&id.to_string()).ok_or(error)?;
                unread.push(RawUnread {
                    addr,
                    name: info.Name().ok().map(|n| n.to_string()),
                    connected: false,
                    error,
                });
                continue;
            }
        };
        match describe(handle, &device).await {
            Ok(Some(raw)) => devices.push(raw),
            Ok(None) => {}
            Err(error) => {
                let addr = device.BluetoothAddress().ok().and_then(addr_from_u64);
                unread.push(RawUnread {
                    addr: addr.ok_or(error)?,
                    name: info.Name().ok().map(|n| n.to_string()),
                    connected: device.ConnectionStatus().ok()
                        == Some(BluetoothConnectionStatus::Connected),
                    error,
                });
            }
        }
    }
    Ok((devices, unread))
}

/// `Ok(None)` only for an address that is not a Bluetooth address (rule A1: nothing to show).
async fn describe(
    handle: &Handle,
    device: &BluetoothDevice,
) -> Result<Option<RawDevice>, WinError> {
    let raw_addr = device.BluetoothAddress().map_err(|e| win_error(&e))?;
    let Some(addr) = addr_from_u64(raw_addr) else {
        return Ok(None);
    };
    let name =
        Some(device.Name().map_err(|e| win_error(&e))?.to_string()).filter(|n| !n.is_empty());
    let connected = device.ConnectionStatus().map_err(|e| win_error(&e))?
        == BluetoothConnectionStatus::Connected;

    let mut found = gather(device, BluetoothCacheMode::Cached).await?;
    let mut timed_out = false;
    if connected && needs_uncached_requery(found.sdp_records, found.rfcomm.len()) {
        // Once per listing, never in a loop, and bounded: a device that does not answer must not
        // hold the whole listing. A timeout is not a failed listing (a cold cache would then
        // break every listing): the device is listed as "not identified yet".
        let requery = timeout(
            handle,
            REQUERY_TIMEOUT,
            gather(device, BluetoothCacheMode::Uncached),
        )
        .await;
        if let Ok(again) = requery {
            let again = again?;
            found.sdp_records = found.sdp_records.saturating_add(again.sdp_records);
            found.rfcomm.extend(again.rfcomm);
            found.sdp.extend(again.sdp);
            found.pnp.extend(again.pnp);
            found.not_connected = again.not_connected;
        } else {
            timed_out = true;
            tracing::debug!("uncached service query timed out; identity not read");
        }
    }
    let mut node = None;
    if needs_node_pnp(&found.pnp) {
        // A fallback, bounded like the requery: a failed or slow read leaves the device as it was
        // (no Device ID, so "needs modalias"), never fails the listing.
        match timeout(handle, REQUERY_TIMEOUT, node_pnp(device)).await {
            Ok(Ok(pnp)) => node = pnp,
            Ok(Err(e)) => tracing::debug!(error = ?e, "device node Device ID not read"),
            Err(_) => tracing::debug!("device node Device ID query timed out"),
        }
    }
    let identity_read = identity_read(
        connected,
        found.not_connected,
        timed_out,
        found.sdp_records,
        found.rfcomm.len(),
    );
    Ok(Some(RawDevice {
        addr,
        name,
        pnp: pick_pnp(&with_node_pnp(found.pnp, node)),
        uuids: merge_uuids(found.rfcomm, found.sdp),
        connected,
        identity_read,
    }))
}

/// The RFCOMM services for `mode`, then the SDP records. Every WinRT read is one `?`; a record
/// whose bytes do not parse as SDP is device data, not a failed read, and is left out.
async fn gather(device: &BluetoothDevice, mode: BluetoothCacheMode) -> Result<Gathered, WinError> {
    let mut out = Gathered::default();
    let result =
        awaited!(device.GetRfcommServicesWithCacheModeAsync(mode)).map_err(|e| win_error(&e))?;
    (out.rfcomm, out.not_connected) = rfcomm_uuids(&result)?;
    let records = device.SdpRecords().map_err(|e| win_error(&e))?;
    for buf in &records {
        out.sdp_records = out.sdp_records.saturating_add(1);
        let len = buf.Length().map_err(|e| win_error(&e))?;
        let mut bytes =
            vec![0u8; usize::try_from(len).map_err(|_| WinError::Hresult(E_UNEXPECTED))?];
        DataReader::FromBuffer(&buf)
            .and_then(|r| r.ReadBytes(&mut bytes))
            .map_err(|e| win_error(&e))?;
        let Ok(record) = parse_record(&bytes) else {
            continue;
        };
        out.sdp.extend(service_class_uuids(&record));
        out.pnp.extend(device_id(&record));
    }
    Ok(out)
}

/// The Device ID Windows keeps on the device's nodes (the first node of its container that has all
/// four properties), which it fills even when `SdpRecords` comes back empty.
async fn node_pnp(device: &BluetoothDevice) -> Result<Option<PnpId>, WinError> {
    let container = container_of(device).await?;
    // The property list is not `Send`, so it is dropped before the await.
    let nodes = awaited!({
        let wanted = IIterable::<HSTRING>::from(
            NODE_PNP_KEYS
                .iter()
                .map(|k| HSTRING::from(*k))
                .collect::<Vec<_>>(),
        );
        DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &HSTRING::from(container_filter(container)),
            &wanted,
            DeviceInformationKind::Device,
        )
    })
    .map_err(|e| win_error(&e))?;
    for node in &nodes {
        let props = node.Properties().map_err(|e| win_error(&e))?;
        let [source, vendor, product, version] = NODE_PNP_KEYS.map(|k| {
            props
                .Lookup(&HSTRING::from(k))
                .ok()
                .and_then(|v| unsigned(&v))
        });
        if let Some(pnp) = pnp_from_node(source, vendor, product, version) {
            return Ok(Some(pnp));
        }
    }
    Ok(None)
}

/// A boxed unsigned number (`DEVPROP_TYPE_BYTE` or `UINT16` arrive as `UInt8` or `UInt16`).
fn unsigned(value: &IInspectable) -> Option<u32> {
    let value = value.cast::<IPropertyValue>().ok()?;
    let kind = value.Type().ok()?;
    if kind == PropertyType::UInt8 {
        value.GetUInt8().ok().map(u32::from)
    } else if kind == PropertyType::UInt16 {
        value.GetUInt16().ok().map(u32::from)
    } else if kind == PropertyType::UInt32 {
        value.GetUInt32().ok()
    } else {
        None
    }
}

/// The service UUIDs, and whether the status was `DeviceNotConnected`.
fn rfcomm_uuids(result: &RfcommDeviceServicesResult) -> Result<(Vec<[u8; 16]>, bool), WinError> {
    let status = result.Error().map_err(|e| win_error(&e))?.0;
    rfcomm_status(status)?;
    let not_connected = from_bluetooth_error(status) == Some(WinError::NotConnected);
    let services = result.Services().map_err(|e| win_error(&e))?;
    let mut uuids = Vec::new();
    for service in &services {
        let guid = service
            .ServiceId()
            .and_then(|s| s.Uuid())
            .map_err(|e| win_error(&e))?;
        uuids.push(uuid_from_guid_u128(guid.to_u128()));
    }
    Ok((uuids, not_connected))
}
