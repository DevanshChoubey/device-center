//! Finding an RFCOMM service to open: Windows' cached records first, then the device itself.
//!
//! Listing already reads the cache first. Asking the device (`Uncached`) runs an SDP query, which
//! can be slow while audio streams; the open has one [`crate::raw::OPEN_TIMEOUT`] for everything.
//! A cached record can be stale (the device moved the service to another channel), so a connect
//! through a cached record that fails is tried once more with a fresh record.
//!
//! Behaviour defined here, after an audit against the Windows backends of the Galaxy Buds Client
//! (`timschneeb/GalaxyBudsClient`, read 2026-12-07), which ask the device every time.

use crate::error::WinError;

/// Where a lookup reads the service records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    /// Windows' cached records (`BluetoothCacheMode::Cached`).
    Cached,
    /// The device itself (`BluetoothCacheMode::Uncached`).
    Fresh,
}

/// What the open does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Connect to the service found.
    Connect,
    /// Look the service up again, this way.
    LookUp(Lookup),
    /// Give up with this error.
    Fail(WinError),
}

/// The first lookup of an open.
pub const FIRST: Lookup = Lookup::Cached;

/// After a lookup that found a service (`found`) or none.
#[must_use]
pub fn after_lookup(lookup: Lookup, found: bool) -> Next {
    match (lookup, found) {
        (Lookup::Cached | Lookup::Fresh, true) => Next::Connect,
        (Lookup::Cached, false) => Next::LookUp(Lookup::Fresh),
        (Lookup::Fresh, false) => Next::Fail(WinError::ServiceNotFound),
    }
}

/// After a lookup or connect that failed with `error`. A cached record gets one fresh retry,
/// unless the error says a fresh record cannot help: the device is gone, busy, slow, or Bluetooth
/// is not allowed or not available.
#[must_use]
pub fn after_failure(lookup: Lookup, error: WinError) -> Next {
    if lookup == Lookup::Fresh || !fresh_may_help(error) {
        return Next::Fail(error);
    }
    Next::LookUp(Lookup::Fresh)
}

fn fresh_may_help(error: WinError) -> bool {
    match error {
        WinError::ServiceNotFound
        // The channel of an old record may be the one refused.
        | WinError::ConnectionRefused
        | WinError::Hresult(_)
        | WinError::BluetoothStatus(_)
        | WinError::NotConnected => true,
        WinError::AdapterMissing
        | WinError::AdapterOff
        | WinError::NoClassic
        | WinError::NotPaired
        | WinError::ProfileBusy
        | WinError::Timeout
        | WinError::PermissionDenied
        | WinError::RadioUnsupported
        | WinError::UnpairInProgress
        | WinError::UnpairStatus(_)
        | WinError::NoRuntime
        | WinError::RadioState(_)
        | WinError::NotAudio
        | WinError::NoAudioEndpoint => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_is_read_first_and_the_device_asked_when_it_has_nothing() {
        assert_eq!(FIRST, Lookup::Cached);
        assert_eq!(after_lookup(Lookup::Cached, true), Next::Connect);
        assert_eq!(
            after_lookup(Lookup::Cached, false),
            Next::LookUp(Lookup::Fresh)
        );
        assert_eq!(after_lookup(Lookup::Fresh, true), Next::Connect);
        assert_eq!(
            after_lookup(Lookup::Fresh, false),
            Next::Fail(WinError::ServiceNotFound)
        );
    }

    #[test]
    fn a_failure_through_a_cached_record_gets_one_fresh_retry() {
        // A stale cached channel must not fail every open forever.
        let socket = WinError::Hresult(0x8007_2751);
        assert_eq!(
            after_failure(Lookup::Cached, socket),
            Next::LookUp(Lookup::Fresh)
        );
        assert_eq!(after_failure(Lookup::Fresh, socket), Next::Fail(socket));
    }

    #[test]
    fn a_fresh_record_is_not_tried_when_it_cannot_help() {
        for error in [
            WinError::ProfileBusy,
            WinError::Timeout,
            WinError::PermissionDenied,
            WinError::AdapterOff,
            WinError::NotPaired,
        ] {
            assert_eq!(after_failure(Lookup::Cached, error), Next::Fail(error));
        }
    }

    #[test]
    fn a_refusal_of_a_cached_channel_asks_the_device_again() {
        // Behaviour defined here, as before the refusal had a name.
        assert_eq!(
            after_failure(Lookup::Cached, WinError::ConnectionRefused),
            Next::LookUp(Lookup::Fresh)
        );
        assert_eq!(
            after_failure(Lookup::Fresh, WinError::ConnectionRefused),
            Next::Fail(WinError::ConnectionRefused)
        );
    }
}
