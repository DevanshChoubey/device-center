//! The default output: Core Audio's default render endpoint and its container.

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::StructuredStorage::PropVariantToGUID;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::core::HRESULT;

use super::com::{Com, PropVariant};
use crate::output::DefaultOutput;
use crate::{AudioError, Guid};

fn error(call: &'static str, e: &windows::core::Error) -> AudioError {
    AudioError::new(call, e.code().0.cast_unsigned())
}

/// The default output for sound (the console role) and the physical device it belongs to.
///
/// # Errors
/// When COM or the endpoint cannot be reached.
pub fn default_output() -> Result<DefaultOutput, AudioError> {
    let _com = Com::init()?;
    // SAFETY: the class id is a constant that outlives the call, there is no outer object, and
    // COM is initialised on this thread by `_com`.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| error("CoCreateInstance(MMDeviceEnumerator)", &e))?;
    // SAFETY: both arguments are plain values.
    let device = match unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) } {
        Ok(device) => device,
        // E_NOTFOUND: no device plays sound.
        Err(e) if e.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0) => {
            return Ok(DefaultOutput::NoDefault);
        }
        Err(e) => return Err(error("IMMDeviceEnumerator::GetDefaultAudioEndpoint", &e)),
    };
    // SAFETY: the access mode is a constant.
    let container = unsafe { device.OpenPropertyStore(STGM_READ) }
        .ok()
        .and_then(|store| {
            // SAFETY: the key is a constant that outlives the call; the value is cleared by its
            // guard.
            let value = PropVariant(unsafe { store.GetValue(&PKEY_Device_ContainerId) }.ok()?);
            // SAFETY: the value was initialised by `GetValue` and lives across the call.
            let guid = unsafe { PropVariantToGUID(&raw const value.0) }.ok()?;
            Some(Guid(guid.to_u128()))
        });
    Ok(DefaultOutput::Endpoint { container })
}
