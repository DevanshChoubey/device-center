//! Transport seam types.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use dc_protocol::model::Uuid128;
use tokio::sync::mpsc;

use crate::fixture::hex_byte;
use crate::radio::{PairError, PairSession, ScanSession, not_on_this_platform_scan};

/// A Bluetooth device address.
///
/// `Debug` is masked (`**:**:**:**:**:**`) so a stray `{:?}` cannot leak it. `Display` prints the
/// full `AA:BB:CC:DD:EE:FF` form and is for use inside `dc-transport` and `dc-api` only: front
/// ends must not print it, and nothing may log it (rule D7).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BtAddr(pub [u8; 6]);

impl BtAddr {
    /// Parses `AA:BB:CC:DD:EE:FF` (either case). Returns `None` on anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = [0u8; 6];
        let mut slots = out.iter_mut();
        let mut parts = text.split(':');
        for part in parts.by_ref().take(6) {
            *slots.next()? = hex_byte(part)?;
        }
        if slots.next().is_some() || parts.next().is_some() {
            return None;
        }
        Some(Self(out))
    }
}

impl fmt::Debug for BtAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("**:**:**:**:**:**")
    }
}

impl fmt::Display for BtAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, byte) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(":")?;
            }
            write!(f, "{byte:02X}")?;
        }
        Ok(())
    }
}

/// A device the OS reports as paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    /// Its address.
    pub addr: BtAddr,
    /// The advertised name, if known.
    pub name: Option<String>,
    /// The BlueZ-style modalias, if known.
    pub modalias: Option<String>,
    /// Service UUIDs the device advertises.
    pub uuids: Vec<Uuid128>,
    /// Whether the OS says it is connected right now.
    pub connected: bool,
}

/// What kind of link to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkProfile {
    /// A classic RFCOMM serial link to the service with this UUID.
    Rfcomm {
        /// The service UUID.
        service: Uuid128,
    },
    /// A classic L2CAP link to this protocol service multiplexer, one packet per chunk each way.
    /// Opened only to a device that is paired and already connected.
    L2cap {
        /// The PSM.
        psm: u16,
    },
    /// A Bluetooth LE GATT link on a second, LE address of the device, one chunk per notification
    /// or write each way. The LE address is the one whose manufacturer data for `manufacturer`
    /// starts with the paired device's address (see [`claims_address`]); it is looked for only
    /// while the paired device is connected. Writes go without response.
    Gatt {
        /// The Bluetooth company id of the manufacturer data.
        manufacturer: u16,
        /// The characteristic the device notifies on.
        notify: Uuid128,
        /// The characteristic written to.
        write: Uuid128,
        /// Whether the open may run LE discovery when BlueZ does not already hear the LE address.
        /// `false` uses a known address only and answers [`TransportError::ServiceNotFound`]
        /// at once without one. Discovery can disturb the audio, so a caller allows it at most
        /// once per connection of the paired device.
        discover: bool,
    },
}

/// Whether manufacturer data names `classic` as the address of the device it belongs to: its first
/// six bytes are that address, in the order it is written. Nothing else (a shared tail of the
/// address, a name) makes an LE address the paired device's.
#[must_use]
pub fn claims_address(data: &[u8], classic: BtAddr) -> bool {
    data.get(..6) == Some(&classic.0[..])
}

/// An open byte link. It is closed when `rx` yields `None`; dropping the `Link` closes it.
#[derive(Debug)]
pub struct Link {
    /// Chunks received from the device.
    pub rx: mpsc::Receiver<Vec<u8>>,
    /// Chunks to send to the device.
    pub tx: mpsc::Sender<Vec<u8>>,
}

/// A change the OS reports about a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportEvent {
    /// The device connected.
    Connected(BtAddr),
    /// The device disconnected.
    Disconnected(BtAddr),
    /// Some other property of the device changed.
    Changed(BtAddr),
}

/// A boxed future, so [`Transport`] stays dyn-compatible.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Why a transport call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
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
    /// Another client already holds the profile.
    #[error("the device's profile is in use by another connection")]
    ProfileBusy,
    /// The device did not answer in time.
    #[error("the device did not answer in time")]
    Timeout,
    /// The device does not offer the control channel asked for (no LE address claims it, or the
    /// address lacks the characteristics). Trying again will not help until the device connects
    /// again.
    #[error("the device offers no such control channel")]
    ServiceNotFound,
    /// device-center cannot do this on this system.
    #[error("not available on this system")]
    NotOnThisPlatform,
    /// The OS Bluetooth stack reported an error.
    #[error("Bluetooth stack error: {0}")]
    Os(String),
}

/// The one seam to the OS Bluetooth stack.
pub trait Transport: Send + Sync {
    /// Lists paired devices.
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>>;
    /// Opens a link to a paired, connected device.
    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>>;
    /// Forgets (unpairs) a device: the OS removes its pairing, and disconnects it first if it is
    /// connected. The device must be paired again to be used.
    ///
    /// This is irreversible from here and is a sensitive action (rule A4): callers confirm it with
    /// the user first. [`TransportError::NotPaired`] if the OS does not know the address.
    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>>;
    /// Asks the OS to connect a paired device.
    ///
    /// `Ok` means only that the OS accepted the request: the device is connected once the OS reports
    /// it, by [`TransportEvent::Connected`] or in a listing read later. Dropping the future does not undo a
    /// request the OS already has. The default is [`TransportError::NotOnThisPlatform`].
    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        let _ = addr;
        Box::pin(async { Err(TransportError::NotOnThisPlatform) })
    }
    /// Asks the OS to disconnect a device; it stays paired. Confirmed as for
    /// [`Transport::connect`], by [`TransportEvent::Disconnected`], with the same default.
    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        let _ = addr;
        Box::pin(async { Err(TransportError::NotOnThisPlatform) })
    }
    /// A bounded stream of OS connection events.
    fn events(&self) -> mpsc::Receiver<TransportEvent>;
    /// Starts scanning for devices that are in pairing mode. Dropping the [`ScanSession`] stops
    /// discovery.
    ///
    /// The default is for a transport with no radio: the session yields one
    /// `Adapter(NotOnThisPlatform)`, so nothing claims a scan it cannot do.
    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        Box::pin(async { not_on_this_platform_scan() })
    }
    /// Pairs with the device at `addr`, marks it trusted and connects it.
    ///
    /// This is a sensitive action (rule A4): callers confirm it with the user first. The default
    /// is [`PairError::NotOnThisPlatform`].
    fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        let _ = addr;
        Box::pin(async { Err(PairError::NotOnThisPlatform) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addr_debug_is_masked() {
        assert_eq!(
            format!("{:?}", BtAddr([2, 0, 0, 0, 0, 1])),
            "**:**:**:**:**:**"
        );
    }

    #[test]
    fn addr_parse_and_display() {
        let a = BtAddr::parse("02:00:00:00:0a:Ff").unwrap();
        assert_eq!(a, BtAddr([2, 0, 0, 0, 0x0a, 0xff]));
        assert_eq!(a.to_string(), "02:00:00:00:0A:FF");
        for bad in [
            "",
            "02:00:00:00:00",
            "02:00:00:00:00:00:00",
            "02:00:00:00:00:+1",
            "0200000000001",
        ] {
            assert_eq!(BtAddr::parse(bad), None, "{bad:?}");
        }
    }

    // derived-upstream: socketByGatt.js `_mfgClaimsAddress` (:168-181, c7d169b). The data is that
    // of the X5 Pro BudsLink logged (`08 f0 b6 7e f9 f0 02 10`, edifierBudsSocket.js:58), with
    // the address part ours.
    #[test]
    fn manufacturer_data_claims_an_address_by_its_first_six_bytes() {
        let classic = BtAddr([0x02, 0, 0, 0, 0, 0x01]);
        assert!(claims_address(
            &[0x02, 0, 0, 0, 0, 0x01, 0x02, 0x10],
            classic
        ));
        assert!(claims_address(&[0x02, 0, 0, 0, 0, 0x01], classic));
        // the same tail, another vendor part; reversed; too short
        assert!(!claims_address(
            &[0x03, 0, 0, 0, 0, 0x01, 0x02, 0x10],
            classic
        ));
        assert!(!claims_address(
            &[0x01, 0, 0, 0, 0, 0x02, 0x02, 0x10],
            classic
        ));
        assert!(!claims_address(&[0x02, 0, 0, 0, 0], classic));
    }
}
