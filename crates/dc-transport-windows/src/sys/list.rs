//! Listing paired devices.

use windows::Devices::Bluetooth::Rfcomm::RfcommDeviceServicesResult;
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Storage::Streams::DataReader;

use super::adapter::checked_adapter;
use tokio::runtime::Handle;

use super::cancel::awaited;
use super::{timeout, win_error};
use crate::addr::addr_from_u64;
use crate::error::{WinError, from_bluetooth_error};
use crate::guid::uuid_from_guid_u128;
use crate::listing::{
    device_removed, identity_read, merge_uuids, needs_uncached_requery, pick_pnp, rfcomm_status,
};
use crate::raw::{PnpId, REQUERY_TIMEOUT, RawDevice};
use crate::sdp::{device_id, parse_record, service_class_uuids};
use crate::stream::E_UNEXPECTED;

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

pub(super) async fn paired_devices(handle: &Handle) -> Result<Vec<RawDevice>, WinError> {
    checked_adapter().await?;
    let selector =
        BluetoothDevice::GetDeviceSelectorFromPairingState(true).map_err(|e| win_error(&e))?;
    let infos =
        awaited!(DeviceInformation::FindAllAsyncAqsFilter(&selector)).map_err(|e| win_error(&e))?;
    // Collected first: the collection's iterator is `!Send` and must not live across an await.
    let infos: Vec<DeviceInformation> = infos.into_iter().collect();
    let mut devices = Vec::new();
    for info in &infos {
        let id = info.Id().map_err(|e| win_error(&e))?;
        let device = match awaited!(BluetoothDevice::FromIdAsync(&id)) {
            Ok(d) => d,
            // Only a device removed mid-listing is skipped, as BlueZ does; any other failure
            // (a refusal, a timeout) fails the listing so no paired device vanishes silently.
            Err(e) if device_removed(e.code().0.cast_unsigned()) => continue,
            Err(e) => return Err(win_error(&e)),
        };
        if let Some(raw) = describe(handle, &device).await? {
            devices.push(raw);
        }
    }
    Ok(devices)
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
        pnp: pick_pnp(&found.pnp),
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
