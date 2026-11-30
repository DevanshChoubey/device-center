//! Listing paired devices.

use windows::Devices::Bluetooth::Rfcomm::RfcommDeviceServicesResult;
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Storage::Streams::DataReader;

use super::adapter::checked_adapter;
use super::cancel::awaited;
use super::win_error;
use crate::addr::addr_from_u64;
use crate::error::{WinError, from_bluetooth_error};
use crate::guid::uuid_from_guid_u128;
use crate::listing::{merge_uuids, needs_uncached_requery, pick_pnp};
use crate::raw::{PnpId, RawDevice};
use crate::sdp::{device_id, parse_record, service_class_uuids};

/// What one cache mode told us about a device.
#[derive(Default)]
struct Gathered {
    sdp_records: usize,
    rfcomm: Vec<[u8; 16]>,
    sdp: Vec<[u8; 16]>,
    pnp: Vec<PnpId>,
}

pub(super) async fn paired_devices() -> Result<Vec<RawDevice>, WinError> {
    checked_adapter().await?;
    let selector =
        BluetoothDevice::GetDeviceSelectorFromPairingState(true).map_err(|e| win_error(&e))?;
    let infos =
        awaited!(DeviceInformation::FindAllAsyncAqsFilter(&selector)).map_err(|e| win_error(&e))?;
    // Collected first: the collection's iterator is `!Send` and must not live across an await.
    let infos: Vec<DeviceInformation> = infos.into_iter().collect();
    let mut devices = Vec::new();
    for info in &infos {
        let Ok(id) = info.Id() else { continue };
        let device = match awaited!(BluetoothDevice::FromIdAsync(&id)) {
            Ok(d) => d,
            // Windows refusing is not "removed mid-listing"; the caller must see it.
            Err(e) if win_error(&e) == WinError::PermissionDenied => {
                return Err(WinError::PermissionDenied);
            }
            // A device removed mid-listing is skipped, as BlueZ does.
            Err(_) => continue,
        };
        if let Some(raw) = describe(&device).await? {
            devices.push(raw);
        }
    }
    Ok(devices)
}

async fn describe(device: &BluetoothDevice) -> Result<Option<RawDevice>, WinError> {
    let Ok(raw_addr) = device.BluetoothAddress() else {
        return Ok(None);
    };
    let Some(addr) = addr_from_u64(raw_addr) else {
        return Ok(None);
    };
    let name = device
        .Name()
        .ok()
        .map(|n| n.to_string())
        .filter(|n| !n.is_empty());
    let connected = device.ConnectionStatus().map_err(|e| win_error(&e))?
        == BluetoothConnectionStatus::Connected;

    let mut found = gather(device, BluetoothCacheMode::Cached).await?;
    if connected && needs_uncached_requery(found.sdp_records, found.rfcomm.len()) {
        // Once per listing, never in a loop.
        let again = gather(device, BluetoothCacheMode::Uncached).await?;
        found.sdp_records = found.sdp_records.saturating_add(again.sdp_records);
        found.rfcomm.extend(again.rfcomm);
        found.sdp.extend(again.sdp);
        found.pnp.extend(again.pnp);
    }
    Ok(Some(RawDevice {
        addr,
        name,
        pnp: pick_pnp(&found.pnp),
        uuids: merge_uuids(found.rfcomm, found.sdp),
        connected,
    }))
}

/// The RFCOMM services for `mode`, then the SDP records. A failure that is not "Windows refuses"
/// leaves that source empty: the listing then shows fewer UUIDs, never invented ones.
async fn gather(device: &BluetoothDevice, mode: BluetoothCacheMode) -> Result<Gathered, WinError> {
    let mut out = Gathered::default();
    match awaited!(device.GetRfcommServicesWithCacheModeAsync(mode)) {
        Ok(result) => out.rfcomm = rfcomm_uuids(&result)?,
        Err(e) if win_error(&e) == WinError::PermissionDenied => {
            return Err(WinError::PermissionDenied);
        }
        Err(_) => {}
    }
    if let Ok(records) = device.SdpRecords() {
        for buf in &records {
            out.sdp_records = out.sdp_records.saturating_add(1);
            let Ok(len) = buf.Length().map(usize::try_from) else {
                continue;
            };
            let Ok(len) = len else { continue };
            let mut bytes = vec![0u8; len];
            let read = DataReader::FromBuffer(&buf).and_then(|r| r.ReadBytes(&mut bytes));
            if read.is_err() {
                continue;
            }
            let Ok(record) = parse_record(&bytes) else {
                continue;
            };
            out.sdp.extend(service_class_uuids(&record));
            out.pnp.extend(device_id(&record));
        }
    }
    Ok(out)
}

fn rfcomm_uuids(result: &RfcommDeviceServicesResult) -> Result<Vec<[u8; 16]>, WinError> {
    let status = result.Error().map_err(|e| win_error(&e))?;
    if let Some(e) = from_bluetooth_error(status.0) {
        return match e {
            WinError::PermissionDenied => Err(e),
            WinError::AdapterMissing
            | WinError::AdapterOff
            | WinError::NoClassic
            | WinError::NotPaired
            | WinError::NotConnected
            | WinError::ServiceNotFound
            | WinError::ProfileBusy
            | WinError::Timeout
            | WinError::RadioUnsupported
            | WinError::UnpairInProgress
            | WinError::BluetoothStatus(_)
            | WinError::Hresult(_)
            | WinError::UnpairStatus(_)
            | WinError::RadioState(_) => Ok(Vec::new()),
        };
    }
    let services = result.Services().map_err(|e| win_error(&e))?;
    let mut uuids = Vec::new();
    for service in &services {
        if let Ok(guid) = service.ServiceId().and_then(|s| s.Uuid()) {
            uuids.push(uuid_from_guid_u128(guid.to_u128()));
        }
    }
    Ok(uuids)
}
