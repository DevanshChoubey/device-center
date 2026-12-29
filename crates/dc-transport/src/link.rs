//! Transport seam types.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use crate::Listing;
use dc_core::steps::{LinkNotes, Permission, Radio, RadioHealth};
use dc_protocol::address::{AddressClaim, Aside};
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
    /// A classic L2CAP link to this protocol service multiplexer, one packet per chunk each way.
    /// Opened only to a device that is paired and already connected.
    L2cap {
        /// The PSM.
        psm: u16,
    },
    /// A Bluetooth LE GATT link on a second, LE address of the device, one chunk per notification
    /// or write each way. The LE address is the one whose manufacturer data names the paired device's
    /// address in the maker's way (`claim`); it is looked for only while the paired device is
    /// connected. Writes go without response.
    Gatt {
        /// Where the maker's advert has the paired device's address.
        claim: AddressClaim,
        /// The service that must hold both characteristics; `None` takes them from any.
        service: Option<Uuid128>,
        /// The characteristic the device notifies on.
        notify: Uuid128,
        /// The characteristic written to.
        write: Uuid128,
        /// Characteristics that carry a value of their own, in the same service. What each tells, and what is asked of it,
        /// goes through the link's one stream in the form of [`Aside`].
        asides: &'static [Aside],
        /// Whether the open may run LE discovery when BlueZ does not already hear the LE address.
        /// `false` uses an address BlueZ hears, or else, once, the one the last open for this
        /// device used, and answers [`TransportError::ServiceNotFound`] at once without either.
        /// Discovery can disturb the audio, so a caller allows it on the first open of a
        /// connection of the paired device and rarely after (`dc-api` `manager/discovery.rs`).
        discover: bool,
    },
    /// As [`LinkProfile::Gatt`], for a device whose second address does not advertise the paired
    /// device's address but is named after it: the LE address whose name is the paired device's
    /// name followed by `suffix` (see [`named_after`]). A name does not prove whose address it
    /// is, so the caller must check, before it reads or changes anything, that the device on the
    /// link reports the paired device's address. Writes wait for the device's response.
    GattNamed {
        /// What the second address adds to the paired device's name.
        suffix: &'static str,
        /// The characteristic the device notifies on.
        notify: Uuid128,
        /// The characteristic written to.
        write: Uuid128,
        /// As in [`LinkProfile::Gatt`].
        discover: bool,
    },
}

/// Whether `name` is the name of the paired device called `classic` followed by `suffix`. If
/// `classic` ends in `suffix` itself, it is not added a second time. An unnamed device has no such
/// address.
#[must_use]
pub fn named_after(name: &str, classic: &str, suffix: &str) -> bool {
    let classic = classic.strip_suffix(suffix).unwrap_or(classic);
    !classic.is_empty() && name.strip_prefix(classic) == Some(suffix)
}

/// Whether manufacturer data names `classic` as the address of the device it belongs to: its first
/// six bytes are that address, in the order it is written. Nothing else (a shared tail of the
/// address, a name) makes an LE address the paired device's.
#[must_use]
pub fn claims_address(data: &[u8], classic: BtAddr) -> bool {
    AddressClaim::Starts(0).names(0, data, classic.0)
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
    /// The Bluetooth service of this computer is not running (Linux: BlueZ), so nothing is known of its adapters.
    #[error("the Bluetooth service of this computer is not running")]
    ServiceGone,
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
    /// The computer's own Bluetooth service holds the profile.
    #[error("the computer's Bluetooth service is using the device's profile")]
    HeldBySystem,
    /// The device refused the connection.
    #[error("the device refused the connection")]
    ConnectionRefused,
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

/// What a listing's answer says of the permission and the radio.
#[must_use]
pub fn health_of(listed: &Result<(), TransportError>) -> RadioHealth {
    let (permission, radio) = match listed {
        Ok(()) => (Permission::Allowed, Radio::On),
        Err(TransportError::AdapterOff) => (Permission::Allowed, Radio::Off),
        Err(TransportError::AdapterMissing) => (Permission::Allowed, Radio::Missing),
        Err(TransportError::ServiceGone) => (Permission::Allowed, Radio::NoService),
        Err(TransportError::PermissionDenied) => (Permission::Denied, Radio::NotKnown(None)),
        Err(
            TransportError::NotPaired
            | TransportError::NotConnected
            | TransportError::ProfileBusy
            | TransportError::HeldBySystem
            | TransportError::ConnectionRefused
            | TransportError::Timeout
            | TransportError::ServiceNotFound
            | TransportError::NotOnThisPlatform
            | TransportError::Os(_)
            | TransportError::Unsupported { .. },
        ) => (Permission::NotKnown(None), Radio::NotKnown(None)),
    };
    RadioHealth { permission, radio }
}

/// The one seam to the OS Bluetooth stack.
pub trait Transport: Send + Sync {
    /// Lists paired devices.
    ///
    /// Backend contract: while the adapter is off or missing, this never reports a device as
    /// connected. It returns [`TransportError::AdapterOff`], [`TransportError::AdapterMissing`] or [`TransportError::ServiceGone`],
    /// or lists every paired device as not connected; leaving devices out of the list is allowed.
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>>;
    /// As [`Transport::paired_devices`], but a device that cannot be read is listed with its error
    /// and does not fail the listing. A backend that reads each device on its own implements it.
    fn list(&self) -> BoxFuture<'_, Result<Listing, TransportError>> {
        Box::pin(async {
            Ok(Listing {
                devices: self.paired_devices().await?,
                unread: Vec::new(),
            })
        })
    }
    /// Opens a link to a paired, connected device.
    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>>;
    /// As [`Transport::open`], telling each step on the way, and later how the link ended, to
    /// `notes`. The default tells nothing.
    fn open_noted(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
        notes: LinkNotes,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        let _ = notes;
        self.open(addr, profile)
    }
    /// Whether this app may use Bluetooth, and whether the radio is on. It asks no device anything.
    /// The default reads both from what [`Transport::list`] answers.
    fn health(&self) -> BoxFuture<'_, RadioHealth> {
        Box::pin(async move { health_of(&self.list().await.map(|_| ())) })
    }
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

    // provenance: derived-doc, AhmadRun/jbl-control `bin/jbl/fastpair.py:48` (a276b85) and
    // duskyme/jbl-tune-flex-ctrl README.md:95 (b8bb0ed), read 2026-12-20: "JBL Tune Flex 2-LE"
    #[test]
    fn a_second_address_is_named_after_the_paired_device() {
        assert!(named_after("JBL Tune Flex 2-LE", "JBL Tune Flex 2", "-LE"));
        for (name, classic) in [
            ("JBL Tune Flex 2", "JBL Tune Flex 2"),
            ("JBL Tune Flex 2-LE", "JBL Tune Flex"),
            ("JBL Wave Buds 2-LE", "JBL Tune Flex 2"),
            ("My JBL Tune Flex 2-LE", "JBL Tune Flex 2"),
            ("-LE", ""),
            ("-LE", "-LE"),
            ("JBL Tune Flex 2-LE-LE", "JBL Tune Flex 2-LE"),
            ("JBL Tune Flex 2", "JBL Tune Flex 2-LE"),
        ] {
            assert!(!named_after(name, classic, "-LE"), "{name}");
        }
        // provenance: derived-doc, emperorbug46/JblTray `src/Startup.cs:35-49` (5ccf929), read
        // 2026-12-22: the paired device can have the ending in its own name already
        assert!(named_after(
            "JBL Tune Flex 2-LE",
            "JBL Tune Flex 2-LE",
            "-LE"
        ));
    }
}
