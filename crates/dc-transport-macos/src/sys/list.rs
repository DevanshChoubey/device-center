//! Paired-device listing, the authorization and power checks, and the async handle that runs
//! them on the `dc-iobluetooth` thread.
//!
//! Every `Retained<…>` IOBluetooth object here is created, used and dropped inside one job on the
//! run-loop thread: they are `!Send`. Nothing in this module runs an IOBluetooth call from
//! `start`; each job begins with [`check_ready`], so "Bluetooth off" and "permission denied" come
//! back from the call that needed Bluetooth and the manager keeps running meanwhile.
//!
//! Reading rules for every IOBluetooth getter here:
//! - Objects are used only on the run-loop thread that created them.
//! - An object-returning getter is read as `Option` unless Apple documents it as never nil
//!   (review C1: `name` is nil until a remote name request completes).
//! - The service records are the cache only: no SDP query runs here. A device with no cached
//!   records lists with `identity_read: false`, so no front end calls it "not recognised" (A1).
//!   M4b queries such a device once while it is connected (`.superpowers/sdd/m3/m4-carry.md`).

use super::runloop::{Job, spawn};
use crate::addr::parse_address_string;
use crate::bridge::Bridge;
use crate::error::{MacError, from_authorization, from_power_state};
use crate::host::host_from_env;
use crate::raw::{PnpId, RawDevice, device_name, pnp_from_numbers};
use crate::uuid::expand_uuid;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_core_bluetooth::CBManager;
use objc2_foundation::NSString;
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothHostController, IOBluetoothSDPDataElement,
    IOBluetoothSDPServiceRecord, IOBluetoothSDPUUID,
};
use tokio::sync::oneshot;

/// SDP attribute `ServiceClassIDList`.
///
/// derived-doc: Bluetooth Assigned Numbers, SDP attribute IDs (read 2026-11-30).
const ATTR_SERVICE_CLASS_ID_LIST: u16 = 0x0001;
/// The Device ID (`PnP` information) service class.
///
/// derived-doc: Device ID Profile 1.3 (read 2026-11-30): service class 0x1200.
const PNP_SERVICE_CLASS: u16 = 0x1200;
/// `VendorID` attribute.
const ATTR_VENDOR_ID: u16 = 0x0201;
/// `ProductID` attribute.
const ATTR_PRODUCT_ID: u16 = 0x0202;
/// `Version` attribute.
const ATTR_VERSION: u16 = 0x0203;
/// `VendorIDSource` attribute.
const ATTR_VENDOR_ID_SOURCE: u16 = 0x0205;

/// A handle to the IOBluetooth thread. Cheap to clone; holds only the job bridge.
#[derive(Clone)]
pub struct MacBluetooth {
    bridge: Bridge<Job>,
}

impl MacBluetooth {
    /// Starts the `dc-iobluetooth` thread. Call it from the start-up future, never the UI thread.
    ///
    /// It makes no IOBluetooth call and no authorization check: those run at the start of every
    /// job, so a switched-off adapter or a denied permission is an error from the later call, not
    /// a failed start.
    ///
    /// # Errors
    /// `Stopped` when the thread cannot be spawned or never answers.
    pub async fn start() -> Result<Self, MacError> {
        let value = std::env::var("DC_MACOS_RUNLOOP").ok();
        let (bridge, _handle) = spawn(host_from_env(value.as_deref())).await?;
        // The join handle is dropped: the thread ends by itself when the last bridge is gone.
        Ok(Self { bridge })
    }

    /// Runs `work` on the run-loop thread and awaits its answer.
    async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, MacError> + Send + 'static,
    ) -> Result<T, MacError> {
        let (answer, wait) = oneshot::channel();
        let job: Job = Box::new(move || {
            // A caller that gave up has dropped the receiver; nothing to do then.
            let _ = answer.send(work());
        });
        self.bridge.send(job)?;
        wait.await.map_err(|_| MacError::Stopped)?
    }

    /// Lists the paired devices, sorted by address.
    ///
    /// # Errors
    /// `PermissionDenied`, `AdapterMissing`, `AdapterOff` or another [`MacError`] from the checks.
    pub async fn paired_devices(&self) -> Result<Vec<RawDevice>, MacError> {
        self.call(list_paired).await
    }

    /// Forgets a device. macOS has no public way to unpair, so a paired device answers `Unpair`.
    ///
    /// # Errors
    /// `NotPaired` when `addr` is not paired, `Unpair` when it is; the checks' errors first.
    pub async fn forget(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.call(move || forget_paired(addr)).await
    }
}

/// The authorization check, then the adapter's power state.
fn check_ready() -> Result<(), MacError> {
    // SAFETY: a class method with no arguments (a documented replacement for the deprecated
    // `-authorization`); derived-doc
    // https://developer.apple.com/documentation/corebluetooth/cbmanager/authorization-swift.type.property
    // (read 2026-11-30). It does not start a manager, so it shows no prompt.
    let authorization = unsafe { CBManager::authorization_class() };
    from_authorization(authorization.0)?;
    // SAFETY: a class method with no arguments, called on the run-loop thread.
    let controller = unsafe { IOBluetoothHostController::defaultController() }
        .ok_or(MacError::AdapterMissing)?;
    // SAFETY: a plain property read on a live controller object.
    let state = unsafe { controller.powerState() };
    from_power_state(state.0)
}

/// The paired `IOBluetoothDevice` objects; an empty list when macOS returns none.
fn paired_objects() -> Vec<Retained<IOBluetoothDevice>> {
    // SAFETY: a class method with no arguments, called on the run-loop thread after the checks.
    let paired = unsafe { IOBluetoothDevice::pairedDevices() };
    paired
        .iter()
        .flat_map(|array| array.iter())
        .filter_map(|object| object.downcast::<IOBluetoothDevice>().ok())
        .collect()
}

/// The device's address, if its address string parses.
fn device_addr(device: &IOBluetoothDevice) -> Option<[u8; 6]> {
    // SAFETY: a plain property read on a live device object.
    let text = unsafe { device.addressString() }?;
    parse_address_string(&text.to_string())
}

fn list_paired() -> Result<Vec<RawDevice>, MacError> {
    check_ready()?;
    let mut out: Vec<RawDevice> = paired_objects()
        .iter()
        .filter_map(|device| raw_device(device))
        .collect();
    out.sort_by_key(|device| device.addr);
    Ok(out)
}

fn forget_paired(addr: [u8; 6]) -> Result<(), MacError> {
    check_ready()?;
    let paired = paired_objects()
        .iter()
        .any(|device| device_addr(device) == Some(addr));
    if paired {
        Err(MacError::Unpair)
    } else {
        Err(MacError::NotPaired)
    }
}

/// One device as plain data; `None` when its address cannot be read.
fn raw_device(device: &IOBluetoothDevice) -> Option<RawDevice> {
    let addr = device_addr(device)?;
    // SAFETY: a plain property read on a live device object, sent as a raw message because the
    // generated binding declares the return non-null while Apple documents nil until a remote
    // name request completes (derived-doc: objc2-io-bluetooth 0.3.2 IOBluetoothDevice.rs:580-590,
    // read 2026-12-01). The `Option` return makes objc2 accept nil instead of panicking.
    let name: Option<Retained<NSString>> = unsafe { msg_send![device, name] };
    let name = device_name(name.map(|n| n.to_string()));
    // SAFETY: a plain property read on a live device object.
    let connected = unsafe { device.isConnected() };
    let uuids = service_uuids(device);
    let identity_read = uuids.is_some();
    Some(RawDevice {
        addr,
        name,
        pnp: pnp_id(device),
        uuids: uuids.unwrap_or_default(),
        connected,
        identity_read,
    })
}

/// Every UUID in the `ServiceClassIDList` of each cached service record.
///
/// `None` when macOS has no cached service records (no SDP query ever ran): the identity facts
/// are unread, which is not the same as a device that offers no services.
fn service_uuids(device: &IOBluetoothDevice) -> Option<Vec<[u8; 16]>> {
    // SAFETY: a plain property read on a live device object; `None` when no SDP query ran.
    let services = unsafe { device.services() }?;
    let mut out = Vec::new();
    for object in &services {
        let Some(record) = object.downcast_ref::<IOBluetoothSDPServiceRecord>() else {
            continue;
        };
        // SAFETY: a lookup on a live service record.
        let Some(list) = (unsafe { record.getAttributeDataElement(ATTR_SERVICE_CLASS_ID_LIST) })
        else {
            continue;
        };
        // SAFETY: a plain read on a live data element.
        let Some(items) = (unsafe { list.getArrayValue() }) else {
            continue;
        };
        for item in &items {
            let Some(element) = item.downcast_ref::<IOBluetoothSDPDataElement>() else {
                continue;
            };
            // SAFETY: a plain read on a live data element; `None` unless it is a UUID.
            let Some(uuid) = (unsafe { element.getUUIDValue() }) else {
                continue;
            };
            // `IOBluetoothSDPUUID` is an `NSData` subclass holding the UUID's 2, 4 or 16 bytes.
            if let Some(full) = expand_uuid(&uuid.to_vec()) {
                out.push(full);
            }
        }
    }
    Some(out)
}

/// A numeric attribute of a service record, if present and numeric.
fn number_attribute(record: &IOBluetoothSDPServiceRecord, id: u16) -> Option<u64> {
    // SAFETY: a lookup on a live service record.
    let element = unsafe { record.getAttributeDataElement(id) }?;
    // SAFETY: a plain read on a live data element; `None` unless it holds a number.
    let number = unsafe { element.getNumberValue() }?;
    Some(number.unsignedLongLongValue())
}

/// The `PnP` ID from the cached Device ID record, if all four attributes fit 16 bits.
fn pnp_id(device: &IOBluetoothDevice) -> Option<PnpId> {
    // SAFETY: a class method taking a plain integer.
    let class = unsafe { IOBluetoothSDPUUID::uuid16(PNP_SERVICE_CLASS) }?;
    // SAFETY: a lookup on a live device with a live UUID object; reads the cached records.
    let record = unsafe { device.getServiceRecordForUUID(Some(&class)) }?;
    pnp_from_numbers(
        number_attribute(&record, ATTR_VENDOR_ID_SOURCE),
        number_attribute(&record, ATTR_VENDOR_ID),
        number_attribute(&record, ATTR_PRODUCT_ID),
        number_attribute(&record, ATTR_VERSION),
    )
}
