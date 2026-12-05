//! The Bluetooth audio driver's one-shot connect and disconnect, reached through Core Audio and
//! kernel streaming (COM). Every `unsafe` block holds one call and says why it is sound; COM is set
//! up and torn down by [`Com`], and strings and `PROPVARIANT`s are freed by guards. Each failure
//! keeps its `HRESULT` ([`from_hresult`]); no endpoint id or name is logged or kept.
//!
//! The path, for every render and capture endpoint in any state (a paired device that is not
//! connected keeps its endpoints, unplugged): the endpoint's container, then its topology's
//! first connector, the part it is connected to, and that part's topology: the filter's device id.
//! For each filter of the device, `IKsControl::KsProperty` gets `KSPROPSETID_BtAudio` with
//! `KSPROPERTY_ONESHOT_RECONNECT` or `KSPROPERTY_ONESHOT_DISCONNECT`, no value
//! (derived-doc: <https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/ksproperty-oneshot-reconnect>
//! and `.../ksproperty-oneshot-disconnect`, read 2026-12-06: Windows 7 and later, Get only, a
//! filter property, `KSPROPERTY` descriptor, `NULL` value). The set id and property ids come from
//! the `windows` crate 0.62.2, generated from Ksmedia.h: `KSPROPSETID_BtAudio`
//! `7fa06c40-b8f6-4c7e-8556-e8c33a12e54d`, `KSPROPERTY_ONESHOT_RECONNECT` 0,
//! `KSPROPERTY_ONESHOT_DISCONNECT` 1 (`src/Windows/Win32/Media/KernelStreaming/mod.rs:5470-5471`
//! and `:6362`, read 2026-12-06).
//!
//! Runs on a blocking thread (every call here blocks). Not reached by tests (rule E5); the
//! hardware checklist covers it.

use std::ffi::c_void;
use std::marker::PhantomData;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATEMASK_ALL, IDeviceTopology, IMMDevice, IMMDeviceEnumerator, IPart,
    MMDeviceEnumerator, eAll,
};
use windows::Win32::Media::KernelStreaming::{
    IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_ONESHOT_DISCONNECT,
    KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET, KSPROPSETID_BtAudio,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToGUID,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::core::{Interface as _, PCWSTR, PWSTR};

use crate::audio_link::{AudioEndpoint, plan};
use crate::error::{WinError, from_hresult};

/// The size of the property identifier `KsProperty` reads (24 bytes).
const PROPERTY_LEN: usize = size_of::<KSIDENTIFIER>();

fn error(e: &windows::core::Error) -> WinError {
    from_hresult(e.code().0.cast_unsigned())
}

/// COM, initialised on this thread while it lives. Not `Send`: it must be dropped on the thread
/// that made it.
struct Com {
    /// Whether this guard's `CoInitializeEx` succeeded, so it owes a `CoUninitialize`.
    owes_uninit: bool,
    _thread_bound: PhantomData<*const ()>,
}

impl Com {
    /// Joins the multithreaded apartment. A thread already in a single-threaded one is used as it
    /// is (Core Audio works in either), and nothing is torn down for it.
    fn init() -> Result<Self, WinError> {
        // SAFETY: the reserved pointer is None, as required; the matching `CoUninitialize` is made
        // by `Drop` on this same thread (the guard is not `Send`).
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self {
                owes_uninit: true,
                _thread_bound: PhantomData,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                owes_uninit: false,
                _thread_bound: PhantomData,
            })
        } else {
            Err(from_hresult(hr.0.cast_unsigned()))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owes_uninit {
            // SAFETY: pairs the successful `CoInitializeEx` of `init` on this thread; every COM
            // object made under the guard is dropped before it (declared after it).
            unsafe { CoUninitialize() };
        }
    }
}

/// Memory COM allocated with `CoTaskMemAlloc`, freed when this drops.
struct TaskMem(*const c_void);

impl Drop for TaskMem {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a COM call that hands its result to the caller to free
        // with `CoTaskMemFree`, and this guard frees it once.
        unsafe { CoTaskMemFree(Some(self.0)) };
    }
}

/// A `PROPVARIANT` a call filled, cleared when this drops.
struct PropVariant(PROPVARIANT);

impl Drop for PropVariant {
    fn drop(&mut self) {
        // SAFETY: the value was initialised by the call that returned it and is cleared once; a
        // failure leaves nothing to free.
        let _ignored = unsafe { PropVariantClear(&raw mut self.0) };
    }
}

/// What the filters of the device in `container` answered to the one-shot property (`connect`:
/// reconnect, otherwise disconnect), one answer per filter, with the number of the device's
/// endpoints whose filter could not be read.
///
/// # Errors
/// When COM or the endpoint list cannot be reached.
pub(super) fn send(
    container: u128,
    connect: bool,
) -> Result<(Vec<Result<(), WinError>>, usize), WinError> {
    let _com = Com::init()?;
    let enumerator = enumerator()?;
    let plan = plan(container, endpoints(&enumerator)?);
    let sent = plan
        .filters
        .iter()
        .map(|filter| one_shot(&enumerator, filter, connect))
        .collect();
    Ok((sent, plan.unreadable))
}

fn enumerator() -> Result<IMMDeviceEnumerator, WinError> {
    // SAFETY: the class id is a constant that outlives the call, there is no outer object, and
    // COM is initialised on this thread by the caller's `Com` guard.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(|e| error(&e))
}

/// Every render and capture endpoint, in every state.
fn endpoints(enumerator: &IMMDeviceEnumerator) -> Result<Vec<AudioEndpoint>, WinError> {
    // SAFETY: both arguments are plain values.
    let collection =
        unsafe { enumerator.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL)) }
            .map_err(|e| error(&e))?;
    // SAFETY: no arguments.
    let count = unsafe { collection.GetCount() }.map_err(|e| error(&e))?;
    let mut out = Vec::new();
    for index in 0..count {
        // SAFETY: the index is below the collection's count.
        let Ok(device) = (unsafe { collection.Item(index) }) else {
            continue;
        };
        out.push(AudioEndpoint {
            container: container_of(&device),
            filter: filter_of(&device),
        });
    }
    Ok(out)
}

fn container_of(device: &IMMDevice) -> Option<u128> {
    // SAFETY: the access mode is a constant.
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    // SAFETY: the key is a constant that outlives the call; the value is cleared by its guard.
    let value = PropVariant(unsafe { store.GetValue(&PKEY_Device_ContainerId) }.ok()?);
    // SAFETY: the value was initialised by `GetValue` and lives across the call.
    let guid = unsafe { PropVariantToGUID(&raw const value.0) }.ok()?;
    Some(guid.to_u128())
}

/// The device id of the kernel-streaming filter the endpoint is connected to.
fn filter_of(device: &IMMDevice) -> Option<String> {
    // SAFETY: no activation parameters; the interface asked for is the one returned.
    let topology = unsafe { device.Activate::<IDeviceTopology>(CLSCTX_ALL, None) }.ok()?;
    // SAFETY: an endpoint has exactly one connector, at index 0.
    let connector = unsafe { topology.GetConnector(0) }.ok()?;
    // SAFETY: no arguments.
    let other_side = unsafe { connector.GetConnectedTo() }.ok()?;
    let part = other_side.cast::<IPart>().ok()?;
    // SAFETY: no arguments.
    let filter = unsafe { part.GetTopologyObject() }.ok()?;
    // SAFETY: no arguments; the string returned is the caller's to free, which `_free` does.
    let id: PWSTR = unsafe { filter.GetDeviceId() }.ok()?;
    let _free = TaskMem(id.0.cast_const().cast());
    // SAFETY: `GetDeviceId` returned a NUL-terminated UTF-16 string that lives until `_free` drops.
    unsafe { id.to_string() }.ok()
}

/// Sends the one-shot property to the filter `id`. `Ok` means only that the driver made an
/// attempt.
fn one_shot(enumerator: &IMMDeviceEnumerator, id: &str, connect: bool) -> Result<(), WinError> {
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }.map_err(|e| error(&e))?;
    // SAFETY: no activation parameters; the interface asked for is the one returned.
    let control =
        unsafe { device.Activate::<IKsControl>(CLSCTX_ALL, None) }.map_err(|e| error(&e))?;
    let which = if connect {
        KSPROPERTY_ONESHOT_RECONNECT
    } else {
        KSPROPERTY_ONESHOT_DISCONNECT
    };
    let property = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: KSPROPSETID_BtAudio,
                Id: which.0.cast_unsigned(),
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let length = u32::try_from(PROPERTY_LEN).map_err(|_| WinError::Hresult(E_INVALIDARG))?;
    let mut returned: u32 = 0;
    // SAFETY: `property` is a live, initialised identifier of `length` bytes; the property takes
    // no value, so the data pointer is null with length 0; `returned` is a live, writable `u32`.
    unsafe {
        control.KsProperty(
            &raw const property,
            length,
            std::ptr::null_mut(),
            0,
            &raw mut returned,
        )
    }
    .map_err(|e| error(&e))
}

/// `E_INVALIDARG`, for a length that cannot be passed (never, for 24 bytes).
///
/// derived-doc: <https://learn.microsoft.com/en-us/windows/win32/seccrypto/common-hresult-values>
/// (read 2026-12-06).
const E_INVALIDARG: u32 = 0x8007_0057;
