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
    /// Whether the facts that identify the model (`modalias`, `uuids`) were read. `false` means
    /// the OS has not read them for this device yet (for example macOS has no cached service
    /// records), so they are empty because unread, not because the device has none. Nothing may
    /// call such a device unsupported (rule A1).
    pub identity_known: bool,
}

/// What kind of link to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkProfile {
    /// A classic RFCOMM serial link to the service with this UUID.
    Rfcomm {
        /// The service UUID.
        service: Uuid128,
    },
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
    /// The adapter appeared, powered on, powered off or went away. It names no device and
    /// carries no state: the listing is the truth, so the manager lists again.
    ///
    /// This is the one place the adapter-event contract is written; every backend implements it
    /// and tests its half:
    /// 1. A backend emits it at every such transition, also when no device is paired, followed or
    ///    connected. Without it a listing error (`AdapterOff`, `AdapterMissing`) would stay
    ///    shown after the radio is back, and a front end would show stale state (rule A1).
    /// 2. It is emitted once when the watch is armed, as well as on transitions, so a change
    ///    between the manager's first listing and the arming is not lost. A relist is cheap and
    ///    correct; a missed one is not.
    /// 3. A missing adapter at start (an app started at login, before the controller is ready)
    ///    does not end the stream. The backend retries until an adapter appears, and then emits
    ///    this event. The stream ends only when the receiver is dropped or the cause is
    ///    permanent (permission denied, no backend).
    /// 4. Events may be coalesced or dropped when the queue is full, because the manager lists
    ///    again after the last event it receives and the listing reads live state.
    /// 5. A backend may also use it to ask for one relist that names no device, when it lost
    ///    notifications it cannot attribute (a Windows queue overflow that dropped an `Updated`).
    Adapter,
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
    /// The OS Bluetooth stack reported an error.
    #[error("Bluetooth stack error: {0}")]
    Os(String),
    /// This computer, adapter or OS cannot do what was asked, and retrying will not change it.
    /// `reason` says why, in words for the user.
    #[error("{reason}")]
    Unsupported {
        /// Why the request cannot be served here.
        reason: &'static str,
    },
    /// The OS does not let device-center use Bluetooth until the user allows it.
    #[error("{}", PERMISSION_DENIED)]
    PermissionDenied,
}

/// The text of [`TransportError::PermissionDenied`], as a `&'static str` for callers that carry a
/// refusal reason.
pub const PERMISSION_DENIED: &str =
    "device-center is not allowed to use Bluetooth; allow it in the system's privacy settings";

/// The one seam to the OS Bluetooth stack.
pub trait Transport: Send + Sync {
    /// Lists paired devices.
    ///
    /// Backend contract: while the adapter is off or missing, this never reports a device as
    /// connected. It returns [`TransportError::AdapterOff`] or [`TransportError::AdapterMissing`],
    /// or lists every paired device as not connected; leaving devices out of the list is allowed.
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
    /// A bounded stream of OS connection events.
    ///
    /// Backend contract: when the adapter goes off or away, the stream delivers
    /// [`TransportEvent::Disconnected`] for every device last reported connected, or it ends. The
    /// manager lists devices again only when an event arrives, so without one the list would
    /// never be refreshed. A backend's hardware checks confirm that the platform's notifications
    /// fire when the radio is switched off.
    ///
    /// Backend contract: it also delivers [`TransportEvent::Adapter`] when the adapter appears,
    /// powers on or off or goes away, as that variant's documentation lists.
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
    fn refusal_errors_display_their_reason() {
        let reason = "this adapter has no classic Bluetooth";
        assert_eq!(TransportError::Unsupported { reason }.to_string(), reason);
        assert_eq!(
            TransportError::PermissionDenied.to_string(),
            PERMISSION_DENIED
        );
    }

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
}
