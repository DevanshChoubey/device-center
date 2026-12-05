//! The capture endpoints: list them with their container, mute and use; mute one.

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToGUID;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::core::PCWSTR;

use super::com::{Com, PropVariant, TaskMem};
use crate::{AudioError, CaptureEndpoint, Guid};

fn error(call: &'static str, e: &windows::core::Error) -> AudioError {
    AudioError::new(call, e.code().0.cast_unsigned())
}

fn enumerator() -> Result<IMMDeviceEnumerator, AudioError> {
    // SAFETY: the class id is a constant that outlives the call, there is no outer object, and
    // COM is initialised on this thread by the caller's `Com` guard.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(|e| error("CoCreateInstance(MMDeviceEnumerator)", &e))
}

/// Every active capture endpoint whose id, mute and use can be read; one that cannot is left
/// out, never guessed.
///
/// # Errors
/// When COM or the endpoint list cannot be reached.
pub fn capture_endpoints() -> Result<Vec<CaptureEndpoint>, AudioError> {
    let _com = Com::init()?;
    let enumerator = enumerator()?;
    // SAFETY: both arguments are plain values.
    let collection = unsafe { enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }
        .map_err(|e| error("IMMDeviceEnumerator::EnumAudioEndpoints", &e))?;
    // SAFETY: no arguments.
    let count =
        unsafe { collection.GetCount() }.map_err(|e| error("IMMDeviceCollection::GetCount", &e))?;
    let mut out = Vec::new();
    for index in 0..count {
        // SAFETY: the index is below the collection's count.
        let Ok(device) = (unsafe { collection.Item(index) }) else {
            continue;
        };
        if let Some(endpoint) = endpoint(&device) {
            out.push(endpoint);
        }
    }
    Ok(out)
}

fn endpoint(device: &IMMDevice) -> Option<CaptureEndpoint> {
    Some(CaptureEndpoint {
        id: id_of(device)?,
        container: container_of(device),
        muted: muted(device)?,
        in_use: in_use(device)?,
    })
}

fn id_of(device: &IMMDevice) -> Option<String> {
    // SAFETY: no arguments; the string returned is the caller's to free, which `_free` does.
    let id = unsafe { device.GetId() }.ok()?;
    let _free = TaskMem(id.0.cast_const().cast());
    // SAFETY: `GetId` returned a NUL-terminated UTF-16 string that lives until `_free` drops.
    unsafe { id.to_string() }.ok()
}

fn container_of(device: &IMMDevice) -> Option<Guid> {
    // SAFETY: the access mode is a constant.
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    // SAFETY: the key is a constant that outlives the call; the value is cleared by its guard.
    let value = PropVariant(unsafe { store.GetValue(&PKEY_Device_ContainerId) }.ok()?);
    // SAFETY: the value was initialised by `GetValue` and lives across the call.
    let guid = unsafe { PropVariantToGUID(&raw const value.0) }.ok()?;
    Some(Guid(guid.to_u128()))
}

fn volume(device: &IMMDevice) -> Result<IAudioEndpointVolume, windows::core::Error> {
    // SAFETY: no activation parameters; the interface asked for is the one returned.
    unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
}

fn muted(device: &IMMDevice) -> Option<bool> {
    let volume = volume(device).ok()?;
    // SAFETY: no arguments.
    let muted = unsafe { volume.GetMute() }.ok()?;
    Some(muted.as_bool())
}

/// Whether an app records from the endpoint now: some audio session on it is active.
fn in_use(device: &IMMDevice) -> Option<bool> {
    // SAFETY: no activation parameters; the interface asked for is the one returned.
    let manager = unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }.ok()?;
    // SAFETY: no arguments.
    let sessions = unsafe { manager.GetSessionEnumerator() }.ok()?;
    // SAFETY: no arguments.
    let count = unsafe { sessions.GetCount() }.ok()?;
    for index in 0..count {
        // SAFETY: the index is below the enumerator's count.
        let session = unsafe { sessions.GetSession(index) }.ok()?;
        // SAFETY: no arguments.
        if unsafe { session.GetState() }.ok()? == AudioSessionStateActive {
            return Some(true);
        }
    }
    Some(false)
}

/// Mutes or unmutes the capture endpoint `id`. The caller reads it back to confirm.
///
/// # Errors
/// When COM, the endpoint or its volume control cannot be reached, or the change is refused.
pub fn set_mute(id: &str, mute: bool) -> Result<(), AudioError> {
    let _com = Com::init()?;
    let enumerator = enumerator()?;
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
        .map_err(|e| error("IMMDeviceEnumerator::GetDevice", &e))?;
    let volume =
        volume(&device).map_err(|e| error("IMMDevice::Activate(IAudioEndpointVolume)", &e))?;
    // SAFETY: a null event context is allowed (no context is sent to listeners).
    unsafe { volume.SetMute(mute, std::ptr::null()) }
        .map_err(|e| error("IAudioEndpointVolume::SetMute", &e))
}
