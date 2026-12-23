//! macOS error codes mapped to one small enum, with fixed English text and no OS strings.

use dc_core::steps::{Permission, Radio, SystemCode};

/// Why an IOBluetooth call failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MacError {
    /// There is no Bluetooth adapter.
    #[error("no Bluetooth adapter found")]
    AdapterMissing,
    /// The adapter is switched off.
    #[error("the Bluetooth adapter is switched off")]
    AdapterOff,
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
    /// The device did not answer in time.
    #[error("the device did not answer in time")]
    Timeout,
    /// macOS does not let device-center use Bluetooth.
    #[error("macOS does not allow device-center to use Bluetooth")]
    PermissionDenied,
    /// macOS has no public way to unpair a device.
    #[error("macOS does not let apps unpair a device")]
    Unpair,
    /// The run-loop thread is gone.
    #[error("the macOS Bluetooth thread stopped")]
    Stopped,
    /// An `IOReturn` we do not map specially.
    #[error("macOS Bluetooth error 0x{0:08X}")]
    IoReturn(u32),
    /// A `BluetoothHCIPowerState` we do not know.
    #[error("macOS Bluetooth power state {0}")]
    PowerState(u32),
    /// A `CBManagerAuthorization` we do not know.
    #[error("macOS Bluetooth authorization status {0}")]
    AuthorizationUnknown(isize),
}

/// Maps an `IOReturn`; `None` is `kIOReturnSuccess`.
///
/// derived-doc: <https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/iokit/IOKit/IOReturn.h>
/// and `osfmk/mach/error.h` (read 2026-11-30): `iokit_common_err(x)` is `0xE0000000 | x`.
/// Grouping the codes is our mapping.
#[must_use]
pub fn from_ioreturn(code: i32) -> Option<MacError> {
    match code.cast_unsigned() {
        0 => None,
        0xE000_02D6 => Some(MacError::Timeout),
        0xE000_02D5 | 0xE000_02C5 => Some(MacError::ProfileBusy),
        0xE000_02C1 | 0xE000_02E2 => Some(MacError::PermissionDenied),
        0xE000_02C0 | 0xE000_02CD | 0xE000_02D7 | 0xE000_02D9 => Some(MacError::NotConnected),
        other => Some(MacError::IoReturn(other)),
    }
}

/// Maps a `CBManagerAuthorization` raw value.
///
/// derived-doc: <https://developer.apple.com/documentation/corebluetooth/cbmanagerauthorization>
/// (read 2026-11-30). `NotDetermined` is allowed: the first IOBluetooth call shows the prompt.
///
/// # Errors
/// Restricted and denied give `PermissionDenied`; an unknown value gives `AuthorizationUnknown`.
pub fn from_authorization(raw: isize) -> Result<(), MacError> {
    match raw {
        0 | 3 => Ok(()),
        1 | 2 => Err(MacError::PermissionDenied),
        other => Err(MacError::AuthorizationUnknown(other)),
    }
}

/// What a `CBManagerAuthorization` raw value says for a report: as [`from_authorization`], with "not
/// asked yet" (0) kept apart from "allowed" (3).
#[must_use]
pub fn permission(raw: isize) -> Permission {
    match raw {
        0 => Permission::NotAsked,
        1 | 2 => Permission::Denied,
        3 => Permission::Allowed,
        other => Permission::NotKnown(i64::try_from(other).ok().map(SystemCode::Number)),
    }
}

/// What the readiness check says of the radio.
#[must_use]
pub fn radio(ready: Result<(), MacError>) -> Radio {
    match ready {
        Ok(()) => Radio::On,
        Err(MacError::AdapterOff) => Radio::Off,
        Err(MacError::AdapterMissing) => Radio::Missing,
        Err(MacError::PowerState(state)) => {
            Radio::NotKnown(Some(SystemCode::Number(i64::from(state))))
        }
        Err(
            MacError::NotPaired
            | MacError::NotConnected
            | MacError::ServiceNotFound
            | MacError::ProfileBusy
            | MacError::Timeout
            | MacError::PermissionDenied
            | MacError::Unpair
            | MacError::Stopped
            | MacError::IoReturn(_)
            | MacError::AuthorizationUnknown(_),
        ) => Radio::NotKnown(None),
    }
}

/// Maps a `BluetoothHCIPowerState` raw value.
///
/// derived-doc: <https://developer.apple.com/documentation/iobluetooth/bluetoothhcipowerstate>
/// (read 2026-11-30): on 0x01, off 0x00, uninitialized 0xFF.
///
/// # Errors
/// Every state except on.
pub fn from_power_state(raw: u32) -> Result<(), MacError> {
    match raw {
        1 => Ok(()),
        0 => Err(MacError::AdapterOff),
        0xFF => Err(MacError::AdapterMissing),
        other => Err(MacError::PowerState(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioreturn_codes_map() {
        // derived-doc: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/iokit/IOKit/IOReturn.h
        // and osfmk/mach/error.h (read 2026-11-30): iokit_common_err(x) = err_system(0x38)|err_sub(0)|x
        // = 0xE0000000|x; kIOReturnNoDevice 0x2c0, NotPrivileged 0x2c1, ExclusiveAccess 0x2c5,
        // NotOpen 0x2cd, Busy 0x2d5, Timeout 0x2d6, Offline 0x2d7, NotAttached 0x2d9, NotPermitted 0x2e2.
        // Grouping is our mapping.
        let c = |x: u32| (0xE000_0000u32 | x).cast_signed();
        assert_eq!(from_ioreturn(0), None);
        assert_eq!(from_ioreturn(c(0x2d6)), Some(MacError::Timeout));
        for x in [0x2d5, 0x2c5] {
            assert_eq!(from_ioreturn(c(x)), Some(MacError::ProfileBusy));
        }
        for x in [0x2c1, 0x2e2] {
            assert_eq!(from_ioreturn(c(x)), Some(MacError::PermissionDenied));
        }
        for x in [0x2c0, 0x2cd, 0x2d7, 0x2d9] {
            assert_eq!(from_ioreturn(c(x)), Some(MacError::NotConnected));
        }
        assert_eq!(
            from_ioreturn(c(0x2bc)),
            Some(MacError::IoReturn(0xE000_02BC))
        );
    }

    #[test]
    fn authorization_maps() {
        // derived-doc: CBManagerAuthorization, https://developer.apple.com/documentation/corebluetooth/cbmanagerauthorization
        // (read 2026-11-30); raw values NotDetermined 0, Restricted 1, Denied 2, AllowedAlways 3 as generated
        // from the SDK header in objc2-core-bluetooth 0.3.2 src/generated/CBManager.rs:60-66 (fetched
        // from crates.io and read 2026-11-30; the class property is `authorization_class()` at :144).
        // NotDetermined is Ok: the first IOBluetooth call shows the prompt.
        assert_eq!(from_authorization(3), Ok(()));
        assert_eq!(from_authorization(0), Ok(()));
        assert_eq!(from_authorization(1), Err(MacError::PermissionDenied));
        assert_eq!(from_authorization(2), Err(MacError::PermissionDenied));
        assert_eq!(
            from_authorization(9),
            Err(MacError::AuthorizationUnknown(9))
        );
    }

    #[test]
    fn a_report_tells_not_asked_from_allowed() {
        // derived-doc: the CBManagerAuthorization values of `authorization_maps`.
        assert_eq!(permission(0), Permission::NotAsked);
        assert_eq!(permission(1), Permission::Denied);
        assert_eq!(permission(2), Permission::Denied);
        assert_eq!(permission(3), Permission::Allowed);
        let code = Some(SystemCode::Number(9));
        assert_eq!(permission(9), Permission::NotKnown(code));
    }

    #[test]
    fn a_denied_permission_says_nothing_of_the_radio() {
        assert_eq!(radio(Ok(())), Radio::On);
        assert_eq!(radio(Err(MacError::AdapterOff)), Radio::Off);
        assert_eq!(radio(Err(MacError::AdapterMissing)), Radio::Missing);
        assert_eq!(
            radio(Err(MacError::PermissionDenied)),
            Radio::NotKnown(None)
        );
        let code = Some(SystemCode::Number(2));
        assert_eq!(radio(Err(MacError::PowerState(2))), Radio::NotKnown(code));
    }

    #[test]
    fn power_state_maps() {
        // derived-doc: BluetoothHCIPowerState, https://developer.apple.com/documentation/iobluetooth/bluetoothhcipowerstate
        // (read 2026-11-30); ON 0x01, OFF 0x00, Unintialized 0xFF per objc2-io-bluetooth 0.3.2 Bluetooth.rs.
        assert_eq!(from_power_state(1), Ok(()));
        assert_eq!(from_power_state(0), Err(MacError::AdapterOff));
        assert_eq!(from_power_state(0xFF), Err(MacError::AdapterMissing));
        assert_eq!(from_power_state(2), Err(MacError::PowerState(2)));
    }

    #[test]
    fn display_is_fixed_english_with_padded_hex() {
        assert_eq!(
            MacError::IoReturn(0xE000_02BC).to_string(),
            "macOS Bluetooth error 0xE00002BC"
        );
    }
}
