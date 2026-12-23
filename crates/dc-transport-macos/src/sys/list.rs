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
//!   While a device is connected (a listing, a subscription or a connect notification), one SDP
//!   query identifies it (`notify.rs`), and a `Changed` event makes the manager list again.

use super::runloop::{Job, spawn};
use crate::addr::parse_address_string;
use crate::bridge::{Bridge, answer_within};
use crate::error::{MacError, from_authorization, from_power_state, permission, radio};
use crate::host::host_from_env;
use crate::raw::{
    CALL_TIMEOUT, EVENT_CAPACITY, PnpId, RawDevice, RawEvent, device_name, pick_pnp,
    pnp_from_record,
};
use crate::uuid::expand_uuid;
use dc_core::steps::RadioHealth;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_core_bluetooth::CBManager;
use objc2_foundation::NSString;
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothHostController, IOBluetoothSDPDataElement,
    IOBluetoothSDPServiceRecord,
};
use tokio::sync::{mpsc, oneshot};

/// SDP attribute `ServiceClassIDList`.
///
/// derived-doc: Bluetooth Assigned Numbers, SDP attribute IDs (read 2026-11-30).
const ATTR_SERVICE_CLASS_ID_LIST: u16 = 0x0001;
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
    pub(super) bridge: Bridge<Job>,
    /// Timed-out opens per device, for the stuck-link recovery (`stuck_link.rs`).
    pub(super) stuck: std::sync::Arc<std::sync::Mutex<crate::stuck_link::StuckLinks>>,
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
        Ok(Self {
            bridge,
            stuck: std::sync::Arc::default(),
        })
    }

    /// Runs `work` on the run-loop thread and awaits its answer for at most [`CALL_TIMEOUT`].
    ///
    /// A call that times out may still run later; its answer is then dropped, so a job with a
    /// lasting effect must be undone by its caller (the RFCOMM open does, with a close guard).
    ///
    /// # Errors
    /// `Timeout` when the thread does not answer in time, `Stopped` when it is gone.
    pub(super) async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, MacError> + Send + 'static,
    ) -> Result<T, MacError> {
        let (answer, wait) = oneshot::channel();
        let job: Job = Box::new(move || {
            // A caller that gave up has dropped the receiver; nothing to do then.
            let _ = answer.send(work());
        });
        self.bridge.send(job)?;
        answer_within(wait, CALL_TIMEOUT).await
    }

    /// Lists the paired devices, sorted by address.
    ///
    /// # Errors
    /// `PermissionDenied`, `AdapterMissing`, `AdapterOff` or another [`MacError`] from the checks.
    pub async fn paired_devices(&self) -> Result<Vec<RawDevice>, MacError> {
        self.call(list_paired).await
    }

    /// Whether this app may use Bluetooth, and the radio, each with macOS's own code when it is not
    /// one we know. It asks no device anything.
    ///
    /// # Errors
    /// [`MacError::Stopped`] or [`MacError::Timeout`] when the thread does not answer.
    pub async fn health(&self) -> Result<RadioHealth, MacError> {
        self.call(|| Ok(read_health())).await
    }

    /// Subscribes to connect and disconnect events of paired devices.
    ///
    /// The bounded channel (capacity [`EVENT_CAPACITY`]) is made here, on the calling side, and
    /// handed to the thread in a job, so nothing waits for a reply. If the job cannot be queued
    /// (a full queue or a stopped thread) the sender is dropped with it and the returned receiver
    /// is already closed. So it is when the thread refuses the subscription (permission denied or
    /// unknown): a closed stream, which the manager handles, never a silent one (rule A1). A
    /// switched-off or missing adapter is not refused: the stream stays open and reports the
    /// adapter (`RawEvent::Adapter`) when it changes.
    ///
    /// One exception to "closed, never silent", by design: while the adapter is ready but
    /// IOBluetooth keeps refusing the connect registration, the stream stays open and the poll
    /// retries every 2 s. It still reports the adapter, but device connects are missed. Closing
    /// would stop the login recovery, so instead one `warn!` is logged per failure streak, after
    /// about 60 s (review r3). A user-visible state needs a `dc-api` surface (out of scope).
    #[must_use]
    pub fn events(&self) -> mpsc::Receiver<RawEvent> {
        let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
        let job: Job = Box::new(move || super::notify::subscribe(tx));
        if let Err(error) = self.bridge.send(job) {
            tracing::debug!(error = ?error, "event subscription not delivered");
        }
        rx
    }

    /// Forgets a device. macOS has no public way to unpair, so a paired device answers `Unpair`.
    ///
    /// # Errors
    /// `NotPaired` when `addr` is not paired, `Unpair` when it is; the checks' errors first.
    pub async fn forget(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.call(move || forget_paired(addr)).await
    }
}

/// The authorization and the power state as they are; see [`check_ready`].
fn read_health() -> RadioHealth {
    // SAFETY: as in `check_ready`.
    let authorization = unsafe { CBManager::authorization_class() };
    let ready = check_ready();
    RadioHealth {
        permission: permission(authorization.0),
        radio: radio(ready),
    }
}

/// The authorization check, then the adapter's power state.
pub(super) fn check_ready() -> Result<(), MacError> {
    // SAFETY: a class method with no arguments (a documented replacement for the deprecated
    // `-authorization`); derived-doc
    // https://developer.apple.com/documentation/corebluetooth/cbmanager/authorization-swift.type.property
    // (read 2026-11-30). It does not start a manager, so it shows no prompt.
    let authorization = unsafe { CBManager::authorization_class() };
    from_authorization(authorization.0)?;
    // SAFETY: a class method with no arguments, called on the run-loop thread.
    let controller = unsafe { IOBluetoothHostController::defaultController() }
        .ok_or(MacError::AdapterMissing)?;
    // The generated `powerState()` returns `BluetoothHCIPowerState` (encoded `I`, `unsigned
    // int`), but the runtime declares the method as returning `int` (`i`); objc2 checks the
    // encoding in debug builds and panics on the mismatch, so the read is sent as `int`.
    // observed: objc2's check on macos-latest CI, 2026-12-05 ("expected return to have type code
    // 'i', but found 'I'", for both the generated call and a `u32` send).
    // SAFETY: `powerState` takes no arguments and returns `int` (the runtime encoding above);
    // read on a live controller object.
    let state: i32 = unsafe { msg_send![&*controller, powerState] };
    // The documented states are small (0x00, 0x01, 0xFF); keep the bits of anything else.
    from_power_state(state.cast_unsigned())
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
pub(super) fn device_addr(device: &IOBluetoothDevice) -> Option<[u8; 6]> {
    // SAFETY: a plain property read on a live device object.
    let text = unsafe { device.addressString() }?;
    parse_address_string(&text.to_string())
}

/// Whether macOS has cached service records for the device (an SDP query ever ran).
pub(super) fn has_cached_services(device: &IOBluetoothDevice) -> bool {
    // SAFETY: a plain property read on a live device object; `None` when no SDP query ran.
    unsafe { device.services() }.is_some()
}

fn list_paired() -> Result<Vec<RawDevice>, MacError> {
    check_ready()?;
    let mut out: Vec<RawDevice> = paired_objects()
        .iter()
        .filter_map(|device| {
            let mut raw = raw_device(device)?;
            // macOS dropped its audio and we let it go; only our channel kept the link up.
            if raw.connected && super::notify::audio_released(raw.addr) {
                raw.connected = false;
            }
            // A connected device with no cached records is identified by one SDP query; the
            // listing itself never waits for it or fails because of it.
            if raw.connected && !raw.identity_read {
                super::notify::maybe_identify(device);
            }
            Some(raw)
        })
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
        if let Some(record) = object.downcast_ref::<IOBluetoothSDPServiceRecord>() {
            out.extend(record_class_uuids(record));
        }
    }
    Some(out)
}

/// The UUIDs in one record's `ServiceClassIDList`.
fn record_class_uuids(record: &IOBluetoothSDPServiceRecord) -> Vec<[u8; 16]> {
    // SAFETY: a lookup on a live service record.
    match unsafe { record.getAttributeDataElement(ATTR_SERVICE_CLASS_ID_LIST) } {
        Some(list) => class_list_uuids(&list),
        None => Vec::new(),
    }
}

/// The UUIDs in a `ServiceClassIDList` data element: a sequence of UUIDs, or one bare UUID.
///
/// observed: macOS holds a one-class list as a bare UUID element (type 3), not a sequence (type
/// 6); Galaxy Buds Pro on the owner's Mac, device-center 0.1.9, 2026-12-07 (all 12 records).
fn class_list_uuids(list: &IOBluetoothSDPDataElement) -> Vec<[u8; 16]> {
    // SAFETY: a plain read on a live data element; `None` unless it is a UUID.
    if let Some(uuid) = unsafe { list.getUUIDValue() } {
        // `IOBluetoothSDPUUID` is an `NSData` subclass holding the UUID's 2, 4 or 16 bytes.
        return expand_uuid(&uuid.to_vec()).into_iter().collect();
    }
    let mut out = Vec::new();
    // SAFETY: a plain read on a live data element.
    let Some(items) = (unsafe { list.getArrayValue() }) else {
        return out;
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
    out
}

/// A numeric attribute of a service record, if present and numeric.
fn number_attribute(record: &IOBluetoothSDPServiceRecord, id: u16) -> Option<u64> {
    // SAFETY: a lookup on a live service record.
    let element = unsafe { record.getAttributeDataElement(id) }?;
    // SAFETY: a plain read on a live data element; `None` unless it holds a number.
    let number = unsafe { element.getNumberValue() }?;
    Some(number.unsignedLongLongValue())
}

/// The `PnP` ID of the cached Device ID records (class 0x1200 only, review I2; there may be
/// several), picked by [`pick_pnp`].
fn pnp_id(device: &IOBluetoothDevice) -> Option<PnpId> {
    // SAFETY: a plain property read on a live device object; `None` when no SDP query ran.
    let services = unsafe { device.services() }?;
    let ids: Vec<PnpId> = services
        .iter()
        .filter_map(|object| {
            let record = object.downcast_ref::<IOBluetoothSDPServiceRecord>()?;
            pnp_from_record(
                &record_class_uuids(record),
                [
                    number_attribute(record, ATTR_VENDOR_ID_SOURCE),
                    number_attribute(record, ATTR_VENDOR_ID),
                    number_attribute(record, ATTR_PRODUCT_ID),
                    number_attribute(record, ATTR_VERSION),
                ],
            )
        })
        .collect();
    pick_pnp(&ids)
}

#[cfg(test)]
mod tests {
    use super::{check_ready, class_list_uuids};
    use crate::uuid::expand_uuid;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSObject};
    use objc2_io_bluetooth::{IOBluetoothSDPDataElement, IOBluetoothSDPUUID};

    fn uuid16(value: u16) -> Retained<IOBluetoothSDPUUID> {
        // SAFETY: a class method taking a plain 16-bit UUID.
        unsafe { IOBluetoothSDPUUID::uuid16(value) }.expect("a 16-bit UUID object")
    }

    fn element(value: &NSObject) -> Retained<IOBluetoothSDPDataElement> {
        // SAFETY: a class method taking a live UUID or array object.
        unsafe { IOBluetoothSDPDataElement::withElementValue(Some(value)) }.expect("a data element")
    }

    fn full(short: u16) -> [u8; 16] {
        expand_uuid(&short.to_be_bytes()).expect("a 16-bit UUID expands")
    }

    /// macOS stores a one-class `ServiceClassIDList` as a bare UUID element, not a sequence.
    /// observed: Galaxy Buds Pro on the owner's Mac, device-center 0.1.9, 2026-12-07: all 12
    /// cached records held attribute 0x0001 as type 3 (UUID), so the buds were not recognised.
    #[test]
    fn a_class_list_held_as_one_uuid_gives_that_uuid() {
        let uuid = uuid16(0x1101);
        let list = element(&uuid);
        assert_eq!(class_list_uuids(&list), vec![full(0x1101)]);
    }

    /// The Bluetooth Core form: a data element sequence of UUIDs.
    #[test]
    fn a_class_list_held_as_a_sequence_gives_each_uuid() {
        let items: Vec<Retained<IOBluetoothSDPDataElement>> =
            vec![element(&uuid16(0x110B)), element(&uuid16(0x110A))];
        let array = NSArray::from_retained_slice(&items);
        let list = element(&array);
        assert_eq!(class_list_uuids(&list), vec![full(0x110B), full(0x110A)]);
    }

    /// The ready check answers (`Ok` or a typed error) on any Mac, Bluetooth on or off. It reaches
    /// the power-state read only when Bluetooth access is allowed or not decided yet; the dc-cli
    /// test `without_an_app_dcx_uses_bluetooth_itself` reached it on macos-latest CI, where the
    /// read's return type mismatch panicked (2026-12-05).
    #[test]
    fn the_ready_check_answers_instead_of_panicking() {
        let _answer = check_ready();
    }
}
