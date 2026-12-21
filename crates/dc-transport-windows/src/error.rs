//! Windows error codes mapped to one small enum, with fixed English text and no OS strings.

/// Why a WinRT Bluetooth call failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WinError {
    /// There is no Bluetooth adapter.
    #[error("no Bluetooth adapter found")]
    AdapterMissing,
    /// The adapter is switched off.
    #[error("the Bluetooth adapter is switched off")]
    AdapterOff,
    /// The adapter has no classic Bluetooth.
    #[error("the Bluetooth adapter has no classic Bluetooth")]
    NoClassic,
    /// The device is not paired.
    #[error("the device is not paired")]
    NotPaired,
    /// The device is paired but not connected.
    #[error("the device is not connected")]
    NotConnected,
    /// The device does not offer the requested service.
    #[error("the device does not offer the requested service")]
    ServiceNotFound,
    /// Another client holds the profile.
    #[error("the device's profile is in use by another connection")]
    ProfileBusy,
    /// The device refused the connection.
    #[error("the device refused the connection")]
    ConnectionRefused,
    /// The device did not answer in time.
    #[error("the device did not answer in time")]
    Timeout,
    /// Windows does not let device-center use Bluetooth.
    #[error("Windows does not allow device-center to use Bluetooth")]
    PermissionDenied,
    /// The adapter does not support the requested connection.
    #[error("the Bluetooth adapter does not support this connection")]
    RadioUnsupported,
    /// Windows is already removing the device.
    #[error("Windows is already removing this device")]
    UnpairInProgress,
    /// A `BluetoothError` status we do not map specially.
    #[error("Windows Bluetooth status {0}")]
    BluetoothStatus(i32),
    /// An HRESULT we do not map specially.
    #[error("Windows error 0x{0:08X}")]
    Hresult(u32),
    /// A `DeviceUnpairingResultStatus` we do not map specially.
    #[error("Windows could not remove the device (status {0})")]
    UnpairStatus(i32),
    /// The backend was used outside a running tokio runtime, which its link and watcher tasks need.
    #[error("device-center's async runtime is not running")]
    NoRuntime,
    /// A `RadioState` that is neither on nor off (Unknown or an unlisted value).
    #[error("Windows radio state {0}")]
    RadioState(i32),
    /// The device is not an audio device, and Windows connects and disconnects only those for apps
    /// (`audio_link`).
    #[error("{}", crate::audio_link::AUDIO_ONLY)]
    NotAudio,
    /// The device may be an audio device, but Windows lists no audio endpoint for it.
    #[error("Windows lists no audio endpoint for this device")]
    NoAudioEndpoint,
}

/// Maps a `BluetoothError` value; `None` is `Success`.
///
/// derived-doc: <https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetootherror>
/// (read 2026-11-30). Grouping 5/7/8 as permission and 6/9 as radio-unsupported is our mapping.
#[must_use]
pub fn from_bluetooth_error(code: i32) -> Option<WinError> {
    match code {
        0 => None,
        1 => Some(WinError::AdapterOff),
        2 => Some(WinError::ProfileBusy),
        3 => Some(WinError::NotConnected),
        5 | 7 | 8 => Some(WinError::PermissionDenied),
        6 | 9 => Some(WinError::RadioUnsupported),
        other => Some(WinError::BluetoothStatus(other)),
    }
}

/// Maps an HRESULT.
///
/// derived-doc: `0x8007xxxx` is `HRESULT_FROM_WIN32`; `ERROR_DEVICE_NOT_CONNECTED` 0x48F,
/// `ERROR_TIMEOUT` 0x5B4, `ERROR_SEM_TIMEOUT` 0x79, `E_ACCESSDENIED` 0x80070005 (Microsoft
/// Learn winerror and system-error-codes pages, read 2026-11-30). Socket errors are
/// `HRESULT_FROM_WIN32` of the Winsock codes: `WSAEADDRINUSE` 10048 (0x2740, the channel is held
/// by another app), `WSAETIMEDOUT` 10060 (0x274C), `WSAECONNREFUSED` 10061 (0x274D, "the target
/// computer actively refused" the connection), `WSASERVICE_NOT_FOUND` 10108 (0x277C)
/// (Microsoft Learn "Windows Sockets Error Codes", read 2026-12-07).
#[must_use]
pub fn from_hresult(hresult: u32) -> WinError {
    match hresult {
        0x8007_048F => WinError::NotConnected,
        0x8007_05B4 | 0x8007_0079 | 0x8007_274C => WinError::Timeout,
        0x8007_2740 => WinError::ProfileBusy,
        0x8007_274D => WinError::ConnectionRefused,
        0x8007_277C => WinError::ServiceNotFound,
        0x8007_0005 => WinError::PermissionDenied,
        other => WinError::Hresult(other),
    }
}

/// Maps a `DeviceUnpairingResultStatus`.
///
/// derived-doc: <https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceunpairingresultstatus>
/// (read 2026-11-30).
///
/// # Errors
/// Every status except `Unpaired`.
pub fn from_unpair_status(code: i32) -> Result<(), WinError> {
    match code {
        0 => Ok(()),
        1 => Err(WinError::NotPaired),
        2 => Err(WinError::UnpairInProgress),
        3 => Err(WinError::PermissionDenied),
        other => Err(WinError::UnpairStatus(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_error_codes_map() {
        // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetootherror
        // (read 2026-11-30): Success 0, RadioNotAvailable 1 ("radio has been turned off"),
        // ResourceInUse 2, DeviceNotConnected 3, OtherError 4, DisabledByPolicy 5, NotSupported 6,
        // DisabledByUser 7, ConsentRequired 8, TransportNotSupported 9. Grouping 5/7/8 as permission
        // and 6/9 as radio-unsupported is our mapping.
        assert_eq!(from_bluetooth_error(0), None);
        assert_eq!(from_bluetooth_error(1), Some(WinError::AdapterOff));
        assert_eq!(from_bluetooth_error(2), Some(WinError::ProfileBusy));
        assert_eq!(from_bluetooth_error(3), Some(WinError::NotConnected));
        for c in [5, 7, 8] {
            assert_eq!(from_bluetooth_error(c), Some(WinError::PermissionDenied));
        }
        for c in [6, 9] {
            assert_eq!(from_bluetooth_error(c), Some(WinError::RadioUnsupported));
        }
        assert_eq!(from_bluetooth_error(4), Some(WinError::BluetoothStatus(4)));
        assert_eq!(
            from_bluetooth_error(42),
            Some(WinError::BluetoothStatus(42))
        );
    }

    #[test]
    fn hresults_map() {
        // derived-doc: https://learn.microsoft.com/en-us/windows/win32/api/winerror/nf-winerror-hresult_from_win32
        // (0x8007xxxx = HRESULT_FROM_WIN32), https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299-
        // (ERROR_DEVICE_NOT_CONNECTED 1167 = 0x48F), …--1300-1699- (ERROR_TIMEOUT 1460 = 0x5B4),
        // …--0-499- (ERROR_SEM_TIMEOUT 121 = 0x79), https://learn.microsoft.com/en-us/windows/win32/seccrypto/common-hresult-values
        // (E_ACCESSDENIED 0x80070005); all read 2026-11-30.
        assert_eq!(from_hresult(0x8007_048F), WinError::NotConnected);
        assert_eq!(from_hresult(0x8007_05B4), WinError::Timeout);
        assert_eq!(from_hresult(0x8007_0079), WinError::Timeout);
        assert_eq!(from_hresult(0x8007_0005), WinError::PermissionDenied);
        assert_eq!(from_hresult(0x8000_4005), WinError::Hresult(0x8000_4005));
    }

    #[test]
    fn socket_hresults_map() {
        // derived-doc: https://learn.microsoft.com/en-us/windows/win32/winsock/windows-sockets-error-codes-2
        // (read 2026-12-07): WSAEADDRINUSE 10048, WSAETIMEDOUT 10060, WSASERVICE_NOT_FOUND 10108,
        // wrapped by HRESULT_FROM_WIN32 as 0x8007xxxx. GalaxyBudsClient's WinRT backend reads
        // 0x80072740 as "another app holds the connection" (timschneeb/GalaxyBudsClient
        // GalaxyBudsClient.Platform.WindowsRT/BluetoothService.cs, read 2026-12-07).
        assert_eq!(from_hresult(0x8007_2740), WinError::ProfileBusy);
        assert_eq!(from_hresult(0x8007_274C), WinError::Timeout);
        assert_eq!(from_hresult(0x8007_277C), WinError::ServiceNotFound);
    }

    #[test]
    fn a_refused_connect_is_named() {
        // derived-doc: https://learn.microsoft.com/en-us/windows/win32/winsock/windows-sockets-error-codes-2:
        // WSAECONNREFUSED 10061, "Connection refused", wrapped by HRESULT_FROM_WIN32.
        assert_eq!(from_hresult(0x8007_274D), WinError::ConnectionRefused);
    }

    #[test]
    fn unpair_status_maps() {
        // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceunpairingresultstatus
        // (read 2026-11-30): Unpaired 0, AlreadyUnpaired 1, OperationAlreadyInProgress 2, AccessDenied 3, Failed 4.
        assert_eq!(from_unpair_status(0), Ok(()));
        assert_eq!(from_unpair_status(1), Err(WinError::NotPaired));
        assert_eq!(from_unpair_status(2), Err(WinError::UnpairInProgress));
        assert_eq!(from_unpair_status(3), Err(WinError::PermissionDenied));
        assert_eq!(from_unpair_status(4), Err(WinError::UnpairStatus(4)));
    }

    #[test]
    fn display_is_fixed_english_with_padded_hex() {
        assert_eq!(
            WinError::Hresult(0x8000_4005).to_string(),
            "Windows error 0x80004005"
        );
        assert_eq!(
            WinError::Hresult(0x5).to_string(),
            "Windows error 0x00000005"
        );
        assert_eq!(
            WinError::NoRuntime.to_string(),
            "device-center's async runtime is not running"
        );
    }
}
