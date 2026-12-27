//! What listing the paired devices gave: the devices read, and the ones that could not be.

use crate::{BtAddr, PairedDevice, TransportError};

/// A paired device whose facts could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// Its address.
    pub addr: BtAddr,
    /// Its name, if that could be read.
    pub name: Option<String>,
    /// Whether the OS says it is connected; `false` also when that could not be read.
    pub connected: bool,
    /// Why it could not be read.
    pub error: TransportError,
}

/// The paired devices: one that fails to be read is named with its error and does not take the
/// others with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The devices that were read.
    pub devices: Vec<PairedDevice>,
    /// The devices that were not.
    pub unread: Vec<Unread>,
}

impl Listing {
    /// Adds a device that could not be read. One that is no longer paired is left out.
    ///
    /// # Errors
    /// An error that is about the adapter or about permission, not about this device: the whole
    /// listing failed.
    pub fn add_unread(&mut self, device: Unread) -> Result<(), TransportError> {
        match device.error {
            TransportError::AdapterMissing
            | TransportError::ServiceGone
            | TransportError::AdapterOff
            | TransportError::Unsupported { .. }
            | TransportError::PermissionDenied => return Err(device.error),
            TransportError::NotPaired => {}
            TransportError::NotConnected
            | TransportError::ProfileBusy
            | TransportError::HeldBySystem
            | TransportError::ConnectionRefused
            | TransportError::Timeout
            | TransportError::ServiceNotFound
            | TransportError::NotOnThisPlatform
            | TransportError::Os(_) => self.unread.push(device),
        }
        Ok(())
    }

    /// The devices, if every one was read.
    ///
    /// # Errors
    /// The error of the first device that was not.
    pub fn complete(self) -> Result<Vec<PairedDevice>, TransportError> {
        match self.unread.into_iter().next() {
            Some(device) => Err(device.error),
            None => Ok(self.devices),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unread(error: TransportError) -> Unread {
        Unread {
            addr: BtAddr([2, 0, 0, 0, 0, 1]),
            name: None,
            connected: true,
            error,
        }
    }

    #[test]
    fn one_unread_device_is_named_and_an_adapter_error_fails_the_listing() {
        // Behaviour defined here.
        let mut listing = Listing::default();
        assert_eq!(listing.add_unread(unread(TransportError::Timeout)), Ok(()));
        assert_eq!(
            listing.add_unread(unread(TransportError::NotPaired)),
            Ok(())
        );
        assert_eq!(listing.unread, vec![unread(TransportError::Timeout)]);
        for error in [
            TransportError::AdapterOff,
            TransportError::AdapterMissing,
            TransportError::ServiceGone,
            TransportError::PermissionDenied,
        ] {
            assert_eq!(listing.add_unread(unread(error.clone())), Err(error));
        }
        assert_eq!(listing.complete(), Err(TransportError::Timeout));
    }
}
